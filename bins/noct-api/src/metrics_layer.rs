//! HTTP request metrics, request ids, the request trace span and the database pool sampler.
//!
//! Labels never carry the raw path, client IP, user or blog: `route` is the axum route template
//! (`MatchedPath`) or the fixed value `unmatched`, and `method` is restricted to a fixed set.

use axum::{
    extract::{MatchedPath, Request},
    http::{HeaderMap, HeaderValue, Method},
    middleware::Next,
    response::Response,
};
use metrics::{counter, gauge, histogram};
use sqlx::PgPool;
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use tracing::Instrument;
use uuid::Uuid;

/// Header that carries the request id, in requests and responses.
pub const REQUEST_ID_HEADER: &str = "x-request-id";
/// Longest incoming request id accepted as is. Longer or odd values are replaced.
const MAX_REQUEST_ID_LEN: usize = 64;
/// Route label of a request that matches no route.
pub const UNMATCHED: &str = "unmatched";
/// How often the pool sampler refreshes its gauges.
const POOL_SAMPLE_EVERY: Duration = Duration::from_secs(15);
/// Time limit of the `SELECT 1` probe run by the sampler.
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// Maximum connections of the API database pool (see `bootstrap`).
pub const DB_POOL_MAX: u32 = 10;

/// Route template of the request, written by [`record_route`] once routing has run.
#[derive(Clone, Default)]
struct RouteSlot(Arc<OnceLock<String>>);

/// Counts one request in flight while alive. The drop also runs when the client disconnects.
struct InFlight;

impl InFlight {
    fn enter() -> Self {
        gauge!("noct_http_in_flight").increment(1.0);
        Self
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        gauge!("noct_http_in_flight").decrement(1.0);
    }
}

/// Outer middleware: request id, trace span, in-flight gauge, request count and latency.
/// The monitoring routes are not counted (they are scraped and would dominate the series).
pub async fn track(mut req: Request, next: Next) -> Response {
    let counted = !is_monitor_path(req.uri().path());
    let id = request_id(req.headers());
    let method = method_label(req.method());
    let slot = RouteSlot::default();
    req.extensions_mut().insert(slot.clone());

    let span = tracing::info_span!(
        "http_request",
        http_method = method,
        request_id = %id,
        http_route = tracing::field::Empty,
        http_status = tracing::field::Empty,
    );
    let started = Instant::now();
    let mut res = {
        let _in_flight = counted.then(InFlight::enter);
        next.run(req).instrument(span.clone()).await
    };
    let route = slot.0.get().map(String::as_str).unwrap_or(UNMATCHED);
    let status = res.status().as_u16();
    span.record("http_route", route);
    span.record("http_status", status);

    if counted {
        let class = status_class(status);
        let elapsed = started.elapsed().as_secs_f64();
        counter!("noct_http_requests_total", "method" => method, "route" => route.to_owned(), "status_class" => class)
            .increment(1);
        histogram!("noct_http_request_duration_seconds", "method" => method, "route" => route.to_owned())
            .record(elapsed);
    }
    if let Ok(value) = HeaderValue::from_str(&id) {
        res.headers_mut().insert(REQUEST_ID_HEADER, value);
    }
    res
}

/// Inner middleware on every matched route: stores the route template for [`track`].
/// `MatchedPath` is set by the router before route layers run.
pub async fn record_route(req: Request, next: Next) -> Response {
    if let (Some(slot), Some(matched)) = (req.extensions().get::<RouteSlot>(), req.extensions().get::<MatchedPath>()) {
        let _ = slot.0.set(matched.as_str().to_owned());
    }
    next.run(req).await
}

/// `/api/v1/monitor` and everything below it.
fn is_monitor_path(path: &str) -> bool {
    path.strip_prefix("/api/v1/monitor").is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The incoming `x-request-id` if it is a short UUID-like token (ASCII letters, digits and `-`),
/// otherwise a new UUID v4.
fn request_id(headers: &HeaderMap) -> String {
    headers
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|s| {
            (1..=MAX_REQUEST_ID_LEN).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string())
}

/// Standard methods keep their name; anything else is `OTHER`, so clients cannot grow the label set.
fn method_label(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::HEAD => "HEAD",
        Method::OPTIONS => "OPTIONS",
        Method::CONNECT => "CONNECT",
        Method::TRACE => "TRACE",
        _ => "OTHER",
    }
}

fn status_class(status: u16) -> &'static str {
    match status / 100 {
        1 => "1xx",
        2 => "2xx",
        3 => "3xx",
        4 => "4xx",
        5 => "5xx",
        _ => "other",
    }
}

/// Sets `noct_build_info{version,mode}` to 1. `mode` is `solo` or `platform`.
pub fn set_build_info(mode: &'static str) {
    gauge!("noct_build_info", "version" => env!("CARGO_PKG_VERSION"), "mode" => mode).set(1.0);
}

/// Background sampler: pool connections (`idle`, `used`, `max`) and the duration of a `SELECT 1`.
/// A failed probe keeps the last successful duration and logs at debug level.
pub fn start_pool_sampler(pool: PgPool) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(POOL_SAMPLE_EVERY);
        loop {
            tick.tick().await;
            sample_pool(&pool).await;
        }
    });
}

async fn sample_pool(pool: &PgPool) {
    let size = pool.size() as f64;
    let idle = pool.num_idle() as f64;
    gauge!("noct_db_pool_connections", "state" => "idle").set(idle);
    gauge!("noct_db_pool_connections", "state" => "used").set((size - idle).max(0.0));
    gauge!("noct_db_pool_connections", "state" => "max").set(f64::from(DB_POOL_MAX));

    let start = Instant::now();
    match tokio::time::timeout(PROBE_TIMEOUT, sqlx::query("SELECT 1").execute(pool)).await {
        Ok(Ok(_)) => gauge!("noct_db_query_probe_seconds").set(start.elapsed().as_secs_f64()),
        Ok(Err(e)) => tracing::debug!(error = %e, "metrics: database probe failed"),
        Err(_) => tracing::debug!("metrics: database probe timed out"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, middleware, routing::get};
    use tower::ServiceExt;

    /// Router with the same layer order as `app()`: route layer inside, tracking outside.
    fn router() -> Router {
        // the recorder must exist before the first request, or the counters are dropped
        noct_telemetry::install_recorder();
        Router::new()
            .route("/items/{id}", get(|| async { "ok" }))
            .route("/boom", get(|| async { axum::http::StatusCode::INTERNAL_SERVER_ERROR }))
            .route("/api/v1/monitor/status", get(|| async { "m" }))
            .route_layer(middleware::from_fn(record_route))
            .layer(middleware::from_fn(track))
    }

    async fn call(app: &Router, req: axum::http::Request<Body>) -> Response {
        app.clone().oneshot(req).await.unwrap()
    }

    fn scrape() -> String {
        noct_telemetry::install_recorder();
        noct_telemetry::render()
    }

    #[test]
    fn method_and_status_labels_are_bounded() {
        assert_eq!(method_label(&Method::from_bytes(b"BREW").unwrap()), "OTHER");
        assert_eq!(method_label(&Method::GET), "GET");
        assert_eq!(status_class(204), "2xx");
        assert_eq!(status_class(503), "5xx");
    }

    #[test]
    fn request_id_accepts_only_short_tokens() {
        let mut h = HeaderMap::new();
        h.insert(REQUEST_ID_HEADER, HeaderValue::from_static("abc-123-DEF"));
        assert_eq!(request_id(&h), "abc-123-DEF");
        h.insert(REQUEST_ID_HEADER, HeaderValue::from_static("has space"));
        assert!(Uuid::parse_str(&request_id(&h)).is_ok());
        h.insert(REQUEST_ID_HEADER, HeaderValue::from_str(&"a".repeat(65)).unwrap());
        assert!(Uuid::parse_str(&request_id(&h)).is_ok());
    }

    #[test]
    fn monitor_prefix_match_is_exact_segment() {
        assert!(is_monitor_path("/api/v1/monitor"));
        assert!(is_monitor_path("/api/v1/monitor/metrics"));
        assert!(!is_monitor_path("/api/v1/monitorx"));
    }

    #[tokio::test]
    async fn route_label_is_the_template_and_unmatched_is_fixed() {
        let app = router();
        let ok = call(&app, axum::http::Request::get("/items/secret-42?q=1").body(Body::empty()).unwrap()).await;
        assert_eq!(ok.status(), 200);
        let missing = call(&app, axum::http::Request::get("/nope/user-77").body(Body::empty()).unwrap()).await;
        assert_eq!(missing.status(), 404);

        let text = scrape();
        assert!(text.contains(r#"route="/items/{id}""#), "{text}");
        assert!(!text.contains("secret-42"), "raw path leaked into labels");
        assert!(!text.contains("user-77"), "raw path leaked into labels");
        assert!(text.contains(r#"route="unmatched""#), "{text}");
    }

    #[tokio::test]
    async fn status_class_and_monitor_exclusion() {
        let app = router();
        let _ = call(&app, axum::http::Request::get("/boom").body(Body::empty()).unwrap()).await;
        let _ = call(&app, axum::http::Request::get("/api/v1/monitor/status").body(Body::empty()).unwrap()).await;
        let text = scrape();
        assert!(text.contains(r#"route="/boom",status_class="5xx""#), "{text}");
        assert!(!text.contains(r#"route="/api/v1/monitor/status""#), "monitor route must not be counted");
    }

    #[tokio::test]
    async fn request_id_round_trip() {
        let app = router();
        let req =
            axum::http::Request::get("/items/1").header(REQUEST_ID_HEADER, "req-0001").body(Body::empty()).unwrap();
        let res = call(&app, req).await;
        assert_eq!(res.headers().get(REQUEST_ID_HEADER).unwrap(), "req-0001");

        let res = call(&app, axum::http::Request::get("/items/1").body(Body::empty()).unwrap()).await;
        let generated = res.headers().get(REQUEST_ID_HEADER).unwrap().to_str().unwrap().to_owned();
        assert!(Uuid::parse_str(&generated).is_ok());
    }
}
