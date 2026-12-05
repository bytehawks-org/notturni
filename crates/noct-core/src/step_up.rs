//! Step-up: sensitive operations require, in addition to the session, a short-lived token issued
//! after a new password check and second factor (`POST /admin/step-up`).

use crate::{ApiError, RouteCtx};
use chrono::{DateTime, Utc};
use noct_security::jwt;
use serde_json::Value;
use uuid::Uuid;

/// Header that carries the step-up token.
pub const STEP_UP_HEADER: &str = "x-noct-step-up";
/// Token validity.
pub const STEP_UP_TTL_SECS: i64 = 300;
/// `code` of the 403 when the token is missing or invalid.
pub const STEP_UP_REQUIRED_CODE: &str = "step_up_required";
const TOKEN_TYPE: &str = "step_up";
/// Time of the last credential change seen at issue, in microseconds (0 = never).
const CLAIM_CREDENTIALS: &str = "cred";
/// The issue verified a second factor.
const CLAIM_SECOND_FACTOR: &str = "mfa";

fn stamp(changed: Option<DateTime<Utc>>) -> i64 {
    changed.map_or(0, |t| t.timestamp_micros())
}

/// Issues the token for `user`. `credentials_changed_at` is the value read **before** checking the
/// password: a concurrent change makes the token invalid at once.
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
    ApiError::forbidden(crate::tr!("core.step_up_required")).with_code(STEP_UP_REQUIRED_CODE)
}

/// `Ok` only with a valid step-up token of the session user; otherwise 403
/// [`STEP_UP_REQUIRED_CODE`]. The token is not valid after a password change, nor if the account
/// enabled MFA after an issue without a second factor.
pub async fn require_step_up(ctx: &RouteCtx) -> Result<(), ApiError> {
    let user = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized(crate::tr!("core.not_authenticated")))?.user_id;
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
