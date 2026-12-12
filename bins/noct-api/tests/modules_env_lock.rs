//! Modules fixed by the environment (`NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED`): reapplied at every
//! start-up over the state saved from the web UI, with their dependencies, and locked in `/admin/modules`.

use axum::http::StatusCode;
use noct_core::Timestamp;
use std::sync::Arc;
use uuid::Uuid;

struct Fresh {
    url: String,
    admin: sqlx::PgPool,
    name: String,
}

impl Fresh {
    async fn new() -> Fresh {
        let admin_url = std::env::var("NOCT_TEST_DATABASE_URL").expect("NOCT_TEST_DATABASE_URL non impostata");
        let admin = sqlx::postgres::PgPoolOptions::new().max_connections(2).connect(&admin_url).await.unwrap();
        let name = format!("noct_lock_{}", Uuid::new_v4().simple());
        sqlx::query(&format!("CREATE DATABASE {name}")).execute(&admin).await.unwrap();
        Fresh { url: format!("{}/{name}", admin_url.rsplit_once('/').unwrap().0), admin, name }
    }

    fn env(&self, vars: &[(&str, &str)]) -> noct_api::EnvFn {
        let mut all = vec![
            ("NOCT_DATABASE_URL".to_string(), self.url.clone()),
            ("NOCT_JWT_SECRET".to_string(), "x".repeat(40)),
            ("NOCT_LOCAL_STORAGE_BASE_PATH".to_string(), std::env::temp_dir().join(&self.name).display().to_string()),
        ];
        all.extend(vars.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        Arc::new(move |k| all.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()))
    }

    async fn drop(self) {
        sqlx::query(&format!("DROP DATABASE {} WITH (FORCE)", self.name)).execute(&self.admin).await.unwrap();
    }
}

async fn call(app: &axum::Router, path: &str, token: &str, step_up: &str) -> (StatusCode, serde_json::Value) {
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let method = if path.ends_with("/enable") || path.ends_with("/disable") { "POST" } else { "GET" };
    let req = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header(noct_core::STEP_UP_HEADER, step_up)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null))
}

#[tokio::test]
async fn the_environment_fixes_modules_over_the_web_ui() {
    let db = Fresh::new().await;
    // first installation: pages and legal on from NOCT_MODULES, nothing locked
    let rt = noct_api::bootstrap(db.env(&[("NOCT_MODULES", "pages,legal,wiki")])).await.unwrap();
    assert!(rt.state.module_enabled("legal") && rt.state.module_enabled("pages"));
    rt.state.db.close().await;

    // pages off by environment: legal (which needs it) goes off too; graph on by environment
    let rt = noct_api::bootstrap(db.env(&[
        ("NOCT_MODULES", "pages,legal,wiki"),
        ("NOCT_MODULES_DISABLED", "pages"),
        ("NOCT_MODULES_ENABLED", "graph"),
    ]))
    .await
    .unwrap();
    assert!(!rt.state.module_enabled("pages") && !rt.state.module_enabled("legal"));
    assert!(rt.state.module_enabled("graph") && rt.state.module_enabled("wiki"));

    let root: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, platform_role) VALUES ('root', 'root@example.com', 'super_admin') RETURNING id",
    )
    .fetch_one(&rt.state.db)
    .await
    .unwrap();
    let secret = rt.state.config.jwt_secret.as_bytes();
    let token = noct_core::security::jwt::encode(secret, "access", root, Timestamp::now().unix(), 900);
    let su = noct_core::issue_step_up_token(secret, root, None, false, Timestamp::now().unix());
    let app = noct_api::app(&rt.registry, &rt.enabled, rt.state.clone());

    let (s, list) = call(&app, "/admin/modules", &token, &su).await;
    assert_eq!(s, StatusCode::OK, "{list}");
    let locked = |name: &str| list.as_array().unwrap().iter().find(|m| m["name"] == name).unwrap()["locked"].clone();
    assert_eq!(locked("pages"), true);
    assert_eq!(locked("legal"), true, "chi dipende da un modulo spento dall'ambiente è bloccato");
    assert_eq!(locked("graph"), true);
    assert_eq!(locked("wiki"), false);

    // the web UI cannot change a locked module, the others stay free
    let (s, e) = call(&app, "/admin/modules/pages/enable", &token, &su).await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");
    let (s, e) = call(&app, "/admin/modules/graph/disable", &token, &su).await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");
    let (s, e) = call(&app, "/admin/modules/wiki/disable", &token, &su).await;
    assert_eq!(s, StatusCode::OK, "{e}");
    rt.state.db.close().await;

    // without the variables the modules go back to the web UI, from the last state
    let rt = noct_api::bootstrap(db.env(&[])).await.unwrap();
    assert!(!rt.state.module_enabled("pages") && rt.state.module_enabled("graph") && !rt.state.module_enabled("wiki"));
    rt.state.db.close().await;

    // contradictory lists stop the start-up with a clear error
    let err = noct_api::bootstrap(db.env(&[("NOCT_MODULES_ENABLED", "legal"), ("NOCT_MODULES_DISABLED", "pages")]))
        .await
        .err()
        .expect("avvio rifiutato");
    assert!(format!("{err:#}").contains("conflitto"), "{err:#}");
    let err = noct_api::bootstrap(db.env(&[("NOCT_MODULES_DISABLED", "users")])).await.err().expect("avvio rifiutato");
    assert!(format!("{err:#}").contains("core"), "{err:#}");
    db.drop().await;
}
