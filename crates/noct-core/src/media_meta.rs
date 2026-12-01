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
    Ok(library_rows(db, blog, urls)
        .await?
        .into_iter()
        .filter(|r| {
            !r.title.is_empty() || r.caption.as_deref().is_some_and(|c| !c.is_empty()) || !r.alt_text.is_empty()
        })
        .map(|r| (r.url, ImageMeta { title: r.title, caption: r.caption, alt_text: r.alt_text }))
        .collect())
}

/// Own tags of the library images, keyed and resolved like [`for_urls`]. Untagged images are
/// omitted.
pub async fn tags_for_urls(
    db: &PgPool,
    blog: Option<Uuid>,
    urls: &[String],
) -> Result<BTreeMap<String, Vec<String>>, ApiError> {
    Ok(library_rows(db, blog, urls)
        .await?
        .into_iter()
        .filter(|r| !r.tags.is_empty())
        .map(|r| (r.url, r.tags))
        .collect())
}

#[derive(sqlx::FromRow)]
struct LibraryRow {
    url: String,
    title: String,
    caption: Option<String>,
    alt_text: String,
    tags: Vec<String>,
}

/// One row for each library image that matches one of the URLs.
async fn library_rows(db: &PgPool, blog: Option<Uuid>, urls: &[String]) -> Result<Vec<LibraryRow>, ApiError> {
    if urls.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_as(
        r"SELECT u.url, m.title::text AS title, m.caption, m.alt_text, m.tags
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
          WHERE ($2::uuid IS NULL OR m.blog_id = $2)",
    )
    .bind(urls)
    .bind(blog)
    .fetch_all(db)
    .await?)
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
