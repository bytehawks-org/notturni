//! Shared parts of the handlers: session cookie, CSRF, hashing outside the async thread,
//! session response.

use crate::AuthSettings;
use axum::{
    http::{HeaderMap, HeaderValue, header},
    response::Response,
};
use noct_core::ApiError;
use noct_core::media_access::{MEDIA_COOKIE, MEDIA_PRIVATE_PATH, MEDIA_TOKEN_TTL_SECS};
use noct_security::{
    constant_time_eq,
    cookie::{Cookie, read_cookie},
    password,
    token::random_secret,
};

pub const REFRESH_COOKIE: &str = "noct_refresh_token";
/// The refresh cookie travels only to the authentication endpoints.
pub const REFRESH_COOKIE_PATH: &str = "/api/v1/auth";
pub const CSRF_COOKIE: &str = "noct_csrf_token";
pub const CSRF_HEADER: &str = "x-csrf-token";

pub fn msg_bad_credentials() -> String {
    noct_core::tr!("auth.bad_credentials")
}
pub fn msg_inactive() -> String {
    noct_core::tr!("auth.user_inactive")
}
pub fn msg_bad_code() -> String {
    noct_core::tr!("auth.code_invalid_or_expired")
}

/// Argon2 is CPU-bound (tens of ms): it runs outside the runtime thread, otherwise
/// a few concurrent login requests would block the whole API.
pub async fn hash_password(plain: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || password::hash_password(&plain))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)
}

pub async fn verify_password(plain: String, hashed: String) -> Result<bool, ApiError> {
    tokio::task::spawn_blocking(move || password::verify_password(&plain, &hashed)).await.map_err(ApiError::internal)
}

pub async fn verify_dummy(plain: String) -> Result<(), ApiError> {
    tokio::task::spawn_blocking(move || password::verify_dummy(&plain)).await.map_err(ApiError::internal)
}

fn refresh_cookie<'a>(s: &'a AuthSettings, value: &'a str, max_age: i64) -> Cookie<'a> {
    Cookie {
        name: REFRESH_COOKIE,
        value,
        path: REFRESH_COOKIE_PATH,
        domain: s.cookie_domain.as_deref(),
        max_age_secs: max_age,
        http_only: true,
        secure: s.cookie_secure,
        same_site: s.same_site,
    }
}

/// Readable by JavaScript (needed for double-submit) and valid on the whole site.
fn csrf_cookie<'a>(s: &'a AuthSettings, value: &'a str, max_age: i64) -> Cookie<'a> {
    Cookie {
        name: CSRF_COOKIE,
        value,
        path: "/",
        domain: s.cookie_domain.as_deref(),
        max_age_secs: max_age,
        http_only: false,
        secure: s.cookie_secure,
        same_site: s.same_site,
    }
}

/// Media of non-public spaces (see [`noct_core::media_access`]): HttpOnly, only on their path.
fn media_cookie<'a>(s: &'a AuthSettings, value: &'a str, max_age: i64) -> Cookie<'a> {
    Cookie {
        name: MEDIA_COOKIE,
        value,
        path: MEDIA_PRIVATE_PATH,
        domain: s.cookie_domain.as_deref(),
        max_age_secs: max_age,
        http_only: true,
        secure: s.cookie_secure,
        same_site: s.same_site,
    }
}

fn append(res: &mut Response, header_value: String) -> Result<(), ApiError> {
    let v = HeaderValue::from_str(&header_value).map_err(ApiError::internal)?;
    res.headers_mut().append(header::SET_COOKIE, v);
    Ok(())
}

/// Sets the refresh, CSRF and media cookies on the response.
pub fn set_session_cookies(
    res: &mut Response,
    s: &AuthSettings,
    refresh_token: &str,
    media_token: &str,
) -> Result<(), ApiError> {
    let csrf = random_secret(32);
    append(res, refresh_cookie(s, refresh_token, s.refresh_ttl_secs()).to_header().map_err(ApiError::internal)?)?;
    append(res, csrf_cookie(s, &csrf, s.refresh_ttl_secs()).to_header().map_err(ApiError::internal)?)?;
    let media_ttl = MEDIA_TOKEN_TTL_SECS.min(s.refresh_ttl_secs());
    append(res, media_cookie(s, media_token, media_ttl).to_header().map_err(ApiError::internal)?)
}

pub fn clear_session_cookies(res: &mut Response, s: &AuthSettings) -> Result<(), ApiError> {
    append(res, media_cookie(s, "", 0).to_clearing_header().map_err(ApiError::internal)?)?;
    append(res, refresh_cookie(s, "", 0).to_clearing_header().map_err(ApiError::internal)?)?;
    append(res, csrf_cookie(s, "", 0).to_clearing_header().map_err(ApiError::internal)?)
}

/// Refresh cookie only: after a failed refresh the CSRF token has no confidentiality value and
/// keeping it avoids breaking a legitimate concurrent request.
pub fn clear_refresh_cookie(res: &mut Response, s: &AuthSettings) -> Result<(), ApiError> {
    append(res, media_cookie(s, "", 0).to_clearing_header().map_err(ApiError::internal)?)?;
    append(res, refresh_cookie(s, "", 0).to_clearing_header().map_err(ApiError::internal)?)
}

/// Double-submit: the cookie and the header must match. Required only on the endpoints
/// authenticated by cookie (refresh, logout): the other writes use `Authorization`,
/// which a foreign origin cannot set.
pub fn verify_csrf(headers: &HeaderMap) -> Result<(), ApiError> {
    let cookie = cookie_value(headers, CSRF_COOKIE);
    let header = headers.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
    match (cookie, header) {
        (Some(c), Some(h)) if !c.is_empty() && constant_time_eq(c, h) => Ok(()),
        _ => Err(ApiError::forbidden(noct_core::tr!("auth.csrf_invalid"))),
    }
}

pub fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(header::COOKIE).and_then(|v| v.to_str().ok()).and_then(|h| read_cookie(h, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(cookie: Option<&str>, csrf: Option<&str>) -> HeaderMap {
        let mut h = HeaderMap::new();
        if let Some(c) = cookie {
            h.insert(header::COOKIE, c.parse().unwrap());
        }
        if let Some(c) = csrf {
            h.insert(CSRF_HEADER, c.parse().unwrap());
        }
        h
    }

    #[test]
    fn csrf_requires_matching_cookie_and_header() {
        assert!(verify_csrf(&headers(Some("noct_csrf_token=abc"), Some("abc"))).is_ok());
        assert!(verify_csrf(&headers(Some("x=1; noct_csrf_token=abc"), Some("abc"))).is_ok());
        assert!(verify_csrf(&headers(Some("noct_csrf_token=abc"), Some("abd"))).is_err());
        assert!(verify_csrf(&headers(Some("noct_csrf_token=abc"), None)).is_err());
        assert!(verify_csrf(&headers(None, Some("abc"))).is_err());
        assert!(verify_csrf(&headers(Some("noct_csrf_token="), Some(""))).is_err(), "vuoti non valgono");
        assert!(verify_csrf(&headers(None, None)).is_err());
    }
}
