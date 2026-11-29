//! Public metadata of library images (title, caption, alt text) for the images that a piece of
//! content shows. The caller passes only content that the reader can already see, so the library
//! listing is never exposed. Uploader and other private columns are not read.

use crate::ApiError;
use serde::Serialize;
use sqlx::PgPool;
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct ImageMeta {
    pub title: String,
    pub caption: Option<String>,
    pub alt_text: String,
}

/// Metadata keyed by the URL as the content writes it. A WebP variant URL resolves to its
/// original (same rule as `noct-media`: `variants` and `usage::needle`). `blog` limits the
/// search to the library of that blog; `None` is for site content, written by administrators.
/// Images without any metadata are omitted.
pub async fn for_urls(
    db: &PgPool,
    blog: Option<Uuid>,
    urls: &[String],
) -> Result<BTreeMap<String, ImageMeta>, ApiError> {
    if urls.is_empty() {
        return Ok(BTreeMap::new());
    }
    let rows: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
        r"SELECT u.url, m.title::text, m.caption, m.alt_text
          FROM (SELECT DISTINCT url, split_part(split_part(url, '?', 1), '#', 1) AS path
                FROM unnest($1::text[]) AS t(url)) u
          JOIN media_files m
            ON m.url = u.url
            OR (m.object_key <> '' AND right('/' || u.path, length(m.object_key) + 1) = '/' || m.object_key)
            OR (m.object_key ~ '-[0-9]+x[0-9]+\.(png|jpe?g|webp)$'
                AND u.path ~ '-[0-9]+x[0-9]+-[0-9]+\.webp$'
                AND right('/' || regexp_replace(u.path, '-[0-9]+\.webp$', ''),
                          length(regexp_replace(m.object_key, '\.[^.]+$', '')) + 1)
                    = '/' || regexp_replace(m.object_key, '\.[^.]+$', ''))
          WHERE ($2::uuid IS NULL OR m.blog_id = $2)
            AND (m.title <> '' OR coalesce(m.caption, '') <> '' OR m.alt_text <> '')",
    )
    .bind(urls)
    .bind(blog)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(url, title, caption, alt_text)| (url, ImageMeta { title, caption, alt_text })).collect())
}

/// [`for_urls`] for the images of a Markdown text, plus `extra` URLs (such as a cover).
pub async fn for_content(
    db: &PgPool,
    blog: Option<Uuid>,
    markdown: &str,
    extra: Option<&str>,
) -> Result<BTreeMap<String, ImageMeta>, ApiError> {
    let mut urls = noct_markdown::image_urls(markdown);
    urls.extend(extra.map(str::to_string));
    for_urls(db, blog, &urls).await
}
