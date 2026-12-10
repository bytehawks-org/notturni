//! Startup hook: validates the configuration and creates the Super Admin when requested.

use crate::{AuthSettings, util::hash_password};
use noct_audit::{AuditActor, Entry};
use noct_core::{AppState, RequestMeta};
use noct_manifest::ConfigValue;
use noct_security::validate::{normalize_email, validate_email, validate_password_policy, validate_username};
use serde_json::json;

pub async fn run(st: AppState) -> Result<(), String> {
    // A wrong configuration must stop the startup, not show up at the first request.
    let settings = AuthSettings::from_state(&st)?;
    probe_cookies(&settings)?;
    // The environment variable seeds the registration mode: from the first installation
    // applies `platform_config` (editable by the administration)
    sqlx::query(
        "INSERT INTO platform_config (id, registration_mode, default_locale) VALUES (1, $1, $2) ON CONFLICT (id) DO NOTHING",
    )
        .bind(&settings.registration_mode)
        .bind(&settings.default_locale)
        .execute(&st.db)
        .await
        .map_err(|e| format!("impostazioni di piattaforma: {e}"))?;

    let cfg = st.module_config.get("auth").cloned().unwrap_or_default();
    let get = |k: &str| match cfg.get(k) {
        Some(ConfigValue::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    if let (Some(username), Some(email), Some(password)) =
        (get("super_admin_username"), get("super_admin_email"), get("super_admin_password"))
    {
        // Never a fatal error: a provisioning conflict (redeploy with a changed .env
        // after the account exists or was renamed by hand) must not prevent the startup
        if let Err(e) = bootstrap_super_admin(&st, &username, &email, &password).await {
            tracing::error!(error = %e, "creazione del Super Admin non riuscita");
        }
    } else if get("super_admin_email").is_some() && get("super_admin_password").is_none() {
        tracing::warn!(
            "NOCT_SUPER_ADMIN_EMAIL è impostata ma manca NOCT_SUPER_ADMIN_PASSWORD: il Super Admin non viene creato"
        );
    }
    if st.is_solo()
        && let Err(e) = ensure_primary_blog(&st).await
    {
        tracing::error!(error = %e, "creazione del blog primario non riuscita");
    }
    Ok(())
}

/// "solo" mode: ensures the primary blog (idempotent) for the oldest Super Admin.
/// Covers `NOCT_SUPER_ADMIN_*` and existing installations without a blog.
async fn ensure_primary_blog(st: &AppState) -> Result<(), String> {
    let mut tx = st.db.begin().await.map_err(|e| e.to_string())?;
    let owner: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT id FROM users WHERE platform_role = 'super_admin' AND is_active ORDER BY created_at, id LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    let Some(owner) = owner else { return Ok(()) };
    let created =
        noct_blogs::primary::ensure_primary_blog(&mut tx, owner, &noct_blogs::primary::SiteInfo::from_state(st))
            .await
            .map_err(|e| e.detail)?;
    tx.commit().await.map_err(|e| e.to_string())?;
    if created.is_some() {
        tracing::info!("blog primario creato");
    }
    Ok(())
}

/// Builds the cookies with the current configuration: if the domain or the attributes are
/// invalid, this is where it is detected.
fn probe_cookies(s: &AuthSettings) -> Result<(), String> {
    let mut res = axum::response::Response::new(axum::body::Body::empty());
    crate::util::set_session_cookies(&mut res, s, "noct_sess_probe", "noct_media_probe")
        .map_err(|e| format!("configurazione dei cookie di sessione: {}", e.detail))
}

async fn bootstrap_super_admin(st: &AppState, username: &str, email: &str, password: &str) -> Result<(), String> {
    let email = normalize_email(email);
    validate_username(username)?;
    validate_email(&email)?;
    validate_password_policy(password)?;
    if noct_core::is_placeholder_secret(password) {
        return Err("NOCT_SUPER_ADMIN_PASSWORD è il valore d'esempio di .env.example: scegline una propria".into());
    }

    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE username = $1 OR email = $2)")
        .bind(username)
        .bind(&email)
        .fetch_one(&st.db)
        .await
        .map_err(|e| e.to_string())?;
    if exists {
        return Ok(());
    }
    let hash = hash_password(password.to_string()).await.map_err(|e| e.detail)?;
    let mut tx = st.db.begin().await.map_err(|e| e.to_string())?;
    // API and worker run this hook at the same time on a fresh start: the registration lock serializes them,
    // and the loser finds the account and stops quietly (no ERROR in the log)
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(noct_blogs::primary::REGISTRATION_LOCK)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    let id: Option<uuid::Uuid> = sqlx::query_scalar(
        "INSERT INTO users (username, email, hashed_password, platform_role) VALUES ($1, $2, $3, 'super_admin') ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(username)
    .bind(&email)
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    let Some(id) = id else {
        tracing::debug!(%username, "Super Admin già creato da un altro processo");
        return Ok(());
    };
    noct_audit::record(
        &mut tx,
        Entry {
            action: "auth.super_admin_bootstrap",
            actor: AuditActor::System,
            target: Some(("user", id)),
            blog_id: None,
            meta: &RequestMeta::default(),
            payload: json!({ "username": username }),
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())?;
    tracing::info!(%username, "Super Admin creato da NOCT_SUPER_ADMIN_*");
    Ok(())
}
