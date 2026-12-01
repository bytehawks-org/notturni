//! `solo`: two-step reader sign-up (email first, then code, username and password), and moderation of a
//! reader's first comments.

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
const SECRET: &str = "s3cret";

/// Fake Turnstile: accepts the token `good` with the secret `s3cret`.
async fn turnstile() -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/siteverify", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { return };
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut buf = vec![0u8; 4096];
                loop {
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    data.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&data).to_string();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let len = head
                            .to_lowercase()
                            .split("content-length:")
                            .nth(1)
                            .and_then(|r| r.split_whitespace().next())
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(0);
                        if body.len() >= len {
                            break;
                        }
                    }
                }
                let text = String::from_utf8_lossy(&data);
                let ok = text.contains("response=good") && text.contains(&format!("secret={SECRET}"));
                let body = if ok { "{\"success\":true}" } else { "{\"success\":false}" };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });
    url
}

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

/// `solo` with SMTP, a captcha and an owner; the sign-up is enabled through the admin API. The captcha is a
/// platform setting: it works with the `comments` module too, but does not need it.
async fn world_with(modules: &[&str]) -> (Env, Uuid) {
    let verify = turnstile().await;
    let configure = move |config: &mut Config| {
        smtp(config);
        config.turnstile_secret_key = Some(SECRET.into());
        config.turnstile_verify_url = Some(verify.clone());
    };
    let env = setup_configured(modules, &[SOLO], &configure).await;
    let owner = env.user("anna", "super_admin").await;
    let (status, body) = env.patch("/admin/config", Some(owner), json!({"reader_signup_enabled": true})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["reader_signup_enabled"], true);
    (env, owner)
}

async fn world() -> (Env, Uuid) {
    world_with(MODULES).await
}

/// Step 1 body.
fn request(email: &str) -> Value {
    json!({"email": email, "captcha_token": "good"})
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

/// Step 2 body.
fn verification(email: &str, code: &str) -> Value {
    verification_as(email, code, "rita")
}

fn verification_as(email: &str, code: &str, username: &str) -> Value {
    json!({"email": email, "code": code, "username": username, "password": PASSWORD})
}

async fn count(env: &Env, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&env.pool).await.unwrap()
}

/// POST from a given client address.
async fn post_from(env: &Env, ip: [u8; 4], path: &str, body: Value) -> (StatusCode, Value) {
    let mut req = axum::http::Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1{path}"))
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body.to_string()))
        .unwrap();
    req.extensions_mut().insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((ip, 4000))));
    let (status, _, json) = env.send(req).await;
    (status, json)
}

/// Request a code and read it back from the pending row (the mail is not needed).
async fn code_for(env: &Env, email: &str) -> String {
    assert_eq!(env.post(SIGNUP, None, request(email)).await.0, StatusCode::ACCEPTED);
    otp(env, pending(env, email).await.unwrap())
}

#[tokio::test]
async fn off_by_default_and_needs_smtp_and_a_captcha() {
    let verify = turnstile().await;
    let with_captcha = move |c: &mut Config| {
        smtp(c);
        c.turnstile_secret_key = Some(SECRET.into());
        c.turnstile_verify_url = Some(verify.clone());
    };
    let env = setup_configured(MODULES, &[SOLO], &with_captcha).await;
    let owner = env.user("anna", "super_admin").await;
    assert_eq!(env.get("/config", None).await.1["reader_signup_enabled"], false);
    let admin = env.get("/admin/config", Some(owner)).await.1;
    assert_eq!(admin["reader_signup_enabled"], false);
    assert_eq!(admin["infrastructure"]["captcha"], true);
    assert!(!admin.to_string().contains(SECRET), "the secret is never returned");
    assert_eq!(env.post(SIGNUP, None, request("rita@example.com")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(env.post(VERIFY, None, verification("rita@example.com", "000000")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(count(&env, "SELECT count(*) FROM reader_signups").await, 0);
    env.teardown().await;

    // SMTP but no captcha secret: cannot be enabled, and a stored flag keeps the feature off
    let env = setup_configured(MODULES, &[SOLO], &smtp).await;
    let owner = env.user("anna", "super_admin").await;
    assert_eq!(env.get("/admin/config", Some(owner)).await.1["infrastructure"]["captcha"], false);
    let (status, body) = env.patch("/admin/config", Some(owner), json!({"reader_signup_enabled": true})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(detail(&body).contains("captcha"), "{body}");
    sqlx::query("UPDATE platform_config SET reader_signup_enabled = TRUE").execute(&env.pool).await.unwrap();
    assert_eq!(env.get("/config", None).await.1["reader_signup_enabled"], false);
    assert_eq!(env.post(SIGNUP, None, request("rita@example.com")).await.0, StatusCode::FORBIDDEN);
    env.teardown().await;

    // a captcha but no SMTP
    let only_captcha = |c: &mut Config| c.turnstile_secret_key = Some(SECRET.into());
    let env = setup_configured(MODULES, &[SOLO], &only_captcha).await;
    let owner = env.user("anna", "super_admin").await;
    let (status, body) = env.patch("/admin/config", Some(owner), json!({"reader_signup_enabled": true})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(detail(&body).contains("SMTP"), "{body}");
    sqlx::query("UPDATE platform_config SET reader_signup_enabled = TRUE").execute(&env.pool).await.unwrap();
    assert_eq!(env.get("/config", None).await.1["reader_signup_enabled"], false);
    assert_eq!(env.post(SIGNUP, None, request("rita@example.com")).await.0, StatusCode::FORBIDDEN);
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
    assert_eq!(env.post(SIGNUP, None, request("rita@example.com")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.post(VERIFY, None, verification("rita@example.com", "000000")).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn a_reader_signs_up_in_two_steps_and_stays_out_of_the_directory() {
    let (env, owner) = world().await;
    assert_eq!(env.get("/config", None).await.1["reader_signup_enabled"], true);
    let background = env.registry.start_background(&env.enabled, &env.state).await.unwrap();
    // step 1 takes only the email: no username and no password reach the server
    let (status, body) = env.post(SIGNUP, None, request(" Rita@Example.com ")).await;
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
    // the code is not stored in clear text, and the row holds no account data
    let leaks: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM noct_outbox WHERE payload::text LIKE $1)
              + (SELECT count(*) FROM reader_signups WHERE username IS NOT NULL OR hashed_password IS NOT NULL)",
    )
    .bind(format!("%\"{code}\"%"))
    .fetch_one(&env.pool)
    .await
    .unwrap();
    assert_eq!(leaks, 0);

    // step 2: code, username and password
    let (status, user) = env.post(VERIFY, None, verification("RITA@example.com", &code)).await;
    assert_eq!(status, StatusCode::CREATED, "{user}");
    assert_eq!(
        (user["username"].as_str(), user["is_reader"].as_bool(), user["platform_role"].as_str()),
        (Some("rita"), Some(true), Some("utente"))
    );
    assert_eq!(count(&env, "SELECT count(*) FROM reader_signups").await, 0);
    assert_eq!(count(&env, "SELECT count(*) FROM audit_log WHERE action = 'auth.reader_register'").await, 1);
    assert_eq!(count(&env, "SELECT count(*) FROM blog_memberships").await, 0);
    // readers are out of the directory (and the owner stays out too)
    assert_eq!(count(&env, "SELECT count(*) FROM users WHERE is_reader AND directory_listed").await, 0);
    let (status, listing) = env.get("/users", Some(owner)).await;
    assert_eq!(status, StatusCode::OK, "{listing}");
    assert!(!listing.to_string().contains("rita"), "{listing}");
    let login = env.post("/auth/login", None, json!({"email": "rita@example.com", "password": PASSWORD})).await;
    assert_eq!(login.0, StatusCode::OK, "{}", login.1);
    // the code is single use
    let again = verification_as("rita@example.com", &code, "rita2");
    assert_eq!(env.post(VERIFY, None, again).await.0, StatusCode::BAD_REQUEST);
    // owner registration rules do not change
    let register = json!({"username": "zeno", "email": "zeno@example.com", "password": PASSWORD});
    assert_eq!(env.post("/auth/register", None, register).await.0, StatusCode::CONFLICT);
    // disabling stops new requests
    env.patch("/admin/config", Some(owner), json!({"reader_signup_enabled": false})).await;
    assert_eq!(env.post(SIGNUP, None, request("ugo@example.com")).await.0, StatusCode::FORBIDDEN);
    background.stop().await;
    env.teardown().await;
}

#[tokio::test]
async fn a_reader_is_hidden_from_the_directory_even_if_listed() {
    let (env, owner) = world().await;
    let code = code_for(&env, "rita@example.com").await;
    assert_eq!(env.post(VERIFY, None, verification("rita@example.com", &code)).await.0, StatusCode::CREATED);
    sqlx::query("UPDATE users SET directory_listed = TRUE WHERE username = 'rita'").execute(&env.pool).await.unwrap();
    let (status, listing) = env.get("/users", Some(owner)).await;
    assert_eq!(status, StatusCode::OK, "{listing}");
    assert!(!listing.to_string().contains("rita"), "{listing}");
    env.teardown().await;
}

#[tokio::test]
async fn duplicate_email_is_hidden_and_duplicate_username_is_refused() {
    let (env, _) = world().await;
    let new = env.post(SIGNUP, None, request("rita@example.com")).await;
    let known = env.post(SIGNUP, None, request("anna@example.com")).await;
    assert_eq!((new.0, known.0), (StatusCode::ACCEPTED, StatusCode::ACCEPTED));
    assert_eq!(new.1, known.1);
    assert_eq!(pending(&env, "anna@example.com").await, None);
    assert_eq!(count(&env, "SELECT count(*) FROM noct_outbox WHERE payload::text LIKE '%signup_id%'").await, 1);
    // a taken username is a 409 at step 2, with a valid code or not
    let id = pending(&env, "rita@example.com").await.unwrap();
    let (status, body) = env.post(VERIFY, None, verification_as("rita@example.com", &otp(&env, id), "anna")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(
        env.post(VERIFY, None, verification_as("rita@example.com", "000000", "anna")).await.0,
        StatusCode::CONFLICT
    );
    // the request survives a refused username: the reader picks another one
    assert_eq!(pending(&env, "rita@example.com").await, Some(id));
    // taken between steps
    env.user("rita", "utente").await;
    sqlx::query("UPDATE users SET email = 'altra@example.com' WHERE username = 'rita'")
        .execute(&env.pool)
        .await
        .unwrap();
    let (status, body) = env.post(VERIFY, None, verification("rita@example.com", &otp(&env, id))).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    // the email registered between the steps
    sqlx::query("UPDATE users SET email = 'rita@example.com' WHERE username = 'rita'")
        .execute(&env.pool)
        .await
        .unwrap();
    let (status, body) = env.post(VERIFY, None, verification_as("rita@example.com", &otp(&env, id), "rita2")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(pending(&env, "rita@example.com").await, None);
    env.teardown().await;
}

#[tokio::test]
async fn username_and_password_policy_are_checked_without_counting_attempts() {
    let (env, _) = world().await;
    let email = "rita@example.com";
    let code = code_for(&env, email).await;
    let weak = json!({"email": email, "code": code, "username": "rita", "password": "corta"});
    assert_eq!(env.post(VERIFY, None, weak).await.0, StatusCode::BAD_REQUEST);
    let bad_name = json!({"email": email, "code": code, "username": "x", "password": PASSWORD});
    assert_eq!(env.post(VERIFY, None, bad_name).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(count(&env, "SELECT attempts::bigint FROM reader_signups").await, 0);
    assert_eq!(env.post(VERIFY, None, verification(email, &code)).await.0, StatusCode::CREATED);
    env.teardown().await;
}

#[tokio::test]
async fn a_pending_request_is_kept_and_its_code_resent_at_most_once_per_interval() {
    let (env, _) = world().await;
    let email = "rita@example.com";
    let outbox = "SELECT count(*) FROM noct_outbox WHERE payload::text LIKE '%signup_id%'";
    let first = pending_after(&env, email).await;
    assert_eq!(count(&env, outbox).await, 1);
    // again at once: same row, same code, no second mail, still 202
    let (status, _) = env.post(SIGNUP, None, request(email)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(pending(&env, email).await, Some(first));
    assert_eq!(count(&env, outbox).await, 1);
    // a wrong guess is not erased by a new request
    assert_eq!(env.post(VERIFY, None, verification(email, wrong(&otp(&env, first)))).await.0, StatusCode::BAD_REQUEST);
    // after the interval the same code is mailed again
    sqlx::query("UPDATE reader_signups SET last_sent_at = now() - interval '4 minutes'")
        .execute(&env.pool)
        .await
        .unwrap();
    assert_eq!(env.post(SIGNUP, None, request(email)).await.0, StatusCode::ACCEPTED);
    assert_eq!(pending(&env, email).await, Some(first));
    assert_eq!(count(&env, outbox).await, 2);
    assert_eq!(count(&env, "SELECT attempts::bigint FROM reader_signups").await, 1);
    env.teardown().await;
}

#[tokio::test]
async fn an_expired_request_is_replaced_with_a_new_code() {
    let (env, _) = world().await;
    let email = "rita@example.com";
    let outbox = "SELECT count(*) FROM noct_outbox WHERE payload::text LIKE '%signup_id%'";
    let first = pending_after(&env, email).await;
    let code = otp(&env, first);
    assert_eq!(env.post(VERIFY, None, verification(email, wrong(&code))).await.0, StatusCode::BAD_REQUEST);
    // new id, so a new code, and a clean counter
    sqlx::query("UPDATE reader_signups SET expires_at = now() - interval '1 second'").execute(&env.pool).await.unwrap();
    assert_eq!(env.post(SIGNUP, None, request(email)).await.0, StatusCode::ACCEPTED);
    let second = pending(&env, email).await.unwrap();
    assert_ne!(first, second);
    assert_eq!(count(&env, outbox).await, 2);
    assert_eq!(count(&env, "SELECT attempts::bigint FROM reader_signups").await, 0);
    env.teardown().await;
}

async fn pending_after(env: &Env, email: &str) -> Uuid {
    assert_eq!(env.post(SIGNUP, None, request(email)).await.0, StatusCode::ACCEPTED);
    pending(env, email).await.unwrap()
}

#[tokio::test]
async fn wrong_and_expired_codes_are_refused_with_one_message() {
    let (env, _) = world().await;
    let email = "rita@example.com";
    let id = pending_after(&env, email).await;
    let unknown = env.post(VERIFY, None, verification("nessuno@example.com", "000000")).await;
    assert_eq!(unknown.0, StatusCode::BAD_REQUEST);
    let (status, body) = env.post(VERIFY, None, verification(email, wrong(&otp(&env, id)))).await;
    assert_eq!((status, &body), (StatusCode::BAD_REQUEST, &unknown.1));
    sqlx::query("UPDATE reader_signups SET expires_at = now() - interval '1 second'").execute(&env.pool).await.unwrap();
    let (status, body) = env.post(VERIFY, None, verification(email, &otp(&env, id))).await;
    assert_eq!((status, &body), (StatusCode::BAD_REQUEST, &unknown.1));
    assert_eq!(count(&env, "SELECT count(*) FROM users").await, 1);
    env.teardown().await;
}

/// Attempt counting: only a wrong code counts, in a counter shared by every address (large bound), while the
/// guessing rate is limited per email + IP pair. A third party cannot use up the limits of the real owner of an
/// address, nor lock the owner out of a pending request with a few guesses.
#[tokio::test]
async fn attempts_are_counted_per_wrong_code_and_a_third_party_cannot_lock_the_owner_out() {
    let (env, _) = world().await;
    let email = "rita@example.com";
    let code = code_for(&env, email).await;
    let (attacker, owner) = ([192, 0, 2, 66], [192, 0, 2, 7]);

    // the attacker burns its own pair allowance (5 per 10 minutes) with wrong codes
    for _ in 0..5 {
        let (status, _) = post_from(&env, attacker, VERIFY, verification(email, wrong(&code))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    assert_eq!(count(&env, "SELECT attempts::bigint FROM reader_signups").await, 5);
    let (status, _) = post_from(&env, attacker, VERIFY, verification(email, wrong(&code))).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(count(&env, "SELECT attempts::bigint FROM reader_signups").await, 5, "a limited request is not counted");
    // another email from the same attacker is also its own pair
    let (status, _) = post_from(&env, attacker, VERIFY, verification("ugo@example.com", "000000")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // the owner, from another address, is not affected: the right code still works
    let (status, user) = post_from(&env, owner, VERIFY, verification(email, &code)).await;
    assert_eq!(status, StatusCode::CREATED, "{user}");
    env.teardown().await;
}

#[tokio::test]
async fn the_shared_attempt_bound_ends_a_request() {
    let (env, _) = world().await;
    let email = "rita@example.com";
    let code = code_for(&env, email).await;
    // below the bound: still valid
    sqlx::query("UPDATE reader_signups SET attempts = 49").execute(&env.pool).await.unwrap();
    assert_eq!(env.post(VERIFY, None, verification(email, wrong(&code))).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(count(&env, "SELECT attempts::bigint FROM reader_signups").await, 50);
    // at the bound even the right code is refused until the request expires
    assert_eq!(post_from(&env, [192, 0, 2, 9], VERIFY, verification(email, &code)).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(count(&env, "SELECT count(*) FROM users WHERE is_reader").await, 0);
    env.teardown().await;
}

#[tokio::test]
async fn requests_and_verifications_are_rate_limited() {
    let (env, _) = world().await;
    for _ in 0..3 {
        assert_eq!(env.post(SIGNUP, None, request("rita@example.com")).await.0, StatusCode::ACCEPTED);
    }
    let (status, _) = env.post(SIGNUP, None, request("rita@example.com")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    for _ in 0..5 {
        let (status, _) = env.post(VERIFY, None, verification("ugo@example.com", "000000")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (status, _) = env.post(VERIFY, None, verification("ugo@example.com", "000000")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    // per IP, across different addresses
    let mut statuses = Vec::new();
    for n in 0..11 {
        statuses.push(post_from(&env, [192, 0, 2, 70], SIGNUP, request(&format!("u{n}@example.com"))).await.0);
    }
    assert_eq!(statuses[..10], [StatusCode::ACCEPTED; 10]);
    assert_eq!(statuses[10], StatusCode::TOO_MANY_REQUESTS);
    // per IP on the verification, across different emails
    let mut statuses = Vec::new();
    for n in 0..21 {
        statuses.push(
            post_from(&env, [192, 0, 2, 71], VERIFY, verification(&format!("v{n}@example.com"), "000000")).await.0,
        );
    }
    assert_eq!(statuses[..20], [StatusCode::BAD_REQUEST; 20]);
    assert_eq!(statuses[20], StatusCode::TOO_MANY_REQUESTS);
    env.teardown().await;
}

#[tokio::test]
async fn concurrent_verifications_create_one_account() {
    let (env, _) = world().await;
    let email = "rita@example.com";
    let body = verification(email, &code_for(&env, email).await);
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
async fn the_captcha_is_required_and_does_not_depend_on_the_comments_module() {
    // `comments` is off here: the secret is still the platform one
    let (env, _) = world_with(&["gdpr", "taxonomy"]).await;
    assert!(!env.state.module_enabled("comments"));
    let no_token = json!({"email": "rita@example.com"});
    assert_eq!(env.post(SIGNUP, None, no_token).await.0, StatusCode::BAD_REQUEST);
    let refused = json!({"email": "rita@example.com", "captcha_token": "bad"});
    assert_eq!(env.post(SIGNUP, None, refused).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(count(&env, "SELECT count(*) FROM reader_signups").await, 0);
    assert_eq!(env.post(SIGNUP, None, request("rita@example.com")).await.0, StatusCode::ACCEPTED);
    assert_eq!(count(&env, "SELECT count(*) FROM reader_signups").await, 1);
    env.teardown().await;

    // an unreachable verification endpoint fails closed
    let down = |c: &mut Config| {
        smtp(c);
        c.turnstile_secret_key = Some(SECRET.into());
        c.turnstile_verify_url = Some("http://127.0.0.1:1/siteverify".into());
    };
    let env = setup_configured(MODULES, &[SOLO], &down).await;
    let owner = env.user("anna", "super_admin").await;
    env.patch("/admin/config", Some(owner), json!({"reader_signup_enabled": true})).await;
    assert_eq!(env.post(SIGNUP, None, request("rita@example.com")).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(count(&env, "SELECT count(*) FROM reader_signups").await, 0);
    env.teardown().await;
}

#[tokio::test]
async fn expired_requests_are_purged_by_the_scheduled_job() {
    let (env, _) = world().await;
    assert!(env.registry.schedules(&env.enabled).iter().any(|s| s.name == "auth.purge_reader_signups"));
    env.post(SIGNUP, None, request("rita@example.com")).await;
    env.post(SIGNUP, None, request("ugo@example.com")).await;
    sqlx::query("UPDATE reader_signups SET expires_at = now() - interval '1 second' WHERE email = 'rita@example.com'")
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

/// A published post of a public blog owned by `owner`.
async fn published(env: &Env, owner: Uuid) -> String {
    env.blog("diario", owner, "public").await;
    let (status, post) =
        env.post("/blogs/diario/posts", Some(owner), json!({"slug": "uno", "title": "Uno", "content": "x"})).await;
    assert_eq!(status, StatusCode::CREATED, "{post}");
    let post = post["id"].as_str().unwrap().to_string();
    assert_eq!(env.post(&format!("/posts/{post}/publish"), Some(owner), json!({})).await.0, StatusCode::OK);
    post
}

async fn a_reader(env: &Env, name: &str) -> Uuid {
    let id = env.user(name, "utente").await;
    sqlx::query("UPDATE users SET is_reader = TRUE WHERE id = $1").bind(id).execute(&env.pool).await.unwrap();
    id
}

#[tokio::test]
async fn a_reader_comment_is_moderated_until_three_are_approved() {
    let (env, owner) = world().await;
    let post = published(&env, owner).await;
    let rita = a_reader(&env, "rita").await;
    let url = format!("/posts/{post}/comments");
    let comment = |who: Uuid| env.post(&url, Some(who), json!({"content": "Ciao"}));
    let approve = |id: String| {
        let env = &env;
        async move { env.post(&format!("/comments/{id}/approve"), Some(owner), json!({})).await.0 }
    };

    // no captcha for a signed-in reader
    let (status, first) = comment(rita).await;
    assert_eq!((status, first["status"].as_str()), (StatusCode::CREATED, Some("pending")), "{first}");
    assert_eq!(env.get(&url, None).await.1, json!([]));
    assert_eq!(env.get(&url, Some(rita)).await.1, json!([]));
    assert_eq!(env.get("/users/rita/comments", None).await.1, json!([]));
    assert_eq!(env.get(&format!("{url}/pending"), Some(owner)).await.1.as_array().unwrap().len(), 1);
    assert_eq!(env.get("/blogs/diario/comments", Some(owner)).await.1.as_array().unwrap().len(), 1);
    assert_eq!(env.get("/admin/comments", Some(owner)).await.1.as_array().unwrap().len(), 1);

    // a rejected comment does not count as approval
    let id = first["id"].as_str().unwrap();
    assert_eq!(env.post(&format!("/comments/{id}/reject"), Some(owner), json!({})).await.0, StatusCode::OK);
    // approvals one by one: pending after 0, 1 and 2 approved, published from the third
    let mut approved = 0;
    for _ in 0..3 {
        let (_, next) = comment(rita).await;
        assert_eq!(next["status"], "pending", "{approved} approved");
        assert_eq!(approve(next["id"].as_str().unwrap().to_string()).await, StatusCode::OK);
        approved += 1;
    }
    assert_eq!(approved, 3);
    assert_eq!(comment(rita).await.1["status"], "approved");
    assert_eq!(env.get(&url, None).await.1.as_array().unwrap().len(), 4);

    // other signed-in users: unchanged
    let ugo = env.user("ugo", "utente").await;
    assert_eq!(comment(ugo).await.1["status"], "approved");
    env.teardown().await;
}

#[tokio::test]
async fn a_reader_has_a_per_user_comment_rate_limit() {
    let (env, owner) = world().await;
    let post = published(&env, owner).await;
    let (rita, ugo, bruno) =
        (a_reader(&env, "rita").await, a_reader(&env, "ugo").await, env.user("bruno", "utente").await);
    let url = format!("/posts/{post}/comments");
    for _ in 0..5 {
        assert_eq!(env.post(&url, Some(rita), json!({"content": "Ciao"})).await.0, StatusCode::CREATED);
    }
    let (status, _) = env.post(&url, Some(rita), json!({"content": "Ciao"})).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    // the limit is per user, and does not apply to other signed-in users
    assert_eq!(env.post(&url, Some(ugo), json!({"content": "Ciao"})).await.0, StatusCode::CREATED);
    for _ in 0..6 {
        assert_eq!(env.post(&url, Some(bruno), json!({"content": "Ciao"})).await.0, StatusCode::CREATED);
    }
    env.teardown().await;
}

#[tokio::test]
async fn erasing_an_account_removes_a_pending_request_for_its_email() {
    let (env, _) = world().await;
    env.post(SIGNUP, None, request("rita@example.com")).await;
    // the account appears later with the same address (e.g. created by the admin)
    let rita = env.user("rita", "utente").await;
    let (status, body) = env.delete_json("/users/me", Some(rita), json!({"confirm_username": "rita"})).await;
    assert!(status.is_success(), "{status} {body}");
    assert_eq!(pending(&env, "rita@example.com").await, None);
    env.teardown().await;
}
