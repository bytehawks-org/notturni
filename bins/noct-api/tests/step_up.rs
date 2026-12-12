//! Step-up for sensitive operations: `POST /admin/step-up` and the `X-Noct-Step-Up` header. The requests
//! start from `Env::send`: `Env::call` would add a valid token by itself.

mod common;

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use noct_auth_mfa::totp;
use noct_core::{STEP_UP_HEADER, issue_step_up_token, security::otp::derive_otp};
use serde_json::{Value, json};
use uuid::Uuid;

const PASSWORD: &str = "synthetic-Passw0rd!";
const API: &str = "/admin/step-up";

async fn call(
    env: &Env,
    method: Method,
    path: &str,
    who: Uuid,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(t) = token {
        req = req.header(STEP_UP_HEADER, t);
    }
    let (status, _, json) = env.send(req.body(Body::from(body.to_string())).unwrap()).await;
    (status, json)
}

async fn step_up(env: &Env, who: Uuid, body: Value) -> (StatusCode, Value) {
    call(env, Method::POST, API, who, None, body).await
}

async fn user_with_password(env: &Env, name: &str, role: &str) -> Uuid {
    let id = env.user(name, role).await;
    sqlx::query("UPDATE users SET hashed_password = $2 WHERE id = $1")
        .bind(id)
        .bind(noct_security::password::hash_password(PASSWORD).unwrap())
        .execute(&env.pool)
        .await
        .unwrap();
    id
}

async fn token_for(env: &Env, who: Uuid) -> String {
    let (s, j) = step_up(env, who, json!({"password": PASSWORD})).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    assert_eq!(j["expires_in"], 300);
    j["step_up_token"].as_str().unwrap().to_string()
}

async fn audit_rows(env: &Env) -> Vec<(String, Value)> {
    sqlx::query_as("SELECT action, payload FROM audit_log WHERE action LIKE 'admin.step_up%' ORDER BY occurred_at, id")
        .fetch_all(&env.pool)
        .await
        .unwrap()
}

fn assert_required(label: &str, (status, body): (StatusCode, Value)) {
    assert_eq!((status, body["code"].as_str()), (StatusCode::FORBIDDEN, Some("step_up_required")), "{label}: {body}");
}

/// Resets the request limits (the tests allow only a few).
fn fresh_limits(env: &mut Env) {
    let mut state = env.state.clone();
    state.limiter = noct_core::RateLimiter::new(noct_core::Services::in_memory(&env.storage_dir).0.cache);
    env.app = noct_api::app(&env.registry, &env.enabled, state);
}

/// The protected routes with a body that passes validation.
fn protected(other: Uuid) -> Vec<(Method, String, Value)> {
    let smtp = json!({"host": "127.0.0.1", "port": 1, "security": "none", "user": null, "from": "a@example.com"});
    let storage = json!({"endpoint_url": "https://127.0.0.1:1", "access_key_id": "test",
        "secret_access_key": "synthetic-s", "bucket_avatars": "aaa", "bucket_content": "ccc", "bucket_audit": "lll"});
    let backup = json!({"bucket": "dumps", "endpoint_url": "https://127.0.0.1:1", "access_key_id": "test",
        "secret_access_key": "synthetic-s"});
    let sso = json!({"client_id": "id", "client_secret": "synthetic-s"});
    let s = |p: &str| format!("/admin/settings/{p}");
    vec![
        (Method::PUT, s("smtp"), smtp.clone()),
        (Method::DELETE, s("smtp"), json!({})),
        (Method::POST, s("smtp/test"), smtp),
        (Method::PUT, s("storage"), storage.clone()),
        (Method::DELETE, s("storage"), json!({})),
        (Method::POST, s("storage/test"), storage),
        (Method::PUT, s("backup-s3"), backup.clone()),
        (Method::DELETE, s("backup-s3"), json!({})),
        (Method::POST, s("backup-s3/test"), backup),
        (Method::PUT, s("sso/google"), sso),
        (Method::DELETE, s("sso/google"), json!({})),
        (Method::PUT, s("turnstile"), json!({"site_key": "site-key", "secret_key": "synthetic-s"})),
        (Method::DELETE, s("turnstile"), json!({})),
        (Method::POST, format!("/admin/users/{other}/reset-password"), json!({})),
        (Method::PATCH, format!("/admin/users/{other}"), json!({"platform_role": "super_admin", "note": "prova"})),
    ]
}

#[tokio::test]
async fn every_protected_route_needs_a_valid_token_of_the_caller() {
    let mut env = setup(&[], &[]).await;
    let root = user_with_password(&env, "root", "super_admin").await;
    let second = user_with_password(&env, "second", "super_admin").await;
    let anna = env.user("anna", "utente").await;
    let secret = env.state.config.jwt_secret.clone();
    let now = noct_core::Timestamp::now().unix();

    let theirs = token_for(&env, second).await;
    let expired = issue_step_up_token(secret.as_bytes(), root, None, false, now - 301);
    let forged = issue_step_up_token(b"another-synthetic-secret-of-32-bytes!", root, None, false, now);
    let access = env.access_token(root);
    // issued, then the password changes
    let stale = token_for(&env, root).await;
    sqlx::query("UPDATE users SET credentials_changed_at = now() WHERE id = $1")
        .bind(root)
        .execute(&env.pool)
        .await
        .unwrap();

    for (method, path, body) in protected(anna) {
        for (label, token) in [
            ("none", None),
            ("garbage", Some("not-a-token")),
            ("other user", Some(theirs.as_str())),
            ("expired", Some(expired.as_str())),
            ("wrong key", Some(forged.as_str())),
            ("access token", Some(access.as_str())),
            ("before password change", Some(stale.as_str())),
        ] {
            fresh_limits(&mut env);
            let got = call(&env, method.clone(), &path, root, token, body.clone()).await;
            assert_required(&format!("{method} {path} {label}"), got);
        }
    }
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM instance_settings").fetch_one(&env.pool).await.unwrap();
    assert_eq!(rows, 0);
    assert!(env.mailer.sent().is_empty());

    // the step-up token is not an access token
    let req = Request::get("/api/v1/auth/me")
        .header(header::AUTHORIZATION, format!("Bearer {theirs}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(env.send(req).await.0, StatusCode::UNAUTHORIZED);

    // with a valid token every route reaches its logic (409, 400, 200...: not the step-up)
    // the access token must be newer than the change of credentials
    let token = token_for(&env, root).await;
    for (method, path, body) in protected(anna) {
        fresh_limits(&mut env);
        let (s, j) = call(&env, method.clone(), &path, root, Some(&token), body).await;
        assert!(j["code"].is_null() && s != StatusCode::FORBIDDEN && !s.is_server_error(), "{method} {path}: {s} {j}");
    }
    let role: String = sqlx::query_scalar("SELECT platform_role::text FROM users WHERE id = $1")
        .bind(anna)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(role, "super_admin");
    env.teardown().await;
}

#[tokio::test]
async fn reads_saved_tests_and_ordinary_user_changes_need_no_token() {
    let env = setup(&[], &[]).await;
    let root = env.user("root", "super_admin").await;
    let anna = env.user("anna", "utente").await;
    for path in ["smtp", "storage", "backup-s3", "sso", "turnstile"] {
        let path = format!("/admin/settings/{path}");
        assert_eq!(call(&env, Method::GET, &path, root, None, json!({})).await.0, StatusCode::OK, "{path}");
    }
    // without a body the proof uses the settings in use
    for path in ["smtp/test", "storage/test", "backup-s3/test"] {
        let (_, j) = call(&env, Method::POST, &format!("/admin/settings/{path}"), root, None, json!({})).await;
        assert!(j["code"].is_null(), "{path}: {j}");
    }
    let url = format!("/admin/users/{anna}");
    for body in [json!({"platform_role": "moderatore", "note": "prova"}), json!({"is_active": false, "note": "prova"})]
    {
        assert_eq!(call(&env, Method::PATCH, &url, root, None, body).await.0, StatusCode::OK);
    }
    env.teardown().await;
}

#[tokio::test]
async fn removing_or_deactivating_a_super_admin_needs_the_token() {
    let env = setup(&[], &[]).await;
    let root = user_with_password(&env, "root", "super_admin").await;
    let second = env.user("second", "super_admin").await;
    let admin = env.user("capo", "amministratore").await;
    let url = format!("/admin/users/{second}");
    for body in [json!({"platform_role": "utente", "note": "prova"}), json!({"is_active": false, "note": "prova"})] {
        assert_required("super admin", call(&env, Method::PATCH, &url, root, None, body.clone()).await);
        // an Administrator stays refused, without a step-up prompt
        let (s, j) = call(&env, Method::PATCH, &url, admin, None, body).await;
        assert_eq!((s, j["code"].as_str()), (StatusCode::FORBIDDEN, None));
    }
    let (s, j) = step_up(&env, admin, json!({"password": PASSWORD})).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{j}");
    let token = token_for(&env, root).await;
    let body = json!({"platform_role": "utente", "is_active": false, "note": "prova"});
    assert_eq!(call(&env, Method::PATCH, &url, root, Some(&token), body).await.0, StatusCode::OK);
    env.teardown().await;
}

#[tokio::test]
async fn the_password_is_checked_audited_without_secrets_and_required_even_for_sso_accounts() {
    let env = setup(&[], &[]).await;
    let root = user_with_password(&env, "root", "super_admin").await;
    let sso = env.user("esterno", "super_admin").await;

    let (s, j) = step_up(&env, root, json!({"password": "synthetic-wrong"})).await;
    assert_eq!((s, j["code"].as_str()), (StatusCode::BAD_REQUEST, Some("step_up_failed")));
    for bad in
        [json!({"password": 918273645}), json!({"password": PASSWORD, "code": 918273645}), json!({"password": ""})]
    {
        let (s, j) = step_up(&env, root, bad).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{j}");
        assert!(!j.to_string().contains("918273645"), "{j}");
    }
    assert!(step_up(&env, root, json!({})).await.0.is_client_error());
    let (s, j) = step_up(&env, sso, json!({"password": PASSWORD})).await;
    assert_eq!((s, j["code"].as_str()), (StatusCode::FORBIDDEN, Some("step_up_no_password")));
    let token = token_for(&env, root).await;

    let rows = audit_rows(&env).await;
    let seen: Vec<(&str, Option<&str>)> = rows.iter().map(|(a, p)| (a.as_str(), p["reason"].as_str())).collect();
    assert_eq!(
        seen,
        [
            ("admin.step_up_failed", Some("password")),
            ("admin.step_up_failed", Some("no_password")),
            ("admin.step_up_succeeded", None),
        ]
    );
    let all: String = sqlx::query_scalar("SELECT coalesce(string_agg(a::text, ' '), '') FROM audit_log a")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert!(!all.contains(PASSWORD) && !all.contains("synthetic-wrong") && !all.contains(&token), "{all}");
    env.teardown().await;
}

/// The code of the app `ahead` steps after the current one.
fn code(secret: &str, ahead: u64) -> String {
    let step = totp::step_at(noct_core::Timestamp::now().unix()) + ahead;
    totp::hotp(&totp::base32_decode(secret).unwrap(), step)
}

#[tokio::test]
async fn totp_accounts_need_a_fresh_code() {
    let env = setup(&["auth_mfa"], &[]).await;
    let root = user_with_password(&env, "root", "super_admin").await;
    let without = token_for(&env, root).await;
    let (_, setup_) = env.post("/auth/mfa/totp/setup", Some(root), json!({})).await;
    let secret = setup_["secret"].as_str().unwrap().to_string();
    let used = code(&secret, 0);
    let (s, e) = env.post("/auth/mfa/totp/confirm", Some(root), json!({"code": used})).await;
    assert_eq!(s, StatusCode::NO_CONTENT, "{e}");
    // a token issued without a second factor is no longer valid
    let got = call(&env, Method::DELETE, "/admin/settings/smtp", root, Some(&without), json!({})).await;
    assert_required("issued before MFA", got);

    for body in [json!({"password": PASSWORD}), json!({"password": PASSWORD, "code": "  "})] {
        let (s, j) = step_up(&env, root, body).await;
        assert_eq!((s, j), (StatusCode::ACCEPTED, json!({"code_required": true, "method": "totp"})));
    }
    let fresh = code(&secret, 1);
    // with the wrong password the code is not consumed
    let (s, _) = step_up(&env, root, json!({"password": "synthetic-wrong", "code": fresh})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    for bad in ["abcdef", used.as_str()] {
        let (s, j) = step_up(&env, root, json!({"password": PASSWORD, "code": bad})).await;
        assert_eq!((s, j["code"].as_str()), (StatusCode::BAD_REQUEST, Some("step_up_failed")), "{bad}");
    }
    let (s, j) = step_up(&env, root, json!({"password": PASSWORD, "code": fresh})).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    let token = j["step_up_token"].as_str().unwrap();
    let (s, _) = call(&env, Method::DELETE, "/admin/settings/smtp", root, Some(token), json!({})).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = step_up(&env, root, json!({"password": PASSWORD, "code": fresh})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "codice TOTP riusato");
    let all = format!("{:?}", audit_rows(&env).await);
    assert!(!all.contains(&fresh) && !all.contains(&used) && !all.contains(&secret), "{all}");

    // turning off the second-factor module requires step-up
    let disable = "/admin/modules/auth_mfa/disable";
    assert_required("disable", call(&env, Method::POST, disable, root, None, json!({})).await);
    let (s, j) = call(&env, Method::POST, disable, root, Some(token), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    env.teardown().await;
}

#[tokio::test]
async fn email_mfa_sends_a_single_use_code() {
    let env = setup(&["auth_mfa"], &[]).await;
    let root = user_with_password(&env, "root", "super_admin").await;
    sqlx::query("INSERT INTO mfa_settings (user_id, method) VALUES ($1, 'email')")
        .bind(root)
        .execute(&env.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET mfa_enabled = true WHERE id = $1").bind(root).execute(&env.pool).await.unwrap();

    // without the password no code is sent
    assert_eq!(step_up(&env, root, json!({"password": "synthetic-wrong"})).await.0, StatusCode::BAD_REQUEST);
    let count = "SELECT count(*) FROM mfa_email_codes";
    assert_eq!(sqlx::query_scalar::<_, i64>(count).fetch_one(&env.pool).await.unwrap(), 0);
    let (s, j) = step_up(&env, root, json!({"password": PASSWORD})).await;
    assert_eq!((s, j["method"].as_str()), (StatusCode::ACCEPTED, Some("email")));
    let id: Uuid = sqlx::query_scalar("SELECT id FROM mfa_email_codes WHERE consumed_at IS NULL")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    let sent = derive_otp(env.state.config.jwt_secret.as_bytes(), noct_auth_mfa::PURPOSE_MFA_EMAIL, id);
    let wrong = if sent == "000000" { "000001" } else { "000000" };
    assert_eq!(step_up(&env, root, json!({"password": PASSWORD, "code": wrong})).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(step_up(&env, root, json!({"password": PASSWORD, "code": sent})).await.0, StatusCode::OK);
    assert_eq!(step_up(&env, root, json!({"password": PASSWORD, "code": sent})).await.0, StatusCode::BAD_REQUEST);
    env.teardown().await;
}

#[tokio::test]
async fn saved_mfa_is_never_skipped_when_its_module_is_off() {
    let env = setup(&[], &[]).await;
    let root = user_with_password(&env, "root", "super_admin").await;
    sqlx::query("UPDATE users SET mfa_enabled = true WHERE id = $1").bind(root).execute(&env.pool).await.unwrap();
    for body in [json!({"password": PASSWORD}), json!({"password": PASSWORD, "code": "123456"})] {
        let (s, j) = step_up(&env, root, body).await;
        assert_eq!((s, j["code"].as_str()), (StatusCode::FORBIDDEN, Some("step_up_factor_unavailable")));
        assert!(j["step_up_token"].is_null());
    }
    assert_eq!(audit_rows(&env).await[0].1["reason"], "factor_unavailable");
    env.teardown().await;
}

async fn from_ip(env: &Env, who: Uuid, ip: [u8; 4]) -> StatusCode {
    let mut req = Request::post(format!("/api/v1{API}"))
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"password": "synthetic-wrong"}).to_string()))
        .unwrap();
    req.extensions_mut().insert(ConnectInfo(std::net::SocketAddr::from((ip, 4000))));
    env.send(req).await.0
}

#[tokio::test]
async fn attempts_are_limited_per_user_and_per_ip() {
    let env = setup(&[], &[]).await;
    let a = user_with_password(&env, "a", "super_admin").await;
    let b = user_with_password(&env, "b", "super_admin").await;
    let c = user_with_password(&env, "c", "super_admin").await;
    // per user, even changing IP
    for i in 0..10 {
        assert_eq!(from_ip(&env, a, [192, 0, 2, i]).await, StatusCode::BAD_REQUEST);
    }
    assert_eq!(from_ip(&env, a, [192, 0, 2, 200]).await, StatusCode::TOO_MANY_REQUESTS);
    // the right password does not get past the limit
    assert_eq!(step_up(&env, a, json!({"password": PASSWORD})).await.0, StatusCode::TOO_MANY_REQUESTS);
    // per IP, between different users
    for who in [b, c] {
        for _ in 0..10 {
            assert_eq!(from_ip(&env, who, [198, 51, 100, 1]).await, StatusCode::BAD_REQUEST);
        }
    }
    let d = user_with_password(&env, "d", "super_admin").await;
    assert_eq!(from_ip(&env, d, [198, 51, 100, 1]).await, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(from_ip(&env, d, [198, 51, 100, 2]).await, StatusCode::BAD_REQUEST);
    assert!(audit_rows(&env).await.iter().any(|(_, p)| p["reason"] == "rate_limited"));
    env.teardown().await;
}

#[tokio::test]
async fn cors_allows_the_step_up_header() {
    let env = setup(&[], &[]).await;
    let req = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/v1/admin/settings/smtp")
        .header(header::ORIGIN, "http://localhost:3000")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "PUT")
        .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "authorization,x-noct-step-up")
        .body(Body::empty())
        .unwrap();
    let (_, headers, _) = env.send(req).await;
    let allowed = headers[header::ACCESS_CONTROL_ALLOW_HEADERS].to_str().unwrap();
    assert!(allowed.contains("x-noct-step-up"), "{allowed}");
    env.teardown().await;
}

// ---- change of a Super Admin's second factor ----------------------------------------------------------------

/// Enables TOTP; returns the secret. `step_up` goes with both calls.
async fn enrol_totp_with(env: &Env, who: Uuid, step_up: Option<&str>) -> String {
    let (s, j) = call(env, Method::POST, "/auth/mfa/totp/setup", who, step_up, json!({})).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    let secret = j["secret"].as_str().unwrap().to_string();
    let body = json!({"code": code(&secret, 0)});
    let (s, j) = call(env, Method::POST, "/auth/mfa/totp/confirm", who, step_up, body).await;
    assert_eq!(s, StatusCode::NO_CONTENT, "{j}");
    secret
}

/// First setup without a step-up header: other roles, and a Super Admin without a password (SSO only).
async fn enrol_totp(env: &Env, who: Uuid) -> String {
    enrol_totp_with(env, who, None).await
}

/// First setup of a Super Admin with a password: a password-only step-up is required, so a stolen session
/// cannot enrol its own factor.
async fn enrol_totp_super_admin(env: &Env, who: Uuid) -> String {
    assert_required("first setup", call(env, Method::POST, "/auth/mfa/totp/setup", who, None, json!({})).await);
    let token = token_for(env, who).await;
    enrol_totp_with(env, who, Some(&token)).await
}

/// Saved secret, pending secret, method and number of email codes: what the MFA routes change.
async fn mfa_state(env: &Env, who: Uuid) -> (Option<String>, Option<String>, Option<String>, i64) {
    sqlx::query_as(
        "SELECT method::text, totp_secret, pending_totp_secret,
                (SELECT count(*) FROM mfa_email_codes WHERE user_id = $1)
         FROM mfa_settings WHERE user_id = $1",
    )
    .bind(who)
    .fetch_one(&env.pool)
    .await
    .unwrap()
}

fn mfa_changes() -> [(&'static str, Value); 4] {
    [
        ("/auth/mfa/totp/setup", json!({})),
        ("/auth/mfa/totp/confirm", json!({"code": "000000"})),
        ("/auth/mfa/email/setup", json!({})),
        ("/auth/mfa/email/confirm", json!({"code": "000000"})),
    ]
}

#[tokio::test]
async fn a_super_admin_with_mfa_needs_the_token_to_change_the_factor() {
    let mut env = setup(&["auth_mfa"], &[]).await;
    let root = user_with_password(&env, "root", "super_admin").await;
    // first setup: password-only token
    let secret = enrol_totp_super_admin(&env, root).await;
    let before = mfa_state(&env, root).await;
    for (path, body) in mfa_changes() {
        fresh_limits(&mut env);
        assert_required(path, call(&env, Method::POST, path, root, None, body.clone()).await);
        assert_required(path, call(&env, Method::POST, path, root, Some("not-a-token"), body).await);
    }
    assert_eq!(mfa_state(&env, root).await, before);

    // with the token it moves to email
    fresh_limits(&mut env);
    let body = json!({"password": PASSWORD, "code": code(&secret, 1)});
    let (s, j) = step_up(&env, root, body).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    let token = j["step_up_token"].as_str().unwrap();
    let (s, j) = call(&env, Method::POST, "/auth/mfa/totp/setup", root, Some(token), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    let next = j["secret"].as_str().unwrap().to_string();
    let body = json!({"code": code(&next, 0)});
    let (s, j) = call(&env, Method::POST, "/auth/mfa/totp/confirm", root, Some(token), body).await;
    assert_eq!(s, StatusCode::NO_CONTENT, "{j}");
    let (s, j) = call(&env, Method::POST, "/auth/mfa/email/setup", root, Some(token), json!({})).await;
    assert_eq!(s, StatusCode::ACCEPTED, "{j}");
    let id: Uuid = sqlx::query_scalar("SELECT id FROM mfa_email_codes WHERE consumed_at IS NULL")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    let sent = derive_otp(env.state.config.jwt_secret.as_bytes(), noct_auth_mfa::PURPOSE_MFA_EMAIL, id);
    // even with the right code the token is needed, and the code is not consumed
    let body = json!({"code": sent});
    let path = "/auth/mfa/email/confirm";
    assert_required(path, call(&env, Method::POST, path, root, None, body.clone()).await);
    let (s, j) = call(&env, Method::POST, path, root, Some(token), body).await;
    assert_eq!(s, StatusCode::NO_CONTENT, "{j}");
    assert_eq!(mfa_state(&env, root).await.0.as_deref(), Some("email"));
    // attiva via email: stessa regola
    for (path, body) in mfa_changes() {
        fresh_limits(&mut env);
        assert_required(path, call(&env, Method::POST, path, root, None, body).await);
    }
    env.teardown().await;
}

#[tokio::test]
async fn other_roles_change_their_factor_without_a_token() {
    let env = setup(&["auth_mfa"], &[]).await;
    for (name, role) in [("anna", "utente"), ("capo", "amministratore"), ("mod", "moderatore")] {
        let who = env.user(name, role).await;
        enrol_totp(&env, who).await;
        enrol_totp(&env, who).await;
        let (s, j) = call(&env, Method::POST, "/auth/mfa/email/setup", who, None, json!({})).await;
        assert_eq!(s, StatusCode::ACCEPTED, "{role}: {j}");
        let (_, j) = call(&env, Method::POST, "/auth/mfa/email/confirm", who, None, json!({"code": "x"})).await;
        assert!(j["code"].is_null(), "{role}: {j}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn a_super_admin_cannot_disable_mfa_without_a_code_even_when_configured_so() {
    let env = setup(&["auth_mfa"], &[("NOCT_MFA_DISABLE_REQUIRES_CODE", "false")]).await;
    let root = env.user("root", "super_admin").await;
    let secret = enrol_totp(&env, root).await;
    let path = "/auth/mfa/disable";
    let (s, j) = call(&env, Method::POST, path, root, None, json!({})).await;
    assert_eq!((s, j["method"].as_str()), (StatusCode::ACCEPTED, Some("totp")), "{j}");
    // a step-up token does not replace the code
    let token = env.step_up_token(root).await.unwrap();
    assert_eq!(call(&env, Method::POST, path, root, Some(&token), json!({})).await.0, StatusCode::ACCEPTED);
    let (s, _) = call(&env, Method::POST, path, root, None, json!({"code": "abcdef"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(mfa_state(&env, root).await.0.as_deref(), Some("totp"));
    let (s, j) = call(&env, Method::POST, path, root, None, json!({"code": code(&secret, 1)})).await;
    assert_eq!(s, StatusCode::NO_CONTENT, "{j}");

    // MFA marked as active but without a method: nothing to verify, so it is refused
    sqlx::query("UPDATE users SET mfa_enabled = true WHERE id = $1").bind(root).execute(&env.pool).await.unwrap();
    let (s, j) = call(&env, Method::POST, path, root, None, json!({})).await;
    assert_eq!((s, j["code"].as_str()), (StatusCode::FORBIDDEN, Some("step_up_factor_unavailable")), "{j}");
    let enabled: bool = sqlx::query_scalar("SELECT mfa_enabled FROM users WHERE id = $1")
        .bind(root)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert!(enabled);
    env.teardown().await;
}

// ---- segnalazioni, configurazione di piattaforma, promozione ad amministratore ------------------------------------

#[tokio::test]
async fn deactivating_a_super_admin_owner_from_reports_needs_the_token() {
    let env = setup(&["reports"], &[]).await;
    let root = env.user("root", "super_admin").await;
    let second = env.user("second", "super_admin").await;
    let admin = env.user("capo", "amministratore").await;
    let anna = env.user("anna", "utente").await;
    let theirs = env.blog("second-blog", second, "public").await;
    let ordinary = env.blog("anna-blog", anna, "public").await;
    let url = |id: Uuid| format!("/admin/blogs/{id}/action");
    let body = json!({"action": "deactivate_owner", "note": "prova"});
    let active = |id: Uuid| {
        sqlx::query_scalar::<_, bool>("SELECT is_active FROM users WHERE id = $1").bind(id).fetch_one(&env.pool)
    };

    assert_required("reports", call(&env, Method::POST, &url(theirs), root, None, body.clone()).await);
    assert!(active(second).await.unwrap());
    let (s, j) = call(&env, Method::POST, &url(theirs), admin, None, body.clone()).await;
    assert_eq!((s, j["code"].as_str()), (StatusCode::FORBIDDEN, None), "{j}");
    // the other actions and the ordinary owners stay as before
    let dismiss = json!({"action": "dismiss", "note": "prova"});
    assert_eq!(call(&env, Method::POST, &url(theirs), root, None, dismiss).await.0, StatusCode::OK);
    let (s, j) = call(&env, Method::POST, &url(ordinary), admin, None, body.clone()).await;
    assert_eq!(s, StatusCode::OK, "{j}");

    let token = env.step_up_token(root).await.unwrap();
    let (s, j) = call(&env, Method::POST, &url(theirs), root, Some(&token), body).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    assert!(!active(second).await.unwrap());
    env.teardown().await;
}

#[tokio::test]
async fn platform_config_and_promotion_to_administrator_need_the_token() {
    let env = setup(&[], &[]).await;
    let root = env.user("root", "super_admin").await;
    let admin = env.user("capo", "amministratore").await;
    let anna = env.user("anna", "utente").await;
    let user_url = format!("/admin/users/{anna}");
    let config = json!({"max_blogs_per_user": 7});
    let promote = json!({"platform_role": "amministratore", "note": "prova"});

    assert_required("config", call(&env, Method::PATCH, "/admin/config", root, None, config.clone()).await);
    assert_required("promote", call(&env, Method::PATCH, &user_url, root, None, promote.clone()).await);
    let (s, j) = call(&env, Method::GET, "/admin/config", root, None, json!({})).await;
    assert_eq!(s, StatusCode::OK);
    assert_ne!(j["max_blogs_per_user"], 7);
    // the other roles stay refused, without a step-up prompt
    for (path, body) in [("/admin/config", &config), (user_url.as_str(), &promote)] {
        let (s, j) = call(&env, Method::PATCH, path, admin, None, body.clone()).await;
        assert_eq!((s, j["code"].as_str()), (StatusCode::FORBIDDEN, None), "{path}: {j}");
    }
    let token = env.step_up_token(root).await.unwrap();
    let (s, j) = call(&env, Method::PATCH, "/admin/config", root, Some(&token), config).await;
    assert_eq!((s, j["max_blogs_per_user"].as_i64()), (StatusCode::OK, Some(7)), "{j}");
    let (s, j) = call(&env, Method::PATCH, &user_url, root, Some(&token), promote).await;
    assert_eq!((s, j["platform_role"].as_str()), (StatusCode::OK, Some("amministratore")), "{j}");
    env.teardown().await;
}
