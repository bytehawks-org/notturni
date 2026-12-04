//! Instance keys: sealing of the private seed, creation, rotation, emergency revocation and erasure.
//!
//! States: `pending` (published in DNS by the administrator, never signs, not in the instance
//! document) -> `active` (signs; exactly one) -> `retiring` (trusted by peers until `not_after`,
//! then its private part is erased). `compromised` keys lose their private part at once and are
//! never published or used again.
//!
//! Every change after the first key runs under one database lock (see [`begin`]).

use crate::{fqdn, store::By};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use noct_audit::{AuditActor, Entry};
use noct_core::{
    ApiError, AppState, RequestMeta,
    http::dns,
    security::secrets::{self, SecretError},
};
use noct_security::fedkey::{InstanceKey, PublicKey};
use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, Transaction};
use std::time::Duration;

/// Days during which peers still accept a replaced key.
pub const RETIRING_DAYS: i32 = 7;
/// Most keys that can be published at the same time (active, pending and unexpired retiring ones).
/// Peers refuse more than 16 keys or TXT records.
pub const MAX_LIVE_KEYS: i64 = 8;
const DNS_TIMEOUT: Duration = Duration::from_secs(5);

/// Associated data of a sealed private key: a sealed value copied to another row does not open.
fn aad(kid: &str) -> Vec<u8> {
    format!("federation_key:{kid}").into_bytes()
}

/// Seals the private seed of `key` for storage.
pub fn seal(secrets_key: &[u8; 32], key: &InstanceKey) -> String {
    let seed = URL_SAFE_NO_PAD.encode(key.seed());
    secrets::seal_bound(secrets_key, &aad(&key.public_key().kid()), &seed)
}

/// Opens the sealed private key stored for `kid`.
pub fn open(secrets_keys: &[[u8; 32]], kid: &str, sealed: &str) -> Result<InstanceKey, SecretError> {
    let seed = secrets::open_bound(secrets_keys, &aad(kid), sealed)?;
    let seed = URL_SAFE_NO_PAD.decode(seed).ok().and_then(|s| <[u8; 32]>::try_from(s).ok());
    seed.map(|s| InstanceKey::from_seed(&s)).ok_or(SecretError::Malformed)
}

/// Creates the first instance key if the table is empty. Idempotent and safe between concurrent
/// callers and replicas: the partial unique index on the active state lets only one insert win, and
/// only the winner writes the audit event.
///
/// Answers 409 without a usable `NOCT_SECRETS_KEY`, even if a key already exists.
pub async fn ensure_first_key(st: &AppState) -> Result<(), ApiError> {
    let secrets_key =
        st.config.web_settings_key().map_err(|e| ApiError::conflict(format!("Federazione non disponibile: {e}.")))?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM federation_keys)").fetch_one(&st.db).await?;
    if exists {
        return Ok(());
    }
    let key = InstanceKey::generate();
    let public = key.public_key();
    let kid = public.kid();
    let mut tx = st.db.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO federation_keys (kid, public_key, sealed_private_key, state)
         SELECT $1, $2, $3, 'active' WHERE NOT EXISTS (SELECT 1 FROM federation_keys)
         ON CONFLICT DO NOTHING",
    )
    .bind(&kid)
    .bind(public.to_base64url())
    .bind(seal(&secrets_key, &key))
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if inserted == 1 {
        let entry = Entry {
            action: "federation.key_created",
            actor: AuditActor::System,
            target: None,
            blog_id: None,
            meta: &RequestMeta::default(),
            payload: json!({ "kid": kid }),
        };
        noct_audit::record(&mut tx, entry).await.map_err(ApiError::internal)?;
    }
    tx.commit().await?;
    Ok(())
}

/// A transaction that excludes every other change of the keys, also between replicas.
async fn begin(st: &AppState) -> Result<Transaction<'static, Postgres>, ApiError> {
    let mut tx = st.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('noct.federation.keys', 0))").execute(&mut *tx).await?;
    Ok(tx)
}

fn coded(status: u16, code: &'static str, detail: &str) -> ApiError {
    ApiError::new(status, detail).with_code(code)
}

fn secrets_key(st: &AppState) -> Result<[u8; 32], ApiError> {
    st.config.web_settings_key().map_err(|e| ApiError::conflict(format!("Federazione non disponibile: {e}.")))
}

/// `true` if the sealed private key of `kid` opens with the current secrets key.
pub fn usable(st: &AppState, kid: &str, sealed: Option<&str>) -> bool {
    let Ok(secrets) = st.config.web_settings_open_keys() else { return false };
    sealed.is_some_and(|sealed| open(&secrets, kid, sealed).is_ok_and(|k| k.public_key().kid() == kid))
}

async fn audit(conn: &mut PgConnection, by: &By, action: &str, payload: Value) -> Result<(), ApiError> {
    crate::store::audit(conn, by, action, None, payload).await
}

/// Inserts a new key in `state` and returns its identifier.
async fn insert(conn: &mut PgConnection, secrets_key: &[u8; 32], state: &str) -> Result<String, ApiError> {
    let key = InstanceKey::generate();
    let public = key.public_key();
    let kid = public.kid();
    sqlx::query(
        "INSERT INTO federation_keys (kid, public_key, sealed_private_key, state)
         VALUES ($1, $2, $3, $4::federation_key_state)",
    )
    .bind(&kid)
    .bind(public.to_base64url())
    .bind(seal(secrets_key, &key))
    .bind(state)
    .execute(conn)
    .await?;
    Ok(kid)
}

/// The pending key as `(kid, public key, sealed private key)`.
async fn pending(conn: &mut PgConnection) -> Result<Option<(String, String, Option<String>)>, ApiError> {
    Ok(sqlx::query_as(
        "SELECT kid, public_key, sealed_private_key FROM federation_keys WHERE state = 'pending'
         ORDER BY created_at, kid LIMIT 1",
    )
    .fetch_optional(conn)
    .await?)
}

/// Starts a rotation: creates the only pending key and returns its identifier.
///
/// A pending key that does not open with the current `NOCT_SECRETS_KEY` can never be activated: it
/// is discarded and replaced. It never signed and was never trusted.
pub async fn rotate(st: &AppState, by: &By) -> Result<String, ApiError> {
    let secrets_key = secrets_key(st)?;
    ensure_first_key(st).await?;
    let mut tx = begin(st).await?;
    let mut discarded = None;
    if let Some((kid, _, sealed)) = pending(&mut tx).await? {
        if usable(st, &kid, sealed.as_deref()) {
            return Err(coded(409, "rotation_pending", "Esiste già una rotazione in attesa della pubblicazione DNS."));
        }
        sqlx::query("DELETE FROM federation_keys WHERE state = 'pending'").execute(&mut *tx).await?;
        discarded = Some(kid);
    }
    let live: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM federation_keys
         WHERE state = 'active' OR (state = 'retiring' AND not_after > now())",
    )
    .fetch_one(&mut *tx)
    .await?;
    if live >= MAX_LIVE_KEYS - 1 {
        return Err(coded(409, "too_many_keys", "Troppe chiavi ancora valide: attendi la scadenza delle precedenti."));
    }
    let kid = insert(&mut tx, &secrets_key, "pending").await?;
    let payload = json!({ "kid": kid, "discarded": discarded });
    audit(&mut tx, by, "federation.key_rotation_started", payload).await?;
    tx.commit().await?;
    Ok(kid)
}

/// Activates the pending key if its TXT record is visible in DNS: it becomes `active` and the
/// previous one `retiring` for [`RETIRING_DAYS`] days, in one transaction.
///
/// Errors (409 or 502) carry a code: `no_pending_key`, `key_unusable`, `txt_not_visible`,
/// `dns_unavailable`.
pub async fn activate(st: &AppState, by: &By) -> Result<(), ApiError> {
    let none = || coded(409, "no_pending_key", "Nessuna chiave in attesa.");
    let (kid, public, sealed) = pending(&mut *st.db.acquire().await?).await?.ok_or_else(none)?;
    // an unusable key must not replace one that works
    if !usable(st, &kid, sealed.as_deref()) {
        return Err(coded(
            409,
            "key_unusable",
            "La chiave in attesa non si apre con NOCT_SECRETS_KEY attuale: avvia una nuova rotazione.",
        ));
    }
    let public = PublicKey::from_base64url(&public).map_err(ApiError::internal)?;
    // the lookup runs outside the transaction: no lock is held while the network answers
    let name = fqdn::txt_name(&st.config.instance_fqdn);
    let server = st.config.dns_server.as_deref().unwrap_or_default();
    let records = dns::lookup_txt(server, DNS_TIMEOUT, &name).await.map_err(|error| {
        tracing::warn!(%error, "federation own TXT lookup failed");
        coded(502, "dns_unavailable", "Interrogazione DNS non riuscita.")
    })?;
    if !records.iter().any(|r| PublicKey::from_txt_record(r).is_ok_and(|k| k == public)) {
        return Err(coded(409, "txt_not_visible", "Il record TXT della nuova chiave non è ancora visibile."));
    }

    let mut tx = begin(st).await?;
    // first the old key: the unique index allows one active row at every instant
    let previous: Option<String> = sqlx::query_scalar(
        "UPDATE federation_keys SET state = 'retiring', not_after = now() + make_interval(days => $1),
                updated_at = now() WHERE state = 'active' RETURNING kid",
    )
    .bind(RETIRING_DAYS)
    .fetch_optional(&mut *tx)
    .await?;
    let activated = sqlx::query(
        "UPDATE federation_keys SET state = 'active', updated_at = now() WHERE kid = $1 AND state = 'pending'",
    )
    .bind(&kid)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    // changed meanwhile (activated or revoked): the dropped transaction keeps the old key active
    if activated != 1 {
        return Err(none());
    }
    audit(&mut tx, by, "federation.key_rotated", json!({ "kid": kid, "previous": previous })).await?;
    tx.commit().await?;
    Ok(())
}

/// The automatic form of [`activate`]: nothing happens without a pending key or its TXT record.
pub async fn activate_if_published(st: &AppState) -> Result<(), ApiError> {
    match activate(st, &By::system()).await {
        Err(e) if matches!(e.code, Some("no_pending_key" | "txt_not_visible")) => Ok(()),
        other => other,
    }
}

/// Emergency revocation of `kid`: it becomes `compromised` and its private part is erased. If it was
/// the active key, a new key is active in the same transaction, and a pending key is discarded.
///
/// Until the TXT record of the replacement is published, peers cannot verify it. They keep accepting
/// the compromised key until their next verification of this instance (cache of one hour).
pub async fn compromise(st: &AppState, by: &By, kid: &str) -> Result<(), ApiError> {
    let mut tx = begin(st).await?;
    let state: Option<String> = sqlx::query_scalar("SELECT state::text FROM federation_keys WHERE kid = $1")
        .bind(kid)
        .fetch_optional(&mut *tx)
        .await?;
    let state = state.ok_or_else(|| ApiError::not_found("Chiave non trovata."))?;
    if state == "compromised" {
        return Err(coded(409, "key_already_compromised", "La chiave è già segnata come compromessa."));
    }
    // checked before any change: an active key is never revoked without a replacement
    let secrets_key = if state == "active" { Some(secrets_key(st)?) } else { None };
    sqlx::query(
        "UPDATE federation_keys SET state = 'compromised', sealed_private_key = NULL, not_after = now(),
                updated_at = now() WHERE kid = $1",
    )
    .bind(kid)
    .execute(&mut *tx)
    .await?;
    let (mut replacement, mut discarded) = (None, None);
    if let Some(secrets_key) = secrets_key {
        // a pending key was stored next to the revoked one: do not trust it either
        discarded =
            sqlx::query_scalar::<_, String>("DELETE FROM federation_keys WHERE state = 'pending' RETURNING kid")
                .fetch_optional(&mut *tx)
                .await?;
        replacement = Some(insert(&mut tx, &secrets_key, "active").await?);
    }
    let payload = json!({ "kid": kid, "was": state, "replacement": replacement, "discarded": discarded });
    audit(&mut tx, by, "federation.key_compromised", payload).await?;
    tx.commit().await?;
    Ok(())
}

/// Erases, irreversibly, the private part of retiring keys whose `not_after` has passed. Returns how
/// many. The instance document stops listing them at `not_after` by itself.
pub async fn erase_expired(st: &AppState) -> Result<u64, ApiError> {
    let mut tx = begin(st).await?;
    let erased = sqlx::query(
        "UPDATE federation_keys SET sealed_private_key = NULL, updated_at = now()
         WHERE state = 'retiring' AND not_after <= now() AND sealed_private_key IS NOT NULL",
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    if erased > 0 {
        tracing::info!(erased, "federation expired private keys erased");
    }
    Ok(erased)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_key_opens_only_with_its_kid_and_secrets_key() {
        let key = InstanceKey::from_seed(&[3; 32]);
        let kid = key.public_key().kid();
        let sealed = seal(&[1; 32], &key);
        assert!(!sealed.contains(&URL_SAFE_NO_PAD.encode(key.seed())));
        assert_eq!(open(&[[1; 32]], &kid, &sealed).unwrap().seed(), key.seed());
        let other = InstanceKey::from_seed(&[4; 32]).public_key().kid();
        assert!(open(&[[1; 32]], &other, &sealed).is_err());
        assert!(open(&[[2; 32]], &kid, &sealed).is_err());
    }
}
