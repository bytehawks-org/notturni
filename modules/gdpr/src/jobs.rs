//! Periodic jobs (`[jobs.*]` in module.toml) and the deletion of storage objects they share with the
//! erasure handlers.

use noct_core::{
    ApiError, AppState, StoredObject,
    bus::{HandlerError, Message},
};
use uuid::Uuid;

/// Rows claimed by one run.
pub const BATCH: i64 = 50;
/// Attempts after which a failure is logged as `error` instead of `warn`.
pub const ERROR_AFTER_ATTEMPTS: i32 = 10;
/// Days a closed row stays in the table before the job removes it.
const KEEP_CLOSED_DAYS: i32 = 7;

/// A storage object recorded for deletion, in the table `gdpr_pending_object_deletions`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PendingObject {
    pub id: Uuid,
    pub bucket: String,
    pub key: String,
    pub attempts: i32,
}

impl PendingObject {
    pub fn object(&self) -> StoredObject {
        StoredObject { bucket: self.bucket.clone(), key: self.key.clone() }
    }
}

pub async fn retry_objects(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    run_retry(&st).await.map_err(|e| HandlerError::Retry(e.detail))
}

/// Deletes again the objects whose earlier attempt failed. Safe between replicas: a run claims its
/// rows by moving `next_attempt_at` ahead, so no other run takes them while this one works.
pub async fn run_retry(st: &AppState) -> Result<(), ApiError> {
    let due: Vec<PendingObject> = sqlx::query_as(
        "UPDATE gdpr_pending_object_deletions SET next_attempt_at = now() + interval '10 minutes' WHERE id IN (
             SELECT id FROM gdpr_pending_object_deletions WHERE deleted_at IS NULL AND next_attempt_at <= now()
             ORDER BY next_attempt_at, id LIMIT $1 FOR UPDATE SKIP LOCKED)
         RETURNING id, bucket, key, attempts",
    )
    .bind(BATCH)
    .fetch_all(&st.db)
    .await?;
    let total = due.len();
    let failed = delete_pending(st, due).await;
    if total > 0 {
        tracing::info!(total, failed, "cancellazione differita degli oggetti dopo la cancellazione account");
    }
    sqlx::query(
        "DELETE FROM gdpr_pending_object_deletions
         WHERE deleted_at IS NOT NULL AND deleted_at < now() - make_interval(days => $1)",
    )
    .bind(KEEP_CLOSED_DAYS)
    .execute(&st.db)
    .await?;
    Ok(())
}

/// Tries each deletion once. A success closes the row. A failure counts the attempt, keeps the error
/// and delays the next attempt (1 minute, doubling, at most one day). Returns the number of failures.
/// The storage treats a missing object as deleted.
pub async fn delete_pending(st: &AppState, rows: Vec<PendingObject>) -> usize {
    let mut failed = 0;
    for row in rows {
        match st.services.storage.delete(&row.bucket, &row.key).await {
            Ok(()) => {
                let r = sqlx::query("UPDATE gdpr_pending_object_deletions SET deleted_at = now() WHERE id = $1")
                    .bind(row.id)
                    .execute(&st.db)
                    .await;
                if let Err(e) = r {
                    // the object is gone; the next run deletes it again and closes the row
                    tracing::warn!(error = %e, id = %row.id, "riga di cancellazione oggetto non chiusa");
                }
            }
            Err(e) => {
                failed += 1;
                let attempts = row.attempts + 1;
                if attempts >= ERROR_AFTER_ATTEMPTS {
                    tracing::error!(error = %e, bucket = row.bucket, key = row.key, attempts, "cancellazione dell'oggetto su storage ancora non riuscita");
                } else {
                    tracing::warn!(error = %e, bucket = row.bucket, key = row.key, attempts, "cancellazione dell'oggetto su storage non riuscita, sarà ritentata");
                }
                let r = sqlx::query(
                    "UPDATE gdpr_pending_object_deletions
                     SET attempts = attempts + 1, last_error = left($2, 500),
                         next_attempt_at = now() + LEAST(interval '1 day', interval '1 minute' * power(2, LEAST(attempts, 11)))
                     WHERE id = $1",
                )
                .bind(row.id)
                .bind(e.to_string())
                .execute(&st.db)
                .await;
                if let Err(e) = r {
                    tracing::warn!(error = %e, id = %row.id, "tentativo di cancellazione non registrato");
                }
            }
        }
    }
    failed
}
