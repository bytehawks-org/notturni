//! Generation of the signed snapshot.

use crate::store;
use chrono::{DateTime, SubsecRound, TimeDelta, Utc};
use noct_core::{ApiError, AppState};
use noct_federation::{
    client,
    directory_format::{self as format, Entry, EntryKind, EntryStatus, Snapshot},
    peers::{self, PeerKey},
};
use noct_security::{fedkey::InstanceKey, snapshot};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgConnection, types::Json};

/// Snapshots kept in the database.
pub const KEPT: i64 = 24;
/// A snapshot older than this is replaced even without changes.
const MAX_AGE_SECS: i64 = 3600;

#[derive(FromRow)]
struct Row {
    fqdn: String,
    name: String,
    description: String,
    languages: Json<Vec<String>>,
    protocol_versions: Json<Vec<u32>>,
    keys: Json<Vec<PeerKey>>,
    dnssec: Option<bool>,
    software_version: String,
    status: String,
    last_verified_at: DateTime<Utc>,
}

impl From<Row> for Entry {
    fn from(r: Row) -> Self {
        Entry {
            fqdn: r.fqdn,
            kind: EntryKind::Platform,
            name: r.name,
            description: r.description,
            languages: r.languages.0,
            protocol_versions: r.protocol_versions.0,
            keys: r.keys.0,
            dnssec: r.dnssec,
            software_version: r.software_version,
            status: if r.status == "unreachable" { EntryStatus::Unreachable } else { EntryStatus::Active },
            last_verified_at: r.last_verified_at,
        }
    }
}

/// The valid entries, oldest registration first.
async fn entries(conn: &mut PgConnection, allow_private: bool) -> Result<Vec<Entry>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT fqdn, name, description, languages, protocol_versions, keys, dnssec, software_version,
                status::text AS status, last_verified_at
         FROM directory_entries WHERE NOT revoked ORDER BY registered_at, fqdn",
    )
    .fetch_all(conn)
    .await?;
    let valid = rows.into_iter().map(Entry::from).filter(|entry| match entry.validate(allow_private) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(peer = entry.fqdn, reason = %error, "directory entry not published");
            false
        }
    });
    Ok(valid.collect())
}

/// Keeps the leading entries that fit the count and size limits of the format.
fn fit(head: &Snapshot, entries: Vec<Entry>) -> Result<Vec<Entry>, ApiError> {
    let size = |value: Result<String, serde_json::Error>| value.map(|s| s.len()).map_err(ApiError::internal);
    let mut used = size(serde_json::to_string(head))?;
    let total = entries.len();
    let mut kept = Vec::new();
    for entry in entries.into_iter().take(format::MAX_ENTRIES) {
        // one more byte for the separator
        used += size(serde_json::to_string(&entry))? + 1;
        if used > format::MAX_BODY_BYTES {
            break;
        }
        kept.push(entry);
    }
    if kept.len() < total {
        tracing::warn!(left_out = total - kept.len(), "directory snapshot is full");
    }
    Ok(kept)
}

/// Publishes a new snapshot if the entries, the authority name or the signing key changed, or if the
/// latest one is older than one hour. Returns the new sequence number, or `None` if nothing was
/// published.
///
/// The sequence number, the previous hash and the previous authority continue from the latest stored
/// snapshot, whoever signed it.
pub async fn publish(st: &AppState) -> Result<Option<i64>, ApiError> {
    if !crate::active(st) {
        return Ok(None);
    }
    let allow_private = peers::allow_private(st);
    // before the transaction: it needs its own database connection
    let key = client::local_key(st).await.map_err(ApiError::internal)?;
    let kid = key.public_key().kid();
    let mut tx = store::begin(&st.db).await?;
    store::purge_blocked(&mut tx).await?;
    let latest: Option<(i64, String, String, bool)> = sqlx::query_as(
        "SELECT seq, body, kid, created_at <= now() - make_interval(secs => $1)
         FROM directory_snapshots ORDER BY seq DESC LIMIT 1",
    )
    .bind(MAX_AGE_SECS as f64)
    .fetch_optional(&mut *tx)
    .await?;
    let previous = match &latest {
        Some((_, body, _, _)) => Some(Snapshot::parse(body, allow_private).map_err(ApiError::internal)?),
        None => None,
    };
    let predecessor = latest.as_ref().map(|l| l.1.as_str()).zip(previous.as_ref());
    let seq = after(latest.as_ref().map_or(0, |l| l.0))?;
    let next = build(st, &mut tx, predecessor, seq).await?;
    if let (Some((_, _, old_kid, old)), Some(previous)) = (&latest, &previous) {
        let same = *old_kid == kid && previous.authority == next.authority && previous.entries == next.entries;
        if same && !old {
            tx.commit().await?;
            return Ok(None);
        }
    }
    write(st, &mut tx, &key, &next).await?;
    tx.commit().await?;
    Ok(Some(seq))
}

/// The sequence number that follows `seq`.
pub(crate) fn after(seq: i64) -> Result<i64, ApiError> {
    seq.checked_add(1).ok_or_else(|| ApiError::conflict("The snapshot sequence is exhausted."))
}

/// The snapshot number `seq` of the current entries, signed by this instance after `predecessor` (the
/// text and the content of the previous snapshot, whoever signed it).
pub(crate) async fn build(
    st: &AppState,
    conn: &mut PgConnection,
    predecessor: Option<(&str, &Snapshot)>,
    seq: i64,
) -> Result<Snapshot, ApiError> {
    let authority = st.config.instance_fqdn.clone();
    let generated_at = Utc::now().trunc_subsecs(0);
    let mut next = Snapshot {
        v: format::VERSION,
        previous_authority: predecessor.and_then(|(_, p)| {
            if p.authority == authority { p.previous_authority.clone() } else { Some(p.authority.clone()) }
        }),
        previous_sha256: predecessor.map(|(text, _)| hex::encode(Sha256::digest(text.as_bytes()))),
        authority,
        seq,
        generated_at,
        expires_at: generated_at + TimeDelta::days(format::VALIDITY_DAYS),
        entries: Vec::new(),
    };
    let all = entries(conn, peers::allow_private(st)).await?;
    next.entries = fit(&next, all)?;
    Ok(next)
}

/// Signs and stores `next`, and prunes the old snapshots. `conn` is a transaction of [`store::begin`].
pub(crate) async fn write(
    st: &AppState,
    conn: &mut PgConnection,
    key: &InstanceKey,
    next: &Snapshot,
) -> Result<(), ApiError> {
    // never publish a text that readers would refuse
    next.validate(peers::allow_private(st)).map_err(ApiError::internal)?;
    let body = serde_json::to_string(next).map_err(ApiError::internal)?;
    sqlx::query("INSERT INTO directory_snapshots (seq, body, signature, kid) VALUES ($1, $2, $3, $4)")
        .bind(next.seq)
        .bind(&body)
        .bind(snapshot::sign(key, body.as_bytes()))
        .bind(key.public_key().kid())
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM directory_snapshots WHERE seq <= $1").bind(next.seq - KEPT).execute(conn).await?;
    Ok(())
}
