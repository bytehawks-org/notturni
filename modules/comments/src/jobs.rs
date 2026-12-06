//! Periodic job that removes the clear emails of anonymous comments written before the keyed hash.

use crate::rules;
use noct_core::{
    ApiError, AppState,
    bus::{HandlerError, Message},
};
use uuid::Uuid;

/// Comments converted in one transaction.
pub const BATCH: i64 = 500;

pub async fn backfill_email_hash(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    run_backfill(&st).await.map(|_| ()).map_err(|e| HandlerError::Retry(e.detail))
}

/// Replaces `comments.author_email` with `author_email_hash` (HMAC) in batches and converts the legacy
/// SHA-256 block hashes of those emails to the HMAC in the same transaction, before the email is dropped.
/// Idempotent: it only selects rows that still have an email. Safe between replicas: rows are claimed with
/// `FOR UPDATE SKIP LOCKED`. Returns the number of converted comments. Logs counts only, never emails.
pub async fn run_backfill(st: &AppState) -> Result<u64, ApiError> {
    let key = rules::email_key(st.config.secrets_key.as_deref(), &st.config.jwt_secret);
    let (mut comments, mut blocks) = (0u64, 0u64);
    loop {
        let mut tx = st.db.begin().await?;
        let rows: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT id, author_email FROM comments WHERE author_email IS NOT NULL
             ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED",
        )
        .bind(BATCH)
        .fetch_all(&mut *tx)
        .await?;
        if rows.is_empty() {
            break;
        }
        let ids: Vec<Uuid> = rows.iter().map(|(id, _)| *id).collect();
        let legacy: Vec<String> = rows.iter().map(|(_, e)| rules::email_hash(e)).collect();
        let hmacs: Vec<String> = rows.iter().map(|(_, e)| rules::email_hmac(&key, e)).collect();
        blocks += sqlx::query(
            "UPDATE blog_blocked_authors b SET email_hash = m.new_hash, updated_at = now()
             FROM unnest($1::text[], $2::text[]) AS m(old_hash, new_hash) WHERE b.email_hash = m.old_hash",
        )
        .bind(&legacy)
        .bind(&hmacs)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        sqlx::query(
            "UPDATE comments c SET author_email_hash = m.new_hash, author_email = NULL
             FROM unnest($1::uuid[], $2::text[]) AS m(id, new_hash) WHERE c.id = m.id",
        )
        .bind(&ids)
        .bind(&hmacs)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        comments += rows.len() as u64;
        if (rows.len() as i64) < BATCH {
            break;
        }
    }
    if comments > 0 {
        tracing::info!(comments, blocks, "anonymous comment emails replaced by keyed hashes");
    }
    Ok(comments)
}
