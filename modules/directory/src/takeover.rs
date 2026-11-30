//! Manual takeover: this instance becomes the authority and continues the snapshot that it copied.
//! There is no automatic failover. The other instances change `NOCT_DIRECTORY_URL` by hand.

use crate::{domain, snapshot, store};
use chrono::Utc;
use noct_core::{ApiError, AppState};
use noct_federation::{
    client,
    directory_format::{Entry, Snapshot},
    directory_replica, peers,
    store::{self as federation, By},
};
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;

/// What a takeover did.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub seq: i64,
    pub previous_authority: String,
    pub previous_seq: i64,
    /// Entries added from the copy.
    pub imported: u64,
    pub skipped_blocked: u64,
    pub skipped_domain_limit: u64,
    /// Seconds since the copied snapshot was generated.
    pub replica_age_seconds: i64,
    pub replica_expired: bool,
}

fn refused(code: &'static str, detail: &str) -> ApiError {
    ApiError::new(409, detail).with_code(code)
}

/// Imports the verified copy and signs the next snapshot with `authority` = this instance, all in one
/// transaction. An expired copy is accepted: the report says how old it is.
pub async fn run(st: &AppState, by: &By, max_per_domain: i64) -> Result<Report, ApiError> {
    let allow_private = peers::allow_private(st);
    // before the transaction: it needs its own database connection
    let key = client::local_key(st).await.map_err(ApiError::internal)?;
    // the same lock order as a registration: federation blocks first
    let mut tx = federation::begin(&st.db).await?;
    store::lock(&mut tx).await?;
    let copy = directory_replica::stored(&mut tx)
        .await?
        .ok_or_else(|| refused("directory_no_replica", "There is no verified copy of a directory."))?;
    // the signature was verified when the copy was stored; the format is checked again
    let mut source = Snapshot::parse(&copy.body, allow_private)
        .map_err(|_| refused("directory_replica_invalid", "The stored copy is not usable."))?;
    if source.authority == st.config.instance_fqdn {
        return Err(refused("already_taken_over", "This instance is already the authority of the copy."));
    }
    let local: Option<(i64, String)> =
        sqlx::query_as("SELECT seq, body FROM directory_snapshots ORDER BY seq DESC LIMIT 1")
            .fetch_optional(&mut *tx)
            .await?;
    // a second takeover of the same copy would bring back entries removed since the first one
    let done = local.as_ref().and_then(|(_, body)| Snapshot::parse(body, allow_private).ok()).is_some_and(|l| {
        l.authority == st.config.instance_fqdn
            && l.previous_authority.as_ref() == Some(&source.authority)
            && l.seq > source.seq
    });
    if done {
        return Err(refused("already_taken_over", "This copy was already taken over."));
    }

    store::purge_blocked(&mut tx).await?;
    let known: Vec<(String, String)> =
        sqlx::query_as("SELECT fqdn, domain FROM directory_entries").fetch_all(&mut *tx).await?;
    let mut per_domain: HashMap<String, i64> = HashMap::new();
    for (_, domain) in &known {
        *per_domain.entry(domain.clone()).or_default() += 1;
    }
    let (mut skipped_blocked, mut skipped_domain_limit) = (0, 0);
    let all = source.clone();
    let mut kept: Vec<Entry> = Vec::new();
    for entry in std::mem::take(&mut source.entries) {
        if entry.fqdn == st.config.instance_fqdn || known.iter().any(|(fqdn, _)| *fqdn == entry.fqdn) {
            continue;
        }
        if federation::blocked(&mut tx, &entry.fqdn).await? {
            skipped_blocked += 1;
            continue;
        }
        // the snapshot lists the oldest registrations first: they keep their place
        let count = per_domain.entry(domain::registrable(&entry.fqdn, allow_private)).or_default();
        if *count >= max_per_domain {
            skipped_domain_limit += 1;
            continue;
        }
        *count += 1;
        kept.push(entry);
    }
    source.entries = kept;
    let imported = store::import_entries(st, &mut tx, &source).await?;

    // the copied snapshot is stored as it is, so that the chain of hashes and numbers continues
    sqlx::query(
        "INSERT INTO directory_snapshots (seq, body, signature, kid) VALUES ($1, $2, $3, $4)
         ON CONFLICT (seq) DO UPDATE SET body = EXCLUDED.body, signature = EXCLUDED.signature, kid = EXCLUDED.kid,
             created_at = now()",
    )
    .bind(copy.seq)
    .bind(&copy.body)
    .bind(&copy.signature)
    .bind(&copy.kid)
    .execute(&mut *tx)
    .await?;
    // own snapshots published before the takeover can be ahead: numbers never go back
    let seq = snapshot::after(local.map_or(0, |l| l.0).max(copy.seq))?;
    let next = snapshot::build(st, &mut tx, Some((&copy.body, &all)), seq).await?;
    snapshot::write(st, &mut tx, &key, &next).await?;

    let now = Utc::now();
    let report = Report {
        seq,
        previous_authority: all.authority.clone(),
        previous_seq: copy.seq,
        imported,
        skipped_blocked,
        skipped_domain_limit,
        replica_age_seconds: now.signed_duration_since(all.generated_at).num_seconds().max(0),
        replica_expired: all.is_expired(now),
    };
    let payload = json!(report);
    federation::audit(&mut tx, by, "directory.takeover", None, payload).await?;
    tx.commit().await?;
    tracing::info!(previous = report.previous_authority, seq, "directory taken over");
    Ok(report)
}
