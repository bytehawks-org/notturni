use crate::{
    CoverImageUpdate, MediaBulkDelete, MediaBulkDeleteOut, MediaFileUpdate, MediaLibraryOut, MediaUploaded,
    upload::{self, FAVICON_TYPES, MAX_FAVICON_BYTES, MAX_MEDIA_BYTES, MEDIA_TYPES, Upload},
    usage::{self, Usage},
    variants::{self, PrepareError},
};
use axum::http::header::CONTENT_TYPE;
use chrono::{DateTime, Utc};
use noct_audit::Entry;
use noct_core::{
    ApiError, AppState, BlogRef, RouteCtx, body_map, membership_role, parse_uuid, permalink::Permalinks, revalidate,
};
use noct_posts::rules::validate_categories;
use serde_json::{Value, json};
use sqlx::{FromRow, Postgres, QueryBuilder};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

fn blog(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope del blog assente"))
}

fn user(ctx: &RouteCtx) -> Result<Uuid, ApiError> {
    ctx.actor.as_ref().map(|a| a.user_id).ok_or_else(|| ApiError::unauthorized("Not authenticated"))
}

/// Solo il proprietario gestisce copertina e favicon.
fn owner_only(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    let b = blog(ctx)?;
    if b.owner_id != user(ctx)? {
        return Err(ApiError::forbidden("Solo il proprietario può farlo."));
    }
    Ok(b)
}

async fn read_upload(ctx: &RouteCtx) -> Result<Upload, ApiError> {
    let ct = ctx.headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok());
    upload::read_file(ct, ctx.body.clone()).await
}

/// Controlla lo spazio massimo per blog (`platform_config.max_blog_storage_mb`): somma dei
/// media già in libreria più il nuovo file. Nessun limite se non è impostato.
async fn assert_quota(st: &AppState, blog: Uuid, extra: usize) -> Result<(), ApiError> {
    let Some(limit_mb) = noct_platform::get(&st.db).await?.max_blog_storage_mb else {
        return Ok(());
    };
    let used: i64 =
        sqlx::query_scalar("SELECT COALESCE(sum(size_bytes), 0)::bigint FROM media_files WHERE blog_id = $1")
            .bind(blog)
            .fetch_one(&st.db)
            .await?;
    if used + extra as i64 > i64::from(limit_mb) * 1024 * 1024 {
        return Err(ApiError::new(413, format!("Spazio massimo per questo blog superato ({limit_mb} MB).")));
    }
    Ok(())
}

struct Stored {
    key: String,
    url: String,
    content_type: String,
    size: usize,
    is_sensitive: bool,
}

/// Valida, controlla la quota, salva sullo storage e classifica un'immagine di contenuto.
async fn store_content_image(ctx: &RouteCtx, up: &Upload) -> Result<Stored, ApiError> {
    let st = &ctx.state;
    let b = blog(ctx)?;
    let ext = upload::check_image(up, MEDIA_TYPES, MAX_MEDIA_BYTES, "PNG, JPEG, WEBP o GIF", "10 MiB")?;
    // varianti WebP responsive (le GIF restano com'è: potrebbero essere animate). Decodifica e
    // ridimensionamento pesano sulla CPU: fuori dal thread del runtime.
    let prepared = if ext == "gif" {
        None
    } else {
        let data = up.data.clone();
        match tokio::task::spawn_blocking(move || variants::prepare(&data)).await.map_err(ApiError::internal)? {
            Ok(p) => p,
            Err(PrepareError::TooLarge) => {
                return Err(ApiError::bad_request(format!(
                    "L'immagine supera i {} megapixel consentiti.",
                    variants::MAX_PIXELS / 1_000_000
                )));
            }
        }
    };
    let total = up.data.len() + prepared.as_ref().map_or(0, |p| p.variants.iter().map(|v| v.data.len()).sum());
    assert_quota(st, b.id, total).await?;
    let key =
        upload::media_key(&st.config.site_slug, b.owner_id, b.id, ext, prepared.as_ref().map(|p| (p.width, p.height)));
    let bucket = &st.config.storage.bucket_content;
    st.services.storage.put(bucket, &key, up.data.clone(), &up.content_type).await.map_err(ApiError::internal)?;
    if let Some(p) = prepared {
        for v in p.variants {
            if let Some(vkey) = variants::variant_key(&key, v.width) {
                st.services
                    .storage
                    .put(bucket, &vkey, v.data.into(), "image/webp")
                    .await
                    .map_err(ApiError::internal)?;
            }
        }
    }
    // la classificazione è del modulo opzionale `image_moderation`: spento, nessun controllo
    let is_sensitive = if st.module_enabled("image_moderation") {
        let threshold = noct_platform::get(&st.db).await?.moderation_threshold;
        st.services.moderation.classify(up.data.clone(), &up.filename, &up.content_type, Some(threshold)).await
    } else {
        false
    };
    Ok(Stored {
        url: st.services.storage.public_url(bucket, &key),
        key,
        content_type: up.content_type.clone(),
        size: total,
        is_sensitive,
    })
}

async fn insert_media(st: &AppState, blog: Uuid, uploader: Uuid, s: &Stored) -> Result<Uuid, ApiError> {
    Ok(sqlx::query_scalar(
        "INSERT INTO media_files (blog_id, uploader_id, object_key, url, content_type, size_bytes, is_sensitive)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(blog)
    .bind(uploader)
    .bind(&s.key)
    .bind(&s.url)
    .bind(&s.content_type)
    .bind(s.size as i64)
    .bind(s.is_sensitive)
    .fetch_one(&st.db)
    .await?)
}

pub async fn upload_media(ctx: RouteCtx) -> Result<MediaUploaded, ApiError> {
    let st = &ctx.state;
    let up = read_upload(&ctx).await?;
    let stored = store_content_image(&ctx, &up).await?;
    let media_id = insert_media(st, blog(&ctx)?.id, user(&ctx)?, &stored).await?;
    Ok(MediaUploaded { url: stored.url, is_sensitive: stored.is_sensitive, media_id: Some(media_id) })
}

// ---- libreria ---------------------------------------------------------------------------------------

#[derive(FromRow)]
struct MediaRow {
    id: Uuid,
    url: String,
    object_key: Option<String>,
    content_type: String,
    size_bytes: i64,
    alt_text: String,
    title: String,
    caption: Option<String>,
    categories: Vec<String>,
    is_sensitive: bool,
    uploader_username: Option<String>,
    created_at: DateTime<Utc>,
}

const MEDIA_SELECT: &str = "SELECT m.id, m.url, m.object_key, m.content_type, m.size_bytes, m.alt_text, m.title, \
    m.caption, m.categories, m.is_sensitive, u.username AS uploader_username, m.created_at \
    FROM media_files m LEFT JOIN users u ON u.id = m.uploader_id";

/// Blogs the user owns or collaborates on.
async fn my_blogs(st: &AppState, user: Uuid) -> Result<HashSet<Uuid>, ApiError> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM blogs WHERE owner_id = $1
         UNION SELECT blog_id FROM blog_memberships WHERE user_id = $1",
    )
    .bind(user)
    .fetch_all(&st.db)
    .await?;
    Ok(ids.into_iter().collect())
}

/// API form of each row with all its references; the single source of `used_in` for every view.
async fn with_usages(st: &AppState, viewer: Uuid, rows: &[MediaRow]) -> Result<Vec<(Value, Vec<Usage>)>, ApiError> {
    let needles: Vec<String> = rows.iter().map(|r| usage::needle(&r.url, r.object_key.as_deref())).collect();
    let found = usage::find(&mut *st.db.acquire().await?, &needles).await?;
    let links = Permalinks::load(st).await?;
    let visible = my_blogs(st, viewer).await?;
    Ok(rows
        .iter()
        .zip(found)
        .map(|(r, used)| {
            let used_in: Vec<Value> = used.iter().map(|u| u.to_json(&links, &visible)).collect();
            let item = json!({
                "id": r.id, "url": r.url, "content_type": r.content_type, "size_bytes": r.size_bytes,
                "alt_text": r.alt_text, "title": r.title, "caption": r.caption, "categories": r.categories,
                "is_sensitive": r.is_sensitive, "uploader_username": r.uploader_username,
                "created_at": r.created_at, "used_in": used_in,
            });
            (item, used)
        })
        .collect())
}

async fn media_out(st: &AppState, blog: &BlogRef, viewer: Uuid, rows: Vec<MediaRow>) -> Result<Vec<Value>, ApiError> {
    Ok(with_usages(st, viewer, &rows)
        .await?
        .into_iter()
        .map(|(mut item, used)| {
            let cover = used.iter().any(|u| u.kind == "blog_cover" && u.blog_id == Some(blog.id));
            item["used_as_blog_cover"] = Value::Bool(cover);
            item
        })
        .collect())
}

async fn library(st: &AppState, blog: &BlogRef, viewer: Uuid) -> Result<MediaLibraryOut, ApiError> {
    let rows: Vec<MediaRow> =
        sqlx::query_as(&format!("{MEDIA_SELECT} WHERE m.blog_id = $1 ORDER BY m.created_at DESC, m.id"))
            .bind(blog.id)
            .fetch_all(&st.db)
            .await?;
    let total_bytes = rows.iter().map(|r| r.size_bytes).sum();
    Ok(MediaLibraryOut { items: Value::Array(media_out(st, blog, viewer, rows).await?), total_bytes })
}

pub async fn list_media(ctx: RouteCtx) -> Result<MediaLibraryOut, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let uid = user(&ctx)?;
    if b.owner_id != uid && membership_role(st, uid, b.id).await?.is_none() {
        return Err(ApiError::forbidden("Serve essere proprietario o collaboratore del blog."));
    }
    library(st, b, uid).await
}

pub async fn sync_media(ctx: RouteCtx) -> Result<MediaLibraryOut, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    // una sola riga per URL; una citazione sensibile basta a marcare l'intera riga importata
    sqlx::query(
        "WITH refs AS (
             SELECT pm.url, pm.alt_text, pm.categories, pm.is_sensitive, p.created_at, pm.position
             FROM post_media pm JOIN posts p ON p.id = pm.post_id WHERE p.blog_id = $1
         ), sens AS (
             SELECT url, bool_or(is_sensitive) AS is_sensitive FROM refs GROUP BY url
         )
         INSERT INTO media_files (blog_id, uploader_id, object_key, url, alt_text, categories, is_sensitive)
         SELECT $1, NULL, NULL, f.url, f.alt_text, f.categories, sens.is_sensitive
         FROM (SELECT DISTINCT ON (url) url, alt_text, categories FROM refs ORDER BY url, created_at, position) f
         JOIN sens ON sens.url = f.url
         ON CONFLICT (url) DO NOTHING",
    )
    .bind(b.id)
    .execute(&st.db)
    .await?;
    library(st, b, user(&ctx)?).await
}

async fn assert_in_blog(st: &AppState, blog: &BlogRef, id: Uuid) -> Result<(), ApiError> {
    sqlx::query_scalar::<_, Uuid>("SELECT id FROM media_files WHERE id = $1 AND blog_id = $2")
        .bind(id)
        .bind(blog.id)
        .fetch_optional(&st.db)
        .await?
        .map(|_| ())
        .ok_or_else(|| ApiError::not_found("Media non trovato."))
}

pub async fn update_media(ctx: RouteCtx, body: MediaFileUpdate) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let id = parse_uuid(ctx.path.get("media_id").map(String::as_str).unwrap_or_default())?;
    assert_in_blog(st, b, id).await?;
    let categories = match &body.categories {
        Some(c) => Some(validate_categories(c).map_err(ApiError::bad_request)?),
        None => None,
    };
    let cut = |s: &str| s.trim().chars().take(500).collect::<String>();
    let mut qb = QueryBuilder::<Postgres>::new("UPDATE media_files SET updated_at = now()");
    if let Some(v) = &body.alt_text {
        qb.push(", alt_text = ").push_bind(cut(v));
    }
    if let Some(v) = &body.title {
        qb.push(", title = ").push_bind(v.trim().to_string());
    }
    if let Some(v) = &body.caption {
        qb.push(", caption = ").push_bind(Some(cut(v)).filter(|c| !c.is_empty()));
    }
    if let Some(v) = categories {
        qb.push(", categories = ").push_bind(v);
    }
    qb.push(" WHERE id = ").push_bind(id);
    qb.build().execute(&st.db).await?;
    let row: MediaRow = sqlx::query_as(&format!("{MEDIA_SELECT} WHERE m.id = $1")).bind(id).fetch_one(&st.db).await?;
    media_out(st, b, user(&ctx)?, vec![row]).await?.pop().ok_or_else(|| ApiError::not_found("Media non trovato."))
}

/// Outcome of a guarded delete for one requested id.
enum Deletion {
    Deleted,
    NotFound,
    InUse(Vec<Usage>),
}

/// Deletes the images of the blog that nothing references. Check, delete and audit entry share
/// one transaction that blocks writes on the searched tables. The storage objects are removed
/// after the commit. Residual risk: an editor that already holds the URL can still save it after
/// the commit.
async fn delete_unused(ctx: &RouteCtx, ids: &[Uuid]) -> Result<Vec<(Uuid, Deletion)>, ApiError> {
    let st = &ctx.state;
    let b = blog(ctx)?;
    let uid = user(ctx)?;
    let mut tx = st.db.begin().await?;
    usage::lock_sources(&mut tx).await?;
    let rows: Vec<(Uuid, String, Option<String>)> =
        sqlx::query_as("SELECT id, url, object_key FROM media_files WHERE blog_id = $1 AND id = ANY($2) FOR UPDATE")
            .bind(b.id)
            .bind(ids)
            .fetch_all(&mut *tx)
            .await?;
    let needles: Vec<String> = rows.iter().map(|(_, url, key)| usage::needle(url, key.as_deref())).collect();
    let found = usage::find(&mut tx, &needles).await?;
    let mut outcome: HashMap<Uuid, Deletion> = HashMap::new();
    let mut deleted = Vec::new();
    let mut keys = Vec::new();
    for ((id, url, key), used) in rows.into_iter().zip(found) {
        if used.is_empty() {
            deleted.push(json!({"id": id, "url": url}));
            keys.extend(key);
            outcome.insert(id, Deletion::Deleted);
        } else {
            outcome.insert(id, Deletion::InUse(used));
        }
    }
    if !deleted.is_empty() {
        let gone: Vec<Uuid> =
            outcome.iter().filter(|(_, d)| matches!(d, Deletion::Deleted)).map(|(id, _)| *id).collect();
        sqlx::query("DELETE FROM media_files WHERE id = ANY($1)").bind(&gone).execute(&mut *tx).await?;
        let actor = noct_audit::user_actor(&mut tx, uid).await.map_err(ApiError::internal)?;
        noct_audit::record(
            &mut tx,
            Entry {
                action: "media.deleted",
                actor,
                target: Some(("blog", b.id)),
                blog_id: Some(b.id),
                meta: &ctx.meta,
                payload: json!({ "media": deleted }),
            },
        )
        .await
        .map_err(ApiError::internal)?;
    }
    tx.commit().await?;

    let bucket = &st.config.storage.bucket_content;
    for key in keys {
        for k in std::iter::once(key.clone()).chain(variants::variant_keys(&key)) {
            if let Err(e) = st.services.storage.delete(bucket, &k).await {
                // la riga è già andata: un oggetto orfano non deve far fallire la richiesta
                tracing::warn!(error = %e, key = k, "cancellazione dell'oggetto su storage non riuscita");
            }
        }
    }
    Ok(ids.iter().map(|id| (*id, outcome.remove(id).unwrap_or(Deletion::NotFound))).collect())
}

/// 409 message for an image that is still referenced.
fn in_use_error(blog: Uuid, used: &[Usage]) -> ApiError {
    if used.iter().any(|u| u.kind == "blog_cover" && u.blog_id == Some(blog)) {
        return ApiError::conflict("L'immagine è ancora la cover del blog: rimuovila prima da lì.");
    }
    if used.iter().any(|u| matches!(u.kind, "post" | "post_cover")) {
        return ApiError::conflict("L'immagine è ancora usata in un post: rimuovila prima dal contenuto.");
    }
    let mut kinds: Vec<&str> = used.iter().map(|u| u.kind).collect();
    kinds.dedup();
    ApiError::conflict(format!("L'immagine è ancora usata ({}): rimuovila prima da lì.", kinds.join(", ")))
}

pub async fn delete_media(ctx: RouteCtx) -> Result<(), ApiError> {
    let id = parse_uuid(ctx.path.get("media_id").map(String::as_str).unwrap_or_default())?;
    match delete_unused(&ctx, &[id]).await?.pop() {
        Some((_, Deletion::Deleted)) => Ok(()),
        Some((_, Deletion::InUse(used))) => Err(in_use_error(blog(&ctx)?.id, &used)),
        _ => Err(ApiError::not_found("Media non trovato.")),
    }
}

/// Largest number of ids accepted by one bulk delete.
const MAX_BULK_DELETE: usize = 100;

pub async fn delete_unused_media(ctx: RouteCtx, body: MediaBulkDelete) -> Result<MediaBulkDeleteOut, ApiError> {
    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    for raw in &body.ids {
        let id = parse_uuid(raw)?;
        if seen.insert(id) {
            ids.push(id);
        }
    }
    if ids.is_empty() || ids.len() > MAX_BULK_DELETE {
        return Err(ApiError::bad_request(format!("Indicare da 1 a {MAX_BULK_DELETE} immagini.")));
    }
    let outcomes = delete_unused(&ctx, &ids).await?;
    let links = Permalinks::load(&ctx.state).await?;
    let visible = my_blogs(&ctx.state, user(&ctx)?).await?;
    let mut deleted = Vec::new();
    let mut blocked = Vec::new();
    for (id, outcome) in outcomes {
        match outcome {
            Deletion::Deleted => deleted.push(json!(id)),
            Deletion::NotFound => blocked.push(json!({"id": id, "reason": "not_found", "used_in": []})),
            Deletion::InUse(used) => {
                let used_in: Vec<Value> = used.iter().map(|u| u.to_json(&links, &visible)).collect();
                blocked.push(json!({"id": id, "reason": "in_use", "used_in": used_in}));
            }
        }
    }
    Ok(MediaBulkDeleteOut { deleted: Value::Array(deleted), blocked: Value::Array(blocked) })
}

// ---- copertina e favicon ----------------------------------------------------------------------------------

async fn images_response(ctx: &RouteCtx) -> Result<Value, ApiError> {
    let b = blog(ctx)?;
    ctx.state.services.revalidate.spawn(vec![revalidate::blog(&b.slug)]);
    noct_blogs::view::render_one(&ctx.state, b.id, Some(user(ctx)?)).await
}

pub async fn upload_cover(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = owner_only(&ctx)?;
    let up = read_upload(&ctx).await?;
    let stored = store_content_image(&ctx, &up).await?;
    // come ogni altra immagine, anche la copertina entra nella libreria
    insert_media(st, b.id, user(&ctx)?, &stored).await?;
    sqlx::query(
        "UPDATE blogs SET cover_image_url = $2, cover_image_is_sensitive = $3, cover_image_categories = '{}',
                cover_image_alt_text = '', updated_at = now() WHERE id = $1",
    )
    .bind(b.id)
    .bind(&stored.url)
    .bind(stored.is_sensitive)
    .execute(&st.db)
    .await?;
    images_response(&ctx).await
}

pub async fn update_cover(ctx: RouteCtx, body: CoverImageUpdate) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = owner_only(&ctx)?;
    let has_cover: bool = sqlx::query_scalar("SELECT cover_image_url IS NOT NULL FROM blogs WHERE id = $1")
        .bind(b.id)
        .fetch_one(&st.db)
        .await?;
    if !has_cover {
        return Err(ApiError::bad_request("Il blog non ha una cover da annotare."));
    }
    let categories = validate_categories(&body.categories).map_err(ApiError::bad_request)?;
    let mut qb = QueryBuilder::<Postgres>::new("UPDATE blogs SET updated_at = now()");
    qb.push(", cover_image_is_sensitive = ").push_bind(!categories.is_empty());
    qb.push(", cover_image_categories = ").push_bind(categories);
    if body_map(&ctx.body).contains_key("alt_text") {
        qb.push(", cover_image_alt_text = ").push_bind(body.alt_text.clone().unwrap_or_default());
    }
    qb.push(" WHERE id = ").push_bind(b.id);
    qb.build().execute(&st.db).await?;
    images_response(&ctx).await
}

pub async fn delete_cover(ctx: RouteCtx) -> Result<Value, ApiError> {
    let b = owner_only(&ctx)?;
    // l'oggetto su storage resta: potrebbe essere citato altrove
    sqlx::query(
        "UPDATE blogs SET cover_image_url = NULL, cover_image_is_sensitive = false, cover_image_categories = '{}',
                cover_image_alt_text = '', updated_at = now() WHERE id = $1",
    )
    .bind(b.id)
    .execute(&ctx.state.db)
    .await?;
    images_response(&ctx).await
}

pub async fn upload_favicon(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = owner_only(&ctx)?;
    let up = read_upload(&ctx).await?;
    let ext = upload::check_image(&up, FAVICON_TYPES, MAX_FAVICON_BYTES, "PNG, JPEG o WEBP", "512 KiB")?;
    let key = upload::favicon_key(b.id, ext);
    let bucket = &st.config.storage.bucket_avatars;
    st.services.storage.put(bucket, &key, up.data.clone(), &up.content_type).await.map_err(ApiError::internal)?;
    let old: Option<String> =
        sqlx::query_scalar("SELECT favicon_object_key FROM blogs WHERE id = $1").bind(b.id).fetch_one(&st.db).await?;
    sqlx::query("UPDATE blogs SET favicon_object_key = $2, updated_at = now() WHERE id = $1")
        .bind(b.id)
        .bind(&key)
        .execute(&st.db)
        .await?;
    // la favicon è piccola e dedicata: la precedente si cancella (a differenza della copertina)
    if let Some(old) = old
        && let Err(e) = st.services.storage.delete(bucket, &old).await
    {
        tracing::warn!(error = %e, old, "cancellazione della favicon precedente non riuscita");
    }
    images_response(&ctx).await
}

pub async fn delete_favicon(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = owner_only(&ctx)?;
    let old: Option<String> =
        sqlx::query_scalar("SELECT favicon_object_key FROM blogs WHERE id = $1").bind(b.id).fetch_one(&st.db).await?;
    if let Some(old) = old {
        sqlx::query("UPDATE blogs SET favicon_object_key = NULL, updated_at = now() WHERE id = $1")
            .bind(b.id)
            .execute(&st.db)
            .await?;
        if let Err(e) = st.services.storage.delete(&st.config.storage.bucket_avatars, &old).await {
            tracing::warn!(error = %e, old, "cancellazione della favicon non riuscita");
        }
    }
    images_response(&ctx).await
}

/// Libreria di tutti i blog dell'utente (proprietario o collaboratore, esclusi quelli in
/// cancellazione), con il blog di appartenenza e tutti i riferimenti a ogni immagine.
pub async fn my_media(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let st = &ctx.state;
    let uid = user(&ctx)?;
    #[derive(FromRow)]
    struct BlogOfMedia {
        id: Uuid,
        slug: String,
        title: String,
    }
    let blogs: Vec<BlogOfMedia> = sqlx::query_as(
        "SELECT b.id, b.slug, b.title FROM blogs b WHERE b.deleted_at IS NULL AND (b.owner_id = $1 OR EXISTS
             (SELECT 1 FROM blog_memberships mb WHERE mb.blog_id = b.id AND mb.user_id = $1))",
    )
    .bind(uid)
    .fetch_all(&st.db)
    .await?;
    let ids: Vec<Uuid> = blogs.iter().map(|b| b.id).collect();
    #[derive(FromRow)]
    struct Row {
        #[sqlx(flatten)]
        media: MediaRow,
        blog_id: Uuid,
    }
    let select = MEDIA_SELECT.replacen("SELECT ", "SELECT m.blog_id, ", 1);
    let rows: Vec<Row> =
        sqlx::query_as(&format!("{select} WHERE m.blog_id = ANY($1) ORDER BY m.created_at DESC, m.id"))
            .bind(&ids)
            .fetch_all(&st.db)
            .await?;
    let (media, owners): (Vec<MediaRow>, Vec<Uuid>) = rows.into_iter().map(|r| (r.media, r.blog_id)).unzip();
    Ok(with_usages(st, uid, &media)
        .await?
        .into_iter()
        .zip(owners)
        .map(|((mut item, _), owner)| {
            if let Some(b) = blogs.iter().find(|b| b.id == owner) {
                item["blog_slug"] = json!(b.slug);
                item["blog_title"] = json!(b.title);
            }
            item
        })
        .collect())
}
