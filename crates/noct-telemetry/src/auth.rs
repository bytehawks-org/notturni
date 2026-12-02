//! Access control for monitoring endpoints (`/api/v1/monitor/*` and the worker metrics listener).
//!
//! The check is a plain function over headers and a peer address ([`MonitorAuth::check`]), plus an
//! axum middleware wrapper ([`require`]). It does not use the database-backed `Policy`, so it works
//! while the database is down. Order of checks:
//!
//! 1. no token configured -> 404 (the endpoint does not exist);
//! 2. client (IPv4 address or IPv6 /64) or everybody (global failure cap) locked out -> 429;
//! 3. missing or wrong `Authorization: Bearer` token -> 401 (constant-time compare);
//! 4. client address outside `NOCT_MONITORING_ALLOWED_CIDRS` (when set) -> 403.
//!
//! Every failure of step 3 or 4 counts toward the rate limits and `noct_monitor_auth_failures_total{reason}`
//! and is logged at warn level; the token is never logged, the client address only on the first failure
//! of a window.

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use noct_core::{Cidr, PEER_IP_HEADER, RateLimiter, TelemetryConfig, cache::Cache, client_ip};
use std::{net::IpAddr, sync::Arc, time::Duration};
use subtle::ConstantTimeEq;

/// Failures allowed per client address and window before the client is locked out.
const MAX_FAILURES: u32 = 10;
const WINDOW: Duration = Duration::from_secs(60);
/// Failures allowed across all clients per window before everybody is refused for the rest of it.
const MAX_GLOBAL_FAILURES: u32 = 300;
const GLOBAL_FAIL: &str = "monitor:fail:all";
const GLOBAL_LOCK: &str = "monitor:lock:all";

/// Why a request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denied {
    /// No token configured: the endpoint is off.
    NotFound,
    /// Missing or wrong token.
    Unauthorized,
    /// Client address outside the allowlist.
    Forbidden,
    /// Too many failures; retry after this many seconds.
    TooManyRequests(u64),
}

impl IntoResponse for Denied {
    fn into_response(self) -> Response {
        let (status, retry) = match self {
            Denied::NotFound => (StatusCode::NOT_FOUND, None),
            Denied::Unauthorized => (StatusCode::UNAUTHORIZED, None),
            Denied::Forbidden => (StatusCode::FORBIDDEN, None),
            Denied::TooManyRequests(s) => (StatusCode::TOO_MANY_REQUESTS, Some(s)),
        };
        let mut res = status.into_response();
        if status == StatusCode::UNAUTHORIZED {
            res.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        if let Some(v) = retry.and_then(|s| HeaderValue::from_str(&s.to_string()).ok()) {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        res
    }
}

/// Token, network allowlist and failure throttle for a monitoring endpoint.
#[derive(Clone)]
pub struct MonitorAuth {
    token: Option<Vec<u8>>,
    cidrs: Vec<Cidr>,
    trusted_proxies: usize,
    throttle: Option<(RateLimiter, Arc<dyn Cache>)>,
}

impl std::fmt::Debug for MonitorAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MonitorAuth")
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .field("cidrs", &self.cidrs)
            .field("trusted_proxies", &self.trusted_proxies)
            .finish()
    }
}

impl MonitorAuth {
    /// `cache` backs the failure throttle (shared between replicas with Redis); `None` = no throttle.
    /// `trusted_proxies` is the number of reverse proxies in front (see `client_ip`).
    pub fn new(cfg: &TelemetryConfig, trusted_proxies: usize, cache: Option<Arc<dyn Cache>>) -> Self {
        Self {
            token: cfg.monitoring_token.as_ref().map(|t| t.as_bytes().to_vec()),
            cidrs: cfg.monitoring_allowed_cidrs.clone(),
            trusted_proxies,
            throttle: cache.map(|c| (RateLimiter::new(c.clone()), c)),
        }
    }

    /// True when a token is configured (the endpoint is on).
    pub fn enabled(&self) -> bool {
        self.token.is_some()
    }

    /// Checks one request. `peer` is the TCP peer address when known; with trusted proxies the
    /// client address comes from `X-Forwarded-For` instead. A client-supplied internal peer header
    /// is ignored unless `peer` is `None` and the caller (the API) has already overwritten it.
    pub async fn check(&self, headers: &HeaderMap, peer: Option<IpAddr>) -> Result<(), Denied> {
        let Some(token) = &self.token else { return Err(Denied::NotFound) };
        let ip = self.client(headers, peer);
        let key = ip.map(throttle_key).unwrap_or_else(|| "unknown".into());
        if let Some((_, cache)) = &self.throttle {
            // the global lock comes first: it refuses everybody, even with the right token
            for k in [GLOBAL_LOCK.to_string(), lock_key(&key)] {
                if let Ok(Some(_)) = cache.get(&k).await {
                    record_failure("throttled");
                    return Err(Denied::TooManyRequests(WINDOW.as_secs()));
                }
            }
        }
        let (failure, reason) = match bearer_state(headers, token) {
            Bearer::Missing => (Denied::Unauthorized, "missing"),
            Bearer::Wrong => (Denied::Unauthorized, "wrong"),
            Bearer::Valid
                if !self.cidrs.is_empty() && !ip.is_some_and(|i| self.cidrs.iter().any(|c| c.contains(i))) =>
            {
                (Denied::Forbidden, "forbidden_ip")
            }
            Bearer::Valid => return Ok(()),
        };
        record_failure(reason);
        let Some((limiter, cache)) = &self.throttle else {
            tracing::warn!(reason, "monitor auth failure");
            return Err(failure);
        };
        // The first failure of a window is the only one that logs the client address (personal data).
        let first = matches!(cache.incr_window(&format!("monitor:seen:{key}"), WINDOW).await, Ok(h) if h.count == 1);
        if first {
            tracing::warn!(reason, client = %ip.map(|i| i.to_string()).unwrap_or_else(|| "unknown".into()), "monitor auth failure");
        } else {
            tracing::warn!(reason, "monitor auth failure");
        }
        // Global cap: a distributed guesser (many /64 prefixes or IPv4 addresses) is stopped for everyone.
        // Trade-off: while the cap is hit, legitimate scrapers get 429 too, even with the right token.
        if let Err(retry) = limiter.check(GLOBAL_FAIL, MAX_GLOBAL_FAILURES, WINDOW).await {
            let _ = cache.set(GLOBAL_LOCK, "1", Some(Duration::from_secs(retry.max(1)))).await;
            return Err(Denied::TooManyRequests(retry));
        }
        if let Err(retry) = limiter.check(&format!("monitor:fail:{key}"), MAX_FAILURES, WINDOW).await {
            // lock the client out so that even a correct token is refused until the window ends
            let _ = cache.set(&lock_key(&key), "1", Some(Duration::from_secs(retry.max(1)))).await;
            return Err(Denied::TooManyRequests(retry));
        }
        Err(failure)
    }

    fn client(&self, headers: &HeaderMap, peer: Option<IpAddr>) -> Option<IpAddr> {
        let mut h = headers.clone();
        // the internal header is trusted only when it is not client input: drop it unless we know the peer
        if let Some(v) = peer.and_then(|p| HeaderValue::from_str(&p.to_string()).ok()) {
            h.insert(PEER_IP_HEADER, v);
        }
        client_ip(&h, self.trusted_proxies).and_then(|s| s.parse().ok())
    }
}

fn lock_key(ip: &str) -> String {
    format!("monitor:lock:{ip}")
}

/// Throttle key of a client: the full address for IPv4, the /64 prefix for IPv6 (one subscriber
/// usually owns a whole /64, so rotating the low bits must not reset the counter).
fn throttle_key(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
    }
}

/// Counts one refused request. `reason` comes from a fixed set (missing, wrong, forbidden_ip, throttled).
fn record_failure(reason: &'static str) {
    metrics::counter!("noct_monitor_auth_failures_total", "reason" => reason).increment(1);
}

enum Bearer {
    Missing,
    Wrong,
    Valid,
}

/// Constant-time comparison of the bearer token (the length can leak, the content cannot).
fn bearer_state(headers: &HeaderMap, token: &[u8]) -> Bearer {
    let Some(value) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else { return Bearer::Missing };
    let Some((scheme, given)) = value.split_once(' ') else { return Bearer::Missing };
    if !scheme.eq_ignore_ascii_case("bearer") {
        return Bearer::Missing;
    }
    let given = given.trim().as_bytes();
    if given.len() == token.len() && bool::from(given.ct_eq(token)) { Bearer::Valid } else { Bearer::Wrong }
}

/// axum middleware: `router.layer(middleware::from_fn_with_state(auth, require))`.
/// The peer address comes from `ConnectInfo` when the server provides it; otherwise from the
/// internal peer header, which `noct-api` always overwrites before routing.
pub async fn require(State(auth): State<Arc<MonitorAuth>>, req: Request, next: Next) -> Response {
    let peer = req.extensions().get::<ConnectInfo<std::net::SocketAddr>>().map(|c| c.0.ip());
    match auth.check(req.headers(), peer).await {
        Ok(()) => next.run(req).await,
        Err(denied) => denied.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, middleware, routing::get};
    use noct_core::cache::MemoryCache;
    use tower::ServiceExt;

    fn cfg(token: Option<&str>, cidrs: &[&str]) -> TelemetryConfig {
        TelemetryConfig {
            monitoring_token: token.map(String::from),
            monitoring_allowed_cidrs: cidrs.iter().map(|c| Cidr::parse(c).unwrap()).collect(),
            ..Default::default()
        }
    }

    fn app(auth: MonitorAuth) -> Router {
        Router::new().route("/m", get(|| async { "ok" })).layer(middleware::from_fn_with_state(Arc::new(auth), require))
    }

    async fn call(app: &Router, bearer: Option<&str>, peer: Option<&str>) -> Response {
        let mut req = Request::builder().uri("/m");
        if let Some(b) = bearer {
            req = req.header(header::AUTHORIZATION, b);
        }
        if let Some(p) = peer {
            req = req.header(PEER_IP_HEADER, p);
        }
        app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap()
    }

    fn mem() -> Option<Arc<dyn Cache>> {
        Some(Arc::new(MemoryCache::default()))
    }

    #[tokio::test]
    async fn unset_token_is_404_even_with_a_header() {
        let a = app(MonitorAuth::new(&cfg(None, &[]), 0, mem()));
        assert_eq!(call(&a, None, None).await.status(), StatusCode::NOT_FOUND);
        assert_eq!(call(&a, Some("Bearer x"), None).await.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn token_is_checked() {
        let a = app(MonitorAuth::new(&cfg(Some("s3cret-token"), &[]), 0, mem()));
        assert_eq!(call(&a, None, None).await.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(call(&a, Some("Bearer wrong"), None).await.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(call(&a, Some("Basic s3cret-token"), None).await.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(call(&a, Some("s3cret-token"), None).await.status(), StatusCode::UNAUTHORIZED);
        let ok = call(&a, Some("Bearer s3cret-token"), None).await;
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(call(&a, Some("bearer s3cret-token"), None).await.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn cidr_allowlist() {
        let a = app(MonitorAuth::new(&cfg(Some("t"), &["192.168.1.0/24"]), 0, mem()));
        let inside = call(&a, Some("Bearer t"), Some("192.168.1.9")).await;
        assert_eq!(inside.status(), StatusCode::OK);
        let outside = call(&a, Some("Bearer t"), Some("10.0.0.1")).await;
        assert_eq!(outside.status(), StatusCode::FORBIDDEN);
        // an unknown peer cannot match an allowlist
        assert_eq!(call(&a, Some("Bearer t"), None).await.status(), StatusCode::FORBIDDEN);
        // a wrong token is 401 first, whatever the address
        assert_eq!(call(&a, Some("Bearer no"), Some("10.0.0.1")).await.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn forwarded_for_is_used_with_trusted_proxies() {
        let auth = MonitorAuth::new(&cfg(Some("t"), &["192.168.1.0/24"]), 1, mem());
        let mut h = HeaderMap::new();
        h.insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer t"));
        // the client forges the left value; the proxy appended the real one on the right
        h.insert("x-forwarded-for", HeaderValue::from_static("192.168.1.5, 10.9.9.9"));
        assert_eq!(auth.check(&h, Some("172.16.0.1".parse().unwrap())).await, Err(Denied::Forbidden));
        h.insert("x-forwarded-for", HeaderValue::from_static("10.9.9.9, 192.168.1.5"));
        assert_eq!(auth.check(&h, Some("172.16.0.1".parse().unwrap())).await, Ok(()));
    }

    #[tokio::test]
    async fn repeated_failures_lock_the_client_out() {
        let a = app(MonitorAuth::new(&cfg(Some("t"), &[]), 0, mem()));
        for _ in 0..MAX_FAILURES {
            assert_eq!(call(&a, Some("Bearer bad"), Some("192.168.9.9")).await.status(), StatusCode::UNAUTHORIZED);
        }
        let blocked = call(&a, Some("Bearer bad"), Some("192.168.9.9")).await;
        assert_eq!(blocked.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(blocked.headers().contains_key(header::RETRY_AFTER));
        // locked out even with the right token; another address is not affected
        assert_eq!(call(&a, Some("Bearer t"), Some("192.168.9.9")).await.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(call(&a, Some("Bearer t"), Some("192.168.9.10")).await.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn ipv6_rotation_inside_a_64_does_not_reset_the_throttle() {
        let a = app(MonitorAuth::new(&cfg(Some("t"), &[]), 0, mem()));
        for i in 0..MAX_FAILURES {
            let peer = format!("2001:db8:1:2::{:x}", i + 1);
            assert_eq!(call(&a, Some("Bearer bad"), Some(&peer)).await.status(), StatusCode::UNAUTHORIZED);
        }
        let next = call(&a, Some("Bearer bad"), Some("2001:db8:1:2:aaaa:bbbb:cccc:dddd")).await;
        assert_eq!(next.status(), StatusCode::TOO_MANY_REQUESTS);
        // the whole /64 is locked, even with the right token; another /64 is not
        assert_eq!(call(&a, Some("Bearer t"), Some("2001:db8:1:2::99")).await.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(call(&a, Some("Bearer t"), Some("2001:db8:1:3::1")).await.status(), StatusCode::OK);
    }

    #[test]
    fn throttle_key_groups_ipv6_by_64() {
        let k = |s: &str| throttle_key(s.parse().unwrap());
        assert_eq!(k("2001:db8:1:2::1"), k("2001:db8:1:2:ffff::2"));
        assert_ne!(k("2001:db8:1:2::1"), k("2001:db8:1:3::1"));
        assert_eq!(k("192.168.1.7"), "192.168.1.7");
    }

    #[tokio::test]
    async fn global_cap_locks_everybody_out() {
        let a = app(MonitorAuth::new(&cfg(Some("t"), &[]), 0, mem()));
        // many distinct IPv4 clients, one failure each: no per-client lock ever triggers
        for i in 0..MAX_GLOBAL_FAILURES {
            let peer = format!("10.{}.{}.1", i / 250, i % 250);
            assert_eq!(call(&a, Some("Bearer bad"), Some(&peer)).await.status(), StatusCode::UNAUTHORIZED);
        }
        assert_eq!(call(&a, Some("Bearer t"), Some("172.16.0.1")).await.status(), StatusCode::OK);
        let over = call(&a, Some("Bearer bad"), Some("172.16.0.2")).await;
        assert_eq!(over.status(), StatusCode::TOO_MANY_REQUESTS);
        // everybody is refused now, even with the right token
        let ok = call(&a, Some("Bearer t"), Some("172.16.0.1")).await;
        assert_eq!(ok.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(ok.headers().contains_key(header::RETRY_AFTER));
    }

    /// Current value of `noct_monitor_auth_failures_total{reason}` in the global recorder.
    fn failures(reason: &str) -> u64 {
        let text = crate::install_recorder().render();
        let prefix = format!("noct_monitor_auth_failures_total{{reason=\"{reason}\"}} ");
        text.lines().find_map(|l| l.strip_prefix(&prefix)).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
    }

    #[tokio::test]
    async fn failures_are_counted_per_reason() {
        let _ = crate::install_recorder();
        let a = app(MonitorAuth::new(&cfg(Some("t"), &["192.168.1.0/24"]), 0, mem()));
        let before = ["missing", "wrong", "forbidden_ip", "throttled"].map(failures);
        call(&a, None, Some("192.168.7.1")).await;
        call(&a, Some("Bearer bad"), Some("192.168.7.2")).await;
        call(&a, Some("Bearer t"), Some("10.0.0.1")).await;
        for _ in 0..=MAX_FAILURES {
            call(&a, Some("Bearer bad"), Some("192.168.7.3")).await;
        }
        call(&a, Some("Bearer t"), Some("192.168.7.3")).await; // locked out -> throttled
        let after = ["missing", "wrong", "forbidden_ip", "throttled"].map(failures);
        // other tests share the recorder: only lower bounds hold
        assert!(after[0] > before[0], "missing");
        assert!(after[1] >= before[1] + 1 + MAX_FAILURES as u64, "wrong");
        assert!(after[2] > before[2], "forbidden_ip");
        assert!(after[3] > before[3], "throttled");
        let ok = call(&a, Some("Bearer t"), Some("192.168.1.9")).await;
        assert_eq!(ok.status(), StatusCode::OK);
    }

    #[test]
    fn debug_hides_the_token() {
        let auth = MonitorAuth::new(&cfg(Some("super-secret"), &[]), 0, None);
        assert!(!format!("{auth:?}").contains("super-secret"));
    }
}
