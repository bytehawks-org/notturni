//! `/api/v1/monitor/{status,metrics}`: token auth, component probes, degraded and down reports.
//! Real Postgres (`NOCT_TEST_DATABASE_URL`) and, for the NATS cases, `NOCT_TEST_NATS_URL`.
mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::{Env, setup_with};
use http_body_util::BodyExt;
use noct_core::{Cidr, Config, bus::*};
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;

const TOKEN: &str = "test-monitoring-token-0123456789";

fn with_token(c: &mut Config) {
    c.telemetry.monitoring_token = Some(TOKEN.to_string());
}

async fn env() -> Env {
    setup_with(&["sandbox"], &[], Some(&|c: &mut Config| with_token(c))).await
}

async fn get(app: &axum::Router, path: &str, bearer: Option<&str>) -> (StatusCode, String) {
    let mut req = Request::builder().method(Method::GET).uri(format!("/api/v1/monitor{path}"));
    if let Some(b) = bearer {
        req = req.header(header::AUTHORIZATION, format!("Bearer {b}"));
    }
    let res = app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let status = res.status();
    (status, String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
}

async fn status_json(app: &axum::Router) -> Value {
    let (code, body) = get(app, "/status", Some(TOKEN)).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    serde_json::from_str(&body).unwrap()
}

/// A NATS-flavoured bus whose connection is gone.
struct DownBus;

#[async_trait::async_trait]
impl Bus for DownBus {
    fn backend(&self) -> &'static str {
        "nats"
    }
    async fn publish(&self, _: Kind, _: &str, _: &str, _: &Value) -> Result<(), BusError> {
        Err(BusError::Backend("down".into()))
    }
    async fn consume(&self, _: ConsumerSpec, _: Arc<dyn Handler>) -> Result<Consumer, BusError> {
        Err(BusError::Backend("down".into()))
    }
    async fn dead_letters(&self) -> Result<Vec<DeadLetter>, BusError> {
        Err(BusError::Backend("down".into()))
    }
    async fn health(&self) -> Result<(), BusError> {
        Err(BusError::Backend("NATS non connesso (nats://secret-host:4222)".into()))
    }
    async fn backlog(&self) -> Result<BusBacklog, BusError> {
        Err(BusError::Backend("down".into()))
    }
}

#[tokio::test]
async fn endpoint_is_off_without_a_token() {
    let env = setup_with(&["sandbox"], &[], None).await;
    for path in ["/status", "/metrics"] {
        assert_eq!(get(&env.app, path, None).await.0, StatusCode::NOT_FOUND);
        assert_eq!(get(&env.app, path, Some(TOKEN)).await.0, StatusCode::NOT_FOUND);
    }
    env.teardown().await;
}

#[tokio::test]
async fn token_is_required_and_cidr_enforced() {
    let env = env().await;
    assert_eq!(get(&env.app, "/status", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(get(&env.app, "/status", Some("wrong")).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(get(&env.app, "/metrics", Some("wrong")).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(get(&env.app, "/status", Some(TOKEN)).await.0, StatusCode::OK);

    // an allowlist the client cannot match (no peer address in this in-process request)
    let mut state = env.state.clone();
    let mut cfg = (*state.config).clone();
    cfg.telemetry.monitoring_allowed_cidrs = vec![Cidr::parse("192.168.0.0/16").unwrap()];
    state.config = Arc::new(cfg);
    let app = noct_api::app(&env.registry, &env.enabled, state);
    assert_eq!(get(&app, "/status", Some(TOKEN)).await.0, StatusCode::FORBIDDEN);
    env.teardown().await;
}

#[tokio::test]
async fn status_reports_all_components_in_memory_mode() {
    let env = env().await;
    let v = status_json(&env.app).await;
    assert_eq!(v["status"], "ok", "{v}");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert!(v["uptime_seconds"].is_u64() && v["checked_at"].as_str().unwrap().ends_with('Z'));
    let c = &v["components"];
    for ok in ["db", "storage"] {
        assert_eq!(c[ok]["state"], "ok", "{ok}: {v}");
        assert!(c[ok]["latency_ms"].is_u64());
    }
    // memory cache and bus, no moderation, no SMTP: disabled, never down
    for off in ["redis", "nats", "moderation", "smtp"] {
        assert_eq!(c[off]["state"], "disabled", "{off}: {v}");
    }
    assert_eq!(v["backlog"]["outbox_pending"], 0);
    assert_eq!(v["backlog"]["outbox_oldest_age_seconds"], 0.0);
    assert_eq!(v["backlog"]["dlq_messages"], 0);
    assert!(v["backlog"].as_object().unwrap().contains_key("jobs_pending"));
    assert!(v["backlog"].as_object().unwrap().contains_key("scheduler_last_run_age_seconds"));
    assert!(v["http"]["requests_total"].is_u64(), "{v}");
    env.teardown().await;
}

#[tokio::test]
async fn status_counts_pending_outbox_rows() {
    let env = env().await;
    sqlx::query("INSERT INTO noct_outbox (kind, subject) VALUES ('event', 'a.b'), ('event', 'a.c')")
        .execute(&env.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE noct_outbox SET created_at = now() - interval '120 seconds' WHERE subject = 'a.b'")
        .execute(&env.pool)
        .await
        .unwrap();
    let v = status_json(&env.app).await;
    assert_eq!(v["backlog"]["outbox_pending"], 2);
    assert!(v["backlog"]["outbox_oldest_age_seconds"].as_f64().unwrap() >= 120.0);
    env.teardown().await;
}

#[tokio::test]
async fn nats_down_is_degraded_but_still_200() {
    let env = env().await;
    let mut state = env.state.clone();
    state.services.bus = Arc::new(DownBus);
    let app = noct_api::app(&env.registry, &env.enabled, state);
    let (code, body) = get(&app, "/status", Some(TOKEN)).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["status"], "degraded");
    assert_eq!(v["components"]["nats"]["state"], "down");
    assert_eq!(v["components"]["db"]["state"], "ok");
    assert!(v["backlog"]["dlq_messages"].is_null());
    // internal hostnames and error text never leave the process
    assert!(!body.contains("secret-host"), "{body}");
    env.teardown().await;
}

#[tokio::test]
async fn database_down_is_down_but_still_200() {
    let env = env().await;
    env.pool.close().await;
    let v = status_json(&env.app).await;
    assert_eq!(v["status"], "down");
    assert_eq!(v["components"]["db"]["state"], "down");
    assert!(v["backlog"]["outbox_pending"].is_null());
    assert_eq!(get(&env.app, "/metrics", Some(TOKEN)).await.0, StatusCode::OK);
    env.teardown().await;
}

#[tokio::test]
async fn metrics_export_component_and_backlog_gauges() {
    let env = env().await;
    status_json(&env.app).await; // fills the gauges as the sampler would
    let (code, text) = get(&env.app, "/metrics", Some(TOKEN)).await;
    assert_eq!(code, StatusCode::OK);
    // the recorder is process-wide and other tests set db to 0: check presence, not value
    assert!(text.contains("noct_component_up{component=\"db\"}"), "{text}");
    assert!(text.contains("noct_component_latency_seconds{component=\"db\"}"), "{text}");
    assert!(text.contains("noct_outbox_pending "), "{text}");
    assert!(text.contains("noct_outbox_oldest_age_seconds "), "{text}");
    assert!(text.contains("noct_dlq_messages "), "{text}");
    env.teardown().await;
}

#[tokio::test]
async fn real_nats_is_ok_and_reports_stream_backlog() {
    let nats = std::env::var("NOCT_TEST_NATS_URL").expect("NOCT_TEST_NATS_URL non impostata");
    let suffix = uuid::Uuid::new_v4().simple().to_string()[..10].to_string();
    let configure = move |c: &mut Config| {
        with_token(c);
        c.nats_url = Some(nats.clone());
        c.nats_prefix = format!("mon{suffix}");
    };
    let env = setup_with(&["sandbox"], &[], Some(&configure)).await;
    let v = status_json(&env.app).await;
    assert_eq!(v["status"], "ok", "{v}");
    assert_eq!(v["components"]["nats"]["state"], "ok");
    assert_eq!(v["backlog"]["dlq_messages"], 0);
    assert_eq!(v["backlog"]["jobs_pending"], 0);
    env.teardown().await;
}

#[tokio::test]
async fn status_http_aggregates_count_api_requests_not_monitor_calls() {
    let env = env().await;
    let before = status_json(&env.app).await["http"]["requests_total"].as_u64().unwrap();
    // a platform route is counted; the monitor calls themselves are not
    let health = env.app.clone().oneshot(Request::get("/api/v1/health").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    assert!(health.headers().contains_key("x-request-id"));
    let after = status_json(&env.app).await["http"]["requests_total"].as_u64().unwrap();
    assert!(after > before, "requests_total did not grow: {before} -> {after}");
    assert!(after - before < 5, "monitor calls leaked into the count: {before} -> {after}");
    env.teardown().await;
}
