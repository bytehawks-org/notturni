//! Verification of remote instances and the cache of their keys.
//!
//! A peer is verified when the TXT records of `_notturni-federation.<fqdn>` and the instance
//! document served by `<fqdn>` publish the same key. Only keys present in both are trusted, for
//! [`CACHE_SECS`] seconds. Nothing is trusted after that without a new successful verification.
//!
//! A verification can be started by unauthenticated input, so every fetch is bounded:
//! one fetch at a time per peer, a budget per peer and a global budget per minute, a negative cache
//! for failures, and at most one forced refresh (unknown key) per peer every [`REFRESH_SECS`].

use crate::fqdn;
use chrono::{DateTime, Utc};
use noct_core::{
    AppState,
    http::{
        dns,
        outbound::{Method, OutboundClient, OutboundRequest, StatusCode, Url},
    },
};
use noct_security::fedkey::PublicKey;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json};
use std::time::Duration;
use tokio::time::Instant;

/// Lifetime of a successful verification, in seconds.
pub const CACHE_SECS: i64 = 3600;
/// Shortest distance between a fetch and a refresh forced by an unknown key, in seconds.
pub const REFRESH_SECS: i64 = 300;
/// Lifetime of a cached failure.
pub const NEGATIVE_TTL: Duration = Duration::from_secs(60);
/// Fetches allowed per peer in each [`BUDGET_WINDOW`].
pub const PEER_BUDGET: u32 = 5;
/// Fetches allowed in each [`BUDGET_WINDOW`], counted separately for peers verified before and for
/// new names, so that a flood of invented names cannot stop the refresh of known peers.
pub const GLOBAL_BUDGET: u32 = 60;
const BUDGET_WINDOW: Duration = Duration::from_secs(60);

/// Largest accepted instance document, in bytes.
const MAX_DOCUMENT_BYTES: usize = 32 * 1024;
const MAX_NAME_CHARS: usize = 256;
const MAX_KEYS: usize = dns::MAX_TXT_RECORDS;
const MAX_VERSIONS: usize = 16;
const PROTOCOL_VERSION: u32 = 1;
const DNS_TIMEOUT: Duration = Duration::from_secs(5);
/// Limit of the optional DNSSEC signal query; with the other steps it stays inside [`FETCH_TIMEOUT`].
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// Limit of one whole verification (DNS and HTTPS).
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
/// Must stay longer than [`FETCH_TIMEOUT`].
const LOCK_TTL: Duration = Duration::from_secs(30);
/// Longest wait for a verification that another request is running.
const LOCK_WAIT: Duration = Duration::from_secs(20);
const LOCK_POLL: Duration = Duration::from_millis(50);

/// A trusted public key of a peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerKey {
    pub kid: String,
    /// Unpadded base64url.
    pub r#pub: String,
    pub not_after: Option<DateTime<Utc>>,
}

impl PeerKey {
    fn expired(&self, now: DateTime<Utc>) -> bool {
        self.not_after.is_some_and(|t| t <= now)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerKind {
    Solo,
    Platform,
}

impl PeerKind {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "solo" => Some(Self::Solo),
            "platform" => Some(Self::Platform),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solo => "solo",
            Self::Platform => "platform",
        }
    }
}

/// A verified peer.
#[derive(Debug, Clone)]
pub struct Peer {
    pub fqdn: String,
    pub kind: PeerKind,
    /// Display name chosen by the peer: untrusted plain text, without control characters.
    pub name: String,
    /// Not expired keys; never empty.
    pub keys: Vec<PeerKey>,
}

/// A peer as a new verification found it.
#[derive(Debug, Clone)]
pub struct Instance {
    pub peer: Peer,
    /// See [`dnssec_signal`].
    pub dnssec: Option<bool>,
    pub protocol_versions: Vec<u32>,
    /// Untrusted plain text, without control characters; possibly empty.
    pub software_version: String,
}

/// The global budget of a [`verify_fresh`] call. Neither is the budget of inbound verification.
#[derive(Debug, Clone, Copy)]
pub enum FreshBudget {
    /// A request of the verified peer itself.
    Registration,
    /// A periodic job.
    Maintenance,
}

/// Why a peer is not trusted. No variant carries resolver or network detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PeerError {
    #[error("invalid peer name")]
    InvalidName,
    #[error("the local instance cannot be a peer")]
    LocalInstance,
    #[error("the peer is blocked")]
    Blocked,
    #[error("the peer cannot be verified")]
    Unverified,
    #[error("the key is not published by the peer")]
    UnknownKey,
    #[error("too many verifications, retry later")]
    Throttled,
    #[error("verification is temporarily unavailable")]
    Unavailable,
}

/// The development switch `NOCT_FEDERATION_ALLOW_PRIVATE`.
pub fn allow_private(st: &AppState) -> bool {
    st.module_flag("federation", "allow_private").unwrap_or(false)
}

/// The canonical name of a remote peer; refuses invalid names and the local instance.
pub fn remote_name(st: &AppState, raw: &str) -> Result<String, PeerError> {
    let name = fqdn::normalize(raw, allow_private(st)).ok_or(PeerError::InvalidName)?;
    if name == st.config.instance_fqdn {
        return Err(PeerError::LocalInstance);
    }
    Ok(name)
}

fn unavailable(error: impl std::fmt::Display) -> PeerError {
    tracing::error!(%error, "federation peer verification unavailable");
    PeerError::Unavailable
}

/// `true` if the administrator blocked the peer. `fqdn` must be canonical.
pub async fn is_blocked(st: &AppState, fqdn: &str) -> Result<bool, PeerError> {
    let blocked: Option<bool> = sqlx::query_scalar("SELECT blocked FROM federation_peers WHERE fqdn = $1")
        .bind(fqdn)
        .fetch_optional(&st.db)
        .await
        .map_err(unavailable)?;
    Ok(blocked.unwrap_or(false))
}

#[derive(FromRow)]
struct Row {
    kind: Option<String>,
    name: Option<String>,
    verified_keys: Option<Json<Vec<PeerKey>>>,
    verified_before: bool,
    fresh: bool,
    /// A fetch started less than [`REFRESH_SECS`] ago.
    attempted_recently: bool,
    blocked: bool,
}

async fn load(st: &AppState, fqdn: &str) -> Result<Option<Row>, PeerError> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT kind::text AS kind, name, verified_keys, verified_at IS NOT NULL AS verified_before,
                COALESCE(verified_at > now() - make_interval(secs => $2), false) AS fresh,
                COALESCE(last_refresh_attempt > now() - make_interval(secs => $3), false) AS attempted_recently,
                blocked
         FROM federation_peers WHERE fqdn = $1",
    )
    .bind(fqdn)
    .bind(CACHE_SECS as f64)
    .bind(REFRESH_SECS as f64)
    .fetch_optional(&st.db)
    .await
    .map_err(unavailable)?;
    match row {
        Some(row) if row.blocked => Err(PeerError::Blocked),
        row => Ok(row),
    }
}

/// The cached peer, only if the verification is still valid and holds `kid` (or any key).
fn cached(fqdn: &str, row: &Row, kid: Option<&str>) -> Option<Peer> {
    if !row.fresh {
        return None;
    }
    let now = Utc::now();
    let keys: Vec<PeerKey> = row.verified_keys.as_ref()?.0.iter().filter(|k| !k.expired(now)).cloned().collect();
    if keys.is_empty() || kid.is_some_and(|kid| keys.iter().all(|k| k.kid != kid)) {
        return None;
    }
    Some(Peer { fqdn: fqdn.to_string(), kind: PeerKind::parse(row.kind.as_deref()?)?, name: row.name.clone()?, keys })
}

fn negative_key(fqdn: &str) -> String {
    format!("fed:verify:failed:{fqdn}")
}

async fn failed_recently(st: &AppState, fqdn: &str) -> Result<bool, PeerError> {
    // without the cache the limits cannot be applied: no fetch
    Ok(st.services.cache.get(&negative_key(fqdn)).await.map_err(unavailable)?.is_some())
}

/// The verified peer named `raw`, from the cache or from a new verification.
///
/// With `kid` the result holds that key; a key unknown to a valid cache forces a new verification,
/// at most once every [`REFRESH_SECS`].
pub async fn resolve(st: &AppState, raw: &str, kid: Option<&str>) -> Result<Peer, PeerError> {
    let fqdn = remote_name(st, raw)?;
    let deadline = Instant::now() + LOCK_WAIT;
    let lock = format!("fed:verify:lock:{fqdn}");
    loop {
        if let Some(peer) = load(st, &fqdn).await?.and_then(|row| cached(&fqdn, &row, kid)) {
            return Ok(peer);
        }
        if failed_recently(st, &fqdn).await? {
            return Err(PeerError::Unverified);
        }
        if let Some(token) = st.services.cache.try_lock(&lock, LOCK_TTL).await.map_err(unavailable)? {
            // a separate task: a caller that goes away must not leave the lock and the result behind
            let (st, kid) = (st.clone(), kid.map(str::to_string));
            let task = tokio::spawn(async move {
                let result = refresh(&st, &fqdn, kid.as_deref()).await;
                if let Err(error) = st.services.cache.unlock(&lock, &token).await {
                    tracing::warn!(%error, "federation verification lock not released");
                }
                result
            });
            return task.await.map_err(unavailable)?;
        }
        if Instant::now() >= deadline {
            return Err(PeerError::Unavailable);
        }
        tokio::time::sleep(LOCK_POLL).await;
    }
}

/// Runs under the per peer lock.
async fn refresh(st: &AppState, fqdn: &str, kid: Option<&str>) -> Result<Peer, PeerError> {
    // another request may have finished between the first check and the lock
    let row = load(st, fqdn).await?;
    if let Some(peer) = row.as_ref().and_then(|row| cached(fqdn, row, kid)) {
        return Ok(peer);
    }
    if failed_recently(st, fqdn).await? {
        return Err(PeerError::Unverified);
    }
    let forced = row.as_ref().is_some_and(|r| r.fresh);
    let known = row.as_ref().is_some_and(|r| r.verified_before);
    // checked before the budgets: a flood of unknown keys must not use up the budget of the peer
    if forced && row.as_ref().is_some_and(|r| r.attempted_recently) {
        return Err(PeerError::UnknownKey);
    }

    let global = if known { "fed:verify:global:known" } else { "fed:verify:global:new" };
    for (key, max) in [(format!("fed:verify:peer:{fqdn}"), PEER_BUDGET), (global.to_string(), GLOBAL_BUDGET)] {
        if st.limiter.check_closed(&key, max, BUDGET_WINDOW).await.is_err() {
            tracing::warn!(peer = fqdn, "federation verification budget exhausted");
            return Err(PeerError::Throttled);
        }
    }

    // atomic claim: a forced refresh is allowed only if the last attempt is old enough
    let claimed = sqlx::query(
        "UPDATE federation_peers SET last_refresh_attempt = now(), updated_at = now()
         WHERE fqdn = $1 AND (NOT $2 OR last_refresh_attempt IS NULL
                              OR last_refresh_attempt <= now() - make_interval(secs => $3))",
    )
    .bind(fqdn)
    .bind(forced)
    .bind(REFRESH_SECS as f64)
    .execute(&st.db)
    .await
    .map_err(unavailable)?
    .rows_affected();
    if forced && claimed == 0 {
        return Err(PeerError::UnknownKey);
    }

    let peer = attempt(st, fqdn).await?.peer;
    if kid.is_some_and(|kid| peer.keys.iter().all(|k| k.kid != kid)) {
        return Err(PeerError::UnknownKey);
    }
    Ok(peer)
}

/// One fetch with its result saved. Runs under the per peer lock; limits are checked by the caller.
async fn attempt(st: &AppState, fqdn: &str) -> Result<Instance, PeerError> {
    let fetched = tokio::time::timeout(FETCH_TIMEOUT, fetch(st, fqdn)).await.unwrap_or(Err("timeout"));
    match fetched {
        Ok(instance) => {
            store(st, &instance.peer, instance.dnssec).await?;
            Ok(instance)
        }
        Err(reason) => {
            tracing::info!(peer = fqdn, reason, "federation peer verification failed");
            st.services.cache.set(&negative_key(fqdn), reason, Some(NEGATIVE_TTL)).await.map_err(unavailable)?;
            // only existing rows: unauthenticated input must not create records
            sqlx::query(
                "UPDATE federation_peers SET consecutive_failures = LEAST(consecutive_failures, 1000000) + 1,
                        last_failure_at = now(), last_failure = $2, updated_at = now() WHERE fqdn = $1",
            )
            .bind(fqdn)
            .bind(reason)
            .execute(&st.db)
            .await
            .map_err(unavailable)?;
            Err(PeerError::Unverified)
        }
    }
}

/// A new verification of `raw` that ignores every cached result, success or failure. It shares the
/// per peer lock and budget with [`resolve`] but has its own global budget. The result refreshes the
/// cache.
pub async fn verify_fresh(st: &AppState, raw: &str, budget: FreshBudget) -> Result<Instance, PeerError> {
    let fqdn = remote_name(st, raw)?;
    let deadline = Instant::now() + LOCK_WAIT;
    let lock = format!("fed:verify:lock:{fqdn}");
    let token = loop {
        if let Some(token) = st.services.cache.try_lock(&lock, LOCK_TTL).await.map_err(unavailable)? {
            break token;
        }
        if Instant::now() >= deadline {
            return Err(PeerError::Unavailable);
        }
        tokio::time::sleep(LOCK_POLL).await;
    };
    let st = st.clone();
    let task = tokio::spawn(async move {
        let result = fresh_locked(&st, &fqdn, budget).await;
        if let Err(error) = st.services.cache.unlock(&lock, &token).await {
            tracing::warn!(%error, "federation verification lock not released");
        }
        result
    });
    task.await.map_err(unavailable)?
}

async fn fresh_locked(st: &AppState, fqdn: &str, budget: FreshBudget) -> Result<Instance, PeerError> {
    // refuses a blocked peer before any network traffic
    load(st, fqdn).await?;
    let global = match budget {
        FreshBudget::Registration => "fed:verify:global:registration",
        FreshBudget::Maintenance => "fed:verify:global:maintenance",
    };
    for (key, max) in [(format!("fed:verify:peer:{fqdn}"), PEER_BUDGET), (global.to_string(), GLOBAL_BUDGET)] {
        if st.limiter.check_closed(&key, max, BUDGET_WINDOW).await.is_err() {
            tracing::warn!(peer = fqdn, "federation verification budget exhausted");
            return Err(PeerError::Throttled);
        }
    }
    attempt(st, fqdn).await
}

/// Saves a successful verification. Never changes the block flag.
async fn store(st: &AppState, peer: &Peer, dnssec: Option<bool>) -> Result<(), PeerError> {
    let blocked: bool = sqlx::query_scalar(
        "INSERT INTO federation_peers (fqdn, kind, name, verified_keys, dnssec, verified_at, last_refresh_attempt)
         VALUES ($1, $2::federation_peer_kind, $3, $4, $5, now(), now())
         ON CONFLICT (fqdn) DO UPDATE SET kind = EXCLUDED.kind, name = EXCLUDED.name,
             verified_keys = EXCLUDED.verified_keys, dnssec = EXCLUDED.dnssec, verified_at = now(), consecutive_failures = 0,
             last_failure_at = NULL, last_failure = NULL, updated_at = now()
         RETURNING blocked",
    )
    .bind(&peer.fqdn)
    .bind(peer.kind.as_str())
    .bind(&peer.name)
    .bind(Json(&peer.keys))
    .bind(dnssec)
    .fetch_one(&st.db)
    .await
    .map_err(unavailable)?;
    if blocked { Err(PeerError::Blocked) } else { Ok(()) }
}

/// The parts of the instance document that verification needs. Other fields are ignored.
#[derive(Deserialize)]
struct Document {
    fqdn: String,
    kind: String,
    name: String,
    protocol_versions: Vec<u32>,
    keys: Vec<PeerKey>,
    /// Informative only: any JSON value is accepted.
    #[serde(default)]
    software_version: serde_json::Value,
}

/// The DNSSEC signal of the TXT records that hold a key of `peer`. `Some(true)`: the resolver says it
/// validated them (AD flag). `Some(false)`: it answered without that flag. `None`: unknown. Notturni
/// validates nothing itself, and the signal never changes whether a key is trusted.
async fn dnssec_signal(server: &str, name: &str, peer: &Peer) -> Option<bool> {
    let answer = dns::probe_txt_ad(server, PROBE_TIMEOUT, name).await.ok()?;
    let trusted = |r: &String| {
        PublicKey::from_txt_record(r).is_ok_and(|key| peer.keys.iter().any(|k| k.r#pub == key.to_base64url()))
    };
    answer.records.iter().any(trusted).then_some(answer.authentic)
}

/// One verification over the network. The error is a short code for logs and the peer row.
async fn fetch(st: &AppState, fqdn: &str) -> Result<Instance, &'static str> {
    let allow_private = allow_private(st);
    let server = st.config.dns_server.as_deref().unwrap_or_default();
    // DNS first: a name without a valid record receives no HTTP request at all
    let name = fqdn::txt_name(fqdn);
    let records = dns::lookup_txt(server, DNS_TIMEOUT, &name).await.map_err(|_| "dns")?;
    let published: Vec<PublicKey> = records.iter().filter_map(|r| PublicKey::from_txt_record(r).ok()).collect();
    if published.is_empty() {
        return Err("dns_no_key");
    }

    let scheme = if allow_private { "http" } else { "https" };
    let url = Url::parse(&format!("{scheme}://{fqdn}/api/v1/federation/instance")).map_err(|_| "url")?;
    let mut request = OutboundRequest::new(Method::GET, url);
    request.max_response_bytes = MAX_DOCUMENT_BYTES;
    let response = OutboundClient::new(allow_private).send(request).await.map_err(|_| "http")?;
    if response.status != StatusCode::OK {
        return Err("http_status");
    }
    let mut instance = check_document(fqdn, &published, &response.body, Utc::now())?;
    instance.dnssec = dnssec_signal(server, &name, &instance.peer).await;
    Ok(instance)
}

/// Checks the instance document of `fqdn` against the keys published in DNS.
fn check_document(
    fqdn: &str,
    published: &[PublicKey],
    body: &[u8],
    now: DateTime<Utc>,
) -> Result<Instance, &'static str> {
    let doc: Document = serde_json::from_slice(body).map_err(|_| "document")?;
    if doc.fqdn != fqdn {
        return Err("fqdn_mismatch");
    }
    let kind = PeerKind::parse(&doc.kind).ok_or("kind")?;
    if doc.protocol_versions.len() > MAX_VERSIONS || !doc.protocol_versions.contains(&PROTOCOL_VERSION) {
        return Err("protocol_version");
    }
    if doc.name.chars().count() > MAX_NAME_CHARS || doc.keys.len() > MAX_KEYS {
        return Err("document_limits");
    }
    let mut keys: Vec<PeerKey> = Vec::new();
    for (index, key) in doc.keys.iter().enumerate() {
        let public = PublicKey::from_base64url(&key.r#pub).map_err(|_| "document_key")?;
        if public.kid() != key.kid || doc.keys[..index].iter().any(|k| k.kid == key.kid) {
            return Err("document_key");
        }
        if !key.expired(now) && published.contains(&public) {
            keys.push(PeerKey { kid: key.kid.clone(), r#pub: public.to_base64url(), not_after: key.not_after });
        }
    }
    if keys.is_empty() {
        return Err("key_mismatch");
    }
    let name = clean_text(&doc.name);
    let name = if name.is_empty() { fqdn.to_string() } else { name };
    let software_version = clean_text(doc.software_version.as_str().unwrap_or_default());
    Ok(Instance {
        peer: Peer { fqdn: fqdn.to_string(), kind, name, keys },
        dnssec: None,
        protocol_versions: doc.protocol_versions,
        software_version,
    })
}

/// Removes control characters and the invisible characters that can reorder or hide text.
pub fn clean_text(raw: &str) -> String {
    let hidden = |c: char| {
        matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    raw.chars().filter(|c| !c.is_control() && !hidden(*c)).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use noct_security::fedkey::InstanceKey;
    use serde_json::{Value, json};

    const FQDN: &str = "peer.example.com";

    fn key(seed: u8) -> PublicKey {
        InstanceKey::from_seed(&[seed; 32]).public_key()
    }

    fn entry(key: PublicKey) -> Value {
        json!({ "kid": key.kid(), "pub": key.to_base64url(), "not_after": null })
    }

    fn document() -> Value {
        json!({ "fqdn": FQDN, "kind": "platform", "name": "Peer", "protocol_versions": [1], "keys": [entry(key(1))] })
    }

    fn check(doc: &Value) -> Result<Peer, &'static str> {
        check_document(FQDN, &[key(1), key(2)], doc.to_string().as_bytes(), Utc::now()).map(|i| i.peer)
    }

    #[test]
    fn only_keys_published_in_both_places_and_not_expired_are_trusted() {
        let mut doc = document();
        let mut expired = entry(key(2));
        expired["not_after"] = json!("2000-01-01T00:00:00Z");
        doc["keys"] = json!([entry(key(1)), expired, entry(key(3))]);
        let peer = check(&doc).unwrap();
        assert_eq!(peer.keys.iter().map(|k| k.kid.clone()).collect::<Vec<_>>(), [key(1).kid()]);
        assert_eq!((peer.kind, peer.name.as_str()), (PeerKind::Platform, "Peer"));
    }

    #[test]
    fn invalid_documents_are_rejected() {
        let wrong_kid = json!([{ "kid": key(2).kid(), "pub": key(1).to_base64url() }]);
        for (field, value, reason) in [
            ("fqdn", json!("other.example.com"), "fqdn_mismatch"),
            ("fqdn", json!("Peer.Example.com"), "fqdn_mismatch"),
            ("fqdn", json!("peer.example.com."), "fqdn_mismatch"),
            ("kind", json!("directory"), "kind"),
            ("protocol_versions", json!([2]), "protocol_version"),
            ("protocol_versions", json!(vec![1; MAX_VERSIONS + 1]), "protocol_version"),
            ("name", json!("a".repeat(MAX_NAME_CHARS + 1)), "document_limits"),
            ("keys", json!(vec![entry(key(1)); MAX_KEYS + 1]), "document_limits"),
            ("keys", json!([entry(key(1)), entry(key(1))]), "document_key"),
            ("keys", wrong_kid, "document_key"),
            ("keys", json!([{ "kid": "x", "pub": "y" }]), "document_key"),
            ("keys", json!([entry(key(3))]), "key_mismatch"),
            ("keys", json!([]), "key_mismatch"),
            ("keys", json!(null), "document"),
        ] {
            let mut doc = document();
            doc[field] = value;
            assert_eq!(check(&doc).unwrap_err(), reason, "{field}");
        }
        assert_eq!(check_document(FQDN, &[key(1)], b"<html>", Utc::now()).unwrap_err(), "document");
    }

    #[test]
    fn names_lose_control_and_bidirectional_characters() {
        let mut doc = document();
        doc["name"] = json!(" A\u{0}B\n\u{1b}\u{202e}C\u{200b} ");
        assert_eq!(check(&doc).unwrap().name, "ABC");
        doc["name"] = json!("\u{7}\u{feff}");
        assert_eq!(check(&doc).unwrap().name, FQDN);
    }
}
