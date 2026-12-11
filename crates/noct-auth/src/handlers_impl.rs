use crate::{
    AuthSettings,
    jobs::{PURPOSE_PASSWORD_RESET, PURPOSE_READER_SIGNUP},
    util::{
        REFRESH_COOKIE, clear_refresh_cookie, clear_session_cookies, cookie_value, hash_password, msg_bad_code,
        msg_bad_credentials, msg_inactive, set_session_cookies, verify_csrf, verify_dummy, verify_password,
    },
    *,
};
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use noct_audit::{AuditActor, Entry};
use noct_core::Timestamp;
use noct_core::{
    ApiError, AppState, RouteCtx, TokenOwner,
    bus::{Kind, outbox},
    http::turnstile,
    map_db_error,
    security::{
        constant_time_eq, jwt,
        otp::derive_otp,
        token::{generate_api_token, generate_refresh_token, sha256_hex},
        validate::{normalize_email, validate_email, validate_password_policy, validate_username},
    },
};
use serde_json::json;
use sqlx::{PgConnection, Row};
use std::time::Duration;
use uuid::Uuid;

const USER_OUT_SQL: &str = "SELECT id, username, email, display_name, mfa_enabled, platform_role::text AS platform_role, ui_locale, is_reader FROM users WHERE id = $1";

// Brute-force protection on login: per IP (bots trying many emails) and per email
// (targeted attempts from different IPs). Applied before the password is verified.
const LOGIN_IP_LIMIT: u32 = 20;
const LOGIN_EMAIL_LIMIT: u32 = 5;
const LOGIN_WINDOW: Duration = Duration::from_secs(300);
const RESET_IP_LIMIT: u32 = 20;
const RESET_EMAIL_LIMIT: u32 = 5;
const RESET_WINDOW: Duration = Duration::from_secs(300);
const RESET_CODE_TTL_MINUTES: i64 = 10;
const SIGNUP_IP_LIMIT: u32 = 10;
const SIGNUP_EMAIL_LIMIT: u32 = 3;
const VERIFY_IP_LIMIT: u32 = 20;
/// Verifications per email + IP pair (and window): see `verify_reader_signup`.
const VERIFY_PAIR_LIMIT: u32 = 5;
/// The same code is mailed again at most once in this time.
const SIGNUP_RESEND_MINUTES: i32 = 3;
const SIGNUP_WINDOW: Duration = Duration::from_secs(600);
const SIGNUP_CODE_TTL_MINUTES: i32 = 30;
/// Wrong codes allowed on one pending sign-up, from any address; then the request must expire. The bound is
/// large on purpose: an anonymous party must not lock the owner out of an address with a few guesses. The
/// guessing rate is bounded per email + IP pair (`VERIFY_PAIR_LIMIT`) and per IP (`VERIFY_IP_LIMIT`).
const SIGNUP_MAX_ATTEMPTS: i32 = 50;
// one message for unknown email, wrong code, expired and exhausted request
fn msg_bad_signup() -> String {
    noct_core::tr!("auth.signup_invalid")
}
fn msg_username_taken() -> String {
    noct_core::tr!("auth.username_taken")
}

/// Settings of the request: host-only cookies when it reached the API on a Space domain.
fn settings(ctx: &RouteCtx) -> Result<AuthSettings, ApiError> {
    let s = AuthSettings::from_state(&ctx.state).map_err(ApiError::internal)?;
    Ok(crate::domain_handoff::for_request(s, ctx))
}

fn audit_err(e: noct_audit::AuditError) -> ApiError {
    ApiError::internal(e)
}

async fn rate_limit(st: &AppState, key: String, max: u32, window: Duration) -> Result<(), ApiError> {
    st.limiter.check(&key, max, window).await.map_err(ApiError::too_many_requests)
}

async fn user_out(conn: &mut PgConnection, id: Uuid) -> Result<UserOut, ApiError> {
    sqlx::query_as::<_, UserOut>(USER_OUT_SQL)
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| ApiError::unauthorized(noct_core::tr!("auth.user_invalid")))
}

/// Tokens of a new session: access JWT, refresh token in clear, media token (cookie of the private media).
pub struct IssuedSession {
    pub access: String,
    pub refresh: String,
    pub media: String,
}

/// Creates a session: row with the hash of the refresh token + access token JWT + media token.
pub async fn issue_session(
    conn: &mut PgConnection,
    st: &AppState,
    s: &AuthSettings,
    user_id: Uuid,
) -> Result<IssuedSession, ApiError> {
    let (refresh, refresh_hash) = generate_refresh_token();
    sqlx::query("INSERT INTO user_sessions (user_id, refresh_token_hash, expires_at) VALUES ($1, $2, now() + make_interval(secs => $3))")
        .bind(user_id)
        .bind(&refresh_hash)
        .bind(s.refresh_ttl_secs() as f64)
        .execute(conn)
        .await?;
    let now = Timestamp::now().unix();
    let secret = st.config.jwt_secret.as_bytes();
    let access = jwt::encode(secret, "access", user_id, now, st.config.jwt_access_ttl_minutes * 60);
    let media = noct_core::media_access::issue_media_token(secret, user_id, now);
    Ok(IssuedSession { access, refresh, media })
}

pub fn session_response(session: IssuedSession, s: &AuthSettings) -> Result<Response, ApiError> {
    let mut res =
        noct_core::json_response(200, &SessionResponse { access_token: session.access, token_type: "bearer".into() });
    set_session_cookies(&mut res, s, &session.refresh, &session.media)?;
    Ok(res)
}

// ---- registrazione ----------------------------------------------------------------

pub async fn register(ctx: RouteCtx, body: RegisterRequest) -> Result<UserOut, ApiError> {
    let s = settings(&ctx)?;
    let mode: Option<String> = sqlx::query_scalar("SELECT registration_mode FROM platform_config WHERE id = 1")
        .fetch_optional(&ctx.state.db)
        .await?;
    match mode.as_deref().unwrap_or(&s.registration_mode) {
        "open" => {}
        "closed" => return Err(ApiError::forbidden(noct_core::tr!("auth.registrations_closed"))),
        _ => {
            return Err(ApiError::forbidden(noct_core::tr!("auth.registration_invite_only")));
        }
    }
    let email = normalize_email(&body.email);
    validate_username(&body.username).map_err(ApiError::bad_request)?;
    validate_email(&email).map_err(ApiError::bad_request)?;
    validate_password_policy(&body.password).map_err(ApiError::bad_request)?;
    let hash = hash_password(body.password.clone()).await?;

    let mut tx = ctx.state.db.begin().await?;
    // Serializes the registrations: the count for "the first user" must not have races
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(noct_blogs::primary::REGISTRATION_LOCK)
        .execute(&mut *tx)
        .await?;
    let is_first: bool = sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM users)").fetch_one(&mut *tx).await?;
    // "solo" mode: a single person runs the instance; the first user is Super Admin
    // and registration closes, without manual DB intervention
    if s.solo && !is_first {
        return Err(ApiError::conflict(noct_core::tr!("auth.registration_unavailable_solo")));
    }
    let role = if s.solo && is_first { "super_admin" } else { "utente" };
    let taken = noct_core::tr!("auth.username_or_email_taken");
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, hashed_password, platform_role) VALUES ($1, $2, $3, $4::platform_role) RETURNING id",
    )
    .bind(&body.username)
    .bind(&email)
    .bind(&hash)
    .bind(role)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| map_db_error(e, &[("uq_users_username", 409, taken.as_str()), ("uq_users_email", 409, taken.as_str())]))?;
    noct_audit::record(
        &mut tx,
        Entry {
            action: "auth.register",
            actor: AuditActor::user(id, &body.username, &email),
            target: Some(("user", id)),
            blog_id: None,
            meta: &ctx.meta,
            payload: json!({ "platform_role": role }),
        },
    )
    .await
    .map_err(audit_err)?;
    // "solo" mode: the site is born with its primary blog, in the same transaction
    if s.solo && is_first {
        noct_blogs::primary::ensure_primary_blog(&mut tx, id, &noct_blogs::primary::SiteInfo::from_state(&ctx.state))
            .await?;
    }
    let out = user_out(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn username_available(ctx: RouteCtx) -> Result<UsernameAvailability, ApiError> {
    let username = ctx
        .query
        .get("username")
        .ok_or_else(|| ApiError::unprocessable(noct_core::tr!("auth.username_param_missing")))?;
    if validate_username(username).is_err() {
        return Ok(UsernameAvailability { available: false, reason: Some("invalid_format".into()) });
    }
    let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE username = $1)")
        .bind(username)
        .fetch_one(&ctx.state.db)
        .await?;
    Ok(UsernameAvailability { available: !taken, reason: taken.then(|| "taken".to_string()) })
}

// ---- reader sign-up (`solo`) ------------------------------------------------------

/// The feature does not exist in `platform` (404). In `solo` it needs the setting, SMTP and an
/// existing account, so that a reader is never the first user of the instance (403).
async fn require_reader_signup(ctx: &RouteCtx) -> Result<(), ApiError> {
    if !settings(ctx)?.solo {
        return Err(ApiError::not_found(noct_core::tr!("auth.not_found")));
    }
    let enabled: bool = sqlx::query_scalar(
        "SELECT coalesce((SELECT reader_signup_enabled FROM platform_config WHERE id = 1), FALSE)
            AND EXISTS (SELECT 1 FROM users)",
    )
    .fetch_one(&ctx.state.db)
    .await?;
    if !enabled || ctx.state.config.smtp.is_none() || ctx.state.captcha_secret().is_none() {
        return Err(ApiError::forbidden(noct_core::tr!("auth.reader_signup_disabled")));
    }
    Ok(())
}

/// The captcha secret is a platform setting (environment or web settings). Without a secret there is no
/// check (`require_reader_signup` keeps the sign-up off then); with a secret the check fails closed.
async fn check_captcha(ctx: &RouteCtx, token: Option<&str>) -> Result<(), ApiError> {
    let Some(secret) = ctx.state.captcha_secret() else { return Ok(()) };
    let url = ctx.state.captcha_verify_url();
    let verified = match token.filter(|t| !t.is_empty()) {
        Some(token) => turnstile::verify(url, secret, token, ctx.meta.ip.as_deref()).await,
        None => false,
    };
    if verified { Ok(()) } else { Err(ApiError::bad_request(noct_core::tr!("auth.captcha_failed"))) }
}

pub async fn request_reader_signup(ctx: RouteCtx, body: ReaderSignupRequest) -> Result<(), ApiError> {
    require_reader_signup(&ctx).await?;
    let email = normalize_email(&body.email);
    if let Some(ip) = &ctx.meta.ip {
        rate_limit(&ctx.state, format!("auth:signup:ip:{ip}"), SIGNUP_IP_LIMIT, SIGNUP_WINDOW).await?;
    }
    validate_email(&email).map_err(ApiError::bad_request)?;
    check_captcha(&ctx, body.captcha_token.as_deref()).await?;
    // after the captcha: a bot cannot use up the allowance of someone else's address
    rate_limit(&ctx.state, format!("auth:signup:email:{email}"), SIGNUP_EMAIL_LIMIT, SIGNUP_WINDOW).await?;

    let mut tx = ctx.state.db.begin().await?;
    let registered: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
        .bind(&email)
        .fetch_one(&mut *tx)
        .await?;
    if registered {
        // same answer as for a new address: no email is sent and nothing reveals the account
        return Ok(());
    }
    // An unexpired request is kept: the code derives from the row id, so the same code is mailed again, at
    // most once per `SIGNUP_RESEND_MINUTES`. An expired one is replaced (new id, new code, no attempts).
    // `now()` is constant inside the statement: `last_sent_at = now()` tells that the row was (re)sent.
    let (id, send): (Uuid, bool) = sqlx::query_as(
        "INSERT INTO reader_signups (email, expires_at) VALUES ($1, now() + make_interval(mins => $2))
         ON CONFLICT (email) DO UPDATE SET
             id = CASE WHEN reader_signups.expires_at <= now() THEN gen_random_uuid() ELSE reader_signups.id END,
             expires_at = CASE WHEN reader_signups.expires_at <= now() THEN EXCLUDED.expires_at
                               ELSE reader_signups.expires_at END,
             attempts = CASE WHEN reader_signups.expires_at <= now() THEN 0 ELSE reader_signups.attempts END,
             last_sent_at = CASE WHEN reader_signups.expires_at <= now()
                                      OR reader_signups.last_sent_at <= now() - make_interval(mins => $3)
                                 THEN now() ELSE reader_signups.last_sent_at END
         RETURNING id, last_sent_at = now()",
    )
    .bind(&email)
    .bind(SIGNUP_CODE_TTL_MINUTES)
    .bind(SIGNUP_RESEND_MINUTES)
    .fetch_one(&mut *tx)
    .await?;
    if send {
        outbox::enqueue(&mut tx, Kind::Job, "auth.reader_signup.send", &json!({ "signup_id": id }))
            .await
            .map_err(ApiError::internal)?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn verify_reader_signup(ctx: RouteCtx, body: ReaderVerifyRequest) -> Result<UserOut, ApiError> {
    require_reader_signup(&ctx).await?;
    let email = normalize_email(&body.email);
    // username and password are checked before any state: a wrong value never counts as a code attempt
    validate_username(&body.username).map_err(ApiError::bad_request)?;
    validate_password_policy(&body.password).map_err(ApiError::bad_request)?;
    // The per-email limit keys on email + IP: a third party cannot use up the allowance of the real owner of
    // the address. The IP limit stays per IP.
    let ip = ctx.meta.ip.as_deref();
    if let Some(ip) = ip {
        rate_limit(&ctx.state, format!("auth:signup_verify:ip:{ip}"), VERIFY_IP_LIMIT, SIGNUP_WINDOW).await?;
    }
    let pair = format!("auth:signup_verify:pair:{email}:{}", ip.unwrap_or("unknown"));
    rate_limit(&ctx.state, pair, VERIFY_PAIR_LIMIT, SIGNUP_WINDOW).await?;
    // username availability is public (`/auth/username-available`)
    let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE username = $1)")
        .bind(&body.username)
        .fetch_one(&ctx.state.db)
        .await?;
    if taken {
        return Err(ApiError::conflict(msg_username_taken()));
    }

    let bad = || ApiError::bad_request(msg_bad_signup());
    let mut tx = ctx.state.db.begin().await?;
    // FOR UPDATE: concurrent verifications count every attempt and only one creates the account
    let pending = sqlx::query(
        "SELECT id, (expires_at <= now() OR attempts >= $2) AS spent
         FROM reader_signups WHERE email = $1 FOR UPDATE",
    )
    .bind(&email)
    .bind(SIGNUP_MAX_ATTEMPTS)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(pending) = pending.filter(|p| !p.get::<bool, _>("spent")) else {
        return Err(bad());
    };
    let signup_id: Uuid = pending.get("id");
    let expected = derive_otp(ctx.state.config.jwt_secret.as_bytes(), PURPOSE_READER_SIGNUP, signup_id);
    if !constant_time_eq(body.code.trim(), &expected) {
        sqlx::query("UPDATE reader_signups SET attempts = attempts + 1 WHERE id = $1")
            .bind(signup_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?; // the attempt counts even if the request fails
        return Err(bad());
    }
    // only the holder of the code reaches the (costly) hashing
    let hash = hash_password(body.password.clone()).await?;

    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(noct_blogs::primary::REGISTRATION_LOCK)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM reader_signups WHERE id = $1").bind(signup_id).execute(&mut *tx).await?;
    let registered: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
        .bind(&email)
        .fetch_one(&mut *tx)
        .await?;
    if registered {
        tx.commit().await?;
        return Err(bad());
    }
    // a taken username rolls back: the pending row stays until it expires, and the reader can retry. Readers
    // are never listed in the public directory.
    let username = body.username.as_str();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, hashed_password, platform_role, is_reader, directory_listed)
         VALUES ($1, $2, $3, 'utente', TRUE, FALSE) RETURNING id",
    )
    .bind(username)
    .bind(&email)
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        map_db_error(
            e,
            &[
                ("uq_users_username", 409, msg_username_taken().as_str()),
                ("uq_users_email", 400, msg_bad_signup().as_str()),
            ],
        )
    })?;
    noct_audit::record(
        &mut tx,
        Entry {
            action: "auth.reader_register",
            actor: AuditActor::user(id, username, &email),
            target: Some(("user", id)),
            blog_id: None,
            meta: &ctx.meta,
            payload: json!({ "platform_role": "utente", "is_reader": true }),
        },
    )
    .await
    .map_err(audit_err)?;
    let out = user_out(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ---- login / session ---------------------------------------------------------------

pub async fn login(ctx: RouteCtx, body: LoginRequest) -> Result<Response, ApiError> {
    let s = settings(&ctx)?;
    let email = normalize_email(&body.email);
    if let Some(ip) = &ctx.meta.ip {
        rate_limit(&ctx.state, format!("auth:login:ip:{ip}"), LOGIN_IP_LIMIT, LOGIN_WINDOW).await?;
    }
    rate_limit(&ctx.state, format!("auth:login:email:{email}"), LOGIN_EMAIL_LIMIT, LOGIN_WINDOW).await?;

    let row = sqlx::query("SELECT id, username, hashed_password, is_active FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&ctx.state.db)
        .await?;
    let failure = |reason: &'static str, message: String| {
        let st = ctx.state.clone();
        let meta = ctx.meta.clone();
        let email = email.clone();
        async move {
            // The event must be written anyway: dedicated transaction, not the (absent) one of the login
            let mut tx = st.db.begin().await?;
            noct_audit::record(
                &mut tx,
                Entry {
                    action: "auth.login_failed",
                    actor: AuditActor::Anonymous { label: Some(email.clone()) },
                    target: None,
                    blog_id: None,
                    meta: &meta,
                    payload: json!({ "email": email, "reason": reason }),
                },
            )
            .await
            .map_err(audit_err)?;
            tx.commit().await?;
            Err::<Response, ApiError>(ApiError::unauthorized(message))
        }
    };

    let Some(row) = row else {
        // Same cost as a real verification: the timing does not reveal whether the email exists
        verify_dummy(body.password.clone()).await?;
        return failure("unknown_or_wrong_password", msg_bad_credentials()).await;
    };
    let Some(hash) = row.get::<Option<String>, _>("hashed_password") else {
        verify_dummy(body.password.clone()).await?;
        return failure("unknown_or_wrong_password", msg_bad_credentials()).await;
    };
    if !verify_password(body.password.clone(), hash).await? {
        return failure("unknown_or_wrong_password", msg_bad_credentials()).await;
    }
    if !row.get::<bool, _>("is_active") {
        return failure("inactive", msg_inactive()).await;
    }

    let (id, username): (Uuid, String) = (row.get("id"), row.get("username"));
    // A module (e.g. auth_mfa) can require a second step before issuing the session
    if let Some(challenge) = ctx.state.login_gates.challenge(&ctx.state, id, None).await? {
        return Ok(noct_core::json_response(200, &challenge));
    }
    let mut tx = ctx.state.db.begin().await?;
    noct_audit::record(
        &mut tx,
        Entry {
            action: "auth.login",
            actor: AuditActor::user(id, &username, &email),
            target: None,
            blog_id: None,
            meta: &ctx.meta,
            payload: json!({ "method": "password" }),
        },
    )
    .await
    .map_err(audit_err)?;
    let session = issue_session(&mut tx, &ctx.state, &s, id).await?;
    tx.commit().await?;
    session_response(session, &s)
}

pub async fn refresh(ctx: RouteCtx) -> Result<Response, ApiError> {
    let s = settings(&ctx)?;
    verify_csrf(&ctx.headers)?;
    let Some(token) = cookie_value(&ctx.headers, REFRESH_COOKIE) else {
        return Err(ApiError::unauthorized(noct_core::tr!("auth.session_missing")));
    };
    let hash = sha256_hex(token);

    let fail = |msg: String| {
        let mut res = ApiError::unauthorized(msg).into_response();
        let _ = clear_refresh_cookie(&mut res, &s);
        res
    };
    let mut tx = ctx.state.db.begin().await?;
    // "rotation": the row is revoked with an atomic UPDATE, so two concurrent refreshes with
    // the same token cannot both succeed
    let claimed = sqlx::query(
        "UPDATE user_sessions SET revoked_at = now(), last_used_at = now()
         WHERE refresh_token_hash = $1 AND revoked_at IS NULL AND expires_at > now() RETURNING user_id",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(claimed) = claimed else {
        let expired: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM user_sessions WHERE refresh_token_hash = $1 AND revoked_at IS NULL)",
        )
        .bind(&hash)
        .fetch_one(&mut *tx)
        .await?;
        return Ok(fail(if expired {
            noct_core::tr!("auth.refresh_token_expired")
        } else {
            noct_core::tr!("auth.refresh_token_invalid")
        }));
    };
    let user_id: Uuid = claimed.get("user_id");
    let active: Option<bool> =
        sqlx::query_scalar("SELECT is_active FROM users WHERE id = $1").bind(user_id).fetch_optional(&mut *tx).await?;
    if active != Some(true) {
        tx.commit().await?; // the revocation stays
        return Ok(fail(noct_core::tr!("auth.user_invalid")));
    }
    let session = issue_session(&mut tx, &ctx.state, &s, user_id).await?;
    tx.commit().await?;
    session_response(session, &s)
}

pub async fn logout(ctx: RouteCtx) -> Result<Response, ApiError> {
    let s = settings(&ctx)?;
    verify_csrf(&ctx.headers)?;
    if let Some(token) = cookie_value(&ctx.headers, REFRESH_COOKIE) {
        sqlx::query("UPDATE user_sessions SET revoked_at = now() WHERE refresh_token_hash = $1 AND revoked_at IS NULL")
            .bind(sha256_hex(token))
            .execute(&ctx.state.db)
            .await?;
    }
    let mut res = StatusCode::NO_CONTENT.into_response();
    clear_session_cookies(&mut res, &s)?;
    Ok(res)
}

pub async fn me(ctx: RouteCtx) -> Result<UserOut, ApiError> {
    let actor = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("auth.not_authenticated")))?;
    let mut conn = ctx.state.db.acquire().await?;
    user_out(&mut conn, actor.user_id).await
}

// ---- password dimenticata / cambio password ---------------------------------------------

/// Issues a reset code for `user_id` and queues the email, in the transaction `conn`. Only
/// the last requested code is valid. Shared with the reset started by an administrator.
pub async fn enqueue_password_reset(conn: &mut PgConnection, user_id: Uuid) -> Result<(), ApiError> {
    sqlx::query("UPDATE password_reset_codes SET consumed_at = now() WHERE user_id = $1 AND consumed_at IS NULL")
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    let code_id: Uuid = sqlx::query_scalar("INSERT INTO password_reset_codes (user_id, expires_at) VALUES ($1, now() + make_interval(mins => $2)) RETURNING id")
        .bind(user_id)
        .bind(RESET_CODE_TTL_MINUTES as i32)
        .fetch_one(&mut *conn)
        .await?;
    // The email starts from a job in the same transaction: if the bus is down the message stays
    // in the outbox, and an existing email does not respond differently from a non-existent one
    outbox::enqueue(conn, Kind::Job, "auth.password_reset.send", &json!({ "code_id": code_id }))
        .await
        .map_err(ApiError::internal)?;
    Ok(())
}

pub async fn forgot_password(ctx: RouteCtx, body: ForgotPasswordRequest) -> Result<(), ApiError> {
    let email = normalize_email(&body.email);
    if let Some(ip) = &ctx.meta.ip {
        rate_limit(&ctx.state, format!("auth:reset:ip:{ip}"), RESET_IP_LIMIT, RESET_WINDOW).await?;
    }
    rate_limit(&ctx.state, format!("auth:reset:email:{email}"), RESET_EMAIL_LIMIT, RESET_WINDOW).await?;

    // Always answers 202: the existence of an account must not be enumerable
    let user: Option<(Uuid, bool)> = sqlx::query_as("SELECT id, is_active FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&ctx.state.db)
        .await?;
    let Some((user_id, true)) = user else { return Ok(()) };

    let mut tx = ctx.state.db.begin().await?;
    enqueue_password_reset(&mut tx, user_id).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn reset_password(ctx: RouteCtx, body: ResetPasswordRequest) -> Result<(), ApiError> {
    let email = normalize_email(&body.email);
    if let Some(ip) = &ctx.meta.ip {
        rate_limit(&ctx.state, format!("auth:reset:ip:{ip}"), RESET_IP_LIMIT, RESET_WINDOW).await?;
    }
    rate_limit(&ctx.state, format!("auth:reset:email:{email}"), RESET_EMAIL_LIMIT, RESET_WINDOW).await?;
    validate_password_policy(&body.new_password).map_err(ApiError::bad_request)?;

    // Same message for unknown email, wrong code, expired or already used
    let bad = || ApiError::bad_request(msg_bad_code());
    let user = sqlx::query("SELECT id, username FROM users WHERE email = $1 AND is_active")
        .bind(&email)
        .fetch_optional(&ctx.state.db)
        .await?;
    let Some(user) = user else {
        verify_dummy(body.new_password.clone()).await?;
        return Err(bad());
    };
    let (user_id, username): (Uuid, String) = (user.get("id"), user.get("username"));
    let new_hash = hash_password(body.new_password.clone()).await?;

    let mut tx = ctx.state.db.begin().await?;
    // FOR UPDATE: two concurrent resets with the same code cannot both succeed
    let pending = sqlx::query(
        "SELECT id, (expires_at <= now()) AS expired FROM password_reset_codes
         WHERE user_id = $1 AND consumed_at IS NULL ORDER BY created_at DESC LIMIT 1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(pending) = pending else { return Err(bad()) };
    let code_id: Uuid = pending.get("id");
    let expected = derive_otp(ctx.state.config.jwt_secret.as_bytes(), PURPOSE_PASSWORD_RESET, code_id);
    if pending.get::<bool, _>("expired") || !constant_time_eq(body.code.trim(), &expected) {
        return Err(bad());
    }
    sqlx::query("UPDATE password_reset_codes SET consumed_at = now() WHERE id = $1")
        .bind(code_id)
        .execute(&mut *tx)
        .await?;
    // A password to reset is a potentially compromised password: out of every session
    // (refresh tokens) and, with `credentials_changed_at`, also the access tokens already issued
    sqlx::query(
        "UPDATE users SET hashed_password = $2, credentials_changed_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(user_id)
    .bind(&new_hash)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM user_sessions WHERE user_id = $1").bind(user_id).execute(&mut *tx).await?;
    noct_audit::record(
        &mut tx,
        Entry {
            action: "auth.password_reset",
            actor: AuditActor::user(user_id, &username, &email),
            target: Some(("user", user_id)),
            blog_id: None,
            meta: &ctx.meta,
            payload: json!({}),
        },
    )
    .await
    .map_err(audit_err)?;
    tx.commit().await?;
    Ok(())
}

pub async fn change_password(ctx: RouteCtx, body: PasswordChangeRequest) -> Result<StatusOut, ApiError> {
    let actor = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("auth.not_authenticated")))?;
    let row = sqlx::query("SELECT username, email, hashed_password FROM users WHERE id = $1")
        .bind(actor.user_id)
        .fetch_one(&ctx.state.db)
        .await?;
    let Some(current_hash) = row.get::<Option<String>, _>("hashed_password") else {
        return Err(ApiError::bad_request(noct_core::tr!("auth.no_password_set")));
    };
    if !verify_password(body.current_password.clone(), current_hash).await? {
        return Err(ApiError::bad_request(noct_core::tr!("auth.current_password_wrong")));
    }
    validate_password_policy(&body.new_password).map_err(ApiError::bad_request)?;
    let new_hash = hash_password(body.new_password.clone()).await?;

    let mut tx = ctx.state.db.begin().await?;
    sqlx::query(
        "UPDATE users SET hashed_password = $2, credentials_changed_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(actor.user_id)
    .bind(&new_hash)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM user_sessions WHERE user_id = $1").bind(actor.user_id).execute(&mut *tx).await?;
    noct_audit::record(
        &mut tx,
        Entry {
            action: "user.password_change",
            actor: AuditActor::user(actor.user_id, &row.get::<String, _>("username"), &row.get::<String, _>("email")),
            target: Some(("user", actor.user_id)),
            blog_id: None,
            meta: &ctx.meta,
            payload: json!({}),
        },
    )
    .await
    .map_err(audit_err)?;
    tx.commit().await?;
    Ok(StatusOut { status: "ok".into() })
}

// ---- API token ----------------------------------------------------------------------------

/// Owner of the tokens that the request can manage, and actor to write in the audit.
async fn token_owner(ctx: &RouteCtx, conn: &mut PgConnection) -> Result<(TokenOwner, AuditActor), ApiError> {
    if let Some(t) = &ctx.token {
        return Ok((t.owner, AuditActor::from_token(t)));
    }
    let actor = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("auth.not_authenticated")))?;
    let row =
        sqlx::query("SELECT username, email FROM users WHERE id = $1").bind(actor.user_id).fetch_one(conn).await?;
    Ok((
        TokenOwner::User(actor.user_id),
        AuditActor::user(actor.user_id, &row.get::<String, _>("username"), &row.get::<String, _>("email")),
    ))
}

fn owner_columns(owner: TokenOwner) -> (&'static str, Option<Uuid>) {
    match owner {
        TokenOwner::Core => ("core", None),
        TokenOwner::User(id) => ("user", Some(id)),
    }
}

/// Issues a token with the same owner as the requester: an existing token
/// (core or user) or, for the first user token, a session.
pub async fn create_token(ctx: RouteCtx, body: TokenCreateRequest) -> Result<TokenCreated, ApiError> {
    let mut tx = ctx.state.db.begin().await?;
    let (owner, actor) = token_owner(&ctx, &mut tx).await?;
    let (owner_type, user_id) = owner_columns(owner);
    let (plaintext, prefix, hash) = generate_api_token();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO api_tokens (name, owner_type, user_id, token_prefix, token_hash) VALUES ($1, $2::api_token_owner, $3, $4, $5) RETURNING id",
    )
    .bind(&body.name)
    .bind(owner_type)
    .bind(user_id)
    .bind(&prefix)
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await?;
    noct_audit::record(
        &mut tx,
        Entry {
            action: "api_token.created",
            actor,
            target: Some(("api_token", id)),
            blog_id: None,
            meta: &ctx.meta,
            payload: json!({ "name": body.name, "owner_type": owner_type }),
        },
    )
    .await
    .map_err(audit_err)?;
    tx.commit().await?;
    Ok(TokenCreated { id, name: body.name, token: plaintext, token_prefix: prefix })
}

pub async fn list_tokens(ctx: RouteCtx) -> Result<Vec<TokenOut>, ApiError> {
    let mut conn = ctx.state.db.acquire().await?;
    let (owner, _) = token_owner(&ctx, &mut conn).await?;
    let (owner_type, user_id) = owner_columns(owner);
    Ok(sqlx::query_as::<_, TokenOut>(
        "SELECT id, name, token_prefix, owner_type::text AS owner_type, created_at, last_used_at, expires_at, revoked_at
         FROM api_tokens WHERE owner_type = $1::api_token_owner AND user_id IS NOT DISTINCT FROM $2 ORDER BY created_at DESC",
    )
    .bind(owner_type)
    .bind(user_id)
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn revoke_token(ctx: RouteCtx) -> Result<(), ApiError> {
    let token_id = noct_core::parse_uuid(ctx.path.get("token_id").map(String::as_str).unwrap_or_default())?;
    let mut tx = ctx.state.db.begin().await?;
    let (owner, actor) = token_owner(&ctx, &mut tx).await?;
    let target =
        sqlx::query("SELECT name, owner_type::text AS owner_type, user_id FROM api_tokens WHERE id = $1 FOR UPDATE")
            .bind(token_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| ApiError::not_found(noct_core::tr!("auth.token_not_found")))?;
    let (owner_type, user_id) = owner_columns(owner);
    let is_own =
        target.get::<String, _>("owner_type") == owner_type && target.get::<Option<Uuid>, _>("user_id") == user_id;
    if !is_own {
        return Err(ApiError::forbidden(noct_core::tr!("auth.token_revoke_forbidden")));
    }
    sqlx::query("UPDATE api_tokens SET revoked_at = COALESCE(revoked_at, now()), updated_at = now() WHERE id = $1")
        .bind(token_id)
        .execute(&mut *tx)
        .await?;
    noct_audit::record(
        &mut tx,
        Entry {
            action: "api_token.revoked",
            actor,
            target: Some(("api_token", token_id)),
            blog_id: None,
            meta: &ctx.meta,
            payload: json!({ "name": target.get::<String, _>("name") }),
        },
    )
    .await
    .map_err(audit_err)?;
    tx.commit().await?;
    Ok(())
}
