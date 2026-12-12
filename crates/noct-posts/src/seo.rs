//! Crawler opt-in (search engines and AI/LLM separately, at blog and post level) and
//! lists for `robots.txt` and `sitemap.xml`.
//!
//! An excluded blog cannot be "reopened" by the override of a post. The lists derive only from
//! public blogs that are not suspended, paused or deleted, and from publicly visible posts: a
//! `members` or `private` blog is anyway not reachable by an anonymous crawler.

use crate::VISIBLE_SQL;
use noct_core::Timestamp;
use noct_core::{ApiError, AppState, RouteCtx};
use serde_json::{Value, json};
use sqlx::FromRow;

/// User-agents of known crawlers used to train models or for real-time retrieval by
/// AI assistants. Not an exhaustive list, to extend by hand; the spiders of traditional
/// search engines remain allowed unless `search_indexing_enabled = false`.
pub const AI_CRAWLER_USER_AGENTS: &[&str] = &[
    "GPTBot",
    "ChatGPT-User",
    "OAI-SearchBot",
    "CCBot",
    "Google-Extended",
    "anthropic-ai",
    "ClaudeBot",
    "Claude-Web",
    "PerplexityBot",
    "Bytespider",
    "Applebot-Extended",
    "Amazonbot",
    "Diffbot",
    "cohere-ai",
    "FacebookBot",
];

/// A space that anyone may list: public, not suspended, not paused, not deleted (alias `b`).
pub const LISTABLE_BLOG: &str =
    "b.visibility = 'public' AND NOT b.is_suspended AND NOT b.is_paused AND b.deleted_at IS NULL";

/// Exclusion of the whole primary blog in `solo` mode: its space is the root of the site, so its
/// routes are listed one by one (those served by `frontend/src/proxy.ts`, plus home, posts and feed).
/// Never `/`, which would close the whole site; `$` (end of the URL) and `?` avoid blocking by prefix the
/// Spaces with a slug that starts the same way (for example `/media-lab`).
const PRIMARY_ROOT_DISALLOW: &[&str] = &[
    "/$",
    "/?",
    "/post/",
    "/pagina/",
    "/pub$",
    "/pub?",
    "/pub/",
    "/archivio$",
    "/archivio?",
    "/bibliografia$",
    "/bibliografia?",
    "/link$",
    "/link?",
    "/mappa$",
    "/mappa?",
    "/media$",
    "/media?",
    "/search$",
    "/search?",
    "/feed.xml$",
    "/atom.xml$",
];

/// The blog forbids the type of crawling → the post cannot reopen it; otherwise the post decides, if it has an
/// override, and in its absence the blog.
pub fn effective(blog: bool, post: Option<bool>) -> bool {
    blog && post.unwrap_or(blog)
}

#[derive(FromRow)]
struct PostRow {
    blog_slug: String,
    slug: String,
    blog_search: bool,
    blog_ai: bool,
    post_search: Option<bool>,
    post_ai: Option<bool>,
    updated_at: Timestamp,
}

async fn visible_posts(ctx: &RouteCtx) -> Result<Vec<PostRow>, ApiError> {
    Ok(sqlx::query_as(&format!(
        "SELECT b.slug AS blog_slug, p.slug, b.search_indexing_enabled AS blog_search, b.ai_crawling_enabled AS blog_ai,
                p.search_indexing_enabled AS post_search, p.ai_crawling_enabled AS post_ai, p.updated_at
         FROM posts p JOIN blogs b ON b.id = p.blog_id WHERE {LISTABLE_BLOG} AND {VISIBLE_SQL}
         ORDER BY b.slug, p.slug, p.locale"
    ))
    .fetch_all(&ctx.state.db)
    .await?)
}

pub async fn crawl_directives(ctx: RouteCtx) -> Result<Value, ApiError> {
    let blogs: Vec<(String, bool, bool)> = sqlx::query_as(&format!(
        "SELECT b.slug, b.search_indexing_enabled, b.ai_crawling_enabled FROM blogs b WHERE {LISTABLE_BLOG} ORDER BY b.slug"
    ))
    .fetch_all(&ctx.state.db)
    .await?;
    let links = crate::permalink::Permalinks::load(&ctx.state).await?;
    let (mut search, mut ai) = (Vec::new(), Vec::new());
    for (slug, s, a) in &blogs {
        let paths: Vec<String> = if links.primary_slug() == Some(slug.as_str()) {
            PRIMARY_ROOT_DISALLOW.iter().map(|p| p.to_string()).collect()
        } else {
            vec![format!("/{slug}")]
        };
        if !s {
            search.extend(paths.iter().cloned());
        }
        if !a {
            ai.extend(paths);
        }
    }
    for p in visible_posts(&ctx).await? {
        // already fully excluded at blog level: no more paths
        if !p.blog_search && !p.blog_ai {
            continue;
        }
        let path = links.of(&p.blog_slug, &p.slug);
        if !effective(p.blog_search, p.post_search) {
            search.push(path.clone());
        }
        if !effective(p.blog_ai, p.post_ai) {
            ai.push(path);
        }
    }
    search.sort();
    search.dedup();
    // content already excluded from search engines makes no sense to leave open to AI crawlers only
    ai.extend(search.iter().cloned());
    ai.sort();
    ai.dedup();
    Ok(json!({"search_disallow": search, "ai_disallow": ai, "ai_user_agents": AI_CRAWLER_USER_AGENTS}))
}

pub async fn sitemap_entries(ctx: RouteCtx) -> Result<Value, ApiError> {
    let blogs: Vec<(String, Timestamp)> = sqlx::query_as(&format!(
        "SELECT b.slug, b.updated_at FROM blogs b WHERE {LISTABLE_BLOG} AND b.search_indexing_enabled ORDER BY b.slug"
    ))
    .fetch_all(&ctx.state.db)
    .await?;
    let links = crate::permalink::Permalinks::load(&ctx.state).await?;
    let posts: Vec<Value> = visible_posts(&ctx)
        .await?
        .into_iter()
        .filter(|p| p.blog_search && effective(p.blog_search, p.post_search))
        .map(|p| json!({"permalink": links.of(&p.blog_slug, &p.slug), "updated_at": p.updated_at.to_rfc3339()}))
        .collect();
    Ok(json!({
        "blogs": blogs.into_iter().map(|(slug, at)| json!({"slug": slug, "updated_at": at.to_rfc3339()})).collect::<Vec<_>>(),
        "posts": posts,
    }))
}

// ---- sitemap ---------------------------------------------------------------------------------------------------------

const MAX_SITEMAP_LIMIT: i64 = 5000;
/// Neither the space nor the post opts out of search indexing (aliases `b` and `p`).
pub const POST_INDEXABLE: &str = "b.search_indexing_enabled AND COALESCE(p.search_indexing_enabled, true)";

#[derive(FromRow)]
struct EntryRow {
    path: String,
    updated_at: Option<Timestamp>,
    grp: Option<uuid::Uuid>,
    total: i64,
}

#[derive(FromRow)]
struct AltRow {
    grp: uuid::Uuid,
    locale: String,
    path: String,
}

/// The table of an optional module is read only while the module is active: after a switch-off the table stays
/// (data kept), but its content must not show up in the sitemaps.
async fn module_table(st: &AppState, module: &str, name: &str) -> Result<bool, ApiError> {
    if !st.module_enabled(module) {
        return Ok(false);
    }
    Ok(sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL").bind(name).fetch_one(&st.db).await?)
}

/// The indexable translations of the posts `groups`, as `{locale, path}` per group.
async fn post_alternates(
    ctx: &RouteCtx,
    groups: &[uuid::Uuid],
    blog: Option<&str>,
    primary: Option<&str>,
) -> Result<std::collections::HashMap<uuid::Uuid, Vec<Value>>, ApiError> {
    let rows: Vec<AltRow> = sqlx::query_as(&format!(
        "SELECT p.translation_group_id AS grp, p.locale, CASE WHEN b.slug = $3 THEN '/post/' || p.slug ELSE '/' || b.slug || '/' || p.slug END AS path
         FROM posts p JOIN blogs b ON b.id = p.blog_id
         WHERE p.translation_group_id = ANY($1) AND {LISTABLE_BLOG} AND {VISIBLE_SQL} AND {POST_INDEXABLE}
           AND ($2::text IS NULL OR b.slug = $2)
         ORDER BY p.locale"
    ))
    .bind(groups)
    .bind(blog)
    .bind(primary)
    .fetch_all(&ctx.state.db)
    .await?;
    let mut map: std::collections::HashMap<uuid::Uuid, Vec<Value>> = std::collections::HashMap::new();
    for r in rows {
        map.entry(r.grp).or_default().push(json!({"locale": r.locale, "path": r.path}));
    }
    // a single language has no alternatives to declare
    map.retain(|_, v| v.len() > 1);
    Ok(map)
}

fn entry(path: &str, updated_at: Option<Timestamp>, alternates: Vec<Value>) -> Value {
    json!({"path": path, "updated_at": updated_at.map(|d| d.to_rfc3339()), "alternates": alternates})
}

/// The portal is closed to search engine indexes (setting of the `branding` module, if present).
pub async fn portal_noindex(st: &AppState) -> Result<bool, ApiError> {
    if !module_table(st, "branding", "site_branding").await? {
        return Ok(false);
    }
    Ok(sqlx::query_scalar("SELECT COALESCE((SELECT noindex FROM site_branding WHERE id = 1), false)")
        .fetch_one(&st.db)
        .await?)
}

/// Page of the global sitemap. The order is stable (home, site pages, Spaces, posts) so that the next
/// pages do not move between one request and the next.
pub async fn sitemap_page(ctx: RouteCtx) -> Result<Value, ApiError> {
    let int = |name: &str, default: i64, max: i64| -> Result<i64, ApiError> {
        match ctx.query.get(name) {
            Some(v) => v
                .parse::<i64>()
                .map(|n| n.clamp(0, max))
                .map_err(|_| ApiError::bad_request(noct_core::tr!("posts.value_invalid", name = name))),
            None => Ok(default),
        }
    };
    let (offset, limit) = (int("offset", 0, i64::MAX / 2)?, int("limit", MAX_SITEMAP_LIMIT, MAX_SITEMAP_LIMIT)?.max(1));
    let noindex = portal_noindex(&ctx.state).await?;
    // solo mode: the primary blog is the root of the site and its posts live at `/post/<slug>`
    let links = crate::permalink::Permalinks::load(&ctx.state).await?;
    let primary = links.primary_slug();
    if noindex {
        return Ok(json!({"total": 0, "noindex": true, "entries": []}));
    }
    let pages = if module_table(&ctx.state, "pages", "platform_pages").await? {
        "SELECT 1 AS ord, '/p/' || slug AS path, max(updated_at) AS updated_at, NULL::uuid AS grp FROM platform_pages
         WHERE is_published GROUP BY slug UNION ALL "
    } else {
        ""
    };
    let rows: Vec<EntryRow> = sqlx::query_as(&format!(
        "WITH entries AS (
           SELECT 0 AS ord, '/' AS path, NULL::timestamptz AS updated_at, NULL::uuid AS grp
           UNION ALL {pages}
           SELECT 2, '/' || b.slug, b.updated_at, NULL::uuid FROM blogs b WHERE {LISTABLE_BLOG} AND b.search_indexing_enabled
             AND b.slug IS DISTINCT FROM $3
           UNION ALL
           SELECT 3, CASE WHEN b.slug = $3 THEN '/post/' || p.slug ELSE '/' || b.slug || '/' || p.slug END, p.updated_at, p.translation_group_id
           FROM posts p JOIN blogs b ON b.id = p.blog_id WHERE {LISTABLE_BLOG} AND {VISIBLE_SQL} AND {POST_INDEXABLE}
         )
         SELECT path, updated_at, grp, count(*) OVER () AS total FROM entries ORDER BY ord, path OFFSET $1 LIMIT $2"
    ))
    .bind(offset)
    .bind(limit)
    .bind(primary)
    .fetch_all(&ctx.state.db)
    .await?;
    let total = rows.first().map_or(0, |r| r.total);
    let groups: Vec<uuid::Uuid> = rows.iter().filter_map(|r| r.grp).collect();
    let alts = post_alternates(&ctx, &groups, None, primary).await?;
    // the translations of a site page live at the same address, chosen with `?locale=`
    let mut page_alts: std::collections::HashMap<String, Vec<Value>> = std::collections::HashMap::new();
    if pages.is_empty() {
        // no site page
    } else {
        let slugs: Vec<String> = rows.iter().filter_map(|r| r.path.strip_prefix("/p/").map(str::to_string)).collect();
        let tr: Vec<(String, String)> = sqlx::query_as(
            "SELECT slug, locale FROM platform_pages WHERE is_published AND slug = ANY($1) ORDER BY locale",
        )
        .bind(&slugs)
        .fetch_all(&ctx.state.db)
        .await?;
        for (slug, locale) in tr {
            page_alts
                .entry(slug.clone())
                .or_default()
                .push(json!({"locale": locale, "path": format!("/p/{slug}?locale={locale}")}));
        }
        page_alts.retain(|_, v| v.len() > 1);
    }
    let entries: Vec<Value> = rows
        .iter()
        .map(|r| {
            let alternates = match r.grp {
                Some(g) => alts.get(&g).cloned().unwrap_or_default(),
                None => r.path.strip_prefix("/p/").and_then(|s| page_alts.remove(s)).unwrap_or_default(),
            };
            entry(&r.path, r.updated_at, alternates)
        })
        .collect();
    Ok(json!({"total": total, "noindex": false, "entries": entries}))
}

/// Sitemap of a single Space. An anonymous crawler does not see private, suspended, paused or deleted Spaces, nor
/// those that excluded the search engines: for all of them it does not exist (404).
pub async fn space_sitemap(ctx: RouteCtx) -> Result<Value, ApiError> {
    let slug = ctx.path.get("slug").cloned().unwrap_or_default();
    if portal_noindex(&ctx.state).await? {
        return Err(ApiError::not_found(noct_core::tr!("posts.space_not_found")));
    }
    let blog: Option<(uuid::Uuid, Timestamp)> = sqlx::query_as(&format!(
        "SELECT b.id, b.updated_at FROM blogs b WHERE b.slug = $1 AND {LISTABLE_BLOG} AND b.search_indexing_enabled"
    ))
    .bind(&slug)
    .fetch_optional(&ctx.state.db)
    .await?;
    let Some((blog_id, updated_at)) = blog else {
        return Err(ApiError::not_found(noct_core::tr!("posts.space_not_found")));
    };
    let links = crate::permalink::Permalinks::load(&ctx.state).await?;
    let is_primary = links.primary_slug() == Some(slug.as_str());
    let posts: Vec<EntryRow> = sqlx::query_as(&format!(
        "SELECT CASE WHEN $2 THEN '/post/' || p.slug ELSE '/' || b.slug || '/' || p.slug END AS path, p.updated_at, p.translation_group_id AS grp, 0::bigint AS total
         FROM posts p JOIN blogs b ON b.id = p.blog_id WHERE b.id = $1 AND {VISIBLE_SQL} AND {POST_INDEXABLE}
         ORDER BY p.published_at DESC NULLS LAST, p.slug"
    ))
    .bind(blog_id)
    .bind(is_primary)
    .fetch_all(&ctx.state.db)
    .await?;
    let groups: Vec<uuid::Uuid> = posts.iter().filter_map(|r| r.grp).collect();
    let alts = post_alternates(&ctx, &groups, Some(&slug), links.primary_slug()).await?;
    let mut entries = vec![entry(&links.space(&slug, ""), Some(updated_at), Vec::new())];
    for r in &posts {
        entries.push(entry(&r.path, r.updated_at, r.grp.and_then(|g| alts.get(&g).cloned()).unwrap_or_default()));
    }
    if module_table(&ctx.state, "pages", "blog_pages").await? {
        let pages: Vec<(String, Timestamp)> = sqlx::query_as(
            "SELECT slug, max(updated_at) FROM blog_pages WHERE blog_id = $1 AND is_published GROUP BY slug ORDER BY slug",
        )
        .bind(blog_id)
        .fetch_all(&ctx.state.db)
        .await?;
        entries.extend(
            pages.into_iter().map(|(s, at)| entry(&links.space(&slug, &format!("/pagina/{s}")), Some(at), Vec::new())),
        );
    }
    if module_table(&ctx.state, "publications", "publications").await? {
        let pubs: Vec<(String, Timestamp)> = sqlx::query_as(
            "SELECT pu.name, pu.updated_at FROM publications pu WHERE pu.blog_id = $1
               AND EXISTS (SELECT 1 FROM post_publications pp JOIN posts p ON p.id = pp.post_id
                           WHERE pp.publication_id = pu.id AND p.status = 'published' AND p.published_at <= now())
             ORDER BY pu.name",
        )
        .bind(blog_id)
        .fetch_all(&ctx.state.db)
        .await?;
        entries.extend(
            pubs.into_iter().map(|(n, at)| entry(&links.space(&slug, &format!("/pub/{n}")), Some(at), Vec::new())),
        );
    }
    Ok(json!({"slug": slug, "entries": entries}))
}
