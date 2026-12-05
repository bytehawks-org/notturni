//! `POST /admin/step-up`: current password, plus the second factor if the account has MFA, in exchange
//! for a short-lived token (see [`noct_core::require_step_up`]). The password and the code never end up
//! in the logs or in the audit log.

use crate::handlers_impl::{actor_id, audit};
use axum::response::Response;
use chrono::{DateTime, Utc};
use noct_core::{ApiError, RouteCtx, STEP_UP_TTL_SECS, SecondFactor, body_map, issue_step_up_token, json_response};
use serde_json::{Value, json};
use std::time::Duration;

const USER_LIMIT: u32 = 10;
const IP_LIMIT: u32 = 20;
const WINDOW: Duration = Duration::from_secs(300);
const MAX_PASSWORD_CHARS: usize = 2048;
const MAX_CODE_CHARS: usize = 16;

async fn record(ctx: &RouteCtx, action: &str, payload: Value) -> Result<(), ApiError> {
    let mut tx = ctx.state.db.begin().await?;
    audit(&mut tx, ctx, action, None, payload).await?;
    tx.commit().await?;
    Ok(())
}

/// Records the refusal and returns the error to reply with.
async fn refuse(ctx: &RouteCtx, reason: &str, error: ApiError) -> ApiError {
    match record(ctx, "admin.step_up_failed", json!({ "reason": reason })).await {
        Ok(()) => error,
        Err(e) => e,
    }
}

fn failed() -> ApiError {
    // same message for password and code
    ApiError::bad_request(noct_core::tr!("admin.step_up_invalid")).with_code("step_up_failed")
}

pub async fn step_up(ctx: RouteCtx, _body: crate::AdminStepUpIn) -> Result<Response, ApiError> {
    let st = &ctx.state;
    let user = actor_id(&ctx)?;
    let mut limits = vec![(format!("step_up:user:{user}"), USER_LIMIT)];
    if let Some(ip) = &ctx.meta.ip {
        limits.push((format!("step_up:ip:{ip}"), IP_LIMIT));
    }
    for (key, max) in limits {
        if let Err(wait) = st.limiter.check_closed(&key, max, WINDOW).await {
            return Err(refuse(&ctx, "rate_limited", ApiError::too_many_requests(wait)).await);
        }
    }

    // read by hand: a type error must not repeat the value in the response
    let body = body_map(&ctx.body);
    let password = match body.get("password") {
        Some(Value::String(p)) if !p.is_empty() && p.chars().count() <= MAX_PASSWORD_CHARS => p.clone(),
        _ => return Err(ApiError::bad_request(noct_core::tr!("admin.step_up_password_invalid"))),
    };
    let code = match body.get("code") {
        None | Some(Value::Null) => None,
        Some(Value::String(c)) if c.chars().count() <= MAX_CODE_CHARS => Some(c.trim()).filter(|c| !c.is_empty()),
        Some(_) => return Err(ApiError::bad_request(noct_core::tr!("admin.step_up_code_invalid"))),
    };

    let (hash, mfa_enabled, changed): (Option<String>, bool, Option<DateTime<Utc>>) =
        sqlx::query_as("SELECT hashed_password, mfa_enabled, credentials_changed_at FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(&st.db)
            .await?;
    let Some(hash) = hash else {
        let error =
            ApiError::forbidden(noct_core::tr!("admin.account_without_password")).with_code("step_up_no_password");
        return Err(refuse(&ctx, "no_password", error).await);
    };
    if !noct_auth::accounts::password_matches(password, hash).await? {
        return Err(refuse(&ctx, "password", failed()).await);
    }
    let second_factor = match st.login_gates.second_factor(st, user, code).await? {
        SecondFactor::Verified => true,
        SecondFactor::Rejected => return Err(refuse(&ctx, "second_factor", failed()).await),
        SecondFactor::CodeRequired { method } => {
            record(&ctx, "admin.step_up_code_required", json!({ "method": method })).await?;
            return Ok(json_response(202, &json!({ "code_required": true, "method": method })));
        }
        // MFA saved but no module checks it (for example `auth_mfa` off): never skip the factor
        SecondFactor::NotConfigured if mfa_enabled => {
            let error =
                ApiError::forbidden(noct_core::tr!("admin.mfa_not_verifiable")).with_code("step_up_factor_unavailable");
            return Err(refuse(&ctx, "factor_unavailable", error).await);
        }
        SecondFactor::NotConfigured => false,
    };
    let token =
        issue_step_up_token(st.config.jwt_secret.as_bytes(), user, changed, second_factor, Utc::now().timestamp());
    record(&ctx, "admin.step_up_succeeded", json!({ "second_factor": second_factor })).await?;
    Ok(json_response(200, &json!({ "step_up_token": token, "expires_in": STEP_UP_TTL_SECS })))
}
