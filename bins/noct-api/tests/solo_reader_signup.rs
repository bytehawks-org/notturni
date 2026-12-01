//! `solo`: reader sign-up with mandatory email verification, and moderation of a reader's first comments.

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use noct_core::{
    Config,
    mail::{SmtpConfig, SmtpSecurity},
    security::otp::derive_otp,
};
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

const PASSWORD: &str = "una-password-lunga-1";
const SIGNUP: &str = "/auth/reader/signup";
const VERIFY: &str = "/auth/reader/verify";
const SOLO: (&str, &str) = ("NOCT_DEPLOYMENT_MODE", "solo");
const MODULES: &[&str] = &["comments", "gdpr", "taxonomy"];

fn smtp(config: &mut Config) {
    config.smtp = Some(SmtpConfig {
        host: "smtp.example.com".into(),
        connect_addr: None,
        port: 25,
        security: SmtpSecurity::None,
        user: None,
        password: None,
        from: "noct@example.com".into(),
    });
}

/// `solo` with SMTP and an owner; the sign-up is enabled through the admin API.
async fn world(env: &[(&str, &str)]) -> (Env, Uuid) {
    let env = setup_configured(MODULES, &[&[SOLO], env].concat(), &smtp).await;
    let owner = env.user("anna", "super_admin").await;
    let (status, body) = env.patch("/admin/config", Some(owner), json!({"reader_signup_enabled": true})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["reader_signup_enabled"], true);
    (env, owner)
}

fn request(username: &str, email: &str) -> Value {
    json!({"username": username, "email": email, "password": PASSWORD})
}

async fn pending(env: &Env, email: &str) -> Option<Uuid> {
    sqlx::query_scalar("SELECT id FROM reader_signups WHERE email = $1")
        .bind(email)
        .fetch_optional(&env.pool)
        .await
        .unwrap()
}

fn otp(env: &Env, id: Uuid) -> String {
    derive_otp(env.state.config.jwt_secret.as_bytes(), "reader_signup", id)
}

fn wrong(code: &str) -> &'static str {
    if code == "000000" { "000001" } else { "000000" }
}

fn verification(email: &str, code: &str) -> Value {
    json!({"email": email, "code": code, "password": PASSWORD})
}

async fn count(env: &Env, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&env.pool).await.unwrap()
}

#[tokio::test]
async fn off_by_default_and_unavailable_without_smtp() {
    let env = setup_configured(MODULES, &[SOLO], &smtp).await;
    let owner = env.user("anna", "super_admin").await;
    assert_eq!(env.get("/config", None).await.1["reader_signup_enabled"], false);
    assert_eq!(env.get("/admin/config", Some(owner)).await.1["reader_signup_enabled"], false);
    assert_eq!(env.post(SIGNUP, None, request("rita", "rita@example.com")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(env.post(VERIFY, None, verification("rita@example.com", "000000")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(count(&env, "SELECT count(*) FROM reader_signups").await, 0);
    env.teardown().await;

    let env = setup(MODULES, &[SOLO]).await;
    let owner = env.user("anna", "super_admin").await;
    let (status, body) = env.patch("/admin/config", Some(owner), json!({"reader_signup_enabled": true})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    // a stored setting without SMTP (e.g. SMTP removed later) keeps the feature off
    sqlx::query("UPDATE platform_config SET reader_signup_enabled = TRUE").execute(&env.pool).await.unwrap();
    assert_eq!(env.get("/config", None).await.1["reader_signup_enabled"], false);
    assert_eq!(env.post(SIGNUP, None, request("rita", "rita@example.com")).await.0, StatusCode::FORBIDDEN);
    env.teardown().await;
}

#[tokio::test]
async fn the_feature_does_not_exist_in_platform_mode() {
    let env = setup_configured(MODULES, &[], &smtp).await;
    let root = env.user("root", "super_admin").await;
    let (status, body) = env.patch("/admin/config", Some(root), json!({"reader_signup_enabled": true})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(env.get("/admin/config", Some(root)).await.1.get("reader_signup_enabled").is_none());
    sqlx::query("UPDATE platform_config SET reader_signup_enabled = TRUE").execute(&env.pool).await.unwrap();
    assert_eq!(env.get("/config", None).await.1["reader_signup_enabled"], false);
    assert_eq!(env.post(SIGNUP, None, request("rita", "rita@example.com")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.post(VERIFY, None, verification("rita@example.com", "000000")).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn a_reader_signs_up_after_verifying_the_email() {
    let (env, owner) = world(&[]).await;
    assert_eq!(env.get("/config", None).await.1["reader_signup_enabled"], true);
    let background = env.registry.start_background(&env.enabled, &env.state).await.unwrap();
    let (status, body) = env.post(SIGNUP, None, request("rita", " Rita@Example.com ")).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(count(&env, "SELECT count(*) FROM users").await, 1, "no user before the verification");
    for _ in 0..100 {
        if !env.mailer.sent().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let sent = env.mailer.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, ["rita@example.com"]);
    let code: String = sent[0].text.split_whitespace().skip_while(|w| *w != "è:").nth(1).unwrap().to_string();
    assert_eq!(code, otp(&env, pending(&env, "rita@example.com").await.unwrap()));
    // neither the code nor the password is stored in clear text
    let leaks: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM noct_outbox WHERE payload::text LIKE $1 OR payload::text LIKE $2)
              + (SELECT count(*) FROM reader_signups WHERE hashed_password = $3)",
    )
    .bind(format!("%\"{code}\"%"))
    .bind(format!("%{PASSWORD}%"))
    .bind(PASSWORD)
    .fetch_one(&env.pool)
    .await
    .unwrap();
    assert_eq!(leaks, 0);

    let (status, user) = env.post(VERIFY, None, verification("RITA@example.com", &code)).await;
    assert_eq!(status, StatusCode::CREATED, "{user}");
    assert_eq!(
        (user["username"].as_str(), user["is_reader"].as_bool(), user["platform_role"].as_str()),
        (Some("rita"), Some(true), Some("utente"))
    );
    assert_eq!(count(&env, "SELECT count(*) FROM reader_signups").await, 0);
    assert_eq!(count(&env, "SELECT count(*) FROM audit_log WHERE action = 'auth.reader_register'").await, 1);
    assert_eq!(count(&env, "SELECT count(*) FROM blog_memberships").await, 0);
    let login = env.post("/auth/login", None, json!({"email": "rita@example.com", "password": PASSWORD})).await;
    assert_eq!(login.0, StatusCode::OK, "{}", login.1);
    // the code is single use
    assert_eq!(env.post(VERIFY, None, verification("rita@example.com", &code)).await.0, StatusCode::BAD_REQUEST);
    // owner registration rules do not change
    let register = json!({"username": "zeno", "email": "zeno@example.com", "password": PASSWORD});
    assert_eq!(env.post("/auth/register", None, register).await.0, StatusCode::CONFLICT);
    // disabling stops new requests
    env.patch("/admin/config", Some(owner), json!({"reader_signup_enabled": false})).await;
    assert_eq!(env.post(SIGNUP, None, request("ugo", "ugo@example.com")).await.0, StatusCode::FORBIDDEN);
    background.stop().await;
    env.teardown().await;
}

#[tokio::test]
async fn duplicate_email_is_hidden_and_duplicate_username_is_refused() {
    let (env, _) = world(&[]).await;
    let new = env.post(SIGNUP, None, request("rita", "rita@example.com")).await;
    let known = env.post(SIGNUP, None, request("ugo", "anna@example.com")).await;
    assert_eq!((new.0, known.0), (StatusCode::ACCEPTED, StatusCode::ACCEPTED));
    assert_eq!(new.1, known.1);
    assert_eq!(pending(&env, "anna@example.com").await, None);
    assert_eq!(count(&env, "SELECT count(*) FROM noct_outbox WHERE payload::text LIKE '%signup_id%'").await, 1);
    // a taken username gives the same answer for a known and an unknown email
    for email in ["anna@example.com", "ivo@example.com"] {
        assert_eq!(env.post(SIGNUP, None, request("anna", email)).await.0, StatusCode::CONFLICT);
    }
    // taken between request and verification
    let id = pending(&env, "rita@example.com").await.unwrap();
    env.user("rita", "utente").await;
    sqlx::query("UPDATE users SET email = 'altra@example.com' WHERE username = 'rita'")
        .execute(&env.pool)
        .await
        .unwrap();
    let (status, body) = env.post(VERIFY, None, verification("rita@example.com", &otp(&env, id))).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    // the email registered between request and verification
    sqlx::query("UPDATE users SET email = 'rita@example.com' WHERE username = 'rita'")
        .execute(&env.pool)
        .await
        .unwrap();
    let (status, body) = env.post(VERIFY, None, verification("rita@example.com", &otp(&env, id))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(pending(&env, "rita@example.com").await, None);
    env.teardown().await;
}

#[tokio::test]
async fn wrong_replaced_and_expired_codes_are_refused() {
    let (env, _) = world(&[]).await;
    let email = "rita@example.com";
    env.post(SIGNUP, None, request("rita", email)).await;
    let first = pending(&env, email).await.unwrap();
    // someone else replaces the request: neither code works with the first password
    let other = json!({"username": "rita", "email": email, "password": "password-di-un-altro-1"});
    assert_eq!(env.post(SIGNUP, None, other).await.0, StatusCode::ACCEPTED);
    let second = pending(&env, email).await.unwrap();
    assert_ne!(first, second);
    let unknown = env.post(VERIFY, None, verification("nessuno@example.com", "000000")).await;
    for code in [otp(&env, first), otp(&env, second), wrong(&otp(&env, second)).to_string()] {
        let (status, body) = env.post(VERIFY, None, verification(email, &code)).await;
        assert_eq!((status, &body), (StatusCode::BAD_REQUEST, &unknown.1));
    }
    sqlx::query("UPDATE reader_signups SET expires_at = now() - interval '1 second', attempts = 0")
        .execute(&env.pool)
        .await
        .unwrap();
    let body = json!({"email": email, "code": otp(&env, second), "password": "password-di-un-altro-1"});
    assert_eq!(env.post(VERIFY, None, body).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(count(&env, "SELECT count(*) FROM users").await, 1);
    env.teardown().await;
}

#[tokio::test]
async fn attempts_on_one_request_are_limited() {
    let (env, _) = world(&[]).await;
    let email = "rita@example.com";
    env.post(SIGNUP, None, request("rita", email)).await;
    let code = otp(&env, pending(&env, email).await.unwrap());
    for _ in 0..5 {
        assert_eq!(env.post(VERIFY, None, verification(email, wrong(&code))).await.0, StatusCode::BAD_REQUEST);
    }
    assert_eq!(count(&env, "SELECT attempts::bigint FROM reader_signups").await, 5);
    assert_eq!(env.post(VERIFY, None, verification(email, &code)).await.0, StatusCode::BAD_REQUEST);
    env.teardown().await;
}

#[tokio::test]
async fn requests_and_verifications_are_rate_limited() {
    let (env, _) = world(&[]).await;
    for _ in 0..3 {
        assert_eq!(env.post(SIGNUP, None, request("rita", "rita@example.com")).await.0, StatusCode::ACCEPTED);
    }
    let (status, _) = env.post(SIGNUP, None, request("rita", "rita@example.com")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    for _ in 0..10 {
        let (status, _) = env.post(VERIFY, None, verification("ugo@example.com", "000000")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (status, _) = env.post(VERIFY, None, verification("ugo@example.com", "000000")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    // per IP, across different addresses
    let from_ip = |n: usize| {
        let mut req = axum::http::Request::builder()
            .method(Method::POST)
            .uri(format!("/api/v1{SIGNUP}"))
            .header("content-type", "application/json")
            .body(axum::body::Body::from(request(&format!("u{n}x"), &format!("u{n}@example.com")).to_string()))
            .unwrap();
        req.extensions_mut().insert(axum::extract::ConnectInfo(std::net::SocketAddr::from(([192, 0, 2, 7], 4000))));
        req
    };
    let mut statuses = Vec::new();
    for n in 0..11 {
        statuses.push(env.send(from_ip(n)).await.0);
    }
    assert_eq!(statuses[..10], [StatusCode::ACCEPTED; 10]);
    assert_eq!(statuses[10], StatusCode::TOO_MANY_REQUESTS);
    env.teardown().await;
}

#[tokio::test]
async fn concurrent_verifications_create_one_account() {
    let (env, _) = world(&[]).await;
    let email = "rita@example.com";
    env.post(SIGNUP, None, request("rita", email)).await;
    let body = verification(email, &otp(&env, pending(&env, email).await.unwrap()));
    let results = tokio::join!(
        env.post(VERIFY, None, body.clone()),
        env.post(VERIFY, None, body.clone()),
        env.post(VERIFY, None, body.clone()),
        env.post(VERIFY, None, body.clone()),
    );
    let mut statuses = [results.0.0, results.1.0, results.2.0, results.3.0];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::CREATED, StatusCode::BAD_REQUEST, StatusCode::BAD_REQUEST, StatusCode::BAD_REQUEST]
    );
    assert_eq!(count(&env, "SELECT count(*) FROM users WHERE is_reader").await, 1);
    env.teardown().await;
}

#[tokio::test]
async fn a_configured_captcha_is_required() {
    // unreachable verification endpoint: the check fails closed
    let (env, _) = world(&[
        ("NOCT_TURNSTILE_SECRET_KEY", "s3cret"),
        ("NOCT_TURNSTILE_VERIFY_URL", "http://127.0.0.1:1/siteverify"),
    ])
    .await;
    let mut body = request("rita", "rita@example.com");
    assert_eq!(env.post(SIGNUP, None, body.clone()).await.0, StatusCode::BAD_REQUEST);
    body["captcha_token"] = json!("good");
    assert_eq!(env.post(SIGNUP, None, body).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(count(&env, "SELECT count(*) FROM reader_signups").await, 0);
    env.teardown().await;
}

#[tokio::test]
async fn expired_requests_are_purged_by_the_scheduled_job() {
    let (env, _) = world(&[]).await;
    assert!(env.registry.schedules(&env.enabled).iter().any(|s| s.name == "auth.purge_reader_signups"));
    env.post(SIGNUP, None, request("rita", "rita@example.com")).await;
    env.post(SIGNUP, None, request("ugo", "ugo@example.com")).await;
    sqlx::query("UPDATE reader_signups SET expires_at = now() - interval '1 second' WHERE username = 'rita'")
        .execute(&env.pool)
        .await
        .unwrap();
    // the first run of the scheduler queues every job
    let background = env.registry.start_background(&env.enabled, &env.state).await.unwrap();
    for _ in 0..200 {
        if pending(&env, "rita@example.com").await.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(pending(&env, "rita@example.com").await, None);
    assert!(pending(&env, "ugo@example.com").await.is_some());
    background.stop().await;
    env.teardown().await;
}

#[tokio::test]
async fn a_reader_comment_is_moderated_until_the_first_approval() {
    let (env, owner) = world(&[]).await;
    env.blog("diario", owner, "public").await;
    let (status, post) =
        env.post("/blogs/diario/posts", Some(owner), json!({"slug": "uno", "title": "Uno", "content": "x"})).await;
    assert_eq!(status, StatusCode::CREATED, "{post}");
    let post = post["id"].as_str().unwrap().to_string();
    assert_eq!(env.post(&format!("/posts/{post}/publish"), Some(owner), json!({})).await.0, StatusCode::OK);
    let rita = env.user("rita", "utente").await;
    sqlx::query("UPDATE users SET is_reader = TRUE WHERE id = $1").bind(rita).execute(&env.pool).await.unwrap();
    let url = format!("/posts/{post}/comments");
    let comment = |who: Uuid| env.post(&url, Some(who), json!({"content": "Ciao"}));

    // no captcha for a signed-in reader
    let (status, first) = comment(rita).await;
    assert_eq!((status, first["status"].as_str()), (StatusCode::CREATED, Some("pending")), "{first}");
    assert_eq!(comment(rita).await.1["status"], "pending");
    assert_eq!(env.get(&url, None).await.1, json!([]));
    assert_eq!(env.get(&url, Some(rita)).await.1, json!([]));
    assert_eq!(env.get("/users/rita/comments", None).await.1, json!([]));
    assert_eq!(env.get(&format!("{url}/pending"), Some(owner)).await.1.as_array().unwrap().len(), 2);
    assert_eq!(env.get("/blogs/diario/comments", Some(owner)).await.1.as_array().unwrap().len(), 2);
    assert_eq!(env.get("/admin/comments", Some(owner)).await.1.as_array().unwrap().len(), 2);

    // a rejected comment does not count as approval
    let id = first["id"].as_str().unwrap();
    assert_eq!(env.post(&format!("/comments/{id}/reject"), Some(owner), json!({})).await.0, StatusCode::OK);
    let (_, next) = comment(rita).await;
    assert_eq!(next["status"], "pending");
    let id = next["id"].as_str().unwrap();
    assert_eq!(env.post(&format!("/comments/{id}/approve"), Some(owner), json!({})).await.0, StatusCode::OK);
    assert_eq!(comment(rita).await.1["status"], "approved");
    assert_eq!(env.get(&url, None).await.1.as_array().unwrap().len(), 2);

    // other signed-in users: unchanged
    let ugo = env.user("ugo", "utente").await;
    assert_eq!(comment(ugo).await.1["status"], "approved");
    env.teardown().await;
}

#[tokio::test]
async fn erasing_an_account_removes_a_pending_request_for_its_email() {
    let (env, _) = world(&[]).await;
    env.post(SIGNUP, None, request("rita", "rita@example.com")).await;
    // the account appears later with the same address (e.g. created by the admin)
    let rita = env.user("rita", "utente").await;
    let (status, body) = env.delete_json("/users/me", Some(rita), json!({"confirm_username": "rita"})).await;
    assert!(status.is_success(), "{status} {body}");
    assert_eq!(pending(&env, "rita@example.com").await, None);
    env.teardown().await;
}
