//! Token-protected monitoring endpoints: `GET /api/v1/monitor/status` (JSON) and
//! `GET /api/v1/monitor/metrics` (Prometheus text).
//!
//! They do not use the database-backed `Policy`: access is a bearer token (`NOCT_MONITORING_TOKEN`)
//! plus an optional CIDR allowlist, checked by [`noct_telemetry::auth`]. They stay up when the
//! database is down: every probe has a timeout and a failure becomes a `down` component, never a 5xx.
//! Error text is logged, never returned, so no hostname or credential reaches a response.

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, header},
    middleware,
    response::{IntoResponse, Response},
    routing::get,
};
use noct_core::AppState;
use noct_telemetry::auth::{self, MonitorAuth};
use serde_json::{Map, Value, json};
use std::{
    future::Future,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Time limit of every probe and query.
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// How often the background sampler refreshes the gauges.
pub const SAMPLE_EVERY: Duration = Duration::from_secs(15);

static STARTED: OnceLock<Instant> = OnceLock::new();
/// Set once the gauges hold a sample, so that the first scrape does not read an empty set.
static SAMPLED: AtomicBool = AtomicBool::new(false);

/// The `/monitor` sub-router, guarded by the token middleware. Without a token every path is a 404.
pub fn router(state: &AppState) -> Router<AppState> {
    STARTED.get_or_init(Instant::now);
    let guard = Arc::new(MonitorAuth::new(
        &state.config.telemetry,
        state.config.trusted_proxies,
        Some(state.services.cache.clone()),
    ));
    Router::new()
        .route("/status", get(status))
        .route("/metrics", get(metrics))
        .layer(middleware::from_fn_with_state(guard, auth::require))
}

async fn status(State(st): State<AppState>) -> Response {
    let report = build(&st).await;
    report.publish();
    no_store(Json(report.body).into_response())
}

async fn metrics(State(st): State<AppState>) -> Response {
    if !SAMPLED.load(Ordering::Relaxed) {
        sample(&st).await;
    }
    let mut res = noct_telemetry::render().into_response();
    res.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"));
    no_store(res)
}

fn no_store(mut res: Response) -> Response {
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

/// Runs the probes and refreshes the gauges. Called by the background sampler.
pub async fn sample(st: &AppState) {
    build(st).await.publish();
}

#[derive(Debug, Clone, PartialEq)]
struct Component {
    name: &'static str,
    /// `ok`, `down` or `disabled`.
    state: &'static str,
    latency_ms: u64,
    detail: Option<&'static str>,
}

#[derive(Debug, Clone, Default)]
struct Backlog {
    outbox_pending: Option<i64>,
    outbox_oldest_age_seconds: Option<f64>,
    dlq_messages: Option<u64>,
    jobs_pending: Option<u64>,
    scheduler_last_run_age_seconds: Option<f64>,
}

struct Report {
    body: Value,
    components: Vec<Component>,
    backlog: Backlog,
}

impl Report {
    /// Exports the sample as gauges (`noct_component_up`, `noct_outbox_pending`, ...).
    fn publish(&self) {
        noct_telemetry::install_recorder();
        for c in &self.components {
            if c.state == "disabled" {
                continue;
            }
            metrics::gauge!("noct_component_up", "component" => c.name).set(if c.state == "ok" { 1.0 } else { 0.0 });
            metrics::gauge!("noct_component_latency_seconds", "component" => c.name).set(c.latency_ms as f64 / 1000.0);
        }
        let b = &self.backlog;
        if let Some(v) = b.outbox_pending {
            metrics::gauge!("noct_outbox_pending").set(v as f64);
        }
        if let Some(v) = b.outbox_oldest_age_seconds {
            metrics::gauge!("noct_outbox_oldest_age_seconds").set(v);
        }
        if let Some(v) = b.dlq_messages {
            metrics::gauge!("noct_dlq_messages").set(v as f64);
        }
        if let Some(v) = b.jobs_pending {
            metrics::gauge!("noct_jobs_pending").set(v as f64);
        }
        SAMPLED.store(true, Ordering::Relaxed);
    }
}

/// Times a probe. `None` from the probe = the component is not configured (`disabled`).
/// The error text goes to the log; the response gets a fixed word.
async fn probe<F, E>(name: &'static str, f: F) -> Component
where
    F: Future<Output = Option<Result<(), E>>>,
    E: std::fmt::Display,
{
    let start = Instant::now();
    let result = tokio::time::timeout(PROBE_TIMEOUT, f).await;
    let latency_ms = start.elapsed().as_millis() as u64;
    let (state, detail) = match result {
        Ok(None) => ("disabled", None),
        Ok(Some(Ok(()))) => ("ok", None),
        Ok(Some(Err(e))) => {
            tracing::warn!(component = name, error = %e, "monitor: probe failed");
            ("down", Some("check failed"))
        }
        Err(_) => {
            tracing::warn!(component = name, "monitor: probe timed out");
            ("down", Some("timeout"))
        }
    };
    Component { name, state, latency_ms: if state == "disabled" { 0 } else { latency_ms }, detail }
}

/// Runs a read-only query with the probe timeout; any failure (timeout, missing table) is `None`.
async fn query<T>(what: &str, f: impl Future<Output = Result<T, sqlx::Error>>) -> Option<T> {
    match tokio::time::timeout(PROBE_TIMEOUT, f).await {
        Ok(Ok(v)) => Some(v),
        Ok(Err(e)) => {
            tracing::debug!(query = what, error = %e, "monitor: backlog query unavailable");
            None
        }
        Err(_) => {
            tracing::debug!(query = what, "monitor: backlog query timed out");
            None
        }
    }
}

async fn build(st: &AppState) -> Report {
    let svc = &st.services;
    let (db, redis, nats, storage, moderation, smtp, outbox, scheduler, bus) = tokio::join!(
        probe("db", async { Some(sqlx::query("SELECT 1").execute(&st.db).await.map(|_| ())) }),
        probe("redis", async { if svc.cache.backend() == "redis" { Some(svc.cache.health().await) } else { None } }),
        probe("nats", async { if svc.bus.backend() == "nats" { Some(svc.bus.health().await) } else { None } }),
        probe("storage", async { Some(svc.storage.health().await) }),
        probe("moderation", async {
            svc.moderation.health().await.map(|up| if up { Ok(()) } else { Err("unreachable") })
        }),
        probe("smtp", async { if st.config.smtp.is_none() { None } else { Some(svc.mailer.health().await) } }),
        query("outbox", noct_core::bus::outbox::pending_stats(&st.db)),
        query(
            "scheduler",
            sqlx::query_scalar::<_, Option<f64>>(
                "SELECT EXTRACT(EPOCH FROM now() - max(last_run_at))::float8 FROM noct_schedules"
            )
            .fetch_one(&st.db)
        ),
        async {
            match tokio::time::timeout(PROBE_TIMEOUT, svc.bus.backlog()).await {
                Ok(Ok(b)) => b,
                _ => Default::default(),
            }
        },
    );
    let components = vec![db, redis, nats, storage, moderation, smtp];
    let backlog = Backlog {
        outbox_pending: outbox.map(|o| o.0),
        // an empty queue has no oldest message: report 0
        outbox_oldest_age_seconds: outbox.map(|o| o.1.unwrap_or(0.0).max(0.0)),
        dlq_messages: bus.dlq_messages,
        jobs_pending: bus.jobs_pending,
        scheduler_last_run_age_seconds: scheduler.flatten().map(|v| v.max(0.0)),
    };
    let status = if components[0].state == "down" {
        "down"
    } else if components.iter().any(|c| c.state == "down") {
        "degraded"
    } else {
        "ok"
    };
    let mut comps = Map::new();
    for c in &components {
        let mut v = json!({ "state": c.state, "latency_ms": c.latency_ms });
        if let Some(d) = c.detail {
            v["detail"] = d.into();
        }
        comps.insert(c.name.to_string(), v);
    }
    let body = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "mode": if st.is_solo() { "solo" } else { "platform" },
        "uptime_seconds": STARTED.get_or_init(Instant::now).elapsed().as_secs(),
        "status": status,
        "checked_at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "components": comps,
        "backlog": {
            "outbox_pending": backlog.outbox_pending,
            "outbox_oldest_age_seconds": backlog.outbox_oldest_age_seconds,
            "dlq_messages": backlog.dlq_messages,
            "jobs_pending": backlog.jobs_pending,
            "scheduler_last_run_age_seconds": backlog.scheduler_last_run_age_seconds,
        },
        "http": http_summary(&noct_telemetry::render()),
    });
    Report { body, components, backlog }
}

/// HTTP aggregates from the recorder text: request counters and the latency histogram
/// (`noct_http_requests_total`, `noct_http_request_duration_seconds`). Missing series give 0 / null.
fn http_summary(text: &str) -> Value {
    const REQ: &str = "noct_http_requests_total";
    const DUR: &str = "noct_http_request_duration_seconds";
    let (mut total, mut errors, mut sum, mut count) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let mut buckets: std::collections::BTreeMap<u64, f64> = Default::default(); // le in microseconds
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let Some((series, value)) = line.rsplit_once(' ') else { continue };
        let Ok(value) = value.parse::<f64>() else { continue };
        let (name, labels) = series.split_once('{').unwrap_or((series, ""));
        match name {
            REQ => {
                total += value;
                if labels.contains("status_class=\"5xx\"") {
                    errors += value;
                }
            }
            n if n == format!("{DUR}_sum") => sum += value,
            n if n == format!("{DUR}_count") => count += value,
            n if n == format!("{DUR}_bucket") => {
                let le = labels.split("le=\"").nth(1).and_then(|r| r.split('"').next());
                if let Some(le) = le.and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()) {
                    *buckets.entry((le * 1e6) as u64).or_default() += value;
                }
            }
            _ => {}
        }
    }
    // smallest upper bound whose cumulative count reaches the quantile
    let quantile = |q: f64| -> Option<f64> {
        let target = q * count;
        (count > 0.0).then_some(())?;
        buckets.iter().find(|(_, c)| **c >= target).map(|(le, _)| (*le as f64 / 1000.0 * 10.0).round() / 10.0)
    };
    json!({
        "requests_total": total as u64,
        "error_5xx_total": errors as u64,
        "p50_ms": quantile(0.5),
        "p95_ms": quantile(0.95),
        "avg_ms": if count > 0.0 { (sum / count * 1000.0 * 10.0).round() / 10.0 } else { 0.0 },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_summary_reads_counters_and_histogram() {
        let text = "\
# TYPE noct_http_requests_total counter
noct_http_requests_total{method=\"GET\",route=\"/a\",status_class=\"2xx\"} 90
noct_http_requests_total{method=\"GET\",route=\"/a\",status_class=\"5xx\"} 10
noct_http_request_duration_seconds_bucket{method=\"GET\",route=\"/a\",le=\"0.01\"} 60
noct_http_request_duration_seconds_bucket{method=\"GET\",route=\"/a\",le=\"0.1\"} 95
noct_http_request_duration_seconds_bucket{method=\"GET\",route=\"/a\",le=\"+Inf\"} 100
noct_http_request_duration_seconds_sum{method=\"GET\",route=\"/a\"} 2.0
noct_http_request_duration_seconds_count{method=\"GET\",route=\"/a\"} 100
";
        let v = http_summary(text);
        assert_eq!(v["requests_total"], 100);
        assert_eq!(v["error_5xx_total"], 10);
        assert_eq!(v["p50_ms"], 10.0);
        assert_eq!(v["p95_ms"], 100.0);
        assert_eq!(v["avg_ms"], 20.0);
    }

    #[test]
    fn http_summary_without_series_is_zero() {
        let v = http_summary("");
        assert_eq!(v["requests_total"], 0);
        assert_eq!(v["avg_ms"], 0.0);
        assert!(v["p50_ms"].is_null() && v["p95_ms"].is_null());
    }
}
