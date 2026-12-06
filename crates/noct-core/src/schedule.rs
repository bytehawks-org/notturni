//! Periodic jobs: jobs with a `schedule` in `module.toml` are queued at regular intervals.
//!
//! Each replica (API or worker) checks periodically. The conditional `UPDATE` on
//! `noct_schedules` assigns the interval to one replica only, which queues the job in the same transaction
//! (outbox). If the process dies between the decision and the commit, nothing remains: the interval
//! is assigned again in the next cycle. A periodic job must still be idempotent.

use noct_bus::{Kind, outbox};
use serde_json::json;
use sqlx::PgPool;

/// A job to queue every `every_secs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    /// `module.job`: key in `noct_schedules`.
    pub name: String,
    pub subject: String,
    pub every_secs: u64,
}

/// Queues the jobs that are due; returns the names of those queued by this call.
pub async fn run_due(db: &PgPool, schedules: &[Schedule]) -> Result<Vec<String>, sqlx::Error> {
    let mut fired = Vec::new();
    for s in schedules {
        let mut tx = db.begin().await?;
        let due: Option<String> = sqlx::query_scalar(
            "INSERT INTO noct_schedules (name, last_run_at) VALUES ($1, now())
             ON CONFLICT (name) DO UPDATE SET last_run_at = now()
               WHERE noct_schedules.last_run_at <= now() - make_interval(secs => $2)
             RETURNING name",
        )
        .bind(&s.name)
        .bind(s.every_secs as f64)
        .fetch_optional(&mut *tx)
        .await?;
        if due.is_some() {
            outbox::enqueue(&mut tx, Kind::Job, &s.subject, &json!({"scheduled": s.name}))
                .await
                .map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
            fired.push(s.name.clone());
        }
        tx.commit().await?;
    }
    Ok(fired)
}
