//! Directory entries in the database.
//!
//! Every change of the entries or of the snapshots runs in a transaction opened with [`begin`], which
//! takes one database lock: caps and sequence numbers hold across replicas.

use noct_core::{ApiError, AppState};
use noct_federation::{
    directory_format::{self as format, Entry, EntryKind, EntryStatus, Snapshot},
    peers::{self, Instance, PeerKey, PeerKind},
    store::{self as federation, By},
};
use serde_json::json;
use sqlx::{PgConnection, PgPool, Postgres, Transaction, types::Json};

/// Opens a transaction that excludes every other change of the directory.
pub async fn begin(db: &PgPool) -> Result<Transaction<'static, Postgres>, ApiError> {
    let mut tx = db.begin().await?;
    lock(&mut tx).await?;
    Ok(tx)
}

pub(crate) async fn lock(conn: &mut PgConnection) -> Result<(), ApiError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('noct.directory', 0))").execute(conn).await?;
    Ok(())
}

/// Why a verified instance cannot be listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlistable {
    /// Only platforms are listed.
    Kind,
    /// The display name is too long.
    Name,
}

impl Unlistable {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Kind => "kind",
            Self::Name => "name",
        }
    }
}

/// The entry that lists `instance`, verified now. Informative fields are cut to the format limits.
pub fn entry_of(instance: &Instance, description: String, languages: Vec<String>) -> Result<Entry, Unlistable> {
    let peer = &instance.peer;
    if peer.kind != PeerKind::Platform {
        return Err(Unlistable::Kind);
    }
    if peer.name.chars().count() > format::MAX_NAME_CHARS {
        return Err(Unlistable::Name);
    }
    let version: String = instance.software_version.chars().take(format::MAX_SOFTWARE_VERSION_CHARS).collect();
    Ok(Entry {
        fqdn: peer.fqdn.clone(),
        kind: EntryKind::Platform,
        name: peer.name.clone(),
        description,
        languages,
        protocol_versions: instance.protocol_versions.clone(),
        keys: peer.keys.iter().take(format::MAX_KEYS).cloned().collect(),
        dnssec: instance.dnssec,
        software_version: peers::clean_text(&version),
        status: EntryStatus::Active,
        last_verified_at: noct_core::Timestamp::now(),
    })
}

fn coded(status: u16, code: &'static str, detail: &str) -> ApiError {
    ApiError::new(status, detail).with_code(code)
}

/// Writes `entry`, replacing a previous one of the same instance. The registration date is kept.
async fn upsert(conn: &mut PgConnection, entry: &Entry, domain: &str) -> Result<(), ApiError> {
    let status = match entry.status {
        EntryStatus::Active => "active",
        EntryStatus::Unreachable => "unreachable",
    };
    sqlx::query(
        "INSERT INTO directory_entries (fqdn, domain, name, description, languages, protocol_versions, keys, dnssec,
                software_version, status, last_verified_at, failing_since)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::directory_entry_status, $11,
                 CASE WHEN $10 = 'unreachable' THEN $11 END)
         ON CONFLICT (fqdn) DO UPDATE SET domain = EXCLUDED.domain, name = EXCLUDED.name,
             description = EXCLUDED.description, languages = EXCLUDED.languages,
             protocol_versions = EXCLUDED.protocol_versions, keys = EXCLUDED.keys, dnssec = EXCLUDED.dnssec,
             software_version = EXCLUDED.software_version, status = EXCLUDED.status,
             last_verified_at = EXCLUDED.last_verified_at, failing_since = EXCLUDED.failing_since,
             checked_at = now(), revoked = false, updated_at = now()",
    )
    .bind(&entry.fqdn)
    .bind(domain)
    .bind(&entry.name)
    .bind(&entry.description)
    .bind(Json(&entry.languages))
    .bind(Json(&entry.protocol_versions))
    .bind(Json::<&Vec<PeerKey>>(&entry.keys))
    .bind(entry.dnssec)
    .bind(&entry.software_version)
    .bind(status)
    .bind(entry.last_verified_at)
    .execute(conn)
    .await?;
    Ok(())
}

/// Registers or updates `entry`, whose instance the caller has authenticated and verified.
///
/// Block, caps and write are atomic. A new entry is refused (409) if its registrable domain already
/// holds `max_per_domain` entries or if the directory is full; an update is never refused for a cap.
pub async fn register(st: &AppState, by: &By, entry: &Entry, max_per_domain: i64) -> Result<(), ApiError> {
    let domain = crate::domain::registrable(&entry.fqdn, peers::allow_private(st));
    // the lock of the federation blocks first, so that no block can run between check and write
    let mut tx = federation::begin(&st.db).await?;
    lock(&mut tx).await?;
    if federation::blocked(&mut tx, &entry.fqdn).await? {
        tracing::info!(peer = entry.fqdn, reason = "blocked", "directory registration refused");
        return Err(coded(403, "federation_forbidden", "Request refused."));
    }
    let (known, same_domain, total): (bool, i64, i64) = sqlx::query_as(
        "SELECT coalesce(bool_or(fqdn = $1), false), count(*) FILTER (WHERE domain = $2), count(*)
         FROM directory_entries WHERE NOT revoked",
    )
    .bind(&entry.fqdn)
    .bind(&domain)
    .fetch_one(&mut *tx)
    .await?;
    if !known {
        let refused = if same_domain >= max_per_domain {
            Some(("domain_limit", "Too many instances of this domain."))
        } else if total >= format::MAX_ENTRIES as i64 {
            Some(("directory_full", "The directory is full."))
        } else {
            None
        };
        if let Some((code, detail)) = refused {
            tracing::info!(peer = entry.fqdn, reason = code, "directory registration refused");
            return Err(coded(409, code, detail));
        }
    }
    upsert(&mut tx, entry, &domain).await?;
    let payload = json!({"peer": entry.fqdn, "update": known});
    federation::audit(&mut tx, by, "directory.registered", None, payload).await?;
    tx.commit().await?;
    tracing::info!(peer = entry.fqdn, "directory instance registered");
    Ok(())
}

/// Removes the entry of `fqdn` on its own request. `false` if there was none.
pub async fn delist(st: &AppState, by: &By, fqdn: &str) -> Result<bool, ApiError> {
    let mut tx = begin(&st.db).await?;
    let done = sqlx::query("DELETE FROM directory_entries WHERE fqdn = $1").bind(fqdn).execute(&mut *tx).await?;
    if done.rows_affected() == 0 {
        return Ok(false);
    }
    federation::audit(&mut tx, by, "directory.delisted", None, json!({"peer": fqdn})).await?;
    tx.commit().await?;
    tracing::info!(peer = fqdn, "directory instance delisted");
    Ok(true)
}

/// Records one removal decided by the authority. `conn` is a transaction of [`begin`] that has
/// already deleted the row.
pub(crate) async fn removed(conn: &mut PgConnection, fqdn: &str, reason: &str) -> Result<(), ApiError> {
    let payload = json!({"peer": fqdn, "reason": reason});
    federation::audit(conn, &By::system(), "directory.removed", None, payload).await?;
    tracing::info!(peer = fqdn, reason, "directory instance removed");
    Ok(())
}

/// Removes the entries of blocked instances. `conn` is a transaction of [`begin`].
pub(crate) async fn purge_blocked(conn: &mut PgConnection) -> Result<(), ApiError> {
    let gone: Vec<String> = sqlx::query_scalar(
        "DELETE FROM directory_entries e WHERE revoked
            OR EXISTS (SELECT 1 FROM federation_peers p WHERE p.fqdn = e.fqdn AND p.blocked)
         RETURNING fqdn",
    )
    .fetch_all(&mut *conn)
    .await?;
    for fqdn in gone {
        removed(conn, &fqdn, "blocked").await?;
    }
    Ok(())
}

/// Copies the entries of a validated snapshot into the authority tables, in the transaction `conn`,
/// which must come from [`begin`]. Existing entries, the local instance and blocked instances are
/// skipped. The cap per domain is not applied: the entries were listed already. Returns how many
/// entries were added.
///
/// The caller must have checked signature, sequence number and expiry of the snapshot.
pub async fn import_entries(st: &AppState, conn: &mut PgConnection, snapshot: &Snapshot) -> Result<u64, ApiError> {
    let allow_private = peers::allow_private(st);
    snapshot.validate(allow_private).map_err(|e| ApiError::unprocessable(e.to_string()))?;
    let mut added = 0;
    for entry in &snapshot.entries {
        if entry.fqdn == st.config.instance_fqdn || federation::blocked(conn, &entry.fqdn).await? {
            continue;
        }
        let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM directory_entries WHERE fqdn = $1)")
            .bind(&entry.fqdn)
            .fetch_one(&mut *conn)
            .await?;
        if !exists {
            upsert(conn, entry, &crate::domain::registrable(&entry.fqdn, allow_private)).await?;
            added += 1;
        }
    }
    Ok(added)
}
