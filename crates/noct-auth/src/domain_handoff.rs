//! Sign-in on the personal domain of a Space. The session cookies of the platform do not travel to
//! another site, so a user signed in on the platform asks for a one-time code bound to the domain
//! (`POST /auth/domain-handoff`) and the browser redeems it on the domain itself
//! (`POST /auth/domain-handoff/redeem`, served there by the Ingress `/api` path). The new session
//! has host-only cookies on the domain: they are never sent to the platform or to other domains.

use crate::{
    AuthSettings, DomainHandoffOut, DomainHandoffRedeem, DomainHandoffRequest,
    handlers_impl::{issue_session, session_response},
};
use axum::{http::header, response::Response};
use noct_audit::{AuditActor, Entry};
use noct_core::{
    ApiError, RouteCtx,
    security::token::{random_secret, sha256_hex},
};
use serde_json::json;
use std::time::Duration;
use uuid::Uuid;

/// Lifetime of a code: the browser redeems it right after the redirect.
pub const HANDOFF_TTL: Duration = Duration::from_secs(60);

fn key(code: &str) -> String {
    format!("auth:handoff:{}", sha256_hex(code))
}

fn bad_code() -> ApiError {
    ApiError::bad_request(noct_core::tr!("auth.handoff_invalid"))
}

fn unavailable(e: impl std::fmt::Display) -> ApiError {
    tracing::warn!(error = %e, "cache non disponibile per l'accesso sul dominio");
    ApiError::new(503, noct_core::tr!("auth.handoff_unavailable"))
}

/// Host of the request, lowercase and without the port.
pub fn request_host(ctx: &RouteCtx) -> Option<String> {
    let raw = ctx.headers.get(header::HOST)?.to_str().ok()?;
    let host =
        raw.rsplit_once(':').filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit())).map_or(raw, |(h, _)| h);
    Some(host.trim_end_matches('.').to_ascii_lowercase())
}

/// `true` if the request reached the API on the personal domain of a Space.
pub fn on_space_domain(ctx: &RouteCtx) -> bool {
    request_host(ctx).is_some_and(|host| noct_core::origins::is_extra(&format!("https://{host}")))
}

/// The settings of the request: on a Space domain the cookies are host-only (the configured
/// `NOCT_SESSION_COOKIE_DOMAIN` belongs to the platform, the browser would reject it there).
pub fn for_request(mut s: AuthSettings, ctx: &RouteCtx) -> AuthSettings {
    if on_space_domain(ctx) {
        s.cookie_domain = None;
    }
    s
}

pub async fn create_domain_handoff(ctx: RouteCtx, body: DomainHandoffRequest) -> Result<DomainHandoffOut, ApiError> {
    let actor = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("auth.not_authenticated")))?;
    let domain = body.domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if !noct_core::origins::is_extra(&format!("https://{domain}")) {
        return Err(ApiError::bad_request(noct_core::tr!("auth.handoff_domain_unknown")));
    }
    let code = random_secret(32);
    let value = json!({"user_id": actor.user_id, "domain": domain}).to_string();
    ctx.state.services.cache.set(&key(&code), &value, Some(HANDOFF_TTL)).await.map_err(unavailable)?;
    Ok(DomainHandoffOut { code, expires_in: HANDOFF_TTL.as_secs() as i64 })
}

pub async fn redeem_domain_handoff(ctx: RouteCtx, body: DomainHandoffRedeem) -> Result<Response, ApiError> {
    let s = crate::AuthSettings::from_state(&ctx.state).map_err(ApiError::internal)?;
    let host = request_host(&ctx).ok_or_else(bad_code)?;
    // Same origin only: a foreign page cannot sign the visitor in with somebody else's code
    let origin = ctx.headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()).unwrap_or_default();
    if origin != format!("https://{host}") || !on_space_domain(&ctx) {
        return Err(bad_code());
    }
    let cache = &ctx.state.services.cache;
    let key = key(body.code.trim());
    // Single use: the first redeem takes the lock, a replay finds it taken
    if cache.try_lock(&format!("{key}:used"), HANDOFF_TTL).await.map_err(unavailable)?.is_none() {
        return Err(bad_code());
    }
    let stored = cache.get(&key).await.map_err(unavailable)?.ok_or_else(bad_code)?;
    cache.delete(&key).await.map_err(unavailable)?;
    let stored: serde_json::Value = serde_json::from_str(&stored).map_err(ApiError::internal)?;
    if stored["domain"].as_str() != Some(host.as_str()) {
        return Err(bad_code());
    }
    let user_id: Uuid = stored["user_id"].as_str().and_then(|u| u.parse().ok()).ok_or_else(bad_code)?;

    let mut tx = ctx.state.db.begin().await?;
    let user: Option<(String, String, bool)> =
        sqlx::query_as("SELECT username, email, is_active FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((username, email, true)) = user else {
        return Err(ApiError::unauthorized(noct_core::tr!("auth.user_invalid")));
    };
    noct_audit::record(
        &mut tx,
        Entry {
            action: "auth.domain_handoff",
            actor: AuditActor::user(user_id, &username, &email),
            target: None,
            blog_id: None,
            meta: &ctx.meta,
            payload: json!({"domain": host}),
        },
    )
    .await
    .map_err(ApiError::internal)?;
    let session = issue_session(&mut tx, &ctx.state, &s, user_id).await?;
    tx.commit().await?;
    session_response(session, &for_request(s, &ctx))
}
