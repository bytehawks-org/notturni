//! The verified, read only copy of the directory snapshot.
//!
//! The copy is replaced only by a snapshot that the configured authority signed with a key verified
//! through DNS and HTTPS (and equal to the pinned key, if one is configured), that is well formed, not
//! expired and newer than the stored one of the same authority. A failure keeps the stored copy.
//!
//! The directory serves discovery only: nothing in the copy gives trust to an instance.

use crate::{
    directory_client::{self, Authority},
    directory_format::{self as format, SignedSnapshot, Snapshot},
    peers::{self, PeerError, PeerKey, PeerKind},
};
use chrono::{DateTime, Utc};
use noct_core::{
    ApiError, AppState,
    http::outbound::{Method, OutboundClient, OutboundError, OutboundRequest, StatusCode, Url},
};
use sqlx::{FromRow, PgConnection};
use std::time::Duration;

/// Seconds between two updates of the copy.
const REFRESH_SECS: f64 = 6.0 * 3600.0;
/// Seconds until a failed update is tried again.
const RETRY_SECS: f64 = 3600.0;
/// Largest random delay added to both intervals, in seconds.
const JITTER_SECS: f64 = 1800.0;
/// Limit of the download of a snapshot.
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

/// The stored copy.
#[derive(Debug, Clone, FromRow)]
pub struct Replica {
    pub authority: String,
    pub seq: i64,
    /// The exact signed text.
    pub body: String,
    pub signature: String,
    pub kid: String,
    pub generated_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    /// Last successful update.
    pub fetched_at: DateTime<Utc>,
}

/// The stored copy, if any.
pub async fn stored(conn: &mut PgConnection) -> Result<Option<Replica>, ApiError> {
    Ok(sqlx::query_as(
        "SELECT authority, seq, body, signature, kid, generated_at, expires_at, fetched_at
         FROM federation_directory_replica WHERE id = 1",
    )
    .fetch_optional(conn)
    .await?)
}

/// Why an update was refused: a short code for the log and the administrator.
pub type Refusal = &'static str;

/// Updates the copy if it is due (always with `force`). Does nothing in `solo` mode, on an authority
/// and without a usable URL. A refused update is recorded, not returned as an error.
pub async fn sync(st: &AppState, force: bool) -> Result<(), ApiError> {
    if st.is_solo() || directory_client::is_authority(st) {
        return Ok(());
    }
    let Ok(Some(authority)) = directory_client::authority(st) else { return Ok(()) };
    let due: Option<bool> =
        sqlx::query_scalar("SELECT next_attempt_at <= now() FROM federation_directory_sync WHERE id = 1")
            .fetch_optional(&st.db)
            .await?;
    if !force && due == Some(false) {
        return Ok(());
    }
    let outcome = refresh(st, &authority).await;
    if let Err(reason) = outcome {
        tracing::warn!(authority = authority.fqdn, reason, "directory copy not updated");
    }
    sqlx::query(
        "INSERT INTO federation_directory_sync (id, last_attempt_at, next_attempt_at, last_error)
         VALUES (1, now(), now() + make_interval(secs => $1 + random() * $2), $3)
         ON CONFLICT (id) DO UPDATE SET last_attempt_at = EXCLUDED.last_attempt_at,
             next_attempt_at = EXCLUDED.next_attempt_at, last_error = EXCLUDED.last_error",
    )
    .bind(if outcome.is_ok() { REFRESH_SECS } else { RETRY_SECS })
    .bind(JITTER_SECS)
    .bind(outcome.err())
    .execute(&st.db)
    .await?;
    Ok(())
}

fn peer_refusal(error: PeerError) -> Refusal {
    match error {
        PeerError::Blocked => "authority_blocked",
        PeerError::Throttled => "throttled",
        PeerError::Unavailable => "unavailable",
        PeerError::UnknownKey => "unknown_key",
        PeerError::InvalidName | PeerError::LocalInstance | PeerError::Unverified => "authority_unverified",
    }
}

/// The keys of the authority that can sign the snapshot: all verified ones, or only the pinned one.
fn accepted(keys: Vec<PeerKey>, pin: Option<&str>) -> Result<Vec<PeerKey>, Refusal> {
    let Some(pin) = pin else { return Ok(keys) };
    let pinned: Vec<PeerKey> = keys.into_iter().filter(|k| k.r#pub == pin).collect();
    if pinned.is_empty() { Err("key_pin_mismatch") } else { Ok(pinned) }
}

async fn download(st: &AppState, authority: &Authority) -> Result<SignedSnapshot, Refusal> {
    let url = format!("{}://{}/api/v1/federation/authority/snapshot", authority.scheme, authority.fqdn);
    let mut request = OutboundRequest::new(Method::GET, Url::parse(&url).map_err(|_| "url_invalid")?);
    request.max_response_bytes = format::MAX_RESPONSE_BYTES;
    request.timeout = FETCH_TIMEOUT;
    let response = OutboundClient::new(peers::allow_private(st)).send(request).await.map_err(|e| match e {
        OutboundError::TooLarge(_) => "too_large",
        _ => "unreachable",
    })?;
    if response.status != StatusCode::OK {
        return Err("http_status");
    }
    serde_json::from_slice(&response.body).map_err(|_| "malformed")
}

/// One update from `authority`.
pub async fn refresh(st: &AppState, authority: &Authority) -> Result<(), Refusal> {
    // verification first: an unverified authority receives no snapshot request
    let peer = peers::resolve(st, &authority.fqdn, None).await.map_err(peer_refusal)?;
    if peer.kind != PeerKind::Platform {
        return Err("authority_not_platform");
    }
    let pin = st.module_config_str("federation", "directory_authority_key").map(str::trim).filter(|p| !p.is_empty());
    accepted(peer.keys.clone(), pin)?;
    let signed = download(st, authority).await?;
    let peer = if peer.keys.iter().any(|k| k.kid == signed.kid) {
        peer
    } else {
        // a new key of the authority: verify again (rate limited)
        peers::resolve(st, &authority.fqdn, Some(&signed.kid)).await.map_err(peer_refusal)?
    };
    let keys = accepted(peer.keys, pin)?;
    let snapshot = signed.verify(&keys, peers::allow_private(st)).map_err(|e| match e {
        format::FormatError::TooLarge => "too_large",
        format::FormatError::Malformed => "malformed",
        format::FormatError::Invalid(_) => "invalid",
        format::FormatError::UnknownKey if pin.is_some() => "key_pin_mismatch",
        format::FormatError::UnknownKey => "unknown_key",
        format::FormatError::Signature => "bad_signature",
    })?;
    if snapshot.authority != authority.fqdn {
        return Err("authority_mismatch");
    }
    if snapshot.is_expired(Utc::now()) {
        return Err("expired");
    }
    store(st, &signed, &snapshot).await
}

/// Writes the verified snapshot. The comparison with the stored one and the write are atomic.
async fn store(st: &AppState, signed: &SignedSnapshot, snapshot: &Snapshot) -> Result<(), Refusal> {
    let failed = |error: sqlx::Error| {
        tracing::error!(%error, "directory copy not written");
        "unavailable"
    };
    let mut tx = st.db.begin().await.map_err(failed)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('noct.federation.directory_replica', 0))")
        .execute(&mut *tx)
        .await
        .map_err(failed)?;
    let old = stored(&mut tx).await.map_err(|_| "unavailable")?;
    // sequence numbers count per authority: another configured authority starts again
    if let Some(old) = old.filter(|o| o.authority == snapshot.authority) {
        if snapshot.seq < old.seq {
            return Err("rollback");
        }
        if snapshot.seq == old.seq && signed.snapshot != old.body {
            return Err("seq_conflict");
        }
    }
    sqlx::query(
        "INSERT INTO federation_directory_replica (id, authority, seq, body, signature, kid, generated_at, expires_at)
         VALUES (1, $1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (id) DO UPDATE SET authority = EXCLUDED.authority, seq = EXCLUDED.seq, body = EXCLUDED.body,
             signature = EXCLUDED.signature, kid = EXCLUDED.kid, generated_at = EXCLUDED.generated_at,
             expires_at = EXCLUDED.expires_at, fetched_at = now()",
    )
    .bind(&snapshot.authority)
    .bind(snapshot.seq)
    .bind(&signed.snapshot)
    .bind(&signed.signature)
    .bind(&signed.kid)
    .bind(snapshot.generated_at)
    .bind(snapshot.expires_at)
    .execute(&mut *tx)
    .await
    .map_err(failed)?;
    tx.commit().await.map_err(failed)
}
