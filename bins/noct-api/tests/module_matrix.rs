//! Independence of the optional modules: with each one switched off (and the modules that need it), and with
//! all of them off, the core routes keep working and nothing answers 5xx. The database was migrated with every
//! module on, so the tables of the modules that are off still exist: the case of a module switched off from the
//! web UI after use.

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use common::*;
use http_body_util::BodyExt;
use noct_core::{AppState, Config, Services};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn call(app: &Router, method: &str, path: &str, token: Option<&str>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(format!("/api/v1{path}"));
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let res = app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Router and state with only `on` among the optional modules, on the database of `env`.
async fn with_modules(env: &Env, on: &[String]) -> (Router, AppState) {
    let enabled = env.registry.resolve_enabled(Some(on)).unwrap_or_else(|e| panic!("{on:?}: {e}"));
    let lookup = |k: &str| (k == "NOCT_DIRECTORY_URL").then(String::new);
    let module_cfg = env.registry.module_configs(&enabled, &lookup).unwrap_or_else(|e| panic!("{e}"));
    let mut config = Config::minimal(env.state.config.database_url.clone());
    config.modules = Some(on.to_vec());
    config.storage.local_base_path = env.storage_dir.clone();
    let (services, _) = Services::in_memory(&env.storage_dir);
    let state = env
        .registry
        .wire(&enabled, AppState::new(env.pool.clone(), config, services, module_cfg))
        .unwrap_or_else(|e| panic!("{e}"));
    env.registry.run_startup(&enabled, &state).await.unwrap_or_else(|e| panic!("{e}"));
    (noct_api::app(&env.registry, &enabled, state.clone()), state)
}

#[tokio::test]
async fn core_routes_work_with_any_optional_module_switched_off() {
    let env0 = setup(&[], &[]).await;
    let catalog = env0.registry.catalog();
    env0.teardown().await;
    let optional: Vec<String> = catalog.iter().filter(|m| !m.is_core()).map(|m| m.name.clone()).collect();
    let env = setup(&optional.iter().map(String::as_str).collect::<Vec<_>>(), &[]).await;

    let anna = env.user("anna", "utente").await;
    let root = env.user("root", "super_admin").await;
    env.blog("diario", anna, "public").await;
    let (s, p) = env
        .post("/blogs/diario/posts", Some(anna), json!({"slug": "primo", "title": "Primo", "content": "Ciao #rust"}))
        .await;
    assert_eq!(s, StatusCode::CREATED, "{p}");
    let post_id = p["id"].as_str().unwrap().to_string();
    let (s, b) = env.post(&format!("/posts/{post_id}/publish"), Some(anna), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let anna_t = env.access_token(anna);
    let root_t = env.access_token(root);

    // each optional module off (with what needs it), then all of them off
    let mut cases: Vec<Vec<String>> = optional
        .iter()
        .map(|m| {
            let off = noct_core::locked_modules(&catalog, &[], std::slice::from_ref(m)).unwrap();
            off.into_keys().collect()
        })
        .collect();
    cases.push(optional.clone());

    for off in cases {
        let on: Vec<String> = optional.iter().filter(|m| !off.contains(m)).cloned().collect();
        let (app, _state) = with_modules(&env, &on).await;
        let label = format!("off={off:?}");

        // the public configuration lists only the active modules
        let (s, cfg) = call(&app, "GET", "/config", None).await;
        assert_eq!(s, StatusCode::OK, "{label}: {cfg}");
        let listed: Vec<&str> = cfg["modules"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        for m in &off {
            assert!(!listed.contains(&m.as_str()), "{label}: {m} in /config");
        }

        let core_ok = [
            ("GET", "/blogs/diario", None),
            ("GET", "/blogs/diario/posts", None),
            ("GET", "/blogs/diario/posts/primo", None),
            ("GET", "/blogs/diario/search?q=ciao", None),
            ("GET", "/seo/sitemap-entries", None),
            ("GET", "/blogs/diario/sitemap", None),
            ("GET", "/footer", None),
            ("GET", "/users/me", Some(anna_t.as_str())),
            ("GET", "/blogs/mine", Some(anna_t.as_str())),
            ("GET", "/users/me/posts", Some(anna_t.as_str())),
            ("GET", "/admin/modules", Some(root_t.as_str())),
            ("GET", "/admin/config", Some(root_t.as_str())),
        ];
        for (method, path, token) in core_ok {
            let (s, body) = call(&app, method, path, token).await;
            assert_eq!(s, StatusCode::OK, "{label}: {method} {path}: {body}");
        }
        let (s, body) = call(&app, "GET", &format!("/posts/{post_id}"), None).await;
        assert_eq!(s, StatusCode::OK, "{label}: post: {body}");

        // the routes of the modules that are off do not exist; nothing answers 5xx
        let optional_routes = [
            "/blogs/diario/overview",
            "/blogs/diario/graph",
            "/blogs/diario/bibliography",
            "/blogs/diario/publications",
            "/blogs/diario/pages",
            "/blogs/diario/comments",
            "/blogs/diario/newsletter/settings",
            "/blogs/diario/layouts",
            "/blogs/diario/snippets",
            "/legal/privacy",
            "/admin/blog-domains",
        ];
        for path in optional_routes {
            for token in [None, Some(anna_t.as_str()), Some(root_t.as_str())] {
                let (s, body) = call(&app, "GET", path, token).await;
                assert!(!s.is_server_error(), "{label}: GET {path}: {s} {body}");
            }
        }
    }
    env.teardown().await;
}
