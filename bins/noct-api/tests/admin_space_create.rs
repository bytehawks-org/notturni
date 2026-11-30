//! `POST /admin/blogs`: an administrator creates a space with a short or reserved name for a registered user.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

fn space(slug: &str, owner: &str) -> Value {
    json!({"slug": slug, "title": format!("Spazio {slug}"), "owner": owner})
}

async fn spaces(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM blogs").fetch_one(&env.pool).await.unwrap()
}

#[tokio::test]
async fn only_platform_administrators_can_create() {
    let env = setup(&[], &[]).await;
    env.user("anna", "utente").await;
    let plain = env.user("bruno", "utente").await;
    let moderator = env.user("mod", "moderatore").await;
    let admin = env.user("capo", "amministratore").await;
    let root = env.user("root", "super_admin").await;

    let (s, _) = env.post("/admin/blogs", None, space("ab", "anna")).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    for who in [plain, moderator] {
        let (s, b) = env.post("/admin/blogs", Some(who), space("ab", "anna")).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{b}");
    }
    assert_eq!(spaces(&env).await, 0);
    for (who, slug) in [(admin, "ab"), (root, "cd")] {
        let (s, b) = env.post("/admin/blogs", Some(who), space(slug, "anna")).await;
        assert_eq!(s, StatusCode::CREATED, "{b}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn assigns_short_and_reserved_names_and_writes_the_audit_event() {
    let env = setup(&["comments", "pages"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let root = env.user("root", "super_admin").await;
    sqlx::query(
        "INSERT INTO platform_config (id, reserved_blog_names) VALUES (1, '{riservato}')
         ON CONFLICT (id) DO UPDATE SET reserved_blog_names = '{riservato}'",
    )
    .execute(&env.pool)
    .await
    .unwrap();

    // the owner is found by username or by email, whatever the letter case of the email
    let email: String =
        sqlx::query_scalar("SELECT email FROM users WHERE id = $1").bind(anna).fetch_one(&env.pool).await.unwrap();
    for (slug, owner) in
        [("a", "anna".to_string()), ("blog", email.clone()), ("journal", email.to_uppercase()), ("riservato", email)]
    {
        let (s, b) = env.post("/admin/blogs", Some(root), space(slug, &owner)).await;
        assert_eq!(s, StatusCode::CREATED, "{slug}: {b}");
        assert_eq!((b["slug"].as_str(), b["owner_username"].as_str()), (Some(slug), Some("anna")), "{b}");
    }
    // public routes and owner actions accept the short name
    assert_eq!(env.get("/blogs/a", None).await.0, StatusCode::OK);
    let (s, b) = env.patch("/blogs/a", Some(anna), json!({"title": "Nuovo"})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, b) = env.delete_json("/blogs/a", Some(anna), json!({"confirm_slug": "a"})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, b) = env.post("/blogs/a/restore", Some(anna), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let heir = env.user("erede", "utente").await;
    let id: Uuid = sqlx::query_scalar("SELECT id FROM blogs WHERE slug = 'a'").fetch_one(&env.pool).await.unwrap();
    env.member(id, heir, "co_autore").await;
    let (s, b) = env.post("/blogs/a/transfer", Some(anna), json!({"username": "erede"})).await;
    assert_eq!(s, StatusCode::OK, "{b}");

    let (actor, blog, payload): (Uuid, Uuid, Value) = sqlx::query_as(
        "SELECT actor_id, blog_id, payload FROM audit_log WHERE action = 'blog.admin_created' AND payload->>'slug' = 'a'",
    )
    .fetch_one(&env.pool)
    .await
    .unwrap();
    assert_eq!((actor, blog), (root, id));
    assert_eq!(payload, json!({"slug": "a", "owner": "anna", "owner_id": anna}));
    let self_service: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'blog.created'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(self_service, 0);
    env.teardown().await;
}

#[tokio::test]
async fn refuses_forbidden_names_bad_format_unknown_owner_and_duplicates() {
    let env = setup(&[], &[]).await;
    env.user("anna", "utente").await;
    let gone = env.user("spento", "utente").await;
    sqlx::query("UPDATE users SET is_active = false WHERE id = $1").bind(gone).execute(&env.pool).await.unwrap();
    let root = env.user("root", "super_admin").await;

    let long = "a".repeat(64);
    let infrastructure = ["www", "mail", "api", "admin", "s3", "monitor", "stats", "status"];
    let routes = ["search", "users", "login", "u", "p", "media", "storage", "_next"];
    for slug in infrastructure.into_iter().chain(routes).chain(["Maiuscolo", "-ab", "a.b", long.as_str()]) {
        let (s, b) = env.post("/admin/blogs", Some(root), space(slug, "anna")).await;
        assert!(matches!(s, StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY), "{slug}: {s} {b}");
    }
    for owner in ["nessuno", "nessuno@example.com", "spento"] {
        let (s, b) = env.post("/admin/blogs", Some(root), space("ab", owner)).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{owner}: {b}");
    }
    for (field, value) in [("kind", "forum"), ("visibility", "segreto")] {
        let mut body = space("ab", "anna");
        body[field] = json!(value);
        let (s, b) = env.post("/admin/blogs", Some(root), body).await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{field}: {b}");
    }
    assert_eq!(spaces(&env).await, 0);

    assert_eq!(env.post("/admin/blogs", Some(root), space("ab", "anna")).await.0, StatusCode::CREATED);
    let (s, b) = env.post("/admin/blogs", Some(root), space("ab", "root")).await;
    assert_eq!(s, StatusCode::CONFLICT, "{b}");
    assert_eq!(spaces(&env).await, 1);
    env.teardown().await;
}

#[tokio::test]
async fn owner_limit_holds_under_concurrency_and_self_service_rules_do_not_change() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let root = env.user("root", "super_admin").await;
    // 8 concurrent requests: the default limit is 5
    let results = futures::future::join_all(
        (0..8).map(|i| env.post("/admin/blogs", Some(root), space(&format!("a{i}"), "anna"))),
    )
    .await;
    assert_eq!(results.iter().filter(|(s, _)| *s == StatusCode::CREATED).count(), 5, "{results:?}");
    assert!(
        results
            .iter()
            .filter(|(s, _)| *s != StatusCode::CREATED)
            .all(|(s, b)| *s == StatusCode::BAD_REQUEST && detail(b).contains("@anna: Limite massimo di 5")),
        "{results:?}"
    );
    // the spaces count against the self-service limit too
    let (s, b) = env.post("/blogs", Some(anna), json!({"slug": "ancora-uno", "title": "T"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    // an administrator gets no relaxed rule on the self-service route, even with an `owner` field
    for slug in ["ab", "blog", "journal"] {
        let (s, b) = env.post("/blogs", Some(root), space(slug, "root")).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{slug}: {b}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn solo_mode_refuses_the_route() {
    let env = setup(&[], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    env.user("anna", "utente").await;
    let root = env.user("root", "super_admin").await;
    let (s, b) = env.post("/admin/blogs", Some(root), space("diario", "anna")).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    assert!(detail(&b).contains("solo"), "{b}");
    assert_eq!(spaces(&env).await, 0);
    env.teardown().await;
}
