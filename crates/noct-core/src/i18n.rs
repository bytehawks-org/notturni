//! Request language for API messages.
//!
//! The locale primitives live in `noct-security` (the lowest crate, so its validators
//! can translate too) and are re-exported here. This module adds the axum middleware
//! and the [`tr!`](crate::tr) macro.
//!
//! Usage in a crate with user-facing messages:
//! 1. dependency `rust-i18n.workspace = true`;
//! 2. `rust_i18n::i18n!("locales", fallback = "it");` once in `src/lib.rs`;
//! 3. `locales/it.yml` and `locales/en.yml` with the same keys;
//! 4. `ApiError::bad_request(noct_core::tr!("blogs.slug_too_short", min = 3))`.

use axum::{
    extract::Request,
    http::{HeaderValue, header},
    middleware::Next,
    response::Response,
};

pub use noct_security::i18n::{DEFAULT_LOCALE, SUPPORTED, locale, parse_accept_language, scope};
/// Re-exported for the [`tr!`](crate::tr) macro.
pub use rust_i18n;

/// Axum middleware: reads `Accept-Language`, scopes the request locale for the whole
/// handler and marks the response `Vary: Accept-Language` (caches must not mix languages).
pub async fn middleware(req: Request, next: Next) -> Response {
    let loc = req
        .headers()
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .map_or(DEFAULT_LOCALE, parse_accept_language);
    let mut res = scope(loc, next.run(req)).await;
    res.headers_mut().append(header::VARY, HeaderValue::from_static("accept-language"));
    res
}

/// Message translated to the request language, as an owned `String`.
///
/// `tr!("key")` or `tr!("key", name = value, ...)`; placeholders are `%{name}` in the
/// catalog. The catalog is the one of the **calling** crate (its `i18n!` call).
#[macro_export]
macro_rules! tr {
    ($key:literal $(, $name:ident = $val:expr)* $(,)?) => {
        $crate::i18n::rust_i18n::t!($key, locale = $crate::i18n::locale() $(, $name = $val)*).into_owned()
    };
}

// ---- default messages used by the generated validation (see `noct-codegen`) ----------

/// Generated code calls these so that module crates need no catalog for the defaults.
pub fn resource_not_found() -> String {
    crate::tr!("core.resource_not_found")
}
pub fn field_required(field: &str) -> String {
    crate::tr!("core.field_required", field = field)
}
pub fn field_length(field: &str, min: Option<i64>, max: Option<i64>) -> String {
    match (min, max) {
        (Some(a), Some(b)) => crate::tr!("core.field_length_between", field = field, min = a, max = b),
        (Some(a), None) => crate::tr!("core.field_length_min", field = field, min = a),
        (None, b) => crate::tr!("core.field_length_max", field = field, max = b.unwrap_or_default()),
    }
}
pub fn field_format(field: &str) -> String {
    crate::tr!("core.field_format", field = field)
}
pub fn field_items(field: &str) -> String {
    crate::tr!("core.field_items", field = field)
}
pub fn field_range(field: &str) -> String {
    crate::tr!("core.field_range", field = field)
}
pub fn field_enum(field: &str, values: &str) -> String {
    crate::tr!("core.field_enum", field = field, values = values)
}

#[cfg(test)]
mod tests {
    use axum::{Router, body::Body, routing::get};
    use tower::ServiceExt;

    async fn hello() -> String {
        crate::tr!("core.not_authenticated")
    }

    async fn call(accept: Option<&str>) -> (String, Option<String>) {
        let app = Router::new().route("/", get(hello)).layer(axum::middleware::from_fn(super::middleware));
        let mut req = axum::http::Request::builder().uri("/");
        if let Some(a) = accept {
            req = req.header("accept-language", a);
        }
        let res = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let vary = res.headers().get("vary").map(|v| v.to_str().unwrap().to_string());
        let bytes = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
        (String::from_utf8(bytes.to_vec()).unwrap(), vary)
    }

    #[tokio::test]
    async fn middleware_scopes_locale_and_sets_vary() {
        let (en, vary) = call(Some("en-US,en;q=0.9")).await;
        assert_eq!(en, "Not authenticated");
        assert_eq!(vary.as_deref(), Some("accept-language"));
        assert_eq!(call(None).await.0, "Autenticazione richiesta.");
        assert_eq!(call(Some("fr")).await.0, "Autenticazione richiesta.");
    }
}
