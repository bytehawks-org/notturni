//! Directory settings and the registration of this platform with a directory authority.
//!
//! Nothing here runs in `solo` mode. The registration is sent only with the explicit opt-in
//! `NOCT_DIRECTORY_REGISTER`. Every authority that can hold an entry of this instance has a row in
//! `federation_directory_registrations`: when it is no longer the configured one (opt-in removed or
//! other URL), the removal is requested until the authority accepts it.

use crate::{
    client::{self, PeerRequest, SendError},
    directory_format as format, directory_replica, fqdn,
    peers::{self, PeerError, clean_text},
    store::{self, By},
};
use axum::body::Bytes;
use noct_core::{ApiError, AppState, http::outbound::Method};
use serde_json::{Value, json};
use std::time::Duration;

/// Route of the authority that registers or updates an entry.
const REGISTRATIONS: &str = "/api/v1/federation/authority/registrations";
/// Route of the authority that removes the entry of the caller.
const REMOVAL: &str = "/api/v1/federation/authority/registrations/self";
/// Seconds until an accepted registration is sent again.
const RENEW_SECS: f64 = 86_400.0;
/// Seconds until a failed registration is sent again.
const RETRY_SECS: f64 = 3_600.0;
/// One synchronisation at a time across replicas.
const LOCK: &str = "fed:directory:sync";
const LOCK_TTL: Duration = Duration::from_secs(120);

/// The configured authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authority {
    /// Canonical instance name.
    pub fqdn: String,
    /// `https`, or `http` under the development switch.
    pub scheme: &'static str,
}

/// The authority named by `NOCT_DIRECTORY_URL`. `Ok(None)`: the value is empty. `Err`: a reason code.
pub fn authority(st: &AppState) -> Result<Option<Authority>, &'static str> {
    let Some(url) = st.module_config_str("federation", "directory_url").map(str::trim).filter(|u| !u.is_empty()) else {
        return Ok(None);
    };
    let allow_private = peers::allow_private(st);
    let (scheme, host) = match url.split_once("://") {
        Some(("https", host)) => ("https", host),
        Some(("http", host)) if allow_private => ("http", host),
        _ => return Err("url_invalid"),
    };
    // a name only: `normalize` refuses paths, user information, queries and, in strict mode, ports
    let name = fqdn::normalize(host.strip_suffix('/').unwrap_or(host), allow_private).ok_or("url_invalid")?;
    if name == st.config.instance_fqdn {
        return Err("url_is_local");
    }
    Ok(Some(Authority { fqdn: name, scheme }))
}

/// `true` if this instance is itself a directory authority: module `directory` active on a platform.
pub fn is_authority(st: &AppState) -> bool {
    !st.is_solo() && st.module_enabled("directory")
}

/// The opt-in `NOCT_DIRECTORY_REGISTER`.
pub fn opted_in(st: &AppState) -> bool {
    st.module_flag("federation", "directory_register").unwrap_or(false)
}

/// The configured description, as it is sent.
pub fn description(st: &AppState) -> String {
    clean_text(st.module_config_str("federation", "directory_description").unwrap_or_default())
}

/// The configured language tags, without repetitions.
pub fn languages(st: &AppState) -> Vec<String> {
    let raw = st.module_config_str("federation", "directory_languages").unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for tag in raw.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !out.iter().any(|t| t == tag) {
            out.push(tag.to_string());
        }
    }
    out
}

/// The body of a registration, or `None` if the authority would refuse the configured texts.
fn registration_body(st: &AppState) -> Option<Value> {
    let (description, languages) = (description(st), languages(st));
    let valid = description.chars().count() <= format::MAX_DESCRIPTION_CHARS
        && languages.len() <= format::MAX_LANGUAGES
        && languages.iter().all(|l| format::is_language(l));
    valid.then(|| json!({ "description": description, "languages": languages }))
}

/// Sends what is due: removals of old entries, the registration and the update of the copy. With
/// `force` (startup) the registration and the copy do not wait for their due time.
pub async fn sync(st: &AppState, force: bool) -> Result<(), ApiError> {
    if st.is_solo() {
        return Ok(());
    }
    let Some(token) = st.services.cache.try_lock(LOCK, LOCK_TTL).await.map_err(ApiError::internal)? else {
        return Ok(());
    };
    // a failure of one part must not stop the other
    let registration = registration(st, force).await;
    let replica = directory_replica::sync(st, force).await;
    if let Err(error) = st.services.cache.unlock(LOCK, &token).await {
        tracing::warn!(%error, "directory lock not released");
    }
    registration.and(replica)
}

/// Why a signed request to an authority failed.
struct Failure {
    code: String,
    /// The authority can have applied the request.
    maybe_applied: bool,
}

async fn send(st: &AppState, authority: &str, method: Method, path: &str, body: Bytes) -> Result<(), Failure> {
    let request = PeerRequest { method, path, query: None, body };
    match client::send(st, authority, request).await {
        Ok(response) if response.status.is_success() => Ok(()),
        Ok(response) => {
            // only a short code of a fixed alphabet is stored: the answer is untrusted
            let code = serde_json::from_slice::<Value>(&response.body)
                .ok()
                .and_then(|v| v["code"].as_str().map(str::to_string))
                .filter(|c| (1..=64).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
                .unwrap_or_else(|| format!("http_{}", response.status.as_u16()));
            Err(Failure { code, maybe_applied: response.status.is_server_error() })
        }
        Err(error) => {
            let code = match &error {
                SendError::Peer(PeerError::Blocked) => "authority_blocked",
                SendError::Peer(PeerError::Throttled) => "throttled",
                SendError::Peer(PeerError::Unavailable) => "unavailable",
                SendError::Peer(_) => "authority_unverified",
                SendError::InvalidRequest => "invalid_request",
                SendError::LocalKey => "local_key",
                SendError::Outbound(_) => "unreachable",
            };
            Err(Failure { code: code.into(), maybe_applied: matches!(error, SendError::Outbound(_)) })
        }
    }
}

async fn registration(st: &AppState, force: bool) -> Result<(), ApiError> {
    let target = match authority(st) {
        // a mistyped URL with the opt-in on changes nothing
        Err("url_invalid") if opted_in(st) => {
            tracing::warn!(reason = "url_invalid", "directory registration skipped");
            return Ok(());
        }
        found => found.ok().flatten().filter(|_| opted_in(st)).map(|a| a.fqdn),
    };
    let old: Vec<(String, bool)> = sqlx::query_as(
        "SELECT authority, maybe_listed FROM federation_directory_registrations
         WHERE authority IS DISTINCT FROM $1 ORDER BY authority",
    )
    .bind(&target)
    .fetch_all(&st.db)
    .await?;
    for (authority, maybe_listed) in old {
        remove(st, &authority, maybe_listed).await?;
    }
    match target {
        Some(authority) => register(st, &authority, force).await,
        None => Ok(()),
    }
}

/// Asks an authority that is no longer the configured one to remove the entry.
async fn remove(st: &AppState, authority: &str, maybe_listed: bool) -> Result<(), ApiError> {
    if maybe_listed && let Err(failure) = send(st, authority, Method::DELETE, REMOVAL, Bytes::new()).await {
        tracing::info!(authority, reason = failure.code, "directory entry not removed, retried later");
        // due at once if the authority becomes the configured one again
        sqlx::query(
            "UPDATE federation_directory_registrations SET last_attempt_at = now(), next_attempt_at = now(),
                    last_error = $2, updated_at = now() WHERE authority = $1",
        )
        .bind(authority)
        .bind(failure.code)
        .execute(&st.db)
        .await?;
        return Ok(());
    }
    let mut tx = st.db.begin().await?;
    sqlx::query("DELETE FROM federation_directory_registrations WHERE authority = $1")
        .bind(authority)
        .execute(&mut *tx)
        .await?;
    if maybe_listed {
        let payload = json!({ "authority": authority });
        store::audit(&mut tx, &By::system(), "federation.directory_unregistered", None, payload).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn register(st: &AppState, authority: &str, force: bool) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO federation_directory_registrations (authority) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(authority)
        .execute(&st.db)
        .await?;
    let (due, listed, registered): (bool, bool, bool) = sqlx::query_as(
        "SELECT next_attempt_at <= now(), maybe_listed, registered_at IS NOT NULL
         FROM federation_directory_registrations WHERE authority = $1",
    )
    .bind(authority)
    .fetch_one(&st.db)
    .await?;
    if !due && !force {
        return Ok(());
    }
    let outcome = match registration_body(st) {
        Some(body) => {
            // recorded before the request: an interrupted process must still remove the entry later
            sqlx::query("UPDATE federation_directory_registrations SET maybe_listed = true WHERE authority = $1")
                .bind(authority)
                .execute(&st.db)
                .await?;
            send(st, authority, Method::POST, REGISTRATIONS, Bytes::from(body.to_string())).await
        }
        None => Err(Failure { code: "config_invalid".into(), maybe_applied: false }),
    };
    let mut tx = st.db.begin().await?;
    match outcome {
        Ok(()) => {
            sqlx::query(
                "UPDATE federation_directory_registrations SET registered_at = now(), last_attempt_at = now(),
                        next_attempt_at = now() + make_interval(secs => $2), last_error = NULL, updated_at = now()
                 WHERE authority = $1",
            )
            .bind(authority)
            .bind(RENEW_SECS)
            .execute(&mut *tx)
            .await?;
            if !registered {
                let payload = json!({ "authority": authority });
                store::audit(&mut tx, &By::system(), "federation.directory_registered", None, payload).await?;
            }
            tracing::info!(authority, "directory registration accepted");
        }
        Err(failure) => {
            tracing::info!(authority, reason = failure.code, "directory registration failed");
            sqlx::query(
                "UPDATE federation_directory_registrations SET maybe_listed = $2, last_attempt_at = now(),
                        next_attempt_at = now() + make_interval(secs => $3), last_error = $4, updated_at = now()
                 WHERE authority = $1",
            )
            .bind(authority)
            .bind(listed || failure.maybe_applied)
            .bind(RETRY_SECS)
            .bind(failure.code)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
