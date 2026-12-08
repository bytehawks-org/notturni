//! Verification of signed requests received from other instances.
//!
//! Every signed route must call [`verify_peer`] before anything else. The route must declare a
//! `request` in `api.toml` when it accepts a body, otherwise the raw body is not available.

use crate::peers::{self, PeerError, PeerKind};
use axum::http::{HeaderMap, Method, Uri};
use noct_core::Timestamp;
use noct_core::{ApiError, AppState, RouteCtx};
use noct_security::{
    fedkey::PublicKey,
    httpsig::{self, ParsedSignature},
};
use std::time::Duration;

/// Header that carries the protocol version.
pub const VERSION_HEADER: &str = "notturni-federation-version";
/// The only protocol version of this software.
pub const VERSION: &str = "1";
/// Largest accepted body of a signed request, in bytes.
pub const MAX_BODY_BYTES: usize = 16 * 1024;
/// Signed requests accepted from one peer in each minute.
pub const PEER_RATE: u32 = 60;
/// A signature stays acceptable for at most 600 seconds after its first use; the margin covers the
/// truncation of the clock to whole seconds.
const NONCE_TTL: Duration = Duration::from_secs(602);

/// The parts of a received request.
#[derive(Debug, Clone, Copy)]
pub struct InboundRequest<'a> {
    pub method: &'a Method,
    /// As received, with the full path and the raw query.
    pub uri: &'a Uri,
    pub headers: &'a HeaderMap,
    pub body: &'a [u8],
}

/// The authenticated sender of a request. Authorisation (links, kind) is up to the caller.
#[derive(Debug, Clone)]
pub struct VerifiedPeer {
    pub fqdn: String,
    pub kind: PeerKind,
    pub name: String,
    pub kid: String,
}

/// [`verify_request`] for the request of a route handler.
pub async fn verify_peer(ctx: &RouteCtx) -> Result<VerifiedPeer, ApiError> {
    let request = InboundRequest { method: &ctx.method, uri: &ctx.uri, headers: &ctx.headers, body: &ctx.body };
    verify_request(&ctx.state, request).await
}

fn error(status: u16, code: &'static str, detail: &str) -> ApiError {
    ApiError::new(status, detail).with_code(code)
}

fn unauthorized() -> ApiError {
    error(401, "federation_unauthorized", "Request signature not accepted.")
}

fn forbidden() -> ApiError {
    error(403, "federation_forbidden", "Request refused.")
}

fn unavailable() -> ApiError {
    error(503, "federation_unavailable", "Temporarily unavailable.")
}

fn too_many(retry_after: u64) -> ApiError {
    let mut e = ApiError::too_many_requests(retry_after);
    e.detail = "Too many requests.".into();
    e.with_code("federation_rate_limited")
}

impl From<PeerError> for ApiError {
    /// The generic answer to a remote caller: it says nothing about resolver or network results.
    fn from(e: PeerError) -> Self {
        match e {
            PeerError::Blocked => forbidden(),
            PeerError::Throttled => too_many(60),
            PeerError::Unavailable => unavailable(),
            PeerError::InvalidName | PeerError::LocalInstance | PeerError::Unverified | PeerError::UnknownKey => {
                unauthorized()
            }
        }
    }
}

/// The value of a header that appears at most once and is visible ASCII.
fn single<'a>(headers: &'a HeaderMap, name: &str) -> Result<Option<&'a str>, ()> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (None, _) => Ok(None),
        (Some(value), None) => value.to_str().map(Some).map_err(|_| ()),
        _ => Err(()),
    }
}

/// Authenticates a signed request. The checks that need no network run first.
///
/// The signed authority is always the configured instance name, never the `Host` header.
pub async fn verify_request(st: &AppState, request: InboundRequest<'_>) -> Result<VerifiedPeer, ApiError> {
    let InboundRequest { method, uri, headers, body } = request;
    if single(headers, VERSION_HEADER) != Ok(Some(VERSION)) {
        return Err(error(400, "federation_version", "Unsupported protocol version. Supported versions: 1."));
    }
    if body.len() > MAX_BODY_BYTES {
        return Err(error(413, "federation_body_too_large", "Request body too large."));
    }
    let (Ok(Some(input)), Ok(Some(signature)), Ok(digest)) =
        (single(headers, "signature-input"), single(headers, "signature"), single(headers, "content-digest"))
    else {
        return Err(unauthorized());
    };
    let parsed = ParsedSignature::parse(input, signature).map_err(|_| unauthorized())?;
    let key_id = parsed.claimed_key_id().clone();
    // only the canonical spelling: blocks, limits and nonces are keyed by it
    let fqdn = peers::remote_name(st, &key_id.fqdn)?;
    if fqdn != key_id.fqdn {
        return Err(unauthorized());
    }
    let signed = httpsig::Request {
        method: method.as_str(),
        authority: &st.config.instance_fqdn,
        path: uri.path(),
        query: uri.query(),
        body,
    };
    let digest_matches = match digest {
        Some(value) => !body.is_empty() && value == httpsig::content_digest(body),
        None => body.is_empty(),
    };
    if !digest_matches {
        return Err(unauthorized());
    }
    parsed.precheck(&signed, Timestamp::now().unix()).map_err(|_| unauthorized())?;
    if peers::is_blocked(st, &fqdn).await? {
        return Err(forbidden());
    }

    let peer = peers::resolve(st, &fqdn, Some(&key_id.kid)).await?;
    let key = peer.keys.iter().find(|k| k.kid == key_id.kid).ok_or_else(unauthorized)?;
    let key = PublicKey::from_base64url(&key.r#pub).map_err(|_| unauthorized())?;
    // a new clock reading: the key lookup can take seconds, and the nonce lifetime counts from here
    let verified = parsed.verify(&signed, digest, &key, Timestamp::now().unix()).map_err(|_| unauthorized())?;

    // recorded only now, so that an unsigned request cannot consume a nonce; never released
    let nonce = format!("fed:nonce:{fqdn}:{}:{}", key_id.kid, verified.nonce);
    match st.services.cache.try_lock(&nonce, NONCE_TTL).await {
        Ok(Some(_)) => {}
        Ok(None) => return Err(unauthorized()),
        // a replayed read only costs load; a replayed change of state is not acceptable
        Err(e) if method == Method::GET => {
            tracing::warn!(peer = fqdn, error = %e, "federation replay check unavailable, read accepted");
        }
        Err(e) => {
            tracing::warn!(peer = fqdn, error = %e, "federation replay check unavailable, request refused");
            return Err(unavailable());
        }
    }
    st.limiter.check(&format!("fed:peer:{fqdn}"), PEER_RATE, Duration::from_secs(60)).await.map_err(too_many)?;
    Ok(VerifiedPeer { fqdn, kind: peer.kind, name: peer.name, kid: key_id.kid })
}
