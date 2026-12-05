//! Jobs of the module (`[jobs.*]` in module.toml).

use noct_core::{
    AppState,
    bus::{HandlerError, Message},
    mail::Email,
    security::otp::derive_otp,
};
use sqlx::Row;
use uuid::Uuid;

pub const PURPOSE_PASSWORD_RESET: &str = "password_reset";
pub const PURPOSE_READER_SIGNUP: &str = "reader_signup";

/// Sends the reset code. The message carries only the id of the code: the value
/// is regenerated here, so it never passes through the outbox, the bus or the dead letter.
pub async fn send_password_reset(st: AppState, msg: Message) -> Result<(), HandlerError> {
    let code_id = msg
        .payload
        .get("code_id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| HandlerError::Permanent("payload senza `code_id` valido".into()))?;

    let row = sqlx::query(
        "SELECT u.email, u.is_active, (c.consumed_at IS NOT NULL OR c.expires_at <= now()) AS spent
         FROM password_reset_codes c JOIN users u ON u.id = c.user_id WHERE c.id = $1",
    )
    .bind(code_id)
    .fetch_optional(&st.db)
    .await
    .map_err(|e| HandlerError::Retry(e.to_string()))?;
    // Code already used, expired, or user gone: nothing to send, and retrying does not help.
    let Some(row) = row else { return Ok(()) };
    if row.get::<bool, _>("spent") || !row.get::<bool, _>("is_active") {
        return Ok(());
    }

    let code = derive_otp(st.config.jwt_secret.as_bytes(), PURPOSE_PASSWORD_RESET, code_id);
    let body = format!(
        "Hai chiesto di reimpostare la password di Notturni.\n\nIl tuo codice è: {code}\n\n\
         Vale 10 minuti. Se non sei stato tu, ignora questa email: la tua password non cambia.\n"
    );
    st.services
        .mailer
        .send(&Email::text(row.get::<String, _>("email"), "Notturni — codice per reimpostare la password", body))
        .await
        .map_err(|e| HandlerError::Retry(e.to_string()))
}

/// Sends the verification code of a pending reader sign-up. As for the password reset, the message
/// carries only the row id.
pub async fn send_reader_signup(st: AppState, msg: Message) -> Result<(), HandlerError> {
    let id = msg
        .payload
        .get("signup_id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| HandlerError::Permanent("payload senza `signup_id` valido".into()))?;
    let email: Option<String> =
        sqlx::query_scalar("SELECT email FROM reader_signups WHERE id = $1 AND expires_at > now()")
            .bind(id)
            .fetch_optional(&st.db)
            .await
            .map_err(|e| HandlerError::Retry(e.to_string()))?;
    // replaced, used or expired: nothing to send
    let Some(email) = email else { return Ok(()) };

    let code = derive_otp(st.config.jwt_secret.as_bytes(), PURPOSE_READER_SIGNUP, id);
    let body = format!(
        "Hai chiesto di creare un account lettore su Notturni.\n\nIl tuo codice è: {code}\n\n\
         Inseriscilo nella pagina di registrazione, poi scegli username e password. Vale 30 minuti. \
         Se non sei stato tu, ignora questa email: nessun account viene creato.\n"
    );
    st.services
        .mailer
        .send(&Email::text(email, "Notturni — codice per confermare l'indirizzo email", body))
        .await
        .map_err(|e| HandlerError::Retry(e.to_string()))
}

/// Deletes the expired pending sign-ups.
pub async fn purge_reader_signups(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    sqlx::query("DELETE FROM reader_signups WHERE expires_at <= now()")
        .execute(&st.db)
        .await
        .map_err(|e| HandlerError::Retry(e.to_string()))?;
    Ok(())
}
