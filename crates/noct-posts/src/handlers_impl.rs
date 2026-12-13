use crate::{
    LinkBibliographyEntry, MediaBibliographyEntry, MyLinkEntry, PostCreate, PostRow, PostTranslation, PostUpdate,
    PublishRequest, TranslationSummary, UNPROTECTED_SQL, UnlockRequest, VISIBLE_SQL, preview, protection, render_open,
    rules::{self, UserNames},
};
use noct_core::Timestamp;
use noct_core::{
    Actor, ApiError, AppState, BlogRef, Entity, ExtCtx, Op, RouteCtx, access_gate, body_map,
    bus::{Kind, outbox},
    can_view_blog, can_write_blog, event_envelope, load_blog, map_db_error, membership_role, parse_uuid, revalidate,
};
use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, QueryBuilder};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

/// Maximum length of `q` in the search, in Unicode characters (not in bytes).
const MAX_SEARCH_QUERY_CHARS: usize = 200;

/// Maps a unique violation on the post slug (per blog and locale) to a 409 with a translated message;
/// other database errors go through the shared mapping.
fn map_slug_conflict(err: sqlx::Error) -> ApiError {
    let is_slug_conflict = matches!(&err, sqlx::Error::Database(db)
        if db.code().as_deref() == Some("23505") && db.constraint() == Some("uq_post_blog_slug_locale"));
    if is_slug_conflict { ApiError::conflict(noct_core::tr!("posts.slug_taken")) } else { map_db_error(err, &[]) }
}

fn actor(ctx: &RouteCtx) -> Result<Actor, ApiError> {
    ctx.actor.clone().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("posts.not_authenticated")))
}

fn scoped_blog(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope del blog assente"))
}

fn path_uuid(ctx: &RouteCtx, name: &str) -> Result<Uuid, ApiError> {
    parse_uuid(ctx.path.get(name).map(String::as_str).unwrap_or_default())
}

fn not_found() -> ApiError {
    ApiError::not_found(noct_core::tr!("posts.post_not_found"))
}

async fn fetch_row(conn: &mut PgConnection, id: Uuid, lock: bool) -> Result<Option<PostRow>, ApiError> {
    let sql = format!("{} WHERE p.id = $1{}", PostRow::SELECT, if lock { " FOR UPDATE OF p" } else { "" });
    Ok(sqlx::query_as::<_, PostRow>(&sql).bind(id).fetch_optional(conn).await?)
}

async fn fetch_row_pool(st: &AppState, id: Uuid) -> Result<Option<PostRow>, ApiError> {
    Ok(sqlx::query_as::<_, PostRow>(&format!("{} WHERE p.id = $1", PostRow::SELECT))
        .bind(id)
        .fetch_optional(&st.db)
        .await?)
}

async fn row_or_404(st: &AppState, id: Uuid) -> Result<PostRow, ApiError> {
    fetch_row_pool(st, id).await?.ok_or_else(not_found)
}

async fn blog_of(st: &AppState, row: &PostRow) -> Result<BlogRef, ApiError> {
    load_blog(st, &row.blog_slug).await?.ok_or_else(|| ApiError::not_found(noct_core::tr!("posts.blog_not_found")))
}

/// Single post, with the library metadata of the images it shows. The caller has already checked
/// that the reader can see the post. Lists do not carry the metadata. `open`: a protected post is
/// shown whole (see [`crate::out::render_open`]).
async fn render_one(st: &AppState, row: PostRow, open: bool) -> Result<Value, ApiError> {
    let locked = row.is_protected() && !open;
    let text = if locked { "" } else { row.content.as_str() };
    let images =
        noct_core::media_meta::for_content(&st.db, Some(row.blog_id), text, row.cover_image_url.as_deref()).await?;
    let mut post = render_open(st, vec![row], |_| open).await?.pop().ok_or_else(not_found)?;
    post["image_metadata"] = json!(images);
    Ok(post)
}

fn revalidate_post(st: &AppState, row: &PostRow) {
    st.services.revalidate.spawn(vec![
        revalidate::feed(),
        revalidate::blog(&row.blog_slug),
        revalidate::post(&row.blog_slug, &row.slug),
    ]);
}

async fn can_review(st: &AppState, user: Uuid, blog: &BlogRef) -> Result<bool, ApiError> {
    Ok(blog.owner_id == user || membership_role(st, user, blog.id).await?.as_deref() == Some("revisore"))
}

/// Public name with which `user` signs the posts of `blog` (membership alias → blog name → profile).
async fn author_name(conn: &mut PgConnection, user: Uuid, blog: Uuid) -> Result<String, ApiError> {
    let (alias, default): (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT (SELECT author_display_name FROM blog_memberships WHERE user_id = $1 AND blog_id = $2),
                (SELECT default_author_display_name FROM blogs WHERE id = $2)",
    )
    .bind(user)
    .bind(blog)
    .fetch_one(&mut *conn)
    .await?;
    let (username, display_name, first_name, last_name, style, verified_domain): (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT username, display_name, first_name, last_name, post_author_name_style::text, verified_domain
         FROM users WHERE id = $1",
    )
    .bind(user)
    .fetch_one(&mut *conn)
    .await?;
    Ok(rules::pick_display_name(
        alias.as_deref(),
        default.as_deref(),
        &UserNames { username, display_name, first_name, last_name, style, verified_domain },
    ))
}

/// Replaces the effective tags of the post (tags created on demand).
async fn sync_tags(conn: &mut PgConnection, post: Uuid, tags: &[String]) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM post_tags WHERE post_id = $1").bind(post).execute(&mut *conn).await?;
    if tags.is_empty() {
        return Ok(());
    }
    sqlx::query("INSERT INTO tags (name) SELECT unnest($1::text[]) ON CONFLICT (name) DO NOTHING")
        .bind(tags)
        .execute(&mut *conn)
        .await?;
    sqlx::query("INSERT INTO post_tags (post_id, tag_id) SELECT $1, id FROM tags WHERE name = ANY($2)")
        .bind(post)
        .bind(tags)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Rewrites the cache of cited media and links from the Markdown (the single source of truth).
async fn sync_content_refs(conn: &mut PgConnection, post: Uuid, content: &str) -> Result<(), ApiError> {
    let media: Vec<Value> = rules::extract_media(content)
        .into_iter()
        .map(|m| json!({"position": m.position, "url": m.url, "alt_text": m.alt_text, "categories": m.categories, "is_sensitive": m.is_sensitive}))
        .collect();
    let links: Vec<Value> = rules::extract_links(content)
        .into_iter()
        .map(|l| json!({"position": l.position, "url": l.url, "link_text": l.link_text}))
        .collect();
    sqlx::query("DELETE FROM post_media WHERE post_id = $1").bind(post).execute(&mut *conn).await?;
    sqlx::query("DELETE FROM post_links WHERE post_id = $1").bind(post).execute(&mut *conn).await?;
    if !media.is_empty() {
        sqlx::query(
            "INSERT INTO post_media (post_id, position, url, alt_text, categories, is_sensitive)
             SELECT $1, x.position, x.url, x.alt_text, ARRAY(SELECT jsonb_array_elements_text(x.categories)), x.is_sensitive
             FROM jsonb_to_recordset($2::jsonb) AS x(position int, url text, alt_text text, categories jsonb, is_sensitive bool)",
        )
        .bind(post)
        .bind(Value::Array(media))
        .execute(&mut *conn)
        .await?;
    }
    if !links.is_empty() {
        sqlx::query(
            "INSERT INTO post_links (post_id, position, url, link_text)
             SELECT $1, x.position, x.url, x.link_text
             FROM jsonb_to_recordset($2::jsonb) AS x(position int, url text, link_text text)",
        )
        .bind(post)
        .bind(Value::Array(links))
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

async fn emit(
    conn: &mut PgConnection,
    ctx: &RouteCtx,
    blog: &BlogRef,
    actor: &Actor,
    subject: &str,
    data: Value,
) -> Result<(), ApiError> {
    let envelope = event_envelope(crate::MODULE_NAME, Some(blog), Some(actor), data);
    outbox::enqueue(conn, Kind::Event, subject, &envelope).await.map(|_| ()).map_err(ApiError::internal)?;
    let _ = ctx;
    Ok(())
}

/// "Post saved" event: consumed by the backup to storage. It contains the text because the
/// consumer must not reread a state that may have changed in the meantime.
async fn emit_saved(
    conn: &mut PgConnection,
    ctx: &RouteCtx,
    blog: &BlogRef,
    actor: &Actor,
    row: &PostRow,
) -> Result<(), ApiError> {
    emit(
        conn,
        ctx,
        blog,
        actor,
        "posts.post.saved",
        json!({
            "post_id": row.id, "blog_id": row.blog_id, "owner_id": row.blog_owner_id,
            "title": row.title, "content": row.content, "locale": row.locale,
        }),
    )
    .await
}

struct NewPost<'a> {
    id: Uuid,
    group: Uuid,
    content_kind: &'a str,
    locale: &'a str,
    slug: &'a str,
    title: &'a str,
    subtitle: Option<String>,
    content: &'a str,
    cover_url: Option<&'a str>,
    cover_categories: Vec<String>,
    cover_sensitive: bool,
    cover_alt: &'a str,
    manual_tags: Vec<String>,
    effective_tags: Vec<String>,
}

async fn insert_post(conn: &mut PgConnection, blog: &BlogRef, author: Uuid, p: &NewPost<'_>) -> Result<(), ApiError> {
    let name = author_name(conn, author, blog.id).await?;
    sqlx::query(
        "INSERT INTO posts (id, blog_id, author_id, author_display_name, locale, translation_group_id, title, subtitle, slug, content,
                            cover_image_url, cover_image_is_sensitive, cover_image_categories, cover_image_alt_text, manual_tags, content_kind)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16::post_content_kind)",
    )
    .bind(p.id)
    .bind(blog.id)
    .bind(author)
    .bind(name)
    .bind(p.locale)
    .bind(p.group)
    .bind(p.title)
    .bind(&p.subtitle)
    .bind(p.slug)
    .bind(p.content)
    .bind(p.cover_url)
    .bind(p.cover_sensitive)
    .bind(&p.cover_categories)
    .bind(p.cover_alt)
    .bind(&p.manual_tags)
    .bind(p.content_kind)
    .execute(&mut *conn)
    .await
    .map_err(map_slug_conflict)?;
    sync_tags(conn, p.id, &p.effective_tags).await?;
    sync_content_refs(conn, p.id, p.content).await
}

// ---- creation and translations ------------------------------------------------------------------

pub async fn create_post(ctx: RouteCtx, body: PostCreate) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let st = &ctx.state;
    let blog = scoped_blog(&ctx)?;
    let (default_locale, space_kind, wiki_enabled): (String, String, bool) =
        sqlx::query_as("SELECT default_locale, kind::text, wiki_enabled FROM blogs WHERE id = $1")
            .bind(blog.id)
            .fetch_one(&st.db)
            .await?;
    let content_kind = rules::resolve_content_kind(&space_kind, wiki_enabled, body.content_kind.as_deref())
        .map_err(ApiError::bad_request)?;
    let locale = body.locale.clone().unwrap_or(default_locale);
    noct_blogs::rules::validate_locale(&locale).map_err(ApiError::bad_request)?;
    rules::validate_post_slug(&body.slug).map_err(ApiError::bad_request)?;
    rules::validate_galleries(&body.content).map_err(ApiError::bad_request)?;
    let (manual_tags, effective_tags) =
        rules::resolve_tags(body.tags.as_deref().unwrap_or_default(), &body.content).map_err(ApiError::bad_request)?;
    let cover_categories = rules::validate_categories(body.cover_image_categories.as_deref().unwrap_or_default())
        .map_err(ApiError::bad_request)?;
    let password = password_change(&body_map(&ctx.body))?.flatten();

    let id = Uuid::new_v4();
    let mut tx = st.db.begin().await?;
    insert_post(
        &mut tx,
        blog,
        actor.user_id,
        &NewPost {
            id,
            group: id,
            content_kind,
            locale: &locale,
            slug: &body.slug,
            title: &body.title,
            subtitle: rules::normalize_subtitle(body.subtitle.as_deref()),
            content: &body.content,
            cover_url: body.cover_image_url.as_deref().filter(|u| !u.is_empty()),
            cover_sensitive: body.cover_image_is_sensitive.unwrap_or(false) || !cover_categories.is_empty(),
            cover_categories,
            cover_alt: body.cover_image_alt_text.as_deref().unwrap_or_default(),
            manual_tags,
            effective_tags,
        },
    )
    .await?;
    if let Some(hash) = &password {
        sqlx::query("UPDATE posts SET password_hash = $2 WHERE id = $1").bind(id).bind(hash).execute(&mut *tx).await?;
    }
    st.extensions
        .apply(
            &mut tx,
            Entity::Post,
            &ExtCtx { state: st, op: Op::Create, entity_id: id, source_id: None, blog, actor: &actor },
            &body_map(&ctx.body),
        )
        .await?;
    let row = fetch_row(&mut tx, id, false).await?.ok_or_else(not_found)?;
    emit_saved(&mut tx, &ctx, blog, &actor, &row).await?;
    tx.commit().await?;
    if row.is_publicly_visible() {
        revalidate_post(st, &row);
    }
    render_one(st, row, true).await
}

pub async fn add_translation(ctx: RouteCtx, body: PostTranslation) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let st = &ctx.state;
    let original = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &original).await?;
    if !can_write_blog(st, Some(actor.user_id), &blog).await? {
        return Err(ApiError::forbidden(noct_core::tr!("posts.write_forbidden")));
    }
    noct_blogs::rules::validate_locale(&body.locale).map_err(ApiError::bad_request)?;
    rules::validate_post_slug(&body.slug).map_err(ApiError::bad_request)?;
    rules::validate_galleries(&body.content).map_err(ApiError::bad_request)?;
    let (manual_tags, effective_tags) =
        rules::resolve_tags(body.tags.as_deref().unwrap_or_default(), &body.content).map_err(ApiError::bad_request)?;
    let cover_categories = rules::validate_categories(body.cover_image_categories.as_deref().unwrap_or_default())
        .map_err(ApiError::bad_request)?;

    let id = Uuid::new_v4();
    let mut tx = st.db.begin().await?;
    insert_post(
        &mut tx,
        &blog,
        actor.user_id,
        &NewPost {
            id,
            group: original.translation_group_id,
            // the whole translation group has the same nature
            content_kind: &original.content_kind,
            locale: &body.locale,
            slug: &body.slug,
            title: &body.title,
            subtitle: rules::normalize_subtitle(body.subtitle.as_deref()),
            content: &body.content,
            cover_url: body.cover_image_url.as_deref().filter(|u| !u.is_empty()),
            cover_sensitive: body.cover_image_is_sensitive.unwrap_or(false) || !cover_categories.is_empty(),
            cover_categories,
            cover_alt: body.cover_image_alt_text.as_deref().unwrap_or_default(),
            manual_tags,
            effective_tags,
        },
    )
    .await?;
    // a translation of a protected post is protected with the same password
    if let Some(hash) = &original.password_hash {
        sqlx::query("UPDATE posts SET password_hash = $2 WHERE id = $1").bind(id).bind(hash).execute(&mut *tx).await?;
    }
    st.extensions
        .apply(
            &mut tx,
            Entity::Post,
            &ExtCtx {
                state: st,
                op: Op::Translate,
                entity_id: id,
                source_id: Some(original.id),
                blog: &blog,
                actor: &actor,
            },
            &body_map(&ctx.body),
        )
        .await?;
    let row = fetch_row(&mut tx, id, false).await?.ok_or_else(not_found)?;
    emit_saved(&mut tx, &ctx, &blog, &actor, &row).await?;
    tx.commit().await?;
    if row.is_publicly_visible() {
        revalidate_post(st, &row);
    }
    render_one(st, row, true).await
}

pub async fn list_translations(ctx: RouteCtx) -> Result<Vec<TranslationSummary>, ApiError> {
    let st = &ctx.state;
    let original = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &original).await?;
    if !can_view_blog(st, ctx.actor.as_ref().map(|a| a.user_id), &blog).await? {
        return Err(not_found());
    }
    Ok(sqlx::query_as(&format!(
        "SELECT p.id, p.locale, p.slug, p.status::text AS status FROM posts p
         WHERE p.translation_group_id = $1 AND {VISIBLE_SQL} ORDER BY p.locale"
    ))
    .bind(original.translation_group_id)
    .fetch_all(&st.db)
    .await?)
}

// ---- reads -----------------------------------------------------------------------------------------

fn limit_offset(ctx: &RouteCtx) -> Result<(i64, i64), ApiError> {
    let num = |k: &str, default: i64| -> Result<i64, ApiError> {
        match ctx.query.get(k) {
            None => Ok(default),
            Some(v) => v.parse().map_err(|_| ApiError::unprocessable(noct_core::tr!("posts.param_invalid", key = k))),
        }
    };
    Ok((num("limit", 20)?.clamp(1, 50), num("offset", 0)?.max(0)))
}

pub async fn list_posts(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let st = &ctx.state;
    let blog = scoped_blog(&ctx)?;
    // `enforce` lets an anonymous caller on a `members` blog through to decide here
    if let Some(gate) = access_gate(blog, ctx.actor.is_some()) {
        return Err(gate);
    }
    // those who can write also see drafts, reviews and scheduled posts; the others only the published ones
    let writer = can_write_blog(st, ctx.actor.as_ref().map(|a| a.user_id), blog).await?;
    let mut qb = QueryBuilder::<Postgres>::new(format!("{} WHERE p.blog_id = ", PostRow::SELECT));
    qb.push_bind(blog.id);
    if let Some(locale) = ctx.query.get("locale") {
        qb.push(" AND p.locale = ").push_bind(locale);
    }
    // `article` for the home, RSS and archive of a blog with an integrated wiki; `wiki` for its pages
    match ctx.query.get("content_kind").map(String::as_str) {
        None | Some("") => {}
        Some(kind @ ("article" | "wiki")) => {
            qb.push(" AND p.content_kind = ").push_bind(kind.to_owned()).push("::post_content_kind");
        }
        Some(_) => return Err(ApiError::unprocessable(noct_core::tr!("posts.content_kind_invalid"))),
    }
    if !writer {
        qb.push(format!(" AND {VISIBLE_SQL}"));
    }
    qb.push(" ORDER BY p.created_at, p.id");
    let rows: Vec<PostRow> = qb.build_query_as().fetch_all(&st.db).await?;
    let open = writer || opens_protected(st, ctx.actor.as_ref(), blog).await?;
    render_open(st, rows, |_| open).await
}

pub async fn search_posts(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let st = &ctx.state;
    let blog = scoped_blog(&ctx)?;
    let q = ctx.query.get("q").map(|q| q.trim()).unwrap_or_default();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    if q.chars().count() > MAX_SEARCH_QUERY_CHARS {
        return Err(ApiError::unprocessable(noct_core::tr!("posts.query_too_long")));
    }
    let (limit, offset) = limit_offset(&ctx)?;
    // `%`, `_` and `\` in the searched text are literals
    let needle = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let rows: Vec<PostRow> = sqlx::query_as(&format!(
        "{} WHERE p.blog_id = $1 AND {VISIBLE_SQL} AND (p.title ILIKE $2 OR ({UNPROTECTED_SQL} AND p.content ILIKE $2))
         ORDER BY p.published_at DESC NULLS LAST, p.id LIMIT $3 OFFSET $4",
        PostRow::SELECT
    ))
    .bind(blog.id)
    .bind(needle)
    .bind(limit)
    .bind(offset)
    .fetch_all(&st.db)
    .await?;
    let open = opens_protected(st, ctx.actor.as_ref(), blog).await?;
    render_open(st, rows, |_| open).await
}

/// A post not visible to the public is shown only to those who can write (404, not 403).
async fn visible_to(st: &AppState, ctx: &RouteCtx, row: &PostRow, blog: &BlogRef) -> Result<(), ApiError> {
    if row.is_publicly_visible() {
        return Ok(());
    }
    let user = ctx.actor.as_ref().map(|a| a.user_id);
    if user.is_none() || !can_write_blog(st, user, blog).await? {
        return Err(not_found());
    }
    Ok(())
}

pub async fn get_post(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let row = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &row).await?;
    if !can_view_blog(st, ctx.actor.as_ref().map(|a| a.user_id), &blog).await? {
        // anonymous on a `members` blog: 401 only for content that is public once logged in
        return Err(access_gate(&blog, ctx.actor.is_some())
            .filter(|_| row.is_publicly_visible())
            .unwrap_or_else(not_found));
    }
    visible_to(st, &ctx, &row, &blog).await?;
    let open = unlocked(&ctx, &row, &blog).await?;
    render_one(st, row, open).await
}

pub async fn get_post_by_permalink(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let blog = scoped_blog(&ctx)?;
    let slug = ctx.path.get("post_slug").map(String::as_str).unwrap_or_default();
    let candidates: Vec<PostRow> =
        sqlx::query_as(&format!("{} WHERE p.blog_id = $1 AND p.slug = $2 ORDER BY p.locale", PostRow::SELECT))
            .bind(blog.id)
            .bind(slug)
            .fetch_all(&st.db)
            .await?;
    // the slug is unique per (blog, language): if two translations share it, the main language wins
    let pos = candidates.iter().position(|p| p.locale == p.blog_default_locale).unwrap_or(0);
    let row = candidates.into_iter().nth(pos).ok_or_else(not_found)?;
    // `enforce` lets an anonymous caller on a `members` blog through: 401 only for existing,
    // published content; anything else stays 404
    if let Some(gate) = access_gate(blog, ctx.actor.is_some()) {
        return Err(if row.is_publicly_visible() { gate } else { not_found() });
    }
    visible_to(st, &ctx, &row, blog).await?;
    let open = unlocked(&ctx, &row, blog).await?;
    render_one(st, row, open).await
}

/// Who always reads the protected posts of a Space: the owner and its members (any role).
async fn opens_protected(st: &AppState, actor: Option<&Actor>, blog: &BlogRef) -> Result<bool, ApiError> {
    let Some(actor) = actor else { return Ok(false) };
    Ok(blog.owner_id == actor.user_id || membership_role(st, actor.user_id, blog.id).await?.is_some())
}

/// `true` if the reader may see the whole post: not protected, a member of the Space, or a valid
/// unlock token in the [`protection::UNLOCK_HEADER`] header.
async fn unlocked(ctx: &RouteCtx, row: &PostRow, blog: &BlogRef) -> Result<bool, ApiError> {
    let Some(hash) = row.password_hash.as_deref() else { return Ok(true) };
    if let Some(token) = ctx.headers.get(protection::UNLOCK_HEADER).and_then(|v| v.to_str().ok())
        && protection::verify(&ctx.state, row.id, hash, token)
    {
        return Ok(true);
    }
    opens_protected(&ctx.state, ctx.actor.as_ref(), blog).await
}

/// Checks the password of a protected post and returns a short-lived token that opens it.
pub async fn unlock_post(ctx: RouteCtx, body: UnlockRequest) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let row = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &row).await?;
    if !can_view_blog(st, ctx.actor.as_ref().map(|a| a.user_id), &blog).await? {
        return Err(access_gate(&blog, ctx.actor.is_some())
            .filter(|_| row.is_publicly_visible())
            .unwrap_or_else(not_found));
    }
    visible_to(st, &ctx, &row, &blog).await?;
    let Some(hash) = row.password_hash.as_deref() else {
        return Err(ApiError::unprocessable(noct_core::tr!("posts.not_protected")).with_code("not_protected"));
    };
    // Argon2 is slow on purpose: outside the async runtime
    let (plain, stored) = (body.password.clone(), hash.to_string());
    let ok = tokio::task::spawn_blocking(move || noct_security::password::verify_password(&plain, &stored))
        .await
        .unwrap_or(false);
    if !ok {
        return Err(ApiError::forbidden(noct_core::tr!("posts.password_wrong")).with_code("password_wrong"));
    }
    let (token, expires_at) = protection::issue(st, row.id, hash);
    Ok(json!({"token": token, "expires_at": expires_at, "header": protection::UNLOCK_HEADER}))
}

/// A preview link of the post, for who can write in its Space (others get 404, as for a draft they cannot see).
pub async fn create_post_preview(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let actor = actor(&ctx)?;
    let row = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &row).await?;
    if !can_write_blog(st, Some(actor.user_id), &blog).await? {
        return Err(not_found());
    }
    let (token, expires_at) = preview::issue(st, row.id);
    Ok(json!({"token": token, "expires_at": expires_at}))
}

/// The post of a preview token, whatever its status: the token is the permission (members-only Space and
/// password included). 404 for an invalid or expired token and for a deleted post.
pub async fn get_post_preview(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let token = ctx.path.get("token").map(String::as_str).unwrap_or_default();
    let id = preview::verify(st, token).ok_or_else(not_found)?;
    let row = row_or_404(st, id).await?;
    render_one(st, row, true).await
}

/// The `password` field of a write: absent → `None`; `null` or `""` → `Some(None)` (removed); a string →
/// `Some(Some(hash))`.
fn password_change(raw: &noct_core::JsonMap) -> Result<Option<Option<String>>, ApiError> {
    match raw.get("password") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) if s.is_empty() => Ok(Some(None)),
        Some(Value::String(s)) => Ok(Some(Some(protection::hash(s).map_err(ApiError::unprocessable)?))),
        Some(_) => Err(ApiError::unprocessable(noct_core::tr!("posts.password_string_or_null"))),
    }
}

// ---- editing ---------------------------------------------------------------------------------------------------

/// Three-state from the raw body: absent → `None`; `null` → `Some(None)`; boolean → `Some(Some(b))`.
fn tristate_bool(raw: &noct_core::JsonMap, key: &str) -> Result<Option<Option<bool>>, ApiError> {
    match raw.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::Bool(b)) => Ok(Some(Some(*b))),
        Some(_) => Err(ApiError::unprocessable(noct_core::tr!("posts.field_boolean_or_null", key = key))),
    }
}

pub async fn update_post(ctx: RouteCtx, body: PostUpdate) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let st = &ctx.state;
    let found = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &found).await?;
    if !can_write_blog(st, Some(actor.user_id), &blog).await? {
        return Err(ApiError::forbidden(noct_core::tr!("posts.write_forbidden")));
    }
    let raw = body_map(&ctx.body);
    let search = tristate_bool(&raw, "search_indexing_enabled")?;
    let ai = tristate_bool(&raw, "ai_crawling_enabled")?;
    let password = password_change(&raw)?;
    let new_categories = match &body.cover_image_categories {
        Some(c) => Some(rules::validate_categories(c).map_err(ApiError::bad_request)?),
        None => None,
    };

    let mut tx = st.db.begin().await?;
    let row = fetch_row(&mut tx, found.id, true).await?.ok_or_else(not_found)?;
    if let Some(requested) = body.content_kind.as_deref().filter(|k| *k != row.content_kind) {
        convert_content_kind(&mut tx, &row, requested).await?;
    }
    let content = body.content.clone().unwrap_or_else(|| row.content.clone());
    if body.content.is_some() {
        rules::validate_galleries(&content).map_err(ApiError::bad_request)?;
    }
    let mut qb = QueryBuilder::<Postgres>::new("UPDATE posts SET updated_at = now()");
    if let Some(t) = &body.title {
        qb.push(", title = ").push_bind(t);
    }
    // tri-state: absent = unchanged; `null`, `""` or blanks = removed (see `rules::normalize_subtitle`)
    if raw.contains_key("subtitle") {
        qb.push(", subtitle = ").push_bind(rules::normalize_subtitle(body.subtitle.as_deref()));
    }
    if body.content.is_some() {
        qb.push(", content = ").push_bind(&content);
    }
    if let Some(url) = &body.cover_image_url {
        if url.is_empty() {
            // removed: it makes no sense to stay "sensitive"
            qb.push(", cover_image_url = NULL, cover_image_categories = '{}', cover_image_is_sensitive = false");
        } else {
            let cats = new_categories.clone().unwrap_or_default();
            let sensitive = body.cover_image_is_sensitive.unwrap_or(false) || !cats.is_empty();
            qb.push(", cover_image_url = ").push_bind(url);
            qb.push(", cover_image_is_sensitive = ").push_bind(sensitive);
            qb.push(", cover_image_categories = ").push_bind(cats);
        }
    } else if let Some(cats) = new_categories {
        // the cover does not change: the warning modal updates the categories of the existing one
        if !cats.is_empty() {
            qb.push(", cover_image_is_sensitive = true");
        }
        qb.push(", cover_image_categories = ").push_bind(cats);
    }
    if raw.contains_key("cover_image_alt_text") {
        qb.push(", cover_image_alt_text = ").push_bind(body.cover_image_alt_text.clone().unwrap_or_default());
    }
    // the tags are recalculated if the content changes (the #hashtags) or if the dedicated field was sent
    let mut effective = None;
    if body.content.is_some() || body.tags.is_some() {
        let manual_in = body.tags.clone().unwrap_or_else(|| row.manual_tags.clone());
        let (manual, eff) = rules::resolve_tags(&manual_in, &content).map_err(ApiError::bad_request)?;
        qb.push(", manual_tags = ").push_bind(manual);
        effective = Some(eff);
    }
    if let Some(v) = search {
        qb.push(", search_indexing_enabled = ").push_bind(v);
    }
    if let Some(v) = ai {
        qb.push(", ai_crawling_enabled = ").push_bind(v);
    }
    // a new or removed password invalidates the unlock tokens already issued
    if let Some(hash) = &password {
        qb.push(", password_hash = ").push_bind(hash.clone());
    }
    // when the author saves again, the public name is realigned to the current rules
    if actor.user_id == row.author_id {
        let name = author_name(&mut tx, actor.user_id, blog.id).await?;
        qb.push(", author_display_name = ").push_bind(name);
    }
    qb.push(" WHERE id = ").push_bind(row.id);
    qb.build().execute(&mut *tx).await?;
    if let Some(eff) = effective {
        sync_tags(&mut tx, row.id, &eff).await?;
    }
    if body.content.is_some() {
        sync_content_refs(&mut tx, row.id, &content).await?;
    }
    st.extensions
        .apply(
            &mut tx,
            Entity::Post,
            &ExtCtx { state: st, op: Op::Update, entity_id: row.id, source_id: None, blog: &blog, actor: &actor },
            &raw,
        )
        .await?;
    let updated = fetch_row(&mut tx, row.id, false).await?.ok_or_else(not_found)?;
    emit_saved(&mut tx, &ctx, &blog, &actor, &updated).await?;
    tx.commit().await?;
    if updated.is_publicly_visible() {
        revalidate_post(st, &updated);
    }
    render_one(st, updated, true).await
}

/// Article ↔ wiki page, only in a blog with the integrated wiki: the whole translation group changes,
/// so the feed never shows one language of a page. The `wiki` extension then moves the pages in or
/// out of the Space index.
async fn convert_content_kind(conn: &mut PgConnection, row: &PostRow, requested: &str) -> Result<(), ApiError> {
    let (space_kind, wiki_enabled): (String, bool) =
        sqlx::query_as("SELECT kind::text, wiki_enabled FROM blogs WHERE id = $1")
            .bind(row.blog_id)
            .fetch_one(&mut *conn)
            .await?;
    if space_kind != "blog" || !wiki_enabled {
        return Err(ApiError::bad_request(noct_core::tr!("posts.content_kind_blog_only")));
    }
    let kind =
        rules::resolve_content_kind(&space_kind, wiki_enabled, Some(requested)).map_err(ApiError::bad_request)?;
    sqlx::query(
        "UPDATE posts SET content_kind = $2::post_content_kind, updated_at = now() WHERE translation_group_id = $1",
    )
    .bind(row.translation_group_id)
    .bind(kind)
    .execute(conn)
    .await?;
    Ok(())
}

// ---- states ------------------------------------------------------------------------------------------------------------

pub async fn submit_for_review(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let st = &ctx.state;
    let found = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &found).await?;
    if !can_write_blog(st, Some(actor.user_id), &blog).await? {
        return Err(ApiError::forbidden(noct_core::tr!("posts.write_forbidden")));
    }
    let done = sqlx::query(
        "UPDATE posts SET status = 'pending_review', updated_at = now() WHERE id = $1 AND status = 'draft'",
    )
    .bind(found.id)
    .execute(&st.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::bad_request(noct_core::tr!("posts.only_draft_to_review")));
    }
    render_one(st, row_or_404(st, found.id).await?, true).await
}

pub async fn return_to_draft(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let st = &ctx.state;
    let found = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &found).await?;
    if !can_review(st, actor.user_id, &blog).await? {
        return Err(ApiError::forbidden(noct_core::tr!("posts.review_forbidden")));
    }
    let done = sqlx::query(
        "UPDATE posts SET status = 'draft', updated_at = now() WHERE id = $1 AND status = 'pending_review'",
    )
    .bind(found.id)
    .execute(&st.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::bad_request(noct_core::tr!("posts.not_in_review")));
    }
    render_one(st, row_or_404(st, found.id).await?, true).await
}

pub async fn publish_post(ctx: RouteCtx, body: PublishRequest) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let st = &ctx.state;
    let found = row_or_404(st, path_uuid(&ctx, "post_id")?).await?;
    let blog = blog_of(st, &found).await?;
    if !can_write_blog(st, Some(actor.user_id), &blog).await? {
        // a reviewer can only approve a post under review
        let approval = found.status == "pending_review" && can_review(st, actor.user_id, &blog).await?;
        if !approval {
            return Err(ApiError::forbidden(noct_core::tr!("posts.approve_forbidden")));
        }
    }
    let scheduled: Option<Timestamp> = body.published_at;
    let mut tx = st.db.begin().await?;
    let row = fetch_row(&mut tx, found.id, true).await?.ok_or_else(not_found)?;
    if row.status == "published" && scheduled.is_none() {
        // already published and no new time: idempotent no-op
        tx.commit().await?;
        return render_one(st, row, true).await;
    }
    let published_at = scheduled.unwrap_or_else(Timestamp::now);
    sqlx::query("UPDATE posts SET status = 'published', published_at = $2, updated_at = now() WHERE id = $1")
        .bind(row.id)
        .bind(published_at)
        .execute(&mut *tx)
        .await?;
    let updated = fetch_row(&mut tx, row.id, false).await?.ok_or_else(not_found)?;
    // the newsletter (if active) creates a single campaign per post even if the event repeats
    emit(
        &mut tx,
        &ctx,
        &blog,
        &actor,
        "posts.post.published",
        json!({"post_id": updated.id, "blog_id": updated.blog_id, "title": updated.title, "slug": updated.slug,
               "locale": updated.locale, "published_at": updated.published_at}),
    )
    .await?;
    tx.commit().await?;
    if updated.is_publicly_visible() {
        revalidate_post(st, &updated);
    }
    render_one(st, updated, true).await
}

/// Author of the post (write on the blog) required by `unpublish_post` and `delete_post`.
async fn writable_post(ctx: &RouteCtx) -> Result<(Actor, PostRow, BlogRef), ApiError> {
    let actor = actor(ctx)?;
    let st = &ctx.state;
    let found = row_or_404(st, path_uuid(ctx, "post_id")?).await?;
    let blog = blog_of(st, &found).await?;
    if !can_write_blog(st, Some(actor.user_id), &blog).await? {
        return Err(ApiError::forbidden(noct_core::tr!("posts.write_forbidden")));
    }
    Ok((actor, found, blog))
}

pub async fn unpublish_post(ctx: RouteCtx) -> Result<Value, ApiError> {
    let (actor, found, blog) = writable_post(&ctx).await?;
    let st = &ctx.state;
    let mut tx = st.db.begin().await?;
    let done = sqlx::query(
        "UPDATE posts SET status = 'draft', published_at = NULL, updated_at = now() WHERE id = $1 AND status = 'published'",
    )
    .bind(found.id)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::bad_request(noct_core::tr!("posts.not_published")));
    }
    emit(
        &mut tx,
        &ctx,
        &blog,
        &actor,
        "posts.post.unpublished",
        json!({"post_id": found.id, "blog_id": found.blog_id, "slug": found.slug, "locale": found.locale}),
    )
    .await?;
    tx.commit().await?;
    revalidate_post(st, &found);
    render_one(st, row_or_404(st, found.id).await?, true).await
}

pub async fn delete_post(ctx: RouteCtx) -> Result<(), ApiError> {
    let (actor, found, blog) = writable_post(&ctx).await?;
    let st = &ctx.state;
    let mut tx = st.db.begin().await?;
    // comments, notes, fragments, tags, media and cited links are deleted in cascade (FK `on_delete = cascade`)
    sqlx::query("DELETE FROM posts WHERE id = $1").bind(found.id).execute(&mut *tx).await?;
    emit(
        &mut tx,
        &ctx,
        &blog,
        &actor,
        "posts.post.deleted",
        json!({"post_id": found.id, "blog_id": found.blog_id, "slug": found.slug, "locale": found.locale}),
    )
    .await?;
    tx.commit().await?;
    revalidate_post(st, &found);
    Ok(())
}

// ---- bibliographies -------------------------------------------------------------------------------------------------------

/// Whether the owner left a public section of the Space visible. `column` is a trusted constant.
async fn section_enabled(st: &noct_core::AppState, blog_id: Uuid, column: &str) -> Result<bool, ApiError> {
    let on: Option<bool> = sqlx::query_scalar(&format!("SELECT {column} FROM blogs WHERE id = $1"))
        .bind(blog_id)
        .fetch_optional(&st.db)
        .await?;
    Ok(on.unwrap_or(false))
}

pub async fn media_bibliography(ctx: RouteCtx) -> Result<Vec<MediaBibliographyEntry>, ApiError> {
    media_entries(&ctx).await
}

/// One page of the media bibliography, searched and filtered on the server (same rules as the full list
/// filtered by the public page).
pub async fn media_bibliography_page(ctx: RouteCtx) -> Result<Value, ApiError> {
    use noct_core::archive::{self, ArchiveQuery};
    let query = ArchiveQuery::from_params(&ctx.query, 24);
    let all: Vec<Value> = media_entries(&ctx).await?.into_iter().map(|e| json!(e)).collect();
    let dates = |v: &Value| archive::strings_at(v, &["/citations/*/used_at"]);
    let years = archive::years(&all.iter().flat_map(dates).collect::<Vec<_>>());
    let items = all
        .into_iter()
        .filter(|v| {
            let text = archive::strings_at(
                v,
                &["/title", "/alt_text", "/caption", "/tags/*", "/inherited_tags/*", "/citations/*/post_title"],
            );
            archive::matches(&query, &text, &dates(v))
        })
        .collect();
    Ok(archive::page(items, &query, years))
}

async fn media_entries(ctx: &RouteCtx) -> Result<Vec<MediaBibliographyEntry>, ApiError> {
    let blog = scoped_blog(ctx)?;
    if !section_enabled(&ctx.state, blog.id, "public_media_enabled").await? {
        return Err(ApiError::not_found(noct_core::tr!("posts.blog_not_found")));
    }
    #[derive(sqlx::FromRow)]
    struct MediaRow {
        post_id: Uuid,
        title: String,
        slug: String,
        locale: String,
        published_at: Option<Timestamp>,
        alt_text: String,
        categories: Vec<String>,
        is_sensitive: bool,
        url: String,
    }
    let rows: Vec<MediaRow> = sqlx::query_as(&format!(
        "SELECT p.id AS post_id, p.title, p.slug, p.locale, p.published_at, m.alt_text, m.categories, m.is_sensitive, m.url
         FROM posts p JOIN post_media m ON m.post_id = p.id
         WHERE p.blog_id = $1 AND {VISIBLE_SQL} AND {UNPROTECTED_SQL}
         ORDER BY p.published_at DESC NULLS LAST, p.id, m.position"
    ))
    .bind(blog.id)
    .fetch_all(&ctx.state.db)
    .await?;
    let links = crate::permalink::Permalinks::load(&ctx.state).await?;
    let urls: Vec<String> = rows.iter().map(|r| r.url.clone()).collect();
    let library = noct_core::media_meta::for_urls(&ctx.state.db, Some(blog.id), &urls).await?;
    let own_tags = noct_core::media_meta::tags_for_urls(&ctx.state.db, Some(blog.id), &urls).await?;
    // only the posts returned above: a hidden post must never contribute a tag
    let post_ids: Vec<Uuid> = rows.iter().map(|r| r.post_id).collect();
    let tag_rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT pt.post_id, t.name::text FROM post_tags pt JOIN tags t ON t.id = pt.tag_id
         WHERE pt.post_id = ANY($1)",
    )
    .bind(&post_ids)
    .fetch_all(&ctx.state.db)
    .await?;
    let mut tags_of: HashMap<Uuid, Vec<String>> = HashMap::new();
    for (post, tag) in tag_rows {
        tags_of.entry(post).or_default().push(tag);
    }
    let mut inherited: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut entries: HashMap<String, MediaBibliographyEntry> = HashMap::new();
    for r in rows {
        if let Some(tags) = tags_of.get(&r.post_id) {
            inherited.entry(r.url.clone()).or_default().extend(tags.iter().cloned());
        }
        let cite = json!({
            "post_title": r.title, "post_slug": r.slug, "permalink": links.of(&blog.slug, &r.slug),
            "locale": r.locale, "used_at": r.published_at,
        });
        let entry = entries.entry(r.url.clone()).or_insert_with(|| {
            order.push(r.url.clone());
            let meta = library.get(&r.url);
            MediaBibliographyEntry {
                title: meta.map(|m| m.title.clone()).unwrap_or_default(),
                caption: meta.and_then(|m| m.caption.clone()),
                url: r.url.clone(),
                alt_text: r.alt_text.clone(),
                categories: r.categories.clone(),
                is_sensitive: r.is_sensitive,
                tags: own_tags.get(&r.url).cloned().unwrap_or_default(),
                inherited_tags: Vec::new(),
                citations: json!([]),
            }
        });
        // a single sensitive citation makes the whole entry sensitive
        entry.is_sensitive |= r.is_sensitive;
        if let Some(list) = entry.citations.as_array_mut() {
            list.push(cite);
        }
    }
    for (url, entry) in &mut entries {
        let tags = inherited.remove(url).unwrap_or_default();
        entry.inherited_tags = tags.into_iter().filter(|t| !entry.tags.contains(t)).collect();
    }
    // the alt written in the content wins; the library value is only a fallback
    for (url, entry) in &mut entries {
        if let (true, Some(meta)) = (entry.alt_text.is_empty(), library.get(url)) {
            entry.alt_text.clone_from(&meta.alt_text);
        }
    }
    Ok(order.into_iter().filter_map(|u| entries.remove(&u)).collect())
}

pub async fn links_bibliography(ctx: RouteCtx) -> Result<Vec<LinkBibliographyEntry>, ApiError> {
    link_entries(&ctx).await
}

/// One page of the link bibliography, searched on the server, grouped by host (largest groups first)
/// like the public page.
pub async fn links_bibliography_page(ctx: RouteCtx) -> Result<Value, ApiError> {
    use noct_core::archive::{self, ArchiveQuery};
    let query = ArchiveQuery::from_params(&ctx.query, 20);
    let all: Vec<Value> = link_entries(&ctx).await?.into_iter().map(|e| json!(e)).collect();
    let dates = |v: &Value| archive::strings_at(v, &["/citations/*/used_at"]);
    let years = archive::years(&all.iter().flat_map(dates).collect::<Vec<_>>());
    let found: Vec<Value> = all
        .into_iter()
        .filter(|v| {
            archive::matches(
                &query,
                &archive::strings_at(v, &["/url", "/link_text", "/citations/*/post_title"]),
                &dates(v),
            )
        })
        .collect();
    let hosts = found
        .iter()
        .map(|e| archive::host_of(e["url"].as_str().unwrap_or_default()))
        .collect::<std::collections::HashSet<_>>()
        .len();
    let mut out = archive::page(archive::by_host(found), &query, years);
    out["hosts"] = json!(hosts);
    Ok(out)
}

async fn link_entries(ctx: &RouteCtx) -> Result<Vec<LinkBibliographyEntry>, ApiError> {
    let blog = scoped_blog(ctx)?;
    if !section_enabled(&ctx.state, blog.id, "public_links_enabled").await? {
        return Err(ApiError::not_found(noct_core::tr!("posts.blog_not_found")));
    }
    #[derive(sqlx::FromRow)]
    struct LinkRow {
        title: String,
        slug: String,
        locale: String,
        published_at: Option<Timestamp>,
        link_text: String,
        url: String,
    }
    let rows: Vec<LinkRow> = sqlx::query_as(&format!(
        "SELECT p.title, p.slug, p.locale, p.published_at, l.link_text, l.url
         FROM posts p JOIN post_links l ON l.post_id = p.id
         WHERE p.blog_id = $1 AND {VISIBLE_SQL} AND {UNPROTECTED_SQL}
         ORDER BY p.published_at DESC NULLS LAST, p.id, l.position"
    ))
    .bind(blog.id)
    .fetch_all(&ctx.state.db)
    .await?;
    let links = crate::permalink::Permalinks::load(&ctx.state).await?;
    let mut order: Vec<String> = Vec::new();
    let mut entries: HashMap<String, LinkBibliographyEntry> = HashMap::new();
    for r in rows {
        let cite = json!({
            "post_title": r.title, "post_slug": r.slug, "permalink": links.of(&blog.slug, &r.slug),
            "locale": r.locale, "used_at": r.published_at,
        });
        let entry = entries.entry(r.url.clone()).or_insert_with(|| {
            order.push(r.url.clone());
            LinkBibliographyEntry { url: r.url.clone(), link_text: r.link_text.clone(), citations: json!([]) }
        });
        if let Some(list) = entry.citations.as_array_mut() {
            list.push(cite);
        }
    }
    Ok(order.into_iter().filter_map(|u| entries.remove(&u)).collect())
}

// ---- author views across all their blogs ------------------------------------------------------------------------

/// SQL condition for the blogs of the user `$1`: owner or collaborator, not in deletion
/// (an aggregated view must not show content of a blog that the owner has already deleted).
pub const MY_BLOGS_SQL: &str = "b.deleted_at IS NULL AND (b.owner_id = $1 OR EXISTS (SELECT 1 FROM blog_memberships m WHERE m.blog_id = b.id AND m.user_id = $1))";

pub async fn my_posts(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let user = actor(&ctx)?.user_id;
    let rows: Vec<PostRow> =
        sqlx::query_as(&format!("{} WHERE {MY_BLOGS_SQL} ORDER BY p.created_at DESC, p.id", PostRow::SELECT))
            .bind(user)
            .fetch_all(&ctx.state.db)
            .await?;
    // only Spaces one owns or is a member of: their protected posts are open
    render_open(&ctx.state, rows, |_| true).await
}

pub async fn my_links(ctx: RouteCtx) -> Result<Vec<MyLinkEntry>, ApiError> {
    let user = actor(&ctx)?.user_id;
    #[derive(sqlx::FromRow)]
    struct Row {
        title: String,
        slug: String,
        locale: String,
        published_at: Option<Timestamp>,
        link_text: String,
        url: String,
        blog_slug: String,
        blog_title: String,
    }
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT p.title, p.slug, p.locale, p.published_at, l.link_text, l.url, b.slug AS blog_slug, b.title AS blog_title
         FROM posts p JOIN blogs b ON b.id = p.blog_id JOIN post_links l ON l.post_id = p.id
         WHERE {MY_BLOGS_SQL} ORDER BY p.created_at DESC, p.id, l.position"
    ))
    .bind(user)
    .fetch_all(&ctx.state.db)
    .await?;
    let links = crate::permalink::Permalinks::load(&ctx.state).await?;
    let mut order: Vec<String> = Vec::new();
    let mut entries: HashMap<String, MyLinkEntry> = HashMap::new();
    for r in rows {
        let cite = json!({
            "post_title": r.title, "post_slug": r.slug, "permalink": links.of(&r.blog_slug, &r.slug),
            "locale": r.locale, "used_at": r.published_at, "blog_slug": r.blog_slug, "blog_title": r.blog_title,
        });
        let entry = entries.entry(r.url.clone()).or_insert_with(|| {
            order.push(r.url.clone());
            MyLinkEntry { url: r.url.clone(), link_text: r.link_text.clone(), citations: json!([]) }
        });
        if let Some(list) = entry.citations.as_array_mut() {
            list.push(cite);
        }
    }
    Ok(order.into_iter().filter_map(|u| entries.remove(&u)).collect())
}

// ---- import -----------------------------------------------------------------------------------------------

/// A post read from another platform, already converted to Markdown.
#[derive(Debug, Clone, Default)]
pub struct ImportedPost {
    pub title: String,
    /// Wanted slug; empty or invalid: derived from the title.
    pub slug: String,
    pub subtitle: Option<String>,
    pub content: String,
    /// `None`: the default language of the Space.
    pub locale: Option<String>,
    /// `article` or `wiki`; `None`: the default of the Space.
    pub content_kind: Option<String>,
    /// Raw tags: invalid ones are dropped, the rest is cut at [`rules::MAX_TAGS_PER_POST`].
    pub tags: Vec<String>,
    pub cover_url: Option<String>,
    /// `true`: published at `published_at` (or now); `false`: draft.
    pub publish: bool,
    pub published_at: Option<Timestamp>,
    /// Category of the post (module `taxonomy`), already created in the Space.
    pub category_id: Option<Uuid>,
}

/// What to do when the slug is already used in the Space for the same language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlugConflict {
    Skip,
    Rename,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportOutcome {
    Created {
        id: Uuid,
        slug: String,
    },
    /// The slug is already used (policy [`SlugConflict::Skip`]).
    Skipped {
        slug: String,
    },
}

/// Slug from free text: lowercase ASCII letters, digits and hyphens, at most 200 characters.
pub fn slug_from_title(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 200 {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "post".into() } else { out }
}

/// Creates one imported post in `blog`, in the caller's transaction, with `actor` as author.
/// Same rules as `create_post` (language, kind, slug, tags, cover, extensions), but:
/// * invalid tags are dropped and the list is cut instead of refused;
/// * an already published post keeps its original date;
/// * the `posts.post.published` event carries `"imported": true`, so the newsletter does not
///   announce old posts (the backup still copies them).
pub async fn import_post(
    conn: &mut PgConnection,
    st: &AppState,
    blog: &BlogRef,
    actor: &Actor,
    post: ImportedPost,
    on_conflict: SlugConflict,
) -> Result<ImportOutcome, ApiError> {
    let (default_locale, space_kind, wiki_enabled): (String, String, bool) =
        sqlx::query_as("SELECT default_locale, kind::text, wiki_enabled FROM blogs WHERE id = $1")
            .bind(blog.id)
            .fetch_one(&mut *conn)
            .await?;
    let content_kind = rules::resolve_content_kind(&space_kind, wiki_enabled, post.content_kind.as_deref())
        .map_err(ApiError::bad_request)?;
    let locale = post.locale.filter(|l| noct_blogs::rules::validate_locale(l).is_ok()).unwrap_or(default_locale);
    let title: String = post.title.trim().chars().take(255).collect();
    if title.is_empty() {
        return Err(ApiError::bad_request(noct_core::tr!("posts.import_title_missing")));
    }
    if post.content.chars().count() > 500_000 {
        return Err(ApiError::bad_request(noct_core::tr!("posts.content_too_long")));
    }
    let wanted = post.slug.trim();
    let base = if rules::validate_post_slug(wanted).is_ok() { wanted.to_string() } else { slug_from_title(&title) };
    let base = if rules::validate_post_slug(&base).is_ok() { base } else { format!("{base}-1") };
    let mut slug = base.clone();
    let mut n = 1u32;
    loop {
        let taken: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM posts WHERE blog_id = $1 AND slug = $2 AND locale = $3)")
                .bind(blog.id)
                .bind(&slug)
                .bind(&locale)
                .fetch_one(&mut *conn)
                .await?;
        if !taken {
            break;
        }
        if on_conflict == SlugConflict::Skip {
            return Ok(ImportOutcome::Skipped { slug });
        }
        n += 1;
        slug = format!("{base}-{n}");
    }
    let manual: Vec<String> =
        post.tags.iter().filter_map(|t| rules::normalize_tag(t).ok()).fold(Vec::new(), |mut acc, t| {
            if !acc.contains(&t) {
                acc.push(t);
            }
            acc
        });
    // hashtags of the text count toward the cap: keep as many manual tags as fit
    let hashtags = rules::extract_hashtags(&post.content).into_iter().filter(|t| !manual.contains(t)).count();
    let manual: Vec<String> = manual.into_iter().take(rules::MAX_TAGS_PER_POST.saturating_sub(hashtags)).collect();
    let effective = rules::effective_tags(&manual, &post.content);
    let content = if rules::validate_galleries(&post.content).is_ok() {
        post.content
    } else {
        // a malformed gallery block from the source: keep the text, drop the fence marker
        post.content.replace("```gallery carousel", "```").replace("```gallery", "```")
    };
    let id = Uuid::new_v4();
    insert_post(
        conn,
        blog,
        actor.user_id,
        &NewPost {
            id,
            group: id,
            content_kind,
            locale: &locale,
            slug: &slug,
            title: &title,
            subtitle: rules::normalize_subtitle(post.subtitle.as_deref()).map(|s| s.chars().take(255).collect()),
            content: &content,
            cover_url: post.cover_url.as_deref().filter(|u| !u.is_empty() && u.len() <= 2048),
            cover_categories: Vec::new(),
            cover_sensitive: false,
            cover_alt: "",
            manual_tags: manual,
            effective_tags: effective,
        },
    )
    .await?;
    let mut input = noct_core::JsonMap::new();
    if let Some(category) = post.category_id {
        input.insert("category_id".into(), json!(category));
    }
    st.extensions
        .apply(
            conn,
            Entity::Post,
            &ExtCtx { state: st, op: Op::Create, entity_id: id, source_id: None, blog, actor },
            &input,
        )
        .await?;
    if post.publish {
        let at = post.published_at.unwrap_or_else(Timestamp::now);
        sqlx::query("UPDATE posts SET status = 'published', published_at = $2 WHERE id = $1")
            .bind(id)
            .bind(at)
            .execute(&mut *conn)
            .await?;
    }
    let row = fetch_row(conn, id, false).await?.ok_or_else(not_found)?;
    let saved = json!({
        "post_id": row.id, "blog_id": row.blog_id, "owner_id": row.blog_owner_id,
        "title": row.title, "content": row.content, "locale": row.locale,
    });
    let envelope = event_envelope(crate::MODULE_NAME, Some(blog), Some(actor), saved);
    outbox::enqueue(conn, Kind::Event, "posts.post.saved", &envelope).await.map_err(ApiError::internal)?;
    if post.publish {
        let data = json!({"post_id": row.id, "blog_id": row.blog_id, "title": row.title, "slug": row.slug,
                          "locale": row.locale, "published_at": row.published_at, "imported": true});
        let envelope = event_envelope(crate::MODULE_NAME, Some(blog), Some(actor), data);
        outbox::enqueue(conn, Kind::Event, "posts.post.published", &envelope).await.map_err(ApiError::internal)?;
    }
    Ok(ImportOutcome::Created { id, slug })
}
