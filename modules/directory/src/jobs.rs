//! The periodic jobs (`[jobs.*]` in module.toml). Both do nothing in `solo` mode.

use crate::{snapshot, store};
use noct_core::{
    ApiError, AppState,
    bus::{HandlerError, Message},
};
use noct_federation::peers::{self, FreshBudget, PeerError};
use sqlx::types::Json;
use tokio::task::JoinSet;

/// Hours between two verifications of one entry.
pub const CHECK_HOURS: i32 = 24;
/// Days of failures after which an entry is listed as unreachable.
pub const UNREACHABLE_DAYS: i32 = 7;
/// Days of failures after which an entry is removed.
pub const REMOVAL_DAYS: i32 = 30;
/// Entries verified by one run. With a run every 5 minutes this covers a full directory more than
/// twice a day, far below the global verification budget.
pub const BATCH: i64 = 20;
/// Verifications that run at the same time.
const CONCURRENCY: usize = 4;

pub async fn snapshot(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    snapshot::publish(&st).await.map(|_| ()).map_err(|e| HandlerError::Retry(e.detail))
}

pub async fn housekeeping(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    run_housekeeping(&st).await.map_err(|e| HandlerError::Retry(e.detail))
}

/// Removes blocked entries and verifies again the entries that are due. Safe between replicas: each
/// entry is claimed by one run.
pub async fn run_housekeeping(st: &AppState) -> Result<(), ApiError> {
    if !crate::active(st) {
        return Ok(());
    }
    let mut tx = store::begin(&st.db).await?;
    store::purge_blocked(&mut tx).await?;
    tx.commit().await?;

    let due: Vec<String> = sqlx::query_scalar(
        "UPDATE directory_entries SET checked_at = now() WHERE fqdn IN (
             SELECT fqdn FROM directory_entries WHERE checked_at <= now() - make_interval(hours => $1)
             ORDER BY checked_at, fqdn LIMIT $2 FOR UPDATE SKIP LOCKED)
         RETURNING fqdn",
    )
    .bind(CHECK_HOURS)
    .bind(BATCH)
    .fetch_all(&st.db)
    .await?;
    let mut tasks = JoinSet::new();
    for fqdn in due {
        if tasks.len() >= CONCURRENCY {
            tasks.join_next().await;
        }
        let st = st.clone();
        tasks.spawn(async move {
            // one broken entry must not stop the others
            if check(&st, &fqdn).await.is_err() {
                tracing::warn!(peer = fqdn, reason = "internal", "directory entry not checked");
            }
        });
    }
    while tasks.join_next().await.is_some() {}
    Ok(())
}

/// What a verification means for an entry.
enum Outcome {
    Update(Box<noct_federation::directory_format::Entry>),
    Failed,
    Remove(&'static str),
}

async fn check(st: &AppState, fqdn: &str) -> Result<(), ApiError> {
    let found: Option<(String, Json<Vec<String>>)> =
        sqlx::query_as("SELECT description, languages FROM directory_entries WHERE fqdn = $1")
            .bind(fqdn)
            .fetch_optional(&st.db)
            .await?;
    let Some((description, languages)) = found else { return Ok(()) };
    let outcome = match peers::verify_fresh(st, fqdn, FreshBudget::Maintenance).await {
        Ok(instance) => match store::entry_of(&instance, description, languages.0) {
            Ok(entry) => Outcome::Update(Box::new(entry)),
            Err(reason) => Outcome::Remove(reason.reason()),
        },
        Err(PeerError::Unverified | PeerError::UnknownKey) => Outcome::Failed,
        Err(PeerError::Blocked) => Outcome::Remove("blocked"),
        Err(PeerError::InvalidName | PeerError::LocalInstance) => Outcome::Remove("name"),
        // a local limit or fault says nothing about the instance: due again at the next run
        Err(error @ (PeerError::Throttled | PeerError::Unavailable)) => {
            sqlx::query("UPDATE directory_entries SET checked_at = now() - make_interval(hours => $2) WHERE fqdn = $1")
                .bind(fqdn)
                .bind(CHECK_HOURS)
                .execute(&st.db)
                .await?;
            let reason = if error == PeerError::Throttled { "throttled" } else { "unavailable" };
            tracing::info!(peer = fqdn, reason, "directory entry check postponed");
            return Ok(());
        }
    };
    let mut tx = store::begin(&st.db).await?;
    match outcome {
        // an update only: an entry delisted during the verification must not come back
        Outcome::Update(e) => {
            sqlx::query(
                "UPDATE directory_entries SET name = $2, protocol_versions = $3, keys = $4, dnssec = $5,
                        software_version = $6, status = 'active', last_verified_at = $7, failing_since = NULL,
                        updated_at = now()
                 WHERE fqdn = $1",
            )
            .bind(fqdn)
            .bind(&e.name)
            .bind(Json(&e.protocol_versions))
            .bind(Json(&e.keys))
            .bind(e.dnssec)
            .bind(&e.software_version)
            .bind(e.last_verified_at)
            .execute(&mut *tx)
            .await?;
        }
        Outcome::Failed => {
            let expired = sqlx::query(
                "DELETE FROM directory_entries
                 WHERE fqdn = $1 AND failing_since <= now() - make_interval(days => $2)",
            )
            .bind(fqdn)
            .bind(REMOVAL_DAYS)
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if expired == 1 {
                store::removed(&mut tx, fqdn, "unreachable").await?;
            } else {
                sqlx::query(
                    "UPDATE directory_entries SET failing_since = coalesce(failing_since, now()),
                            status = CASE WHEN failing_since <= now() - make_interval(days => $2)
                                          THEN 'unreachable'::directory_entry_status ELSE status END,
                            updated_at = now()
                     WHERE fqdn = $1",
                )
                .bind(fqdn)
                .bind(UNREACHABLE_DAYS)
                .execute(&mut *tx)
                .await?;
            }
        }
        Outcome::Remove(reason) => {
            let done =
                sqlx::query("DELETE FROM directory_entries WHERE fqdn = $1").bind(fqdn).execute(&mut *tx).await?;
            if done.rows_affected() == 1 {
                store::removed(&mut tx, fqdn, reason).await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}
