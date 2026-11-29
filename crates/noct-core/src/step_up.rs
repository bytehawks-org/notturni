//! Step-up: le operazioni sensibili chiedono, oltre alla sessione, un token di breve durata emesso
//! dopo una nuova verifica di password e secondo fattore (`POST /admin/step-up`).

use crate::{ApiError, RouteCtx};
use chrono::{DateTime, Utc};
use noct_security::jwt;
use serde_json::Value;
use uuid::Uuid;

/// Header con il token di step-up.
pub const STEP_UP_HEADER: &str = "x-noct-step-up";
/// Validità del token.
pub const STEP_UP_TTL_SECS: i64 = 300;
/// `code` del 403 quando il token manca o non vale.
pub const STEP_UP_REQUIRED_CODE: &str = "step_up_required";
const TOKEN_TYPE: &str = "step_up";
/// Istante dell'ultimo cambio di credenziali visto all'emissione, in microsecondi (0 = mai).
const CLAIM_CREDENTIALS: &str = "cred";
/// L'emissione ha verificato un secondo fattore.
const CLAIM_SECOND_FACTOR: &str = "mfa";

fn stamp(changed: Option<DateTime<Utc>>) -> i64 {
    changed.map_or(0, |t| t.timestamp_micros())
}

/// Emette il token per `user`. `credentials_changed_at` è il valore letto **prima** di verificare la
/// password: un cambio concorrente rende il token già non valido.
pub fn issue_step_up_token(
    secret: &[u8],
    user: Uuid,
    credentials_changed_at: Option<DateTime<Utc>>,
    second_factor: bool,
    now: i64,
) -> String {
    let mut claims = serde_json::Map::new();
    claims.insert(CLAIM_CREDENTIALS.into(), stamp(credentials_changed_at).into());
    claims.insert(CLAIM_SECOND_FACTOR.into(), second_factor.into());
    jwt::encode_with(secret, TOKEN_TYPE, user, now, STEP_UP_TTL_SECS, claims)
}

fn required() -> ApiError {
    ApiError::forbidden("Conferma la tua identità per continuare.").with_code(STEP_UP_REQUIRED_CODE)
}

/// `Ok` solo con un token di step-up valido dell'utente della sessione; altrimenti 403
/// [`STEP_UP_REQUIRED_CODE`]. Il token non vale dopo un cambio di password, né se l'account ha
/// attivato l'MFA dopo un'emissione senza secondo fattore.
pub async fn require_step_up(ctx: &RouteCtx) -> Result<(), ApiError> {
    let user = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized("Not authenticated"))?.user_id;
    let mut values = ctx.headers.get_all(STEP_UP_HEADER).iter();
    let (Some(value), None) = (values.next(), values.next()) else { return Err(required()) };
    let token = value.to_str().map_err(|_| required())?;
    let claims = jwt::decode(ctx.state.config.jwt_secret.as_bytes(), token, TOKEN_TYPE, Utc::now().timestamp())
        .map_err(|_| required())?;
    if claims.sub != user {
        return Err(required());
    }
    let row: Option<(Option<DateTime<Utc>>, bool)> =
        sqlx::query_as("SELECT credentials_changed_at, mfa_enabled FROM users WHERE id = $1 AND is_active")
            .bind(user)
            .fetch_optional(&ctx.state.db)
            .await?;
    let Some((changed, mfa_enabled)) = row else { return Err(required()) };
    if claims.extra.get(CLAIM_CREDENTIALS).and_then(Value::as_i64) != Some(stamp(changed))
        || (mfa_enabled && claims.extra.get(CLAIM_SECOND_FACTOR).and_then(Value::as_bool) != Some(true))
    {
        return Err(required());
    }
    Ok(())
}
