//! Media of non-public spaces: the `<img>` requests of the browser carry no `Authorization`
//! header (the access token lives in memory), so the session also sets an HttpOnly cookie,
//! valid only on the private media path, with a short signed token that names the user.
//!
//! The objects live under `{site}/privdata/...`, a prefix that no public endpoint serves
//! (the `s3-public` proxy and the local `/storage` route expose `userdata/.../media/` only):
//! the bytes reach the browser only through `GET /api/v1/media/private/...`, after the same
//! visibility check as the space (`can_view_blog`).

use crate::{AppState, Timestamp};
use axum::http::{HeaderMap, header};
use noct_security::{cookie::read_cookie, jwt};
use uuid::Uuid;

/// Cookie with the media token.
pub const MEDIA_COOKIE: &str = "noct_media_token";
/// API path of the private media: the cookie travels only there.
pub const MEDIA_PRIVATE_PATH: &str = "/api/v1/media/private";
/// Token validity: renewed at every login/refresh of the session.
pub const MEDIA_TOKEN_TTL_SECS: i64 = 12 * 3600;
const TOKEN_TYPE: &str = "media";

/// Storage area of the media of a space: `userdata` (public) or `privdata` (any other visibility).
pub fn area_for(visibility: &str) -> &'static str {
    if visibility == "public" { "userdata" } else { "privdata" }
}

/// Canonical URL of a private media object: the API path followed by the whole object key, so that
/// the key stays a suffix of the URL (the usage search and the image metadata match on it).
/// `api_base` is the public origin of the API (`NOCT_API_PUBLIC_URL`, empty = same origin as the site).
pub fn private_url(api_base: &str, key: &str) -> String {
    format!("{}{MEDIA_PRIVATE_PATH}/{key}", api_base.trim_end_matches('/'))
}

/// Storage key of a private media file.
pub fn private_key(site_slug: &str, owner: Uuid, blog: Uuid, file: &str) -> String {
    format!("{site_slug}/privdata/{owner}/{blog}/media/{file}")
}

/// Token for the media cookie.
pub fn issue_media_token(secret: &[u8], user: Uuid, now: i64) -> String {
    jwt::encode_with(secret, TOKEN_TYPE, user, now, MEDIA_TOKEN_TTL_SECS, serde_json::Map::new())
}

/// User of a valid media cookie. The token is refused when the account is inactive or when the
/// credentials changed after its issue (password reset, closed sessions).
pub async fn cookie_user(st: &AppState, headers: &HeaderMap) -> Result<Option<Uuid>, sqlx::Error> {
    let token = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|h| read_cookie(h, MEDIA_COOKIE))
        .filter(|t| !t.is_empty());
    let Some(token) = token else { return Ok(None) };
    let Ok(claims) = jwt::decode(st.config.jwt_secret.as_bytes(), token, TOKEN_TYPE, Timestamp::now().unix()) else {
        return Ok(None);
    };
    let row: Option<Option<Timestamp>> =
        sqlx::query_scalar("SELECT credentials_changed_at FROM users WHERE id = $1 AND is_active")
            .bind(claims.sub)
            .fetch_optional(&st.db)
            .await?;
    Ok(match row {
        Some(changed) if changed.is_none_or(|t| t.unix() <= claims.iat) => Some(claims.sub),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_and_keys_mirror_each_other() {
        let (o, b) = (Uuid::new_v4(), Uuid::new_v4());
        let key = private_key("s", o, b, "x.png");
        assert_eq!(key, format!("s/privdata/{o}/{b}/media/x.png"));
        assert_eq!(
            private_url("https://example.com/", &key),
            format!("https://example.com/api/v1/media/private/{key}")
        );
        assert_eq!(private_url("", &key), format!("/api/v1/media/private/{key}"));
        assert_eq!(area_for("public"), "userdata");
        assert_eq!(area_for("members"), "privdata");
        assert_eq!(area_for("private"), "privdata");
    }

    #[test]
    fn token_names_the_user_and_type() {
        let u = Uuid::new_v4();
        let t = issue_media_token(b"secret", u, 1000);
        let c = jwt::decode(b"secret", &t, TOKEN_TYPE, 1001).unwrap();
        assert_eq!(c.sub, u);
        assert!(jwt::decode(b"secret", &t, "access", 1001).is_err());
        assert!(jwt::decode(b"secret", &t, TOKEN_TYPE, 1000 + MEDIA_TOKEN_TTL_SECS + 1).is_err());
    }
}
