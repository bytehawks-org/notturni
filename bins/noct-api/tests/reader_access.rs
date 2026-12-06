//! Reader accounts (`users.is_reader`): authenticated routes are denied unless api.toml allows them.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

const MODULES: &[&str] =
    &["comments", "fragments", "discovery", "newsletter", "custom_domains", "gdpr", "auth_mfa", "taxonomy", "reports"];
const PASSWORD: &str = "una-password-lunga-1";

async fn reader(env: &Env, name: &str) -> Uuid {
    let id = env.user(name, "utente").await;
    sqlx::query("UPDATE users SET is_reader = TRUE WHERE id = $1").bind(id).execute(&env.pool).await.unwrap();
    id
}

/// One or more routes of each denied group. Public routes are not listed here.
fn denied_routes() -> Vec<(Method, String)> {
    let any = Uuid::new_v4();
    [
        (Method::POST, "/blogs".to_string()),
        (Method::GET, "/blogs/mine".into()),
        (Method::POST, "/blogs/diario/posts".into()),
        (Method::GET, "/blogs/diario/media".into()),
        (Method::POST, "/blogs/diario/media".into()),
        (Method::GET, "/users/me/media".into()),
        (Method::GET, "/users/me/fragments".into()),
        (Method::POST, format!("/posts/{any}/fragments")),
        (Method::GET, "/tokens".into()),
        (Method::POST, "/tokens".into()),
        (Method::GET, "/me/newsletter/smtp".into()),
        (Method::GET, "/blogs/diario/newsletter/smtp".into()),
        (Method::POST, "/users/me/domain".into()),
        (Method::GET, "/blogs/received-invitations".into()),
        (Method::POST, format!("/blogs/received-invitations/{any}/accept")),
        (Method::POST, "/blogs/diario/invitations".into()),
        // authenticated routes that nobody flagged
        (Method::GET, "/admin/comments".into()),
    ]
    .into()
}

#[tokio::test]
async fn a_reader_is_denied_every_unflagged_authenticated_route() {
    let env = setup(MODULES, &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let rita = reader(&env, "rita").await;

    for (method, path) in denied_routes() {
        let (status, body, _) = env.call(method.clone(), &path, Some(rita), Some(json!({}))).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "reader {method} {path}: {body}");
        let (status, body, _) = env.call(method.clone(), &path, Some(anna), Some(json!({}))).await;
        // `/admin/comments` stays forbidden to a normal user because of the platform role
        if path != "/admin/comments" {
            assert_ne!(status, StatusCode::FORBIDDEN, "normal user {method} {path}: {body}");
        }
        assert_ne!(status, StatusCode::UNAUTHORIZED, "normal user {method} {path}: {body}");
    }
    // the platform role does not lift the restriction
    sqlx::query("UPDATE users SET platform_role = 'super_admin' WHERE id = $1")
        .bind(rita)
        .execute(&env.pool)
        .await
        .unwrap();
    assert_eq!(env.get("/admin/comments", Some(rita)).await.0, StatusCode::FORBIDDEN);
    env.teardown().await;
}

#[tokio::test]
async fn a_reader_cannot_use_an_api_token_issued_before_the_marker() {
    let env = setup(MODULES, &[]).await;
    let anna = env.user("anna", "utente").await;
    let (status, created) = env.post("/tokens", Some(anna), json!({"name": "ci"})).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let token = created["token"].as_str().expect("plain token in the response").to_string();
    let list = || {
        Request::builder()
            .uri("/api/v1/tokens")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap()
    };
    assert_eq!(env.send(list()).await.0, StatusCode::OK);
    sqlx::query("UPDATE users SET is_reader = TRUE WHERE id = $1").bind(anna).execute(&env.pool).await.unwrap();
    assert_eq!(env.send(list()).await.0, StatusCode::UNAUTHORIZED);
    env.teardown().await;
}

#[tokio::test]
async fn a_reader_manages_the_own_account() {
    let env = setup(MODULES, &[]).await;
    let (status, user) = env
        .post("/auth/register", None, json!({"username": "rita", "email": "rita@example.com", "password": PASSWORD}))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{user}");
    assert_eq!(user["is_reader"], json!(false), "registration does not create readers");
    let rita = Uuid::parse_str(user["id"].as_str().unwrap()).unwrap();
    sqlx::query("UPDATE users SET is_reader = TRUE WHERE id = $1").bind(rita).execute(&env.pool).await.unwrap();

    // login, refresh and logout are public routes
    let login = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"email": "rita@example.com", "password": PASSWORD}).to_string()))
        .unwrap();
    let (status, cookies, session) = env.send(login).await;
    assert_eq!(status, StatusCode::OK, "{session}");
    let refresh = set_cookie_value(&cookies, "noct_refresh_token").expect("refresh cookie");
    let csrf = set_cookie_value(&cookies, "noct_csrf_token").expect("csrf cookie");
    let browser = |path: &str, refresh: &str, csrf: &str| {
        Request::builder()
            .method(Method::POST)
            .uri(format!("/api/v1{path}"))
            .header(header::COOKIE, format!("noct_refresh_token={refresh}; noct_csrf_token={csrf}"))
            .header("x-csrf-token", csrf)
            .body(Body::empty())
            .unwrap()
    };
    let (status, cookies, body) = env.send(browser("/auth/refresh", &refresh, &csrf)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let refresh = set_cookie_value(&cookies, "noct_refresh_token").expect("rotated refresh cookie");
    let csrf = set_cookie_value(&cookies, "noct_csrf_token").expect("rotated csrf cookie");
    assert_eq!(env.send(browser("/auth/logout", &refresh, &csrf)).await.0, StatusCode::NO_CONTENT);

    let (status, me) = env.get("/auth/me", Some(rita)).await;
    assert_eq!((status, &me["is_reader"]), (StatusCode::OK, &json!(true)), "{me}");
    let (status, body) = env.get("/users/me", Some(rita)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = env.patch("/users/me", Some(rita), json!({"bio": "I read."})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = env.get("/users/me/export-data", Some(rita)).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // these need more setup to succeed: the test proves that authorization lets them through
    for (method, path) in [
        (Method::POST, "/users/me/avatar"),
        (Method::DELETE, "/users/me/avatar"),
        (Method::POST, "/users/me/email/request"),
        (Method::POST, "/users/me/email/verify-current"),
        (Method::POST, "/users/me/email/verify-new"),
        (Method::DELETE, "/users/me/email/request"),
        (Method::POST, "/auth/mfa/totp/setup"),
        (Method::POST, "/auth/mfa/totp/confirm"),
        (Method::POST, "/auth/mfa/email/setup"),
        (Method::POST, "/auth/mfa/email/confirm"),
        (Method::POST, "/auth/mfa/disable"),
    ] {
        let (status, body, _) = env.call(method.clone(), path, Some(rita), Some(json!({}))).await;
        assert!(
            status != StatusCode::FORBIDDEN && status != StatusCode::UNAUTHORIZED,
            "{method} {path}: {status} {body}"
        );
    }

    let (status, body) = env
        .post(
            "/users/me/password",
            Some(rita),
            json!({"current_password": PASSWORD, "new_password": "un-altra-password-2"}),
        )
        .await;
    assert!(status.is_success(), "{status} {body}");
    let (status, body) = env.delete_json("/users/me", Some(rita), json!({"confirm_username": "rita"})).await;
    assert!(status.is_success(), "{status} {body}");
    env.teardown().await;
}

async fn published_post(env: &Env, owner: Uuid, space: &str) -> String {
    let (status, post) = env
        .post(&format!("/blogs/{space}/posts"), Some(owner), json!({"slug": "primo", "title": "Primo", "content": "x"}))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{post}");
    let id = post["id"].as_str().unwrap().to_string();
    let (status, body) = env.post(&format!("/posts/{id}/publish"), Some(owner), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    id
}

#[tokio::test]
async fn a_reader_sees_and_comments_members_spaces_but_not_private_ones() {
    let env = setup(MODULES, &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("circolo", anna, "members").await;
    env.blog("segreto", anna, "private").await;
    let rita = reader(&env, "rita").await;
    let members = published_post(&env, anna, "circolo").await;
    let private = published_post(&env, anna, "segreto").await;
    let comment: Value = json!({"content": "Bel post."});

    let (status, body) = env.get("/blogs/circolo", Some(rita)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = env.get(&format!("/posts/{members}/comments"), Some(rita)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = env.post(&format!("/posts/{members}/comments"), Some(rita), comment.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(env.get("/blogs/circolo", None).await.0, StatusCode::UNAUTHORIZED);

    assert_eq!(env.get("/blogs/segreto", Some(rita)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get(&format!("/posts/{private}/comments"), Some(rita)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.post(&format!("/posts/{private}/comments"), Some(rita), comment).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn a_reader_reports_and_follows_only_visible_content() {
    let env = setup(MODULES, &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("circolo", anna, "members").await;
    env.blog("segreto", anna, "private").await;
    let rita = reader(&env, "rita").await;
    let members = published_post(&env, anna, "circolo").await;
    let private = published_post(&env, anna, "segreto").await;
    let (status, draft) =
        env.post("/blogs/circolo/posts", Some(anna), json!({"slug": "bozza", "title": "Bozza", "content": "x"})).await;
    assert_eq!(status, StatusCode::CREATED, "{draft}");
    let draft = draft["id"].as_str().unwrap().to_string();
    let report = json!({"reason": "spam"});

    for path in ["/blogs/circolo/report".to_string(), format!("/posts/{members}/report")] {
        let (status, body) = env.post(&path, Some(rita), report.clone()).await;
        assert_eq!(status, StatusCode::CREATED, "{path}: {body}");
    }
    for path in
        ["/blogs/segreto/report".to_string(), format!("/posts/{private}/report"), format!("/posts/{draft}/report")]
    {
        let (status, body) = env.post(&path, Some(rita), report.clone()).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
        assert!(body.get("target_id").is_none(), "{body}");
    }

    // a comment report: readers report comments of content they can see (404 on hidden content)
    let (status, comment) =
        env.post(&format!("/posts/{private}/comments"), Some(anna), json!({"content": "mio"})).await;
    assert_eq!(status, StatusCode::CREATED, "{comment}");
    let comment = comment["id"].as_str().unwrap();
    let (status, body) = env.post(&format!("/comments/{comment}/report"), Some(rita), json!({"note": "x"})).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(body.get("content").is_none(), "{body}");
    let (status, shown) =
        env.post(&format!("/posts/{members}/comments"), Some(anna), json!({"content": "visibile"})).await;
    assert_eq!(status, StatusCode::CREATED, "{shown}");
    let shown = shown["id"].as_str().unwrap();
    let path = format!("/comments/{shown}/report");
    let (status, body) = env.post(&path, Some(rita), json!({"note": "offensivo"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // no moderator data and no author email for the reporter
    assert_eq!((&body["reported_to_platform"], &body["report_note"]), (&json!(false), &Value::Null), "{body}");
    assert!(body.get("author_email").is_none(), "{body}");
    // once per reporter
    assert_eq!(env.post(&path, Some(rita), json!({"note": "ancora"})).await.0, StatusCode::OK);
    let reports: i64 = sqlx::query_scalar("SELECT count(*) FROM comment_reports").fetch_one(&env.pool).await.unwrap();
    assert_eq!(reports, 1);
    let flagged: (bool, Option<String>) =
        sqlx::query_as("SELECT reported_to_platform, report_note FROM comments WHERE id = $1::uuid")
            .bind(shown)
            .fetch_one(&env.pool)
            .await
            .unwrap();
    assert_eq!(flagged, (true, Some("offensivo".to_string())));
    // not a pending comment, not an empty note, not a missing comment
    let (_, pending) = env.post(&format!("/posts/{members}/comments"), Some(rita), json!({"content": "mio"})).await;
    let own = format!("/comments/{}/report", pending["id"].as_str().unwrap());
    assert_eq!(env.post(&own, Some(rita), json!({"note": "x"})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.post(&path, Some(rita), json!({"note": " "})).await.0, StatusCode::BAD_REQUEST);
    let missing = format!("/comments/{}/report", Uuid::new_v4());
    assert_eq!(env.post(&missing, Some(rita), json!({"note": "x"})).await.0, StatusCode::NOT_FOUND);
    // a moderator sees the note
    let (_, queue) = env.get("/blogs/circolo/comments?reported=true", Some(anna)).await;
    assert_eq!(queue[0]["report_note"], "offensivo", "{queue}");

    assert_eq!(env.post("/blogs/circolo/follow", Some(rita), json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(env.post("/blogs/segreto/follow", Some(rita), json!({})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.delete("/blogs/segreto/follow", Some(rita)).await, StatusCode::NOT_FOUND);
    // a followed space that becomes private can still be left
    sqlx::query("UPDATE blogs SET visibility = 'private' WHERE slug = 'circolo'").execute(&env.pool).await.unwrap();
    assert_eq!(env.delete("/blogs/circolo/follow", Some(rita)).await, StatusCode::NO_CONTENT);

    assert_eq!(env.post("/users/anna/follow", Some(rita), json!({})).await.0, StatusCode::NO_CONTENT);
    let (status, feed) = env.get("/feed/posts?following=true", Some(rita)).await;
    assert_eq!((status, feed), (StatusCode::OK, json!([])), "following does not reveal hidden posts");
    assert_eq!(env.delete("/users/anna/follow", Some(rita)).await, StatusCode::NO_CONTENT);
    let (status, stats) = env.get("/users/me/follow-stats", Some(rita)).await;
    assert_eq!(status, StatusCode::OK, "{stats}");
    assert_eq!(stats["blogs"], json!([]));

    let (status, link) = env
        .post("/users/me/social-links", Some(rita), json!({"label": "Sito", "url": "https://example.com/rita"}))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{link}");
    let link = format!("/users/me/social-links/{}", link["id"].as_str().unwrap());
    assert_eq!(env.delete(&link, Some(anna)).await, StatusCode::NOT_FOUND);
    assert_eq!(env.delete(&link, Some(rita)).await, StatusCode::NO_CONTENT);
    env.teardown().await;
}

/// Pins the allowlist: a new `reader = true` flag must change this test on purpose.
#[test]
fn the_reader_allowlist_is_exactly_the_pinned_routes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut flagged = Vec::new();
    for dir in ["crates", "modules"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let Ok(manifest) = std::fs::read_to_string(entry.unwrap().path().join("api.toml")) else { continue };
            for route in manifest.split("[[route]]").skip(1) {
                if route.lines().any(|l| l.trim() == "reader = true") {
                    let id = route.lines().find_map(|l| l.strip_prefix("id = ")).expect("route id");
                    flagged.push(id.trim_matches('"').to_string());
                }
            }
        }
    }
    flagged.sort();
    let mut expected = [
        "me",
        "change_password",
        "get_my_profile",
        "update_my_profile",
        "upload_avatar",
        "delete_avatar",
        "request_email_change",
        "verify_current_email",
        "cancel_email_change",
        "verify_new_email",
        "setup_totp",
        "confirm_totp",
        "setup_email",
        "confirm_email",
        "disable_mfa",
        "export_my_data",
        "delete_my_account",
        "report_blog",
        "report_post",
        "report_comment",
        "follow_blog",
        "unfollow_blog",
        "blog_follow_status",
        "follow_user",
        "unfollow_user",
        "my_follow_stats",
        "update_follow_lists",
        "add_social_link",
        "delete_social_link",
    ];
    expected.sort();
    assert_eq!(flagged, expected);
}
