//! Signed requests to other instances.

use crate::{
    inbound::{MAX_BODY_BYTES, VERSION, VERSION_HEADER},
    keys,
    peers::{self, PeerError},
};
use axum::body::Bytes;
use noct_core::Timestamp;
use noct_core::{
    AppState,
    http::outbound::{
        DEFAULT_CONNECT_TIMEOUT, DEFAULT_TIMEOUT, HeaderMap, Method, OutboundClient, OutboundError, OutboundRequest,
        OutboundResponse, Url,
    },
};
use noct_security::{
    fedkey::InstanceKey,
    httpsig::{self, MAX_LIFETIME_SECS, NONCE_BYTES},
    token,
};
use std::time::Duration;

/// Every signed request goes to a path below this one.
pub const PATH_PREFIX: &str = "/api/v1/federation/";
/// Largest accepted response, in bytes.
pub const MAX_RESPONSE_BYTES: usize = 128 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error(transparent)]
    Peer(#[from] PeerError),
    /// The path, query or body is not acceptable.
    #[error("invalid federation request")]
    InvalidRequest,
    #[error("no usable local instance key")]
    LocalKey,
    #[error(transparent)]
    Outbound(#[from] OutboundError),
}

/// A request to a peer. `path` and `query` must already be percent-encoded.
#[derive(Debug, Clone)]
pub struct PeerRequest<'a> {
    pub method: Method,
    /// Below [`PATH_PREFIX`].
    pub path: &'a str,
    /// Without the leading `?`.
    pub query: Option<&'a str>,
    pub body: Bytes,
}

/// The active local key, opened from its sealed value.
pub async fn local_key(st: &AppState) -> Result<InstanceKey, SendError> {
    let failed = |reason: &str| {
        tracing::warn!(reason, "federation signing key unusable");
        SendError::LocalKey
    };
    keys::ensure_first_key(st).await.map_err(|e| failed(&e.detail))?;
    let (kid, sealed): (String, String) = sqlx::query_as(
        "SELECT kid, sealed_private_key FROM federation_keys
         WHERE state = 'active' AND sealed_private_key IS NOT NULL AND (not_after IS NULL OR not_after > now())",
    )
    .fetch_optional(&st.db)
    .await
    .map_err(|e| failed(&e.to_string()))?
    .ok_or_else(|| failed("no active key"))?;
    let secrets = st.config.web_settings_open_keys().map_err(|e| failed(&e.to_string()))?;
    let key = keys::open(&secrets, &kid, &sealed).map_err(|_| {
        failed("the sealed key does not open: if NOCT_SECRETS_KEY changed, rotate or compromise the instance key")
    })?;
    if key.public_key().kid() != kid {
        return Err(failed("the sealed key does not match its identifier"));
    }
    Ok(key)
}

/// Signs `request` with the active local key and sends it to the peer `fqdn`.
///
/// The peer must be verified (from the cache or now) and not blocked. The response is not signed
/// and its status is not interpreted.
pub async fn send(st: &AppState, fqdn: &str, request: PeerRequest<'_>) -> Result<OutboundResponse, SendError> {
    send_within(st, fqdn, request, DEFAULT_CONNECT_TIMEOUT, DEFAULT_TIMEOUT).await
}

/// [`send`] with other limits for the HTTP exchange. They do not cover the verification of the
/// peer: a caller with a deadline must also bound the whole call.
pub async fn send_within(
    st: &AppState,
    fqdn: &str,
    request: PeerRequest<'_>,
    connect_timeout: Duration,
    timeout: Duration,
) -> Result<OutboundResponse, SendError> {
    let PeerRequest { method, path, query, body } = request;
    if !path.starts_with(PATH_PREFIX) || path.contains(['?', '#']) || body.len() > MAX_BODY_BYTES {
        return Err(SendError::InvalidRequest);
    }
    let fqdn = peers::remote_name(st, fqdn)?;
    let allow_private = peers::allow_private(st);
    let scheme = if allow_private { "http" } else { "https" };
    let query_part = query.map(|q| format!("?{q}")).unwrap_or_default();
    let url = Url::parse(&format!("{scheme}://{fqdn}{path}{query_part}")).map_err(|_| SendError::InvalidRequest)?;
    // the URL parser must not rewrite anything (dot segments, encoding): sign what is sent
    if url.path() != path || url.query() != query {
        return Err(SendError::InvalidRequest);
    }
    peers::resolve(st, &fqdn, None).await?;
    let key = local_key(st).await?;

    let mut nonce = [0u8; NONCE_BYTES];
    decode_nonce(&token::random_secret(NONCE_BYTES), &mut nonce)?;
    let created = Timestamp::now().unix();
    let signed = httpsig::Request {
        method: method.as_str(),
        authority: &fqdn,
        path: url.path(),
        query: url.query(),
        body: &body,
    };
    let signature =
        httpsig::sign(&key, &st.config.instance_fqdn, &signed, created, created + MAX_LIFETIME_SECS, &nonce)
            .map_err(|_| SendError::InvalidRequest)?;

    let mut headers = HeaderMap::new();
    let mut add = |name: &'static str, value: &str| -> Result<(), SendError> {
        headers.insert(name, value.parse().map_err(|_| SendError::InvalidRequest)?);
        Ok(())
    };
    add(VERSION_HEADER, VERSION)?;
    add("signature-input", &signature.signature_input)?;
    add("signature", &signature.signature)?;
    if let Some(digest) = &signature.content_digest {
        add("content-digest", digest)?;
        add("content-type", "application/json")?;
    }
    let mut outgoing = OutboundRequest::new(method, url);
    outgoing.headers = headers;
    outgoing.body = body;
    outgoing.max_response_bytes = MAX_RESPONSE_BYTES;
    outgoing.connect_timeout = connect_timeout;
    outgoing.timeout = timeout;
    Ok(OutboundClient::new(allow_private).send(outgoing).await?)
}

fn decode_nonce(encoded: &str, nonce: &mut [u8; NONCE_BYTES]) -> Result<(), SendError> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let bytes = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| SendError::InvalidRequest)?;
    *nonce = bytes.try_into().map_err(|_| SendError::InvalidRequest)?;
    Ok(())
}
