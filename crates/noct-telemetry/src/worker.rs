//! Health and metrics listener of the worker process (`NOCT_WORKER_METRICS_ADDR`).
//!
//! The listener is off unless the address is set. It is for probes and the metrics scraper inside
//! the cluster or the compose network. Never expose it through ingress.
//!
//! * `GET /health`: 200 while the heartbeat ticked within [`HEALTH_MAX_AGE`] seconds, else 503.
//!   No authentication and no body, so probes need no secret.
//! * `GET /metrics`: Prometheus text. Same checks as the monitoring endpoint (see [`crate::auth`]):
//!   404 without `NOCT_MONITORING_TOKEN`, 401 without the bearer token.
//!
//! The heartbeat is a task in the worker process. It proves that the process runtime still runs.
//! It does not prove that every consumer makes progress.

use crate::auth::{MonitorAuth, require};
use axum::{Router, extract::State, http::StatusCode, middleware, routing::get};
use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{net::TcpListener, sync::watch};

/// Seconds without a heartbeat tick after which `/health` answers 503.
pub const HEALTH_MAX_AGE: u64 = 30;
/// Period of the heartbeat task. Shorter than [`HEALTH_MAX_AGE`] with margin.
pub const TICK_EVERY: Duration = Duration::from_secs(5);

const LAST_TICK_GAUGE: &str = "noct_worker_last_tick_timestamp_seconds";

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Unix time (seconds) of the last heartbeat tick; 0 = never ticked.
#[derive(Debug, Default)]
pub struct Heartbeat {
    last: AtomicU64,
}

impl Heartbeat {
    /// Records a tick now.
    pub fn tick(&self) {
        self.tick_at(unix_now());
    }

    /// Records a tick at `now` (unix seconds) and updates the gauge.
    pub fn tick_at(&self, now: u64) {
        self.last.store(now, Ordering::Relaxed);
        metrics::gauge!(LAST_TICK_GAUGE).set(now as f64);
    }

    /// True when the last tick is at most [`HEALTH_MAX_AGE`] seconds before `now`.
    pub fn is_fresh_at(&self, now: u64) -> bool {
        let last = self.last.load(Ordering::Relaxed);
        last != 0 && now.saturating_sub(last) <= HEALTH_MAX_AGE
    }
}

/// Ticks `hb` every [`TICK_EVERY`] until `stop` turns true.
pub async fn run_heartbeat(hb: Arc<Heartbeat>, mut stop: watch::Receiver<bool>) {
    loop {
        hb.tick();
        tokio::select! {
            _ = stop.wait_for(|s| *s) => return,
            _ = tokio::time::sleep(TICK_EVERY) => {}
        }
    }
}

async fn health(State(hb): State<Arc<Heartbeat>>) -> StatusCode {
    if hb.is_fresh_at(unix_now()) { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE }
}

/// The listener's routes. `auth` guards `/metrics` only.
pub fn router(auth: Arc<MonitorAuth>, heartbeat: Arc<Heartbeat>) -> Router {
    let metrics = Router::new()
        .route("/metrics", get(|| async { crate::render() }))
        .layer(middleware::from_fn_with_state(auth, require));
    Router::new().route("/health", get(health)).with_state(heartbeat).merge(metrics)
}

/// Binds the listener. Done before the worker starts, so a bad or busy address stops the start.
pub async fn bind(addr: SocketAddr) -> std::io::Result<TcpListener> {
    TcpListener::bind(addr).await
}

/// Serves `app` until `stop` turns true, then finishes the open requests.
pub async fn serve(listener: TcpListener, app: Router, mut stop: watch::Receiver<bool>) -> std::io::Result<()> {
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async move {
            let _ = stop.wait_for(|s| *s).await;
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::MonitorAuth;
    use axum::{body::Body, http::Request};
    use noct_core::{TelemetryConfig, cache::MemoryCache};
    use tower::ServiceExt;

    fn auth(token: Option<&str>) -> Arc<MonitorAuth> {
        let cfg = TelemetryConfig { monitoring_token: token.map(String::from), ..Default::default() };
        Arc::new(MonitorAuth::new(&cfg, 0, Some(Arc::new(MemoryCache::default()))))
    }

    async fn get_status(app: &Router, uri: &str, bearer: Option<&str>) -> (StatusCode, String) {
        let mut req = Request::builder().uri(uri);
        if let Some(b) = bearer {
            req = req.header("authorization", b);
        }
        let res = app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let status = res.status();
        let body = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    #[test]
    fn heartbeat_is_stale_after_the_limit() {
        let hb = Heartbeat::default();
        assert!(!hb.is_fresh_at(1_000), "never ticked");
        hb.tick_at(1_000);
        assert!(hb.is_fresh_at(1_000));
        assert!(hb.is_fresh_at(1_000 + HEALTH_MAX_AGE));
        assert!(!hb.is_fresh_at(1_000 + HEALTH_MAX_AGE + 1));
    }

    #[tokio::test]
    async fn health_flips_to_503_when_the_tick_is_stale() {
        let hb = Arc::new(Heartbeat::default());
        let app = router(auth(None), hb.clone());
        // never ticked: not healthy
        assert_eq!(get_status(&app, "/health", None).await.0, StatusCode::SERVICE_UNAVAILABLE);
        hb.tick();
        let (status, body) = get_status(&app, "/health", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.is_empty(), "no body detail: {body}");
        // a tick long ago: 503
        hb.tick_at(1);
        let (status, body) = get_status(&app, "/health", None).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(body.is_empty());
    }

    #[tokio::test]
    async fn metrics_need_the_token_and_404_without_it() {
        crate::install_recorder();
        let hb = Arc::new(Heartbeat::default());
        hb.tick();
        metrics::counter!("noct_worker_listener_test_total").increment(2);

        let off = router(auth(None), hb.clone());
        assert_eq!(get_status(&off, "/metrics", Some("Bearer t")).await.0, StatusCode::NOT_FOUND);

        let on = router(auth(Some("t-secret")), hb);
        assert_eq!(get_status(&on, "/metrics", None).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(get_status(&on, "/metrics", Some("Bearer wrong")).await.0, StatusCode::UNAUTHORIZED);
        let (status, body) = get_status(&on, "/metrics", Some("Bearer t-secret")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("noct_worker_listener_test_total"), "{body}");
        assert!(body.contains(LAST_TICK_GAUGE), "{body}");
        // health stays open without the token
        assert_eq!(get_status(&on, "/health", None).await.0, StatusCode::OK);
    }
}
