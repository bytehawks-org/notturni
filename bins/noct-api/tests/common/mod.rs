//! Common environment for the end-to-end tests: real router, real Postgres (one database per test),
//! servizi in memoria o reali. Richiede `NOCT_TEST_DATABASE_URL`.
#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use noct_core::{AppState, Config, Registry, Services};
use serde_json::Value;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;
use uuid::Uuid;

pub struct Env {
    pub app: Router,
    pub pool: PgPool,
    pub db_name: String,
    pub admin: PgPool,
    pub state: AppState,
    pub registry: Registry,
    pub enabled: Vec<usize>,
    pub storage_dir: std::path::PathBuf,
    pub mailer: std::sync::Arc<noct_core::mail::MemoryMailer>,
}

pub async fn setup(modules: &[&str], env: &[(&str, &str)]) -> Env {
    setup_with(modules, env, None).await
}

/// In-memory services, with `configure` applied to the configuration (e.g. a configured SMTP).
pub async fn setup_configured(modules: &[&str], env: &[(&str, &str)], configure: &dyn Fn(&mut Config)) -> Env {
    setup_inner(modules, env, None, Some(configure)).await
}

/// `config`: configuration of the services (Redis, NATS, S3...) in place of the in-memory services.
pub async fn setup_with(modules: &[&str], env: &[(&str, &str)], infra: Option<&dyn Fn(&mut Config)>) -> Env {
    setup_inner(modules, env, infra, None).await
}

async fn setup_inner(
    modules: &[&str],
    env: &[(&str, &str)],
    infra: Option<&dyn Fn(&mut Config)>,
    memory: Option<&dyn Fn(&mut Config)>,
) -> Env {
    let admin_url = std::env::var("NOCT_TEST_DATABASE_URL").expect("NOCT_TEST_DATABASE_URL non impostata");
    let admin = PgPoolOptions::new().max_connections(2).connect(&admin_url).await.unwrap();
    let db_name = format!("noct_e2e_{}", Uuid::new_v4().simple());
    sqlx::query(&format!("CREATE DATABASE {db_name}")).execute(&admin).await.unwrap();
    let url = format!("{}/{db_name}", admin_url.rsplit_once('/').unwrap().0);
    let pool = PgPoolOptions::new().max_connections(5).connect(&url).await.unwrap();

    // no test reaches the default directory authority: the client is off unless a test configures it
    let lookup = |k: &str| {
        let value = env.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        value.or_else(|| (k == "NOCT_DIRECTORY_URL").then(String::new))
    };
    let registry = Registry::new(noct_bundle::all()).unwrap_or_else(|e| panic!("{e}"));
    let requested: Vec<String> = modules.iter().map(|s| s.to_string()).collect();
    let enabled = registry.resolve_enabled(Some(&requested)).unwrap_or_else(|e| panic!("{e}"));
    let module_cfg = registry.module_configs(&enabled, &lookup).unwrap_or_else(|e| panic!("{e}"));
    registry.migrate(&pool, &enabled).await.unwrap();

    let mut config = Config::minimal(url);
    config.modules = Some(requested);
    if let Some(v) = lookup("NOCT_EXPERIMENTAL_FEATURES") {
        config.experimental_features = noct_core::parse_experimental_features(&v).unwrap_or_else(|e| panic!("{e}"));
    }
    let storage_dir = std::env::temp_dir().join(format!("noct-e2e-{}", Uuid::new_v4().simple()));
    config.storage.local_base_path = storage_dir.clone();
    let (mut services, mailer) = Services::in_memory(&storage_dir);
    if let Some(configure) = infra {
        configure(&mut config);
        services = Services::connect(&config).await.unwrap_or_else(|e| panic!("{e}"));
    }
    if let Some(configure) = memory {
        configure(&mut config);
    }
    let state = registry
        .wire(&enabled, AppState::new(pool.clone(), config, services, module_cfg))
        .unwrap_or_else(|e| panic!("{e}"));
    registry.run_startup(&enabled, &state).await.unwrap_or_else(|e| panic!("{e}"));
    let app = noct_api::app(&registry, &enabled, state.clone());
    Env { app, pool, db_name, admin, state, registry, enabled, storage_dir, mailer }
}

impl Env {
    pub async fn teardown(self) {
        let _ = std::fs::remove_dir_all(&self.storage_dir);
        self.pool.close().await;
        sqlx::query(&format!("DROP DATABASE {} WITH (FORCE)", self.db_name)).execute(&self.admin).await.unwrap();
    }

    /// Sends an already built request; returns status, headers and JSON body (Null if empty).
    pub async fn send(&self, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Value) {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json = if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap_or(Value::Null) };
        (status, headers, json)
    }

    pub async fn call(
        &self,
        method: Method,
        path: &str,
        who: Option<Uuid>,
        body: Option<Value>,
    ) -> (StatusCode, Value, axum::http::HeaderMap) {
        let mut req = Request::builder().method(method).uri(format!("/api/v1{path}"));
        if let Some(u) = who {
            req = req.header(header::AUTHORIZATION, format!("Bearer {}", self.access_token(u)));
            // the sensitive routes also ask for step-up; without the header `send` is tried
            if let Some(token) = self.step_up_token(u).await {
                req = req.header(noct_core::STEP_UP_HEADER, token);
            }
        }
        let req = match body {
            Some(b) => req.header(header::CONTENT_TYPE, "application/json").body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json = if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap_or(Value::Null) };
        (status, json, headers)
    }

    /// GET with a body that is not JSON (for example BibTeX).
    pub async fn get_text(&self, path: &str, who: Option<Uuid>) -> (StatusCode, axum::http::HeaderMap, String) {
        let mut req = Request::builder().method(Method::GET).uri(format!("/api/v1{path}"));
        if let Some(u) = who {
            req = req.header(header::AUTHORIZATION, format!("Bearer {}", self.access_token(u)));
        }
        let res = self.app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, headers, String::from_utf8_lossy(&bytes).to_string())
    }

    pub async fn get(&self, path: &str, who: Option<Uuid>) -> (StatusCode, Value) {
        let (s, j, _) = self.call(Method::GET, path, who, None).await;
        (s, j)
    }
    pub async fn post(&self, path: &str, who: Option<Uuid>, body: Value) -> (StatusCode, Value) {
        let (s, j, _) = self.call(Method::POST, path, who, Some(body)).await;
        (s, j)
    }
    pub async fn patch(&self, path: &str, who: Option<Uuid>, body: Value) -> (StatusCode, Value) {
        let (s, j, _) = self.call(Method::PATCH, path, who, Some(body)).await;
        (s, j)
    }
    pub async fn delete_json(&self, path: &str, who: Option<Uuid>, body: Value) -> (StatusCode, Value) {
        let (s, j, _) = self.call(Method::DELETE, path, who, Some(body)).await;
        (s, j)
    }
    pub async fn put(&self, path: &str, who: Option<Uuid>, body: Value) -> (StatusCode, Value) {
        let (s, j, _) = self.call(Method::PUT, path, who, Some(body)).await;
        (s, j)
    }
    pub async fn delete(&self, path: &str, who: Option<Uuid>) -> StatusCode {
        self.call(Method::DELETE, path, who, None).await.0
    }

    /// Valid access token for `user` (as the login would issue it).
    pub fn access_token(&self, user: Uuid) -> String {
        noct_core::security::jwt::encode(
            self.state.config.jwt_secret.as_bytes(),
            "access",
            user,
            chrono::Utc::now().timestamp(),
            900,
        )
    }

    /// Valid step-up token for `user` (as `/admin/step-up` would issue it after each check).
    pub async fn step_up_token(&self, user: Uuid) -> Option<String> {
        let changed: Option<chrono::DateTime<chrono::Utc>> =
            sqlx::query_scalar("SELECT credentials_changed_at FROM users WHERE id = $1")
                .bind(user)
                .fetch_optional(&self.pool)
                .await
                .unwrap()?;
        Some(noct_core::issue_step_up_token(
            self.state.config.jwt_secret.as_bytes(),
            user,
            changed,
            true,
            chrono::Utc::now().timestamp(),
        ))
    }

    pub async fn user(&self, name: &str, role: &str) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO users (username, email, platform_role) VALUES ($1, $2, $3::platform_role) RETURNING id",
        )
        .bind(name)
        .bind(format!("{name}@example.com"))
        .bind(role)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
    pub async fn blog(&self, slug: &str, owner: Uuid, visibility: &str) -> Uuid {
        sqlx::query_scalar("INSERT INTO blogs (slug, title, owner_id, visibility) VALUES ($1, $1, $2, $3::blog_visibility) RETURNING id")
            .bind(slug)
            .bind(owner)
            .bind(visibility)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
    pub async fn member(&self, blog: Uuid, user: Uuid, role: &str) {
        sqlx::query("INSERT INTO blog_memberships (blog_id, user_id, role) VALUES ($1, $2, $3::blog_role)")
            .bind(blog)
            .bind(user)
            .bind(role)
            .execute(&self.pool)
            .await
            .unwrap();
    }
}

/// `(status, body)` of a response from `Env::call`.
pub trait IntoPair {
    fn into_pair(self) -> (StatusCode, Value);
}
impl IntoPair for (StatusCode, Value, axum::http::HeaderMap) {
    fn into_pair(self) -> (StatusCode, Value) {
        (self.0, self.1)
    }
}

pub fn detail(v: &Value) -> &str {
    v["detail"].as_str().unwrap_or_default()
}

/// Value of the cookie `name` among the `Set-Cookie` headers of a response.
pub fn set_cookie_value(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|c| c.strip_prefix(&format!("{name}=")).map(|rest| rest.split(';').next().unwrap_or("").to_string()))
}

/// The whole `Set-Cookie` header of the cookie `name` (with its attributes).
pub fn set_cookie_header(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|c| c.starts_with(&format!("{name}=")))
        .map(str::to_string)
}

/// Minimal JPEG structure with a synthetic private EXIF segment: `(dirty, clean)`.
pub fn jpeg_with_exif(jpeg: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let exif = b"\xFF\xE1\x00\x1aExif\0\0II*\0\x08\0\0\0GPS-SECRET";
    ([&jpeg[..2], exif, &jpeg[2..]].concat(), jpeg.to_vec())
}

/// Multipart upload of a JPEG `file`, with an optional `keep_metadata` text field.
pub async fn upload_jpeg(env: &Env, path: &str, who: Uuid, data: &[u8], keep: Option<&str>) -> (StatusCode, Value) {
    let mut body = b"--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.jpg\"\r\n".to_vec();
    body.extend_from_slice(b"Content-Type: image/jpeg\r\n\r\n");
    body.extend_from_slice(data);
    if let Some(keep) = keep {
        let field = format!("\r\n--XB\r\nContent-Disposition: form-data; name=\"keep_metadata\"\r\n\r\n{keep}");
        body.extend_from_slice(field.as_bytes());
    }
    body.extend_from_slice(b"\r\n--XB--\r\n");
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1{path}"))
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=XB")
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .body(Body::from(body))
        .unwrap();
    let (s, _, j) = env.send(req).await;
    (s, j)
}
