//! `POST /admin/step-up`: password attuale, più il secondo fattore se l'account ha l'MFA, in cambio
//! di un token di breve durata (vedi [`noct_core::require_step_up`]). Password e codice non finiscono
//! mai nei log né nel registro di audit.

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

/// Registra il rifiuto e restituisce l'errore da rispondere.
async fn refuse(ctx: &RouteCtx, reason: &str, error: ApiError) -> ApiError {
    match record(ctx, "admin.step_up_failed", json!({ "reason": reason })).await {
        Ok(()) => error,
        Err(e) => e,
    }
}

fn failed() -> ApiError {
    // stesso messaggio per password e codice
    ApiError::bad_request("Password o codice non validi.").with_code("step_up_failed")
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

    // letti a mano: un errore di tipo non deve ripetere il valore nella risposta
    let body = body_map(&ctx.body);
    let password = match body.get("password") {
        Some(Value::String(p)) if !p.is_empty() && p.chars().count() <= MAX_PASSWORD_CHARS => p.clone(),
        _ => return Err(ApiError::bad_request("`password` non valida.")),
    };
    let code = match body.get("code") {
        None | Some(Value::Null) => None,
        Some(Value::String(c)) if c.chars().count() <= MAX_CODE_CHARS => Some(c.trim()).filter(|c| !c.is_empty()),
        Some(_) => return Err(ApiError::bad_request("`code` non valido.")),
    };

    let (hash, mfa_enabled, changed): (Option<String>, bool, Option<DateTime<Utc>>) =
        sqlx::query_as("SELECT hashed_password, mfa_enabled, credentials_changed_at FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(&st.db)
            .await?;
    let Some(hash) = hash else {
        let error = ApiError::forbidden(
            "L'account non ha una password (accesso solo tramite SSO): impostane una con «password dimenticata».",
        )
        .with_code("step_up_no_password");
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
        // MFA salvata ma nessun modulo la verifica (es. `auth_mfa` spento): mai saltare il fattore
        SecondFactor::NotConfigured if mfa_enabled => {
            let error = ApiError::forbidden(
                "L'account ha l'autenticazione a due fattori ma non è verificabile: attiva il modulo `auth_mfa`.",
            )
            .with_code("step_up_factor_unavailable");
            return Err(refuse(&ctx, "factor_unavailable", error).await);
        }
        SecondFactor::NotConfigured => false,
    };
    let token =
        issue_step_up_token(st.config.jwt_secret.as_bytes(), user, changed, second_factor, Utc::now().timestamp());
    record(&ctx, "admin.step_up_succeeded", json!({ "second_factor": second_factor })).await?;
    Ok(json_response(200, &json!({ "step_up_token": token, "expires_in": STEP_UP_TTL_SECS })))
}
