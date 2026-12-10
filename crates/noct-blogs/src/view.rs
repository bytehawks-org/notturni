//! Reading and serialization of `BlogOut`, shared with the other crates that return
//! a blog (media: cover and favicon).

use crate::BlogOut;
use noct_core::{ApiError, AppState, Entity};
use serde_json::Value;
use uuid::Uuid;

/// Columns of `BlogOut`. `favicon_url` still holds the object key: the URL is
/// resolved in [`render`].
pub const BLOG_COLUMNS: &str = "b.id, b.slug, b.title, b.subtitle, b.description, b.kind::text AS kind, b.display_mode::text AS display_mode, \
    (b.kind <> 'blog' OR b.wiki_enabled) AS wiki_enabled, b.visibility::text AS visibility, \
    b.default_locale, b.extra_locales, b.mentions_enabled, b.search_indexing_enabled, b.ai_crawling_enabled, \
    b.is_paused, b.is_suspended, b.public_map_enabled, b.public_history_enabled, \
    b.public_bibliography_enabled, b.public_media_enabled, b.public_links_enabled, \
    COALESCE(b.id = (SELECT primary_blog_id FROM platform_config WHERE id = 1), false) AS is_primary, b.deleted_at, b.default_author_display_name, b.cover_image_url, \
    b.cover_image_is_sensitive, b.cover_image_categories, b.cover_image_alt_text, \
    b.cover_image_format, b.cover_image_focus_y::bigint AS cover_image_focus_y, \
    b.favicon_object_key AS favicon_url, b.owner_id, b.created_at";

/// The blogs `ids`, in the same order (missing ids are omitted).
pub async fn fetch(st: &AppState, ids: &[Uuid]) -> Result<Vec<BlogOut>, ApiError> {
    let mut rows: Vec<BlogOut> = sqlx::query_as(&format!("SELECT {BLOG_COLUMNS} FROM blogs b WHERE b.id = ANY($1)"))
        .bind(ids)
        .fetch_all(&st.db)
        .await?;
    rows.sort_by_key(|r| ids.iter().position(|i| *i == r.id).unwrap_or(usize::MAX));
    Ok(rows)
}

/// Public shape of a list of blogs: `owner_id` only for the owner (a blog with
/// an alias must not allow tracing back to the real identity), resolved favicon URL, and fields
/// of the active modules added with one query per module.
pub async fn render(st: &AppState, rows: Vec<BlogOut>, viewer: Option<Uuid>) -> Result<Vec<Value>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|b| b.id).collect();
    let mut extra = st.extensions.enrich(&st.db, Entity::Blog, &ids).await?;
    let mut out = Vec::with_capacity(rows.len());
    for mut b in rows {
        if viewer.is_none() || viewer != b.owner_id {
            b.owner_id = None;
        }
        // the marker is meaningful only in `solo`: a leftover marker does not make a blog primary
        if !st.is_solo() {
            b.is_primary = false;
        }
        if let Some(key) = b.favicon_url.take() {
            b.favicon_url = Some(st.services.storage.public_url(&st.config.storage.bucket_avatars, &key));
        }
        let id = b.id;
        let mut v = serde_json::to_value(&b).map_err(ApiError::internal)?;
        if let (Some(obj), Some(fields)) = (v.as_object_mut(), extra.remove(&id)) {
            obj.extend(fields);
        }
        out.push(v);
    }
    Ok(out)
}

/// A single blog that is already authorized.
pub async fn render_one(st: &AppState, id: Uuid, viewer: Option<Uuid>) -> Result<Value, ApiError> {
    let rows = fetch(st, &[id]).await?;
    render(st, rows, viewer).await?.pop().ok_or_else(|| ApiError::not_found(noct_core::tr!("blogs.not_found")))
}
