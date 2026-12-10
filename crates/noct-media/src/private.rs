//! Media of non-public spaces (`members`, `private`): the objects live under
//! `{site}/privdata/{owner}/{blog}/media/`, a prefix that no public endpoint serves, and reach the
//! browser only through `GET /api/v1/media/private/{key}` after the visibility check of the space.
//! When the visibility of a space changes, [`relocate`] moves its media between the two areas and
//! rewrites the URLs in the contents of the space.

use crate::variants;
use axum::{
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use noct_core::{
    ApiError, AppState, RouteCtx, can_view_blog, load_blog_by_id,
    media_access::{self, area_for},
};
use std::sync::LazyLock;
use uuid::Uuid;

/// Browser cache of a private image: private (never shared caches) and short, so that a revoked
/// membership stops working within minutes.
const CACHE_CONTROL: &str = "private, max-age=300";
/// Media rows moved per run: the scheduled run picks up the rest.
const RELOCATE_BATCH: i64 = 200;

/// Name of an original (`{uuid}.{ext}`, `{uuid}-{W}x{H}.{ext}`) or of a WebP variant (`{uuid}-{W}x{H}-{w}.webp`).
static FILE_RE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}(-[0-9]{1,5}x[0-9]{1,5}(-[0-9]{1,5}\.webp|\.(png|jpg|webp))|\.(png|jpg|webp|gif))$",
    )
    .expect("regex valida")
});

fn valid_site(site: &str) -> bool {
    !site.is_empty() && site.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn content_type_of(file: &str) -> &'static str {
    match file.rsplit_once('.').map(|(_, e)| e) {
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("gif") => "image/gif",
        _ => "image/webp",
    }
}

fn not_found() -> ApiError {
    ApiError::not_found(noct_core::tr!("media.not_found"))
}

/// Who reads: the session user (Bearer) or the user of the media cookie.
async fn reader(ctx: &RouteCtx) -> Result<Option<Uuid>, ApiError> {
    if let Some(a) = &ctx.actor {
        return Ok(Some(a.user_id));
    }
    Ok(media_access::cookie_user(&ctx.state, &ctx.headers).await?)
}

pub async fn get_private_media(ctx: RouteCtx) -> Result<Response, ApiError> {
    let part = |k: &str| ctx.path.get(k).map(String::as_str).unwrap_or_default();
    let (site, file) = (part("site"), part("file"));
    let (Ok(owner), Ok(blog_id)) = (Uuid::parse_str(part("owner")), Uuid::parse_str(part("blog"))) else {
        return Err(not_found());
    };
    if !valid_site(site) || !FILE_RE.is_match(file) {
        return Err(not_found());
    }
    let st = &ctx.state;
    let user = reader(&ctx).await?;
    let blog = load_blog_by_id(st, blog_id).await?.ok_or_else(not_found)?;
    if !can_view_blog(st, user, &blog).await? {
        // without an identity the client can still sign in; with one the file does not exist for it
        return Err(match user {
            None => ApiError::unauthorized(noct_core::tr!("media.not_authenticated")),
            Some(_) => not_found(),
        });
    }
    let key = format!("{site}/privdata/{owner}/{blog_id}/media/{file}");
    let object = st
        .services
        .storage
        .get(&st.config.storage.bucket_content, &key)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(not_found)?;
    let mut res = (StatusCode::OK, object.data).into_response();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type_of(file)));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(CACHE_CONTROL));
    h.insert(header::VARY, HeaderValue::from_static("Authorization, Cookie"));
    Ok(res)
}

/// Storage key and URL of a new content object for the space, in the area of its visibility.
pub fn placed(st: &AppState, visibility: &str, key_in_userdata: &str) -> (String, String) {
    let key = move_key(key_in_userdata, area_for(visibility));
    (key.clone(), url_for(st, &key))
}

/// URL of a content object: public storage URL for `userdata`, API URL for `privdata`.
pub fn url_for(st: &AppState, key: &str) -> String {
    if is_private_key(key) {
        media_access::private_url(&st.config.api_public_url, key)
    } else {
        st.services.storage.public_url(&st.config.storage.bucket_content, key)
    }
}

pub fn is_private_key(key: &str) -> bool {
    key.split('/').nth(1) == Some("privdata")
}

/// The same key in the other area (`{site}/{area}/...`).
fn move_key(key: &str, area: &str) -> String {
    let mut parts = key.splitn(3, '/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(site), Some("userdata" | "privdata"), Some(rest)) => format!("{site}/{area}/{rest}"),
        _ => key.to_string(),
    }
}

fn stem(s: &str) -> &str {
    let tail = s.rsplit('/').next().unwrap_or(s);
    match tail.rsplit_once('.') {
        Some((_, ext)) => &s[..s.len() - ext.len() - 1],
        None => s,
    }
}

/// Text columns of a space that may hold media URLs, rewritten by [`relocate`]. `$1` = old URL
/// stem, `$2` = new one, `$3` = space. Tables of modules never activated are skipped.
const REWRITES: &[(&str, &str)] = &[
    ("posts", "UPDATE posts SET content = replace(content, $1, $2) WHERE blog_id = $3 AND strpos(content, $1) > 0"),
    (
        "posts",
        "UPDATE posts SET cover_image_url = replace(cover_image_url, $1, $2)
         WHERE blog_id = $3 AND strpos(cover_image_url, $1) > 0",
    ),
    (
        "post_revisions",
        "UPDATE post_revisions r SET content = replace(r.content, $1, $2) FROM posts p
         WHERE p.id = r.post_id AND p.blog_id = $3 AND strpos(r.content, $1) > 0",
    ),
    (
        "post_media",
        "UPDATE post_media m SET url = replace(m.url, $1, $2) FROM posts p
         WHERE p.id = m.post_id AND p.blog_id = $3 AND strpos(m.url, $1) > 0",
    ),
    (
        "blogs",
        "UPDATE blogs SET cover_image_url = replace(cover_image_url, $1, $2),
                          description = replace(description, $1, $2), subtitle = replace(subtitle, $1, $2)
         WHERE id = $3 AND strpos(concat_ws(' ', cover_image_url, description, subtitle), $1) > 0",
    ),
    (
        "blog_configs",
        "UPDATE blog_configs SET config = replace(config::text, $1, $2)::jsonb
         WHERE blog_id = $3 AND strpos(config::text, $1) > 0",
    ),
    (
        "blog_pages",
        "UPDATE blog_pages SET content = replace(content, $1, $2) WHERE blog_id = $3 AND strpos(content, $1) > 0",
    ),
    (
        "sandbox_notes",
        "UPDATE sandbox_notes SET body = replace(body, $1, $2) WHERE blog_id = $3 AND strpos(body, $1) > 0",
    ),
    (
        "comments",
        "UPDATE comments c SET content = replace(c.content, $1, $2) FROM posts p
         WHERE p.id = c.post_id AND p.blog_id = $3 AND strpos(c.content, $1) > 0",
    ),
    (
        "newsletter_campaigns",
        "UPDATE newsletter_campaigns SET body_markdown = replace(body_markdown, $1, $2)
         WHERE blog_id = $3 AND strpos(body_markdown, $1) > 0",
    ),
    (
        "newsletter_blog_settings",
        "UPDATE newsletter_blog_settings SET banner_url = replace(banner_url, $1, $2)
         WHERE blog_id = $3 AND strpos(banner_url, $1) > 0",
    ),
];

#[derive(sqlx::FromRow)]
struct Misplaced {
    id: Uuid,
    blog_id: Uuid,
    object_key: String,
    url: String,
    visibility: String,
}

/// Moves to the area of their space's visibility the media that sit in the other one (all spaces
/// with `None`). Per file: copy of the original and its variants, then in one transaction the new
/// key and URL plus the rewrite of the URLs in the contents of the space, then deletion of the old
/// objects. Idempotent: a run interrupted halfway is completed by the next one. Returns the media moved.
pub async fn relocate(st: &AppState, blog: Option<Uuid>) -> Result<usize, ApiError> {
    let rows: Vec<Misplaced> = sqlx::query_as(
        "SELECT m.id, m.blog_id, m.object_key, m.url, b.visibility::text AS visibility
         FROM media_files m JOIN blogs b ON b.id = m.blog_id
         WHERE m.object_key <> '' AND ($1::uuid IS NULL OR m.blog_id = $1)
           AND (b.visibility::text = 'public') = (split_part(m.object_key, '/', 2) = 'privdata')
           AND split_part(m.object_key, '/', 2) IN ('userdata', 'privdata')
         ORDER BY m.created_at LIMIT $2",
    )
    .bind(blog)
    .bind(RELOCATE_BATCH)
    .fetch_all(&st.db)
    .await?;
    let tables: Vec<String> =
        sqlx::query_scalar("SELECT t FROM unnest($1::text[]) AS t WHERE to_regclass(t) IS NOT NULL")
            .bind(REWRITES.iter().map(|(t, _)| *t).collect::<Vec<_>>())
            .fetch_all(&st.db)
            .await?;
    let storage = &st.services.storage;
    let bucket = &st.config.storage.bucket_content;
    let mut moved = 0;
    for m in rows {
        let new_key = move_key(&m.object_key, area_for(&m.visibility));
        let new_url = url_for(st, &new_key);
        let mut pairs = vec![(m.object_key.clone(), new_key.clone())];
        pairs.extend(variants::variant_keys(&m.object_key).into_iter().zip(variants::variant_keys(&new_key)));
        for (i, (from, to)) in pairs.iter().enumerate() {
            match storage.get(bucket, from).await.map_err(ApiError::internal)? {
                Some(obj) => {
                    let ct = obj.content_type.clone().unwrap_or_else(|| content_type_of(to).to_string());
                    storage.put(bucket, to, obj.data, &ct).await.map_err(ApiError::internal)?;
                }
                // an original missing from both areas: the row moves anyway (the file was lost before)
                None if i == 0 && storage.get(bucket, to).await.map_err(ApiError::internal)?.is_none() => {
                    tracing::warn!(media = %m.id, key = m.object_key, "media da spostare senza oggetto nello storage");
                }
                // already moved by an interrupted run, or a variant never produced
                None => {}
            }
        }
        let mut tx = st.db.begin().await?;
        sqlx::query("UPDATE media_files SET object_key = $2, url = $3 WHERE id = $1")
            .bind(m.id)
            .bind(&new_key)
            .bind(&new_url)
            .execute(&mut *tx)
            .await?;
        // the stems cover the original and its WebP variants (`{stem}-{w}.webp`)
        let (old_stem, new_stem) = (stem(&m.url), stem(&new_url));
        for (table, sql) in REWRITES {
            if tables.iter().any(|t| t == table) {
                sqlx::query(sql).bind(old_stem).bind(new_stem).bind(m.blog_id).execute(&mut *tx).await?;
            }
        }
        tx.commit().await?;
        for (from, _) in &pairs {
            if let Err(e) = storage.delete(bucket, from).await {
                tracing::warn!(error = %e, key = from, "oggetto spostato non rimosso dall'area precedente");
            }
        }
        moved += 1;
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_strict() {
        let id = "4f0c2b1e-1111-4222-8333-944455556666";
        for ok in
            [format!("{id}.png"), format!("{id}.gif"), format!("{id}-800x600.jpg"), format!("{id}-800x600-400.webp")]
        {
            assert!(FILE_RE.is_match(&ok), "{ok}");
        }
        for bad in [
            format!("{id}-800x600.gif"),
            format!("{id}.md"),
            format!("../{id}.png"),
            format!("{id}-800x600-400.png"),
            "x.png".to_string(),
        ] {
            assert!(!FILE_RE.is_match(&bad), "{bad}");
        }
        assert!(valid_site("notturni-2") && !valid_site("..") && !valid_site(""));
    }

    #[test]
    fn keys_move_between_areas() {
        let k = "s/userdata/o/b/media/f-10x10.png";
        assert_eq!(move_key(k, "privdata"), "s/privdata/o/b/media/f-10x10.png");
        assert_eq!(move_key(&move_key(k, "privdata"), "userdata"), k);
        assert_eq!(move_key("favicons/b/x.png", "privdata"), "favicons/b/x.png");
        assert!(is_private_key("s/privdata/o/b/media/f.png") && !is_private_key(k));
        assert_eq!(stem("http://h:1/a.b/s/userdata/f-10x10.png"), "http://h:1/a.b/s/userdata/f-10x10");
        assert_eq!(stem("/x/y"), "/x/y");
    }
}
