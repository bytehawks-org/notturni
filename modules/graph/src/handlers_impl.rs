//! Custom handlers of the module: `GET /graph` and `GET /blogs/{slug}/graph`.

use crate::rules::{BlogIn, Inputs, PostIn, build};
use noct_core::Timestamp;
use noct_core::{ApiError, AppState, RouteCtx, permalink::Permalinks};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

const DEFAULT_LIMIT: i64 = 300;
const MAX_LIMIT: i64 = 800;
const ADMIN_ROLES: &[&str] = &["super_admin", "amministratore"];

/// As for public lists: public, not suspended, not paused, not being deleted.
const LISTABLE: &str = "b.visibility = 'public' AND NOT b.is_suspended AND NOT b.is_paused AND b.deleted_at IS NULL";

#[derive(FromRow)]
struct BlogRow {
    id: Uuid,
    slug: String,
    title: String,
    kind: String,
}

#[derive(FromRow)]
struct PostRow {
    id: Uuid,
    blog_slug: String,
    slug: String,
    title: String,
    locale: String,
    status: String,
    published_at: Option<Timestamp>,
}

fn flag(ctx: &RouteCtx, name: &str) -> bool {
    matches!(ctx.query.get(name).map(|v| v.to_ascii_lowercase()).as_deref(), Some("true" | "1" | "yes"))
}

pub async fn get_graph(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = ctx.actor.clone().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("graph.auth_required")))?;
    let st = &ctx.state;
    let scope = match ctx.query.get("scope").map(String::as_str) {
        None | Some("") | Some("mine") => "mine",
        Some("platform") => "platform",
        Some(_) => return Err(ApiError::bad_request(noct_core::tr!("graph.scope_invalid"))),
    };
    if scope == "platform" && !ADMIN_ROLES.contains(&actor.platform_role.as_str()) {
        return Err(ApiError::forbidden(noct_core::tr!("graph.platform_admin_only")));
    }
    let kind = match ctx.query.get("kind").map(String::as_str) {
        None | Some("") => None,
        Some(k @ ("blog" | "wiki" | "docs")) => Some(k),
        Some(_) => return Err(ApiError::bad_request(noct_core::tr!("graph.kind_invalid"))),
    };
    let blog_filter = ctx.query.get("blog").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let limit = limit_param(&ctx)?;
    let drafts_for = (scope == "mine" && flag(&ctx, "drafts")).then_some(actor.user_id);

    let access = if scope == "mine" {
        "NOT b.is_suspended AND b.deleted_at IS NULL
         AND (b.owner_id = $1 OR EXISTS (SELECT 1 FROM blog_memberships m WHERE m.blog_id = b.id AND m.user_id = $1))"
    } else {
        LISTABLE
    };
    let blogs: Vec<BlogRow> = sqlx::query_as(&format!(
        "SELECT b.id, b.slug, b.title, b.kind::text AS kind FROM blogs b
         WHERE {access} AND ($2::text IS NULL OR b.slug = $2) AND ($3::text IS NULL OR b.kind::text = $3)
         ORDER BY b.slug"
    ))
    .bind(actor.user_id)
    .bind(&blog_filter)
    .bind(kind)
    .fetch_all(&st.db)
    .await?;
    if blogs.is_empty() && blog_filter.is_some() {
        return Err(ApiError::not_found(noct_core::tr!("graph.space_not_found")));
    }

    render(st, scope, blogs, drafts_for, limit).await
}

/// The map of one space, only when its owner enabled it. The route scope already returns 404 when the reader
/// cannot view the space. Drafts, hidden and scheduled posts are never included, not even for the owner.
/// Other spaces are never loaded, so links that leave this space are dropped.
pub async fn get_space_graph(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let scoped = ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope del blog assente"))?;
    let blog: Option<BlogRow> =
        sqlx::query_as("SELECT id, slug, title, kind::text AS kind FROM blogs WHERE id = $1 AND public_map_enabled")
            .bind(scoped.id)
            .fetch_optional(&st.db)
            .await?;
    let blog = blog.ok_or_else(|| ApiError::not_found(noct_core::tr!("graph.map_unavailable")))?;
    let limit = limit_param(&ctx)?;
    render(st, "space", vec![blog], None, limit).await
}

fn limit_param(ctx: &RouteCtx) -> Result<i64, ApiError> {
    match ctx.query.get("limit") {
        Some(v) => Ok(v
            .parse::<i64>()
            .map_err(|_| ApiError::bad_request(noct_core::tr!("graph.limit_invalid")))?
            .clamp(1, MAX_LIMIT)),
        None => Ok(DEFAULT_LIMIT),
    }
}

/// Loads the posts of `blogs` (already authorized by the caller) with their relations and builds the response.
async fn render(
    st: &AppState,
    scope: &str,
    blogs: Vec<BlogRow>,
    drafts_for: Option<Uuid>,
    limit: i64,
) -> Result<Value, ApiError> {
    let blog_ids: Vec<Uuid> = blogs.iter().map(|b| b.id).collect();

    // Apply the write policy from noct_core::can_write_blog per space before expanding relations.
    let mut posts: Vec<PostRow> = sqlx::query_as(
        "SELECT p.id, b.slug AS blog_slug, p.slug, p.title, p.locale, p.status::text AS status, p.published_at
         FROM posts p JOIN blogs b ON b.id = p.blog_id
         WHERE p.blog_id = ANY($1) AND NOT p.is_hidden
           AND NOT b.is_suspended
           AND ((p.status = 'published' AND p.published_at <= now())
                OR ($2::uuid IS NOT NULL AND b.deleted_at IS NULL AND (
                    b.owner_id = $2 OR (b.visibility <> 'private' AND EXISTS (
                        SELECT 1 FROM blog_memberships m
                        WHERE m.blog_id = b.id AND m.user_id = $2 AND m.role IN ('autore', 'co_autore')
                    ))
                )))
         ORDER BY COALESCE(p.published_at, p.updated_at) DESC, p.id
         LIMIT $3",
    )
    .bind(&blog_ids)
    .bind(drafts_for)
    .bind(limit + 1)
    .fetch_all(&st.db)
    .await?;
    let truncated = posts.len() as i64 > limit;
    posts.truncate(limit as usize);
    let post_ids: Vec<Uuid> = posts.iter().map(|p| p.id).collect();

    let tags: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT pt.post_id, t.name FROM post_tags pt JOIN tags t ON t.id = pt.tag_id WHERE pt.post_id = ANY($1)",
    )
    .bind(&post_ids)
    .fetch_all(&st.db)
    .await?;
    let urls: Vec<(Uuid, String)> = sqlx::query_as("SELECT post_id, url FROM post_links WHERE post_id = ANY($1)")
        .bind(&post_ids)
        .fetch_all(&st.db)
        .await?;
    // Tables of optional modules: present only if the module was enabled
    let has = |name: &'static str| async move {
        sqlx::query_scalar::<_, bool>("SELECT to_regclass($1) IS NOT NULL").bind(name).fetch_one(&st.db).await
    };
    let categories: Vec<(Uuid, Uuid, String)> = if st.module_enabled("taxonomy") && has("categories").await? {
        sqlx::query_as(
            "SELECT pc.post_id, c.id, c.name FROM post_categories pc JOIN categories c ON c.id = pc.category_id
             WHERE pc.post_id = ANY($1)",
        )
        .bind(&post_ids)
        .fetch_all(&st.db)
        .await?
    } else {
        Vec::new()
    };
    let wikilinks: Vec<(Uuid, String)> = if st.module_enabled("wiki") && has("post_wikilinks").await? {
        sqlx::query_as("SELECT post_id, target_slug FROM post_wikilinks WHERE post_id = ANY($1)")
            .bind(&post_ids)
            .fetch_all(&st.db)
            .await?
    } else {
        Vec::new()
    };

    let image_tags: Vec<(Uuid, String)> = if has("media_files").await? {
        noct_media::image_tags_by_post(&st.db, &blog_ids, &post_ids).await?
    } else {
        Vec::new()
    };

    let primary_slug = Permalinks::load(st).await?.primary_slug().map(str::to_string);
    let inputs = Inputs {
        primary_slug,
        blogs: blogs.into_iter().map(|b| BlogIn { slug: b.slug, title: b.title, kind: b.kind }).collect(),
        posts: posts
            .into_iter()
            .map(|p| PostIn {
                id: p.id,
                blog_slug: p.blog_slug,
                slug: p.slug,
                title: p.title,
                locale: p.locale,
                status: p.status,
                published_at: p.published_at,
            })
            .collect(),
        tags,
        image_tags,
        categories,
        urls,
        wikilinks,
    };
    let graph = build(&inputs, &st.config.instance_fqdn);
    Ok(json!({"scope": scope, "nodes": graph.nodes, "edges": graph.edges, "truncated": truncated}))
}
