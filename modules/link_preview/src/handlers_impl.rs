//! `GET /link-preview?url=`: warm cache (Redis) → persistent table → live fetch.

use crate::{LinkPreview, fetch};
use noct_core::Timestamp;
use noct_core::{ApiError, RouteCtx};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Duration as StdDuration;
use time::Duration;

const HOT_TTL: StdDuration = StdDuration::from_secs(6 * 3600);
/// A preview with real data stays valid for one week; a failure much less, so as not to
/// stay stuck on a host that is temporarily down, nor hammer it on every request.
const STALE_AFTER_OK: Duration = Duration::days(7);
const STALE_AFTER_EMPTY: Duration = Duration::hours(6);

/// (title, description, image, fetch_ok, updated_at)
type CachedRow = (Option<String>, Option<String>, Option<String>, bool, Timestamp);

fn url_hash(url: &str) -> String {
    hex::encode(Sha256::digest(url.trim().as_bytes()))
}

fn preview_json(p: &fetch::Preview) -> serde_json::Value {
    json!({"url": p.url, "title": p.title, "description": p.description, "image": p.image})
}

pub async fn get_link_preview(ctx: RouteCtx) -> Result<LinkPreview, ApiError> {
    let raw = ctx
        .query
        .get("url")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::unprocessable(noct_core::tr!("link_preview.url_required")))?;
    let allow_private = ctx.config_bool("allow_private_hosts").unwrap_or(false);
    let url = fetch::parse_url(raw).map_err(ApiError::bad_request)?;
    if fetch::resolve_public(&url, allow_private).await.is_none() {
        return Err(ApiError::bad_request(noct_core::tr!("link_preview.url_unreachable")));
    }

    let st = &ctx.state;
    let hash = url_hash(raw);
    let cache_key = format!("link-preview:{hash}");
    // The warm cache is an optimization: if it does not respond, continue without it
    let hot = st.services.cache.get(&cache_key).await.ok().flatten();
    if let Some(v) = hot.and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok()) {
        let field = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
        return Ok(LinkPreview {
            url: raw.to_string(),
            title: field("title"),
            description: field("description"),
            image: field("image"),
        });
    }

    let row: Option<CachedRow> = sqlx::query_as(
        "SELECT title, description, image, fetch_ok, updated_at FROM link_preview_cache WHERE url_hash = $1",
    )
    .bind(&hash)
    .fetch_optional(&st.db)
    .await?;
    if let Some((title, description, image, ok, updated_at)) = row {
        let fresh = Timestamp::now() - updated_at < if ok { STALE_AFTER_OK } else { STALE_AFTER_EMPTY };
        if fresh {
            let preview = LinkPreview { url: raw.to_string(), title, description, image };
            warm(&ctx, &cache_key, &preview).await;
            return Ok(preview);
        }
    }

    let live = fetch::fetch(raw, allow_private).await;
    sqlx::query(
        "INSERT INTO link_preview_cache (url_hash, url, title, description, image, fetch_ok)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (url_hash) DO UPDATE SET title = EXCLUDED.title, description = EXCLUDED.description,
           image = EXCLUDED.image, fetch_ok = EXCLUDED.fetch_ok, updated_at = now()",
    )
    .bind(&hash)
    .bind(raw)
    .bind(&live.title)
    .bind(&live.description)
    .bind(&live.image)
    .bind(!live.is_empty())
    .execute(&st.db)
    .await?;
    let preview = LinkPreview { url: live.url, title: live.title, description: live.description, image: live.image };
    warm(&ctx, &cache_key, &preview).await;
    Ok(preview)
}

async fn warm(ctx: &RouteCtx, key: &str, preview: &LinkPreview) {
    let value = preview_json(&fetch::Preview {
        url: preview.url.clone(),
        title: preview.title.clone(),
        description: preview.description.clone(),
        image: preview.image.clone(),
    })
    .to_string();
    if let Err(e) = ctx.state.services.cache.set(key, &value, Some(HOT_TTL)).await {
        tracing::warn!("cache calda dell'anteprima link non disponibile: {e}");
    }
}
