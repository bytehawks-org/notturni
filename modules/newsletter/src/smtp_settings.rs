//! Own SMTP of a blog (only the owner) and of a user (only them), plus the switch of the
//! platform. No response, log line or audit entry contains the password or server text
//! SMTP.
//!
//! The row of a blog is valid only while `configured_by_id` is the owner of the blog: after a
//! transfer the new owner does not see or use any value (`stale`); they can only replace it
//! or delete it.

use crate::{NewsletterSmtpIn, NewsletterSmtpTestIn, smtp_guard};
use axum::{
    http::{HeaderValue, header},
    response::Response,
};
use chrono::{DateTime, Utc};
use noct_audit::{Entry, user_actor};
use noct_core::{ApiError, AppState, JsonMap, RouteCtx, body_map, json_response, security::secrets};
use noct_mail::{Email, MailError, Mailer, SmtpConfig, SmtpMailer, SmtpSecurity};
use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, Transaction};
use std::time::Duration;
use uuid::Uuid;

const MAX_HOST_CHARS: usize = 253;
const MAX_TEXT_CHARS: usize = 255;
const MAX_PASSWORD_CHARS: usize = 1024;
const TEST_LIMIT: u32 = 3;
const TEST_WINDOW: Duration = Duration::from_secs(3600);

/// Who owns a configuration.
#[derive(Debug, Clone, Copy)]
enum Scope {
    Blog(Uuid),
    User,
}

/// The request already authorized: `me` is the owner of the blog or the user themselves.
#[derive(Debug, Clone, Copy)]
struct Target {
    me: Uuid,
    scope: Scope,
}

impl Target {
    /// The owner of the blog. The `blog_write` policy also admits authors and co-authors: not here.
    fn blog(ctx: &RouteCtx) -> Result<Self, ApiError> {
        let me = actor(ctx)?;
        let blog = ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope `blog` assente"))?;
        if blog.owner_id != me {
            return Err(not_owner());
        }
        Ok(Self { me, scope: Scope::Blog(blog.id) })
    }

    fn user(ctx: &RouteCtx) -> Result<Self, ApiError> {
        Ok(Self { me: actor(ctx)?, scope: Scope::User })
    }

    fn key(self) -> Uuid {
        match self.scope {
            Scope::Blog(id) => id,
            Scope::User => self.me,
        }
    }

    fn name(self) -> &'static str {
        match self.scope {
            Scope::Blog(_) => "blog",
            Scope::User => "user",
        }
    }

    /// Locks the blog or user until the end of the transaction and checks ownership again: a
    /// concurrent transfer cannot let the old owner write.
    async fn lock(self, conn: &mut PgConnection) -> Result<(), ApiError> {
        let sql = match self.scope {
            Scope::Blog(_) => "SELECT owner_id FROM blogs WHERE id = $1 FOR NO KEY UPDATE",
            Scope::User => "SELECT id FROM users WHERE id = $1 FOR NO KEY UPDATE",
        };
        let owner: Option<Uuid> = sqlx::query_scalar(sql).bind(self.key()).fetch_optional(conn).await?;
        if owner == Some(self.me) { Ok(()) } else { Err(not_owner()) }
    }
}

fn actor(ctx: &RouteCtx) -> Result<Uuid, ApiError> {
    ctx.actor
        .as_ref()
        .map(|a| a.user_id)
        .ok_or_else(|| ApiError::unauthorized(noct_core::tr!("newsletter.auth_required")))
}

fn not_owner() -> ApiError {
    ApiError::forbidden(noct_core::tr!("newsletter.smtp_owner_only"))
}

// ---- platform switch ------------------------------------------------------------------------------------

/// The saved value of the switch (no row: off).
pub(crate) async fn stored_toggle(conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
    let value: Option<bool> =
        sqlx::query_scalar("SELECT custom_smtp_allowed FROM newsletter_platform_settings WHERE id = 1")
            .fetch_optional(conn)
            .await?;
    Ok(value.unwrap_or(false))
}

/// `true` if blogs and users can use an own SMTP: in `solo` always, otherwise according to
/// the platform switch. It applies to sending too, not only to saving.
pub async fn custom_smtp_allowed(st: &AppState, conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
    Ok(st.is_solo() || stored_toggle(conn).await?)
}

/// `true` if the super admin allows `security = none` in the SMTP of blogs and users (no row: no).
/// It applies in every mode, `solo` included, and for saving, testing and sending.
pub async fn plaintext_allowed(conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
    let value: Option<bool> =
        sqlx::query_scalar("SELECT custom_smtp_plaintext_allowed FROM newsletter_platform_settings WHERE id = 1")
            .fetch_optional(conn)
            .await?;
    Ok(value.unwrap_or(false))
}

/// A super admin switch.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Toggle {
    CustomSmtp,
    Plaintext,
}

impl Toggle {
    /// `(UPDATE, field name, audit action)`.
    fn parts(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::CustomSmtp => (
                "UPDATE newsletter_platform_settings SET custom_smtp_allowed = $1, updated_at = now()
                 WHERE id = 1 AND custom_smtp_allowed <> $1",
                "custom_smtp_allowed",
                "newsletter.custom_smtp_allowed_changed",
            ),
            Self::Plaintext => (
                "UPDATE newsletter_platform_settings SET custom_smtp_plaintext_allowed = $1, updated_at = now()
                 WHERE id = 1 AND custom_smtp_plaintext_allowed <> $1",
                "custom_smtp_plaintext_allowed",
                "newsletter.custom_smtp_plaintext_allowed_changed",
            ),
        }
    }
}

/// Changes a switch; audited only if the value really changes.
pub(crate) async fn set_toggle(ctx: &RouteCtx, toggle: Toggle, allowed: bool) -> Result<(), ApiError> {
    let me = actor(ctx)?;
    let (sql, field, action) = toggle.parts();
    let mut tx = ctx.state.db.begin().await?;
    sqlx::query("INSERT INTO newsletter_platform_settings (id) VALUES (1) ON CONFLICT DO NOTHING")
        .execute(&mut *tx)
        .await?;
    let changed = sqlx::query(sql).bind(allowed).execute(&mut *tx).await?.rows_affected();
    if changed > 0 {
        audit(&mut tx, ctx, me, action, None, json!({field: allowed})).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn require_allowed(st: &AppState) -> Result<(), ApiError> {
    let mut conn = st.db.acquire().await?;
    if custom_smtp_allowed(st, &mut conn).await? {
        Ok(())
    } else {
        Err(ApiError::forbidden(noct_core::tr!("newsletter.custom_smtp_not_allowed")))
    }
}

// ---- storage -------------------------------------------------------------------------------------------------------

/// A saved and usable configuration.
pub struct Saved {
    /// `connect_addr` is `None`: the sender derives it each time from
    /// [`smtp_guard::resolve_destination`].
    pub config: SmtpConfig,
    /// A saved password exists but cannot be read (`config.password` is `None`).
    pub password_unreadable: bool,
    pub updated_at: DateTime<Utc>,
}

/// The row found for a blog or a user.
enum Found {
    Missing,
    /// Saved by someone who is no longer the owner: no value leaves here.
    Stale,
    /// `data` not usable.
    Invalid,
    Usable(Box<Saved>),
}

impl Found {
    fn usable(self) -> Option<Saved> {
        match self {
            Self::Usable(saved) => Some(*saved),
            _ => None,
        }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    /// The current owner saved the row.
    current: bool,
    host: String,
    port: i32,
    security: String,
    username: Option<String>,
    password_sealed: Option<String>,
    from_email: String,
    updated_at: DateTime<Utc>,
}

/// The data the password is bound to: scope (`blog` or `user`), its identifier and the destination
/// as stored in the columns. A missing `username` is omitted.
fn password_aad(
    scope: &str,
    id: Uuid,
    host: &str,
    port: i32,
    security: &str,
    username: Option<&str>,
    from: &str,
) -> Vec<u8> {
    let mut fields = JsonMap::new();
    fields.insert("host".into(), host.into());
    fields.insert("port".into(), port.into());
    fields.insert("security".into(), security.into());
    fields.insert("username".into(), username.into());
    fields.insert("from".into(), from.into());
    secrets::binding("noct:tenant-smtp", &[scope, &id.to_string()], &fields)
}

/// The saved password; `Err` if it is not bound to these values or no key opens it.
fn open_password(st: &AppState, aad: &[u8], sealed: Option<&str>) -> Result<Option<String>, ()> {
    let Some(sealed) = sealed else { return Ok(None) };
    let keys = st.config.web_settings_open_keys().map_err(|_| ())?;
    secrets::open_bound(&keys, aad, sealed).map(Some).map_err(|_| ())
}

fn security_name(security: SmtpSecurity) -> &'static str {
    match security {
        SmtpSecurity::None => "none",
        SmtpSecurity::StartTls => "starttls",
        SmtpSecurity::Tls => "tls",
    }
}

/// `scope` and `id` say whom the searched row belongs to.
fn decode(st: &AppState, scope: &str, id: Uuid, row: Option<Row>) -> Found {
    let Some(row) = row else { return Found::Missing };
    if !row.current {
        return Found::Stale;
    }
    // `none` is always read: whether it is allowed is decided by whoever saves, tests or sends
    let security = match row.security.as_str() {
        "none" => SmtpSecurity::None,
        "starttls" => SmtpSecurity::StartTls,
        "tls" => SmtpSecurity::Tls,
        _ => return Found::Invalid,
    };
    let Ok(port) = u16::try_from(row.port) else { return Found::Invalid };
    let aad = password_aad(scope, id, &row.host, row.port, &row.security, row.username.as_deref(), &row.from_email);
    let password = open_password(st, &aad, row.password_sealed.as_deref());
    Found::Usable(Box::new(Saved {
        password_unreadable: password.is_err(),
        config: SmtpConfig {
            host: row.host,
            port,
            user: row.username,
            password: password.ok().flatten(),
            security,
            connect_addr: None,
            from: row.from_email,
        },
        updated_at: row.updated_at,
    }))
}

/// With `viewer` the row is current only if they saved it and are still the owner.
async fn blog_row(conn: &mut PgConnection, blog: Uuid, viewer: Option<Uuid>) -> Result<Option<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.configured_by_id = b.owner_id AND ($2::uuid IS NULL OR b.owner_id = $2) AS current, s.host, s.port, s.security, s.username,
                s.password_sealed, s.from_email, s.updated_at
         FROM newsletter_smtp_blog s JOIN blogs b ON b.id = s.blog_id WHERE s.blog_id = $1",
    )
    .bind(blog)
    .bind(viewer)
    .fetch_optional(conn)
    .await
}

async fn user_row(conn: &mut PgConnection, user: Uuid) -> Result<Option<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT true AS current, host, port, security, username, password_sealed, from_email, updated_at
         FROM newsletter_smtp_user WHERE user_id = $1",
    )
    .bind(user)
    .fetch_optional(conn)
    .await
}

/// The blog SMTP, only if the current owner saved it. It does not check the switch of
/// the platform (see [`custom_smtp_allowed`]).
pub async fn blog_smtp(st: &AppState, conn: &mut PgConnection, blog: Uuid) -> Result<Option<Saved>, sqlx::Error> {
    Ok(decode(st, "blog", blog, blog_row(conn, blog, None).await?).usable())
}

/// The user SMTP. It does not check the platform switch.
pub async fn user_smtp(st: &AppState, conn: &mut PgConnection, user: Uuid) -> Result<Option<Saved>, sqlx::Error> {
    Ok(decode(st, "user", user, user_row(conn, user).await?).usable())
}

/// The row of a level, for the sender: a row present but not usable is not a row
/// absent.
pub(crate) enum Lookup {
    /// No row, or the one of an old owner: the next level is used.
    Absent,
    /// `data` not usable.
    Invalid,
    Saved(Box<Saved>),
}

impl From<Found> for Lookup {
    fn from(found: Found) -> Self {
        match found {
            Found::Missing | Found::Stale => Self::Absent,
            Found::Invalid => Self::Invalid,
            Found::Usable(saved) => Self::Saved(saved),
        }
    }
}

/// Like [`blog_smtp`], distinguishing an invalid row from an absent one.
pub(crate) async fn lookup_blog(st: &AppState, conn: &mut PgConnection, blog: Uuid) -> Result<Lookup, sqlx::Error> {
    Ok(decode(st, "blog", blog, blog_row(conn, blog, None).await?).into())
}

/// Like [`user_smtp`], distinguishing an invalid row from an absent one.
pub(crate) async fn lookup_user(st: &AppState, conn: &mut PgConnection, user: Uuid) -> Result<Lookup, sqlx::Error> {
    Ok(decode(st, "user", user, user_row(conn, user).await?).into())
}

/// The row as seen by `target`. For a blog it is valid only if `target.me` is who saved it and is still the
/// owner.
async fn find(st: &AppState, conn: &mut PgConnection, target: Target) -> Result<Found, sqlx::Error> {
    let row = match target.scope {
        // The owner may have changed after the request was authorized
        Scope::Blog(id) => blog_row(conn, id, Some(target.me)).await?,
        Scope::User => user_row(conn, target.me).await?,
    };
    Ok(decode(st, target.name(), target.key(), row))
}

// ---- responses -------------------------------------------------------------------------------------------------------

/// The responses of these routes must not be cached.
fn no_store(mut res: Response) -> Response {
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

async fn view(st: &AppState, target: Target) -> Result<Response, ApiError> {
    let mut conn = st.db.acquire().await?;
    let allowed = custom_smtp_allowed(st, &mut conn).await?;
    let plaintext = plaintext_allowed(&mut conn).await?;
    let found = find(st, &mut conn, target).await?;
    let stale = matches!(found, Found::Stale);
    let invalid = matches!(found, Found::Invalid);
    let saved = found.usable();
    let config = saved.as_ref().map(|s| &s.config);
    let problem = if invalid {
        Some("invalid_data")
    } else {
        saved.as_ref().filter(|s| s.password_unreadable).map(|_| "secrets_unreadable")
    };
    Ok(no_store(json_response(
        200,
        &json!({
            "configured": saved.is_some() || invalid,
            "stale": stale,
            "allowed": allowed,
            "plaintext_allowed": plaintext,
            "host": config.map(|c| &c.host),
            "port": config.map(|c| c.port),
            "security": config.map(|c| security_name(c.security)),
            "user": config.and_then(|c| c.user.as_ref()),
            "from": config.map(|c| &c.from),
            "password_set": config.is_some_and(|c| c.password.is_some()),
            "can_save": allowed && st.config.web_settings_key().is_ok(),
            "problem": problem,
            "updated_at": saved.as_ref().map(|s| s.updated_at),
        }),
    )))
}

// ---- validation ----------------------------------------------------------------------------------------------------

/// The requested password: three-state value read from the raw JSON.
enum Password {
    Keep,
    Clear,
    Set(String),
}

fn required<'a>(body: &'a JsonMap, key: &str, max: usize) -> Result<&'a str, ApiError> {
    let value = body.get(key).and_then(Value::as_str).map(str::trim).unwrap_or_default();
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(ApiError::bad_request(noct_core::tr!("newsletter.field_missing_or_invalid", key = key)));
    }
    Ok(value)
}

/// The submitted settings, still without password. Port, destination and permission to use `none` are
/// checked by [`smtp_guard`].
fn parse(body: &JsonMap) -> Result<(SmtpConfig, Password), ApiError> {
    let host = required(body, "host", MAX_HOST_CHARS)?.to_string();
    let port = body
        .get("port")
        .and_then(Value::as_u64)
        .and_then(|p| u16::try_from(p).ok())
        .ok_or_else(|| ApiError::bad_request(noct_core::tr!("newsletter.port_invalid")))?;
    let security = match body.get("security").and_then(Value::as_str) {
        Some("none") => SmtpSecurity::None,
        Some("starttls") => SmtpSecurity::StartTls,
        Some("tls") => SmtpSecurity::Tls,
        _ => return Err(ApiError::bad_request(noct_core::tr!("newsletter.security_invalid"))),
    };
    let user = match body.get("user") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(_) => Some(required(body, "user", MAX_TEXT_CHARS)?.to_string()),
    };
    let from = required(body, "from", MAX_TEXT_CHARS)?.to_string();
    let password = match body.get("password") {
        None => Password::Keep,
        Some(Value::Null) => Password::Clear,
        Some(Value::String(s)) if !s.is_empty() && s.chars().count() <= MAX_PASSWORD_CHARS => Password::Set(s.clone()),
        // The received value is never repeated
        Some(_) => return Err(ApiError::bad_request(noct_core::tr!("newsletter.password_invalid"))),
    };
    if user.is_none() && matches!(password, Password::Set(_)) {
        return Err(ApiError::bad_request(noct_core::tr!("newsletter.password_requires_user")));
    }
    Ok((SmtpConfig { host, port, user, password: None, security, connect_addr: None, from }, password))
}

/// The effective password. The saved one is valid only for the same host, port and user, and does not pass through
/// an encrypted channel with `none`; `saved` is `None` for a row of another owner.
fn resolve_password(new: &SmtpConfig, password: Password, saved: Option<&Saved>) -> Result<Option<String>, ApiError> {
    match password {
        Password::Set(p) => return Ok(Some(p)),
        Password::Clear => return Ok(None),
        Password::Keep => {}
    }
    let downgrade = |old: &Saved| new.security == SmtpSecurity::None && old.config.security != SmtpSecurity::None;
    if let Some(old) = saved
        && (&old.config.host, old.config.port, &old.config.user) == (&new.host, new.port, &new.user)
        && !downgrade(old)
    {
        if old.password_unreadable {
            return Err(ApiError::bad_request(noct_core::tr!("newsletter.saved_password_unreadable")));
        }
        return Ok(old.config.password.clone());
    }
    if new.user.is_some() {
        return Err(ApiError::bad_request(noct_core::tr!("newsletter.password_reenter_required")));
    }
    Ok(None)
}

/// The mailer for `config`; the build error does not report the values. `allow_plaintext` comes
/// from the super admin switch.
fn build(config: &SmtpConfig, allow_plaintext: bool) -> Result<SmtpMailer, ApiError> {
    let mailer = if allow_plaintext { SmtpMailer::new_allowing_plaintext(config) } else { SmtpMailer::new(config) };
    mailer.map_err(|e| match e {
        MailError::InvalidAddress(_) => ApiError::bad_request(noct_core::tr!("newsletter.from_invalid")),
        _ => ApiError::bad_request(noct_core::tr!("newsletter.smtp_settings_invalid")),
    })
}

async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    ctx: &RouteCtx,
    me: Uuid,
    action: &str,
    target: Option<Target>,
    payload: Value,
) -> Result<(), ApiError> {
    let actor = user_actor(&mut *tx, me).await.map_err(ApiError::internal)?;
    let blog_id = target.and_then(|t| match t.scope {
        Scope::Blog(id) => Some(id),
        Scope::User => None,
    });
    let target = target.map(|t| (t.name(), t.key()));
    noct_audit::record(tx, Entry { action, actor, target, blog_id, meta: &ctx.meta, payload })
        .await
        .map_err(ApiError::internal)
}

// ---- write ------------------------------------------------------------------------------------------------------

async fn put(ctx: &RouteCtx, target: Target) -> Result<Response, ApiError> {
    let st = &ctx.state;
    require_allowed(st).await?;
    let (mut new, password) = parse(&body_map(&ctx.body))?;
    let key = st
        .config
        .web_settings_key()
        .map_err(|e| ApiError::conflict(noct_core::tr!("newsletter.save_failed", error = e)))?;
    let plaintext = plaintext_allowed(&mut *st.db.acquire().await?).await?;
    // Unlike the global SMTP, an unverifiable destination is not saved
    smtp_guard::resolve_destination(&new.host, new.port, new.security, smtp_guard::allow_private(st), plaintext)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    let mut tx = st.db.begin().await?;
    target.lock(&mut tx).await?;
    let saved = find(st, &mut tx, target).await?.usable();
    new.password = resolve_password(&new, password, saved.as_ref())?;
    build(&new, plaintext)?;

    let mut fields = Vec::new();
    let old = saved.as_ref().map(|s| &s.config);
    for (name, changed) in [
        ("from", old.is_none_or(|o| o.from != new.from)),
        ("host", old.is_none_or(|o| o.host != new.host)),
        ("port", old.is_none_or(|o| o.port != new.port)),
        ("security", old.is_none_or(|o| o.security != new.security)),
        ("user", old.map_or(new.user.is_some(), |o| o.user != new.user)),
    ] {
        if changed {
            fields.push(name);
        }
    }
    let password_changed = match saved.as_ref() {
        Some(s) => s.password_unreadable || s.config.password != new.password,
        None => new.password.is_some(),
    };
    // Same values: no write and no audit
    if !fields.is_empty() || password_changed {
        // Each write encrypts again, binding the password to the values saved with it
        let aad = password_aad(
            target.name(),
            target.key(),
            &new.host,
            i32::from(new.port),
            security_name(new.security),
            new.user.as_deref(),
            &new.from,
        );
        let sealed = new.password.as_deref().map(|p| secrets::seal_bound(&key, &aad, p));
        let sql = match target.scope {
            Scope::Blog(_) => {
                "INSERT INTO newsletter_smtp_blog
                    (blog_id, host, port, security, username, password_sealed, from_email, configured_by_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                 ON CONFLICT (blog_id) DO UPDATE SET host = EXCLUDED.host, port = EXCLUDED.port,
                    security = EXCLUDED.security, username = EXCLUDED.username,
                    password_sealed = EXCLUDED.password_sealed, from_email = EXCLUDED.from_email,
                    configured_by_id = EXCLUDED.configured_by_id, updated_at = now()"
            }
            Scope::User => {
                "INSERT INTO newsletter_smtp_user
                    (user_id, host, port, security, username, password_sealed, from_email)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 ON CONFLICT (user_id) DO UPDATE SET host = EXCLUDED.host, port = EXCLUDED.port,
                    security = EXCLUDED.security, username = EXCLUDED.username,
                    password_sealed = EXCLUDED.password_sealed, from_email = EXCLUDED.from_email,
                    updated_at = now()"
            }
        };
        let mut query = sqlx::query(sql)
            .bind(target.key())
            .bind(&new.host)
            .bind(i32::from(new.port))
            .bind(security_name(new.security))
            .bind(&new.user)
            .bind(sealed)
            .bind(&new.from);
        if matches!(target.scope, Scope::Blog(_)) {
            query = query.bind(target.me);
        }
        query.execute(&mut *tx).await?;
        let secrets = if password_changed { json!({"password": "changed"}) } else { json!({}) };
        let action = format!("newsletter.smtp_{}_updated", target.name());
        let payload = json!({"fields": fields, "secrets": secrets});
        audit(&mut tx, ctx, target.me, &action, Some(target), payload).await?;
    }
    tx.commit().await?;
    view(st, target).await
}

async fn delete(ctx: &RouteCtx, target: Target) -> Result<Response, ApiError> {
    let mut tx = ctx.state.db.begin().await?;
    target.lock(&mut tx).await?;
    let sql = match target.scope {
        Scope::Blog(_) => "DELETE FROM newsletter_smtp_blog WHERE blog_id = $1",
        Scope::User => "DELETE FROM newsletter_smtp_user WHERE user_id = $1",
    };
    if sqlx::query(sql).bind(target.key()).execute(&mut *tx).await?.rows_affected() > 0 {
        let action = format!("newsletter.smtp_{}_deleted", target.name());
        audit(&mut tx, ctx, target.me, &action, Some(target), json!({})).await?;
        tx.commit().await?;
    }
    Ok(no_store(noct_core::no_content()))
}

// ---- send test -------------------------------------------------------------------------------------------------

async fn test(ctx: &RouteCtx, target: Target) -> Result<Response, ApiError> {
    let st = &ctx.state;
    require_allowed(st).await?;
    let raw = body_map(&ctx.body);
    let mut conn = st.db.acquire().await?;
    let saved = find(st, &mut conn, target).await?;
    // Submitted settings, or the saved ones
    let (source, mut config) = if raw.values().any(|v| !v.is_null()) || raw.contains_key("password") {
        let (mut new, password) = parse(&raw)?;
        new.password = resolve_password(&new, password, saved.usable().as_ref())?;
        ("submitted", new)
    } else {
        match saved {
            Found::Usable(s) if !s.password_unreadable => ("saved", s.config),
            Found::Missing | Found::Stale => {
                return Err(ApiError::conflict(noct_core::tr!("newsletter.smtp_not_configured")));
            }
            _ => {
                return Err(ApiError::conflict(noct_core::tr!("newsletter.saved_smtp_unusable")));
            }
        }
    };
    let plaintext = plaintext_allowed(&mut conn).await?;
    build(&config, plaintext)?;
    // The recipient is always and only the address of the account of whoever requests the test
    let to: String =
        sqlx::query_scalar("SELECT email FROM users WHERE id = $1").bind(target.me).fetch_one(&mut *conn).await?;
    drop(conn);
    // A single counter per user, shared between blog and profile
    st.limiter
        .check(&format!("newsletter:smtp_test:user:{}", target.me), TEST_LIMIT, TEST_WINDOW)
        .await
        .map_err(ApiError::too_many_requests)?;

    let allow_private = smtp_guard::allow_private(st);
    let outcome: Result<(), &'static str> =
        match smtp_guard::resolve_destination(&config.host, config.port, config.security, allow_private, plaintext)
            .await
        {
            Ok(ip) => {
                config.connect_addr = Some(ip);
                let email = Email::text(
                    to,
                    "Notturni: email di prova",
                    "Questa è una email di prova delle impostazioni SMTP di Notturni.",
                );
                build(&config, plaintext)?.send(&email).await.map_err(|e| e.category().as_str())
            }
            // A non-existent name and an internal one give the same answer
            Err(smtp_guard::SmtpGuardError::Unresolvable | smtp_guard::SmtpGuardError::Blocked) => Err("dns"),
            Err(e) => return Err(ApiError::bad_request(e.to_string())),
        };
    if let Err(category) = outcome {
        tracing::warn!(category, "email di prova non inviata");
    }

    let mut tx = st.db.begin().await?;
    let action = format!("newsletter.smtp_{}_tested", target.name());
    let payload = json!({"source": source, "ok": outcome.is_ok(), "error": outcome.err()});
    audit(&mut tx, ctx, target.me, &action, Some(target), payload).await?;
    tx.commit().await?;
    Ok(no_store(json_response(200, &json!({"ok": outcome.is_ok(), "error": outcome.err()}))))
}

// ---- handlers --------------------------------------------------------------------------------------------------------

pub async fn get_blog_smtp(ctx: RouteCtx) -> Result<Response, ApiError> {
    view(&ctx.state, Target::blog(&ctx)?).await
}
pub async fn put_blog_smtp(ctx: RouteCtx, _body: NewsletterSmtpIn) -> Result<Response, ApiError> {
    put(&ctx, Target::blog(&ctx)?).await
}
pub async fn delete_blog_smtp(ctx: RouteCtx) -> Result<Response, ApiError> {
    delete(&ctx, Target::blog(&ctx)?).await
}
pub async fn test_blog_smtp(ctx: RouteCtx, _body: NewsletterSmtpTestIn) -> Result<Response, ApiError> {
    test(&ctx, Target::blog(&ctx)?).await
}
pub async fn get_my_smtp(ctx: RouteCtx) -> Result<Response, ApiError> {
    view(&ctx.state, Target::user(&ctx)?).await
}
pub async fn put_my_smtp(ctx: RouteCtx, _body: NewsletterSmtpIn) -> Result<Response, ApiError> {
    put(&ctx, Target::user(&ctx)?).await
}
pub async fn delete_my_smtp(ctx: RouteCtx) -> Result<Response, ApiError> {
    delete(&ctx, Target::user(&ctx)?).await
}
pub async fn test_my_smtp(ctx: RouteCtx, _body: NewsletterSmtpTestIn) -> Result<Response, ApiError> {
    test(&ctx, Target::user(&ctx)?).await
}
