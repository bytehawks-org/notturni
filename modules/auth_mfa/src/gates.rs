//! Login gate: if the user has MFA enabled, the login stops with a challenge.

use crate::{CHALLENGE_TTL_SECS, CHALLENGE_TYPE, EMAIL_CODE_TTL_MINUTES, handlers_impl::consume_code};
use async_trait::async_trait;
use noct_core::Timestamp;
use noct_core::{
    ApiError, AppState, LoginGate, SecondFactor,
    bus::{Kind, outbox},
    security::jwt,
};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::sync::Arc;
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn LoginGate>> {
    vec![Arc::new(MfaGate)]
}

/// Creates an email code for `user` and enqueues the job that sends it (same transaction:
/// if the bus is down, the message stays in the outbox). Only the last requested code is valid.
/// Without a working mailer it answers `503` (`mfa_email_unavailable`) instead of promising a code that never
/// arrives (for example when the web SMTP row is unreadable and no environment SMTP applies).
pub async fn issue_email_code(st: &AppState, conn: &mut PgConnection, user: Uuid) -> Result<Uuid, ApiError> {
    if !st.services.mailer.is_configured() {
        return Err(ApiError::new(503, noct_core::tr!("auth_mfa.email_unavailable")).with_code("mfa_email_unavailable"));
    }
    sqlx::query("UPDATE mfa_email_codes SET consumed_at = now() WHERE user_id = $1 AND consumed_at IS NULL")
        .bind(user)
        .execute(&mut *conn)
        .await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO mfa_email_codes (user_id, expires_at) VALUES ($1, now() + make_interval(mins => $2)) RETURNING id",
    )
    .bind(user)
    .bind(EMAIL_CODE_TTL_MINUTES)
    .fetch_one(&mut *conn)
    .await?;
    outbox::enqueue(conn, Kind::Job, "auth_mfa.email.send", &json!({ "code_id": id }))
        .await
        .map_err(ApiError::internal)?;
    Ok(id)
}

/// The active MFA method of the user, if any.
async fn active_method(st: &AppState, user_id: Uuid) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT s.method::text FROM mfa_settings s JOIN users u ON u.id = s.user_id
         WHERE s.user_id = $1 AND u.mfa_enabled AND s.method IS NOT NULL",
    )
    .bind(user_id)
    .fetch_optional(&st.db)
    .await?
    .flatten())
}

struct MfaGate;

#[async_trait]
impl LoginGate for MfaGate {
    fn module(&self) -> &'static str {
        "auth_mfa"
    }

    fn provides_second_factor(&self) -> bool {
        true
    }

    async fn second_factor(&self, st: &AppState, user_id: Uuid, code: Option<&str>) -> Result<SecondFactor, ApiError> {
        let Some(method) = active_method(st, user_id).await? else { return Ok(SecondFactor::NotConfigured) };
        let mut tx = st.db.begin().await?;
        let Some(code) = code.map(str::trim).filter(|c| !c.is_empty()) else {
            if method == "email" {
                issue_email_code(st, &mut tx, user_id).await?;
                tx.commit().await?;
            }
            return Ok(SecondFactor::CodeRequired { method });
        };
        let secret: Option<String> = sqlx::query_scalar("SELECT totp_secret FROM mfa_settings WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
        if !consume_code(&mut tx, st, user_id, &method, secret.as_deref(), code).await? {
            return Ok(SecondFactor::Rejected);
        }
        tx.commit().await?;
        Ok(SecondFactor::Verified)
    }

    async fn challenge(&self, st: &AppState, user_id: Uuid, extra: Option<Value>) -> Result<Option<Value>, ApiError> {
        let Some(method) = active_method(st, user_id).await? else { return Ok(None) };

        if method == "email" {
            let mut tx = st.db.begin().await?;
            issue_email_code(st, &mut tx, user_id).await?;
            tx.commit().await?;
        }
        // The pending SSO link travels in the challenge and completes only after verification
        let mut claims = serde_json::Map::new();
        claims.insert("method".into(), method.clone().into());
        if let Some(link) = extra {
            claims.insert("link".into(), link);
        }
        let challenge = jwt::encode_with(
            st.config.jwt_secret.as_bytes(),
            CHALLENGE_TYPE,
            user_id,
            Timestamp::now().unix(),
            CHALLENGE_TTL_SECS,
            claims,
        );
        Ok(Some(json!({ "mfa_required": true, "method": method, "challenge": challenge })))
    }
}
