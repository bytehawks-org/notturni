//! A fixed subset of RFC 9421 (HTTP Message Signatures) with `Content-Digest` (RFC 9530),
//! used to authenticate requests between federated instances.
//!
//! - Signature label `nf`, algorithm `ed25519`, one signature per request.
//! - Covered components, in this order: `@method @authority @path @query content-digest`.
//!   `content-digest` is covered if and only if the body is not empty.
//! - Parameters `created`, `expires`, `nonce`, `keyid` and `alg`: all required, each exactly
//!   once, in any order. No other parameter is accepted.
//! - `keyid` is `<fqdn>#<kid>`, `nonce` is 128 bits in unpadded base64url.
//! - `Content-Digest` is exactly `sha-256=:<base64>:`.
//!
//! No I/O: the clock and the nonce are inputs. This module does **not** detect replays. After a
//! successful [`ParsedSignature::verify`] the caller must record the returned nonce for at least
//! 600 seconds and reject a nonce already seen for that key.
//!
//! The caller must also reject a request that repeats `Signature-Input`, `Signature` or
//! `Content-Digest`, and must limit the body size before verification.

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use sha2::{Digest, Sha256};

use crate::fedkey::{InstanceKey, KID_LENGTH, PublicKey};

/// Accepted distance between `created` and the verifier clock, in seconds.
pub const CLOCK_WINDOW_SECS: i64 = 300;
/// Longest accepted `expires - created`, in seconds.
pub const MAX_LIFETIME_SECS: i64 = 300;
/// Nonce size in bytes.
pub const NONCE_BYTES: usize = 16;

const LABEL_PREFIX: &str = "nf=";
const COMPONENTS: &str = r#"("@method" "@authority" "@path" "@query")"#;
const COMPONENTS_WITH_DIGEST: &str = r#"("@method" "@authority" "@path" "@query" "content-digest")"#;
const NONCE_LENGTH: usize = 22;

const MAX_SIGNATURE_INPUT: usize = 1024;
/// `nf=:` + 88 base64 characters + `:`.
const SIGNATURE_HEADER_LENGTH: usize = 93;
const MAX_METHOD: usize = 16;
const MAX_AUTHORITY: usize = 260;
const MAX_PATH: usize = 2048;
const MAX_QUERY: usize = 4096;
/// Structured field integers have at most 15 digits.
const MAX_INTEGER_DIGITS: usize = 15;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum HttpSigError {
    #[error("malformed Signature-Input header")]
    MalformedInput,
    #[error("malformed Signature header")]
    MalformedSignature,
    #[error("unsupported signature algorithm")]
    UnsupportedAlgorithm,
    #[error("covered components do not match the required set")]
    Components,
    #[error("invalid request component")]
    InvalidRequest,
    #[error("signature created outside the accepted time window")]
    CreatedOutsideWindow,
    #[error("signature expired")]
    Expired,
    #[error("invalid signature lifetime")]
    Lifetime,
    #[error("key does not match the signature key identifier")]
    KeyMismatch,
    #[error("signature verification failed")]
    InvalidSignature,
    #[error("Content-Digest missing or not matching the body")]
    Digest,
}

/// The parts of a request that a signature protects.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// Upper case method.
    pub method: &'a str,
    /// Lower case host, with the port only if not the default one. The verifier must take it from
    /// its own configuration, never from the `Host` header.
    pub authority: &'a str,
    /// Raw (still percent encoded) path, starting with `/`.
    pub path: &'a str,
    /// Raw query without the leading `?`. `None` and `Some("")` are equivalent (RFC 9421, 2.2.7).
    pub query: Option<&'a str>,
    pub body: &'a [u8],
}

/// The signer identity: `<fqdn>#<kid>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyId {
    pub fqdn: String,
    pub kid: String,
}

impl KeyId {
    fn parse(value: &str) -> Option<Self> {
        let (fqdn, kid) = value.split_once('#')?;
        let valid_fqdn = is_authority(fqdn) && !fqdn.starts_with('.') && !fqdn.ends_with('.') && !fqdn.contains('[');
        let valid_kid = kid.len() == KID_LENGTH && kid.bytes().all(is_base64url);
        (valid_fqdn && valid_kid).then(|| Self { fqdn: fqdn.to_string(), kid: kid.to_string() })
    }
}

/// Header values to add to a signed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedHeaders {
    pub signature_input: String,
    pub signature: String,
    /// Present only when the body is not empty.
    pub content_digest: Option<String>,
}

/// The facts established by a successful verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub key_id: KeyId,
    /// To be checked against replays by the caller.
    pub nonce: String,
    pub created: i64,
    pub expires: i64,
}

/// A syntactically valid signature that is **not yet verified**.
#[derive(Debug, Clone)]
pub struct ParsedSignature {
    /// The inner list and parameters exactly as received: the `@signature-params` value.
    params: String,
    covers_digest: bool,
    claims: Verified,
    signature: [u8; 64],
}

/// The `Content-Digest` value of a body.
pub fn content_digest(body: &[u8]) -> String {
    format!("sha-256=:{}:", STANDARD.encode(Sha256::digest(body)))
}

/// Signs `request` as `<fqdn>#<kid of key>`.
///
/// `created` and `expires` are Unix seconds. `nonce` must be freshly random for every request.
pub fn sign(
    key: &InstanceKey,
    fqdn: &str,
    request: &Request<'_>,
    created: i64,
    expires: i64,
    nonce: &[u8; NONCE_BYTES],
) -> Result<SignedHeaders, HttpSigError> {
    check_request(request)?;
    let max_integer = 10_i64.pow(MAX_INTEGER_DIGITS as u32) - 1;
    if !(0..=max_integer).contains(&created) || !(0..=max_integer).contains(&expires) {
        return Err(HttpSigError::Lifetime);
    }
    check_lifetime(created, expires)?;
    let key_id = format!("{fqdn}#{}", key.public_key().kid());
    if KeyId::parse(&key_id).is_none() {
        return Err(HttpSigError::InvalidRequest);
    }
    let digest = (!request.body.is_empty()).then(|| content_digest(request.body));
    let components = if digest.is_some() { COMPONENTS_WITH_DIGEST } else { COMPONENTS };
    let params = format!(
        r#"{components};created={created};expires={expires};nonce="{}";keyid="{key_id}";alg="ed25519""#,
        URL_SAFE_NO_PAD.encode(nonce)
    );
    let base = request_base(request, digest.as_deref(), &params);
    Ok(SignedHeaders {
        signature: format!("{LABEL_PREFIX}:{}:", STANDARD.encode(key.sign(base.as_bytes()))),
        signature_input: format!("{LABEL_PREFIX}{params}"),
        content_digest: digest,
    })
}

impl ParsedSignature {
    /// Parses the `Signature-Input` and `Signature` header values.
    pub fn parse(signature_input: &str, signature: &str) -> Result<Self, HttpSigError> {
        use HttpSigError::{MalformedInput, MalformedSignature};

        if signature_input.len() > MAX_SIGNATURE_INPUT {
            return Err(MalformedInput);
        }
        let params = signature_input.strip_prefix(LABEL_PREFIX).ok_or(MalformedInput)?;
        let list_end = params.find(')').ok_or(MalformedInput)? + 1;
        let (list, mut rest) = params.split_at(list_end);
        let covers_digest = match list {
            COMPONENTS => false,
            COMPONENTS_WITH_DIGEST => true,
            _ if list.starts_with('(') => return Err(HttpSigError::Components),
            _ => return Err(MalformedInput),
        };

        let (mut created, mut expires, mut nonce, mut key_id, mut alg) = (None, None, None, None, None);
        while !rest.is_empty() {
            let part = rest.strip_prefix(';').ok_or(MalformedInput)?;
            let end = part.find(';').unwrap_or(part.len());
            let (item, tail) = part.split_at(end);
            rest = tail;
            let (name, value) = item.split_once('=').ok_or(MalformedInput)?;
            let repeated = match name {
                "created" => created.replace(integer(value)?).is_some(),
                "expires" => expires.replace(integer(value)?).is_some(),
                "nonce" => nonce.replace(string(value)?).is_some(),
                "keyid" => key_id.replace(string(value)?).is_some(),
                "alg" => alg.replace(string(value)?).is_some(),
                _ => return Err(MalformedInput),
            };
            if repeated {
                return Err(MalformedInput);
            }
        }
        if alg.ok_or(MalformedInput)? != "ed25519" {
            return Err(HttpSigError::UnsupportedAlgorithm);
        }
        let nonce = nonce.ok_or(MalformedInput)?;
        let canonical_nonce =
            nonce.len() == NONCE_LENGTH && URL_SAFE_NO_PAD.decode(nonce).is_ok_and(|bytes| bytes.len() == NONCE_BYTES);
        if !canonical_nonce {
            return Err(MalformedInput);
        }
        let claims = Verified {
            key_id: KeyId::parse(key_id.ok_or(MalformedInput)?).ok_or(MalformedInput)?,
            nonce: nonce.to_string(),
            created: created.ok_or(MalformedInput)?,
            expires: expires.ok_or(MalformedInput)?,
        };

        if signature.len() != SIGNATURE_HEADER_LENGTH {
            return Err(MalformedSignature);
        }
        let encoded = signature
            .strip_prefix(LABEL_PREFIX)
            .and_then(|s| s.strip_prefix(':'))
            .and_then(|s| s.strip_suffix(':'))
            .ok_or(MalformedSignature)?;
        let bytes = STANDARD.decode(encoded).map_err(|_| MalformedSignature)?;
        let signature = bytes.try_into().map_err(|_| MalformedSignature)?;

        Ok(Self { params: params.to_string(), covers_digest, claims, signature })
    }

    /// The claimed signer, needed to look up the public key. Untrusted until [`Self::verify`] succeeds.
    pub fn claimed_key_id(&self) -> &KeyId {
        &self.claims.key_id
    }

    /// The checks of [`Self::verify`] that need neither the key nor the received digest: request
    /// syntax, body coverage, lifetime and time window.
    ///
    /// A receiver calls it before it spends resources on a key lookup. Success says nothing about
    /// the authenticity of the request.
    pub fn precheck(&self, request: &Request<'_>, now: i64) -> Result<(), HttpSigError> {
        check_request(request)?;
        if self.covers_digest == request.body.is_empty() {
            return Err(HttpSigError::Components);
        }
        let Verified { created, expires, .. } = self.claims;
        check_lifetime(created, expires)?;
        if created < now.saturating_sub(CLOCK_WINDOW_SECS) || created > now.saturating_add(CLOCK_WINDOW_SECS) {
            return Err(HttpSigError::CreatedOutsideWindow);
        }
        if now > expires {
            return Err(HttpSigError::Expired);
        }
        Ok(())
    }

    /// Verifies the signature against the received request.
    ///
    /// `key` must be a key that the caller trusts for `claimed_key_id().fqdn`. `content_digest` is
    /// the received header value. `now` is the verifier clock in Unix seconds.
    pub fn verify(
        &self,
        request: &Request<'_>,
        content_digest_header: Option<&str>,
        key: &PublicKey,
        now: i64,
    ) -> Result<Verified, HttpSigError> {
        self.precheck(request, now)?;
        if key.kid() != self.claims.key_id.kid {
            return Err(HttpSigError::KeyMismatch);
        }
        let digest = if self.covers_digest {
            let received = content_digest_header.ok_or(HttpSigError::Digest)?;
            if received != content_digest(request.body) {
                return Err(HttpSigError::Digest);
            }
            Some(received)
        } else {
            None
        };
        let base = request_base(request, digest, &self.params);
        if !key.verify(base.as_bytes(), &self.signature) {
            return Err(HttpSigError::InvalidSignature);
        }
        Ok(self.claims.clone())
    }
}

/// The RFC 9421 signature base (section 2.5).
fn signature_base(components: &[(&str, &str)], params: &str) -> String {
    let mut base = String::new();
    for (name, value) in components {
        base.push_str(&format!("\"{name}\": {value}\n"));
    }
    base.push_str(&format!("\"@signature-params\": {params}"));
    base
}

fn request_base(request: &Request<'_>, digest: Option<&str>, params: &str) -> String {
    let query = format!("?{}", request.query.unwrap_or_default());
    let mut components = vec![
        ("@method", request.method),
        ("@authority", request.authority),
        ("@path", request.path),
        ("@query", query.as_str()),
    ];
    if let Some(digest) = digest {
        components.push(("content-digest", digest));
    }
    signature_base(&components, params)
}

/// Rejects values that could not come from a real request line, in particular anything that would
/// add lines to the signature base.
fn check_request(request: &Request<'_>) -> Result<(), HttpSigError> {
    let visible = |s: &str| s.bytes().all(|b| b.is_ascii_graphic());
    let method = !request.method.is_empty()
        && request.method.len() <= MAX_METHOD
        && request.method.bytes().all(|b| b.is_ascii_uppercase());
    let path = request.path.len() <= MAX_PATH
        && request.path.starts_with('/')
        && visible(request.path)
        && !request.path.contains(['?', '#']);
    let query = request.query.is_none_or(|q| q.len() <= MAX_QUERY && visible(q) && !q.contains('#'));
    if method && is_authority(request.authority) && path && query { Ok(()) } else { Err(HttpSigError::InvalidRequest) }
}

fn check_lifetime(created: i64, expires: i64) -> Result<(), HttpSigError> {
    match expires.checked_sub(created) {
        Some(lifetime) if (1..=MAX_LIFETIME_SECS).contains(&lifetime) => Ok(()),
        _ => Err(HttpSigError::Lifetime),
    }
}

fn is_authority(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_AUTHORITY
        && value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-:[]".contains(&b))
}

fn is_base64url(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn integer(value: &str) -> Result<i64, HttpSigError> {
    if value.is_empty() || value.len() > MAX_INTEGER_DIGITS || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(HttpSigError::MalformedInput);
    }
    value.parse().map_err(|_| HttpSigError::MalformedInput)
}

/// A quoted string without escapes: none of the accepted values needs them.
fn string(value: &str) -> Result<&str, HttpSigError> {
    value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .filter(|v| v.bytes().all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\'))
        .ok_or(HttpSigError::MalformedInput)
}

#[cfg(test)]
mod tests {
    use super::*;
    use HttpSigError as E;

    const NOW: i64 = 1_800_000_000;
    const FQDN: &str = "a.example.com";

    fn key() -> InstanceKey {
        InstanceKey::from_seed(&[3; 32])
    }

    fn post() -> Request<'static> {
        Request {
            method: "POST",
            authority: "b.example.com",
            path: "/api/v1/federation/links",
            query: Some("a=1&b=2"),
            body: br#"{"foo":"bar"}"#,
        }
    }

    fn signed(request: &Request<'_>) -> SignedHeaders {
        sign(&key(), FQDN, request, NOW, NOW + 300, &[9; 16]).unwrap()
    }

    fn check(headers: &SignedHeaders, request: &Request<'_>, now: i64) -> Result<Verified, E> {
        ParsedSignature::parse(&headers.signature_input, &headers.signature)?.verify(
            request,
            headers.content_digest.as_deref(),
            &key().public_key(),
            now,
        )
    }

    /// Signs arbitrary parameters, to reach the checks that [`sign`] makes unreachable.
    fn forged(params: &str, request: &Request<'_>) -> SignedHeaders {
        let digest = (!request.body.is_empty()).then(|| content_digest(request.body));
        let base = request_base(request, digest.as_deref(), params);
        SignedHeaders {
            signature_input: format!("nf={params}"),
            signature: format!("nf=:{}:", STANDARD.encode(key().sign(base.as_bytes()))),
            content_digest: digest,
        }
    }

    /// RFC 9421, appendix B.2.6, with the test key of appendix B.1.4.
    #[test]
    fn rfc9421_ed25519_vector() {
        let seed = URL_SAFE_NO_PAD.decode("n4Ni-HpISpVObnQMW0wOhCKROaIKqKtW_2ZYb2p9KcU").unwrap();
        let key = InstanceKey::from_seed(&seed.try_into().unwrap());
        let public = PublicKey::from_base64url("JrQLj5P_89iXES9-vFgrIy29clF9CC_oPPsw3c5D0bs").unwrap();
        assert_eq!(key.public_key(), public);
        let base = signature_base(
            &[
                ("date", "Tue, 20 Apr 2021 02:07:55 GMT"),
                ("@method", "POST"),
                ("@path", "/foo"),
                ("@authority", "example.com"),
                ("content-type", "application/json"),
                ("content-length", "18"),
            ],
            concat!(
                r#"("date" "@method" "@path" "@authority" "content-type" "content-length")"#,
                r#";created=1618884473;keyid="test-key-ed25519""#
            ),
        );
        let expected = "wqcAqbmYJ2ji2glfAMaRy4gruYYnx2nEFN2HN6jrnDnQCK1u02Gb04v9EDgwUPiu4A0w6vuQv5lIp5WPpBKRCw==";
        assert_eq!(STANDARD.encode(key.sign(base.as_bytes())), expected);
        assert!(public.verify(base.as_bytes(), &STANDARD.decode(expected).unwrap().try_into().unwrap()));
    }

    /// RFC 9530, appendix B.
    #[test]
    fn content_digest_known_vector() {
        assert_eq!(content_digest(br#"{"hello": "world"}"#), "sha-256=:X48E9qOokqqrvdts8nOJRJN3OWDUoyWxBf7kbu9DBPE=:");
    }

    #[test]
    fn headers_and_base_have_the_fixed_shape() {
        let headers = signed(&post());
        let kid = key().public_key().kid();
        let params = format!(
            r#"("@method" "@authority" "@path" "@query" "content-digest");created={NOW};expires={};nonce="CQkJCQkJCQkJCQkJCQkJCQ";keyid="{FQDN}#{kid}";alg="ed25519""#,
            NOW + 300
        );
        assert_eq!(headers.signature_input, format!("nf={params}"));
        let digest = headers.content_digest.unwrap();
        assert_eq!(
            request_base(&post(), Some(&digest), &params),
            format!(
                "\"@method\": POST\n\"@authority\": b.example.com\n\"@path\": /api/v1/federation/links\n\
                 \"@query\": ?a=1&b=2\n\"content-digest\": {digest}\n\"@signature-params\": {params}"
            )
        );
    }

    #[test]
    fn a_signed_request_verifies_and_exposes_nonce_and_key_id() {
        let headers = signed(&post());
        let parsed = ParsedSignature::parse(&headers.signature_input, &headers.signature).unwrap();
        let expected = KeyId { fqdn: FQDN.into(), kid: key().public_key().kid() };
        assert_eq!(parsed.claimed_key_id(), &expected);
        let verified = check(&headers, &post(), NOW).unwrap();
        assert_eq!(verified.key_id, expected);
        assert_eq!(verified.nonce, "CQkJCQkJCQkJCQkJCQkJCQ");
        assert_eq!((verified.created, verified.expires), (NOW, NOW + 300));
    }

    #[test]
    fn a_request_without_body_does_not_cover_a_digest() {
        let get = Request { method: "GET", query: None, body: b"", ..post() };
        let headers = signed(&get);
        assert!(headers.content_digest.is_none() && !headers.signature_input.contains("content-digest"));
        assert!(check(&headers, &get, NOW).is_ok());
        // an absent and an empty query have the same signature base
        assert!(check(&headers, &Request { query: Some(""), ..get }, NOW).is_ok());
        // a body added to, or removed from, a signed request changes the required components
        assert_eq!(check(&headers, &Request { body: b"x", ..get }, NOW), Err(E::Components));
        assert_eq!(check(&signed(&post()), &Request { body: b"", ..post() }, NOW), Err(E::Components));
    }

    #[test]
    fn every_covered_component_is_protected() {
        let headers = signed(&post());
        for request in [
            Request { method: "PUT", ..post() },
            Request { authority: "c.example.com", ..post() },
            Request { path: "/api/v1/federation/spaces", ..post() },
            Request { query: Some("b=2&a=1"), ..post() },
            Request { query: None, ..post() },
        ] {
            assert_eq!(check(&headers, &request, NOW), Err(E::InvalidSignature), "{request:?}");
        }
    }

    #[test]
    fn tampered_signatures_and_parameters_are_rejected() {
        let headers = signed(&post());
        let mut bytes = STANDARD.decode(&headers.signature[4..92]).unwrap();
        bytes[0] ^= 1;
        let tampered = SignedHeaders { signature: format!("nf=:{}:", STANDARD.encode(bytes)), ..headers.clone() };
        assert_eq!(check(&tampered, &post(), NOW), Err(E::InvalidSignature));
        for (from, to) in
            [("nonce=\"C", "nonce=\"D"), (FQDN, "evil.example.com"), ("expires=18000003", "expires=18000002")]
        {
            let changed =
                SignedHeaders { signature_input: headers.signature_input.replace(from, to), ..headers.clone() };
            assert_ne!(changed, headers);
            assert_eq!(check(&changed, &post(), NOW), Err(E::InvalidSignature), "{from}");
        }
    }

    #[test]
    fn the_key_must_match_the_key_id() {
        let headers = signed(&post());
        let parsed = ParsedSignature::parse(&headers.signature_input, &headers.signature).unwrap();
        let other = InstanceKey::from_seed(&[4; 32]).public_key();
        let result = parsed.verify(&post(), headers.content_digest.as_deref(), &other, NOW);
        assert_eq!(result, Err(E::KeyMismatch));
    }

    #[test]
    fn time_limits_are_enforced() {
        let headers = signed(&post());
        assert!(check(&headers, &post(), NOW + 300).is_ok());
        assert!(check(&headers, &post(), NOW - 300).is_ok());
        assert_eq!(check(&headers, &post(), NOW + 301), Err(E::CreatedOutsideWindow));
        assert_eq!(check(&headers, &post(), NOW - 301), Err(E::CreatedOutsideWindow));
        assert_eq!(check(&headers, &post(), i64::MIN), Err(E::CreatedOutsideWindow));
        assert_eq!(check(&headers, &post(), i64::MAX), Err(E::CreatedOutsideWindow));
        let short = sign(&key(), FQDN, &post(), NOW, NOW + 60, &[9; 16]).unwrap();
        assert!(check(&short, &post(), NOW + 60).is_ok());
        assert_eq!(check(&short, &post(), NOW + 61), Err(E::Expired));
    }

    #[test]
    fn invalid_lifetimes_are_rejected_by_both_sides() {
        let valid = signed(&post()).signature_input;
        let params = valid.strip_prefix("nf=").unwrap();
        for expires in [NOW + 301, NOW, NOW - 1] {
            assert_eq!(sign(&key(), FQDN, &post(), NOW, expires, &[9; 16]), Err(E::Lifetime));
            let changed = params.replace(&format!("expires={}", NOW + 300), &format!("expires={expires}"));
            assert_eq!(check(&forged(&changed, &post()), &post(), NOW), Err(E::Lifetime));
        }
        for (created, expires) in [(-1, 10), (i64::MIN, i64::MAX), (1_000_000_000_000_000, 1_000_000_000_000_001)] {
            assert_eq!(sign(&key(), FQDN, &post(), created, expires, &[9; 16]), Err(E::Lifetime));
        }
    }

    #[test]
    fn parameter_order_is_free_but_the_received_text_is_signed() {
        let kid = key().public_key().kid();
        let params = format!(
            r#"{COMPONENTS_WITH_DIGEST};alg="ed25519";keyid="{FQDN}#{kid}";nonce="CQkJCQkJCQkJCQkJCQkJCQ";expires={};created={NOW}"#,
            NOW + 300
        );
        assert!(check(&forged(&params, &post()), &post(), NOW).is_ok());
    }

    #[test]
    fn body_and_digest_must_match() {
        let headers = signed(&post());
        let other_body = Request { body: br#"{"foo":"baz"}"#, ..post() };
        assert_eq!(check(&headers, &other_body, NOW), Err(E::Digest));
        // a digest recomputed for the new body is no longer what was signed
        let redigested = SignedHeaders { content_digest: Some(content_digest(other_body.body)), ..headers.clone() };
        assert_eq!(check(&redigested, &other_body, NOW), Err(E::InvalidSignature));
        let good = headers.content_digest.clone().unwrap();
        for digest in [
            None,
            Some(String::new()),
            Some(good.replace("sha-256", "sha-512")),
            Some(format!("{good}, {good}")),
            Some(format!(" {good}")),
        ] {
            let changed = SignedHeaders { content_digest: digest, ..headers.clone() };
            assert_eq!(check(&changed, &post(), NOW), Err(E::Digest));
        }
    }

    #[test]
    fn missing_extra_or_reordered_components_are_rejected() {
        let headers = signed(&post());
        for list in [
            r#"()"#,
            r#"("@method" "@authority" "@path" "content-digest")"#,
            r#"("@method" "@path" "@query" "content-digest")"#,
            r#"("@authority" "@method" "@path" "@query" "content-digest")"#,
            r#"("@method" "@method" "@authority" "@path" "@query" "content-digest")"#,
            r#"("@method" "@authority" "@path" "@query" "content-digest" "date")"#,
            r#"("@method"  "@authority" "@path" "@query" "content-digest")"#,
        ] {
            let input = headers.signature_input.replace(COMPONENTS_WITH_DIGEST, list);
            assert_eq!(ParsedSignature::parse(&input, &headers.signature).unwrap_err(), E::Components, "{list}");
        }
        // correctly signed, but the digest is left out although there is a body
        let without = headers.signature_input.replace(COMPONENTS_WITH_DIGEST, COMPONENTS);
        let params = without.strip_prefix("nf=").unwrap();
        assert_eq!(check(&forged(params, &post()), &post(), NOW), Err(E::Components));
    }

    #[test]
    fn malformed_signature_input_is_rejected() {
        let headers = signed(&post());
        let good = &headers.signature_input;
        let kid = key().public_key().kid();
        let created = format!("created={NOW}");
        let key_id = format!("{FQDN}#{kid}");
        let mut cases = vec![
            String::new(),
            "nf=".into(),
            "nf=(".into(),
            "nf=)".into(),
            good.replacen("nf=", "sig1=", 1),
            good.replacen("nf=", "", 1),
            format!("{good};"),
            format!("{good}, {good}"),
            format!("{good};tag=\"x\""),
            format!("{good};created"),
            format!("{good} "),
            good.replace(");", ") ;"),
            good.replace(&created, "created=\"1800000000\""),
            good.replace(&created, "created=-1"),
            good.replace(&created, "created=+1800000000"),
            good.replace(&created, "created=1800000000.5"),
            good.replace(&created, "created=99999999999999999999"),
            good.replace(&created, "created="),
            good.replace("CQkJCQkJCQkJCQkJCQkJCQ", "short"),
            good.replace("CQkJCQkJCQkJCQkJCQkJCQ", "CQkJCQkJCQkJCQkJCQkJC*"),
            good.replace("CQkJCQkJCQkJCQkJCQkJCQ", "CQkJCQkJCQkJCQkJCQkJCR"),
            good.replace("alg=\"ed25519\"", "alg=ed25519"),
            good.replace("alg=\"ed25519\"", "alg=\""),
            good.replace(&key_id, FQDN),
            good.replace(&key_id, &format!("#{kid}")),
            good.replace(&key_id, &format!("A.example.com#{kid}")),
            good.replace(&key_id, &format!("{FQDN}.#{kid}")),
            good.replace(&key_id, &format!("{FQDN}/x#{kid}")),
            good.replace(&key_id, &format!("{FQDN}#short")),
            good.replace(&key_id, &format!("{key_id}#x")),
            good.replace(&key_id, &format!("{FQDN}#é{}", &kid[2..])),
            format!("{good}{}", ";x=1".repeat(MAX_SIGNATURE_INPUT)),
        ];
        // every parameter is required and may appear only once
        let parts: Vec<&str> = good.split(';').collect();
        for index in 1..parts.len() {
            let mut missing = parts.clone();
            missing.remove(index);
            cases.push(missing.join(";"));
            cases.push(format!("{good};{}", parts[index]));
        }
        for input in cases {
            let result = ParsedSignature::parse(&input, &headers.signature);
            assert_eq!(result.unwrap_err(), E::MalformedInput, "{input}");
        }
    }

    #[test]
    fn truncated_headers_never_panic() {
        let headers = signed(&post());
        for end in 0..headers.signature_input.len() {
            assert!(ParsedSignature::parse(&headers.signature_input[..end], &headers.signature).is_err());
        }
    }

    #[test]
    fn unknown_algorithms_are_rejected() {
        let headers = signed(&post());
        for alg in ["rsa-v1_5-sha256", "hmac-sha256", "none", "Ed25519"] {
            let input = headers.signature_input.replace("alg=\"ed25519\"", &format!("alg=\"{alg}\""));
            let result = ParsedSignature::parse(&input, &headers.signature);
            assert_eq!(result.unwrap_err(), E::UnsupportedAlgorithm);
        }
    }

    #[test]
    fn malformed_signature_header_is_rejected() {
        let headers = signed(&post());
        let good = &headers.signature;
        for signature in [
            String::new(),
            "nf=::".into(),
            good.replacen("nf=", "xx=", 1),
            good.replacen(':', "\"", 2),
            format!("{good}, {good}"),
            format!("nf=:{}:", "*".repeat(88)),
            format!("nf=:{}:", "A".repeat(88)),
            format!("nf=:{}:", "é".repeat(44)),
        ] {
            let result = ParsedSignature::parse(&headers.signature_input, &signature);
            assert_eq!(result.unwrap_err(), E::MalformedSignature, "{signature}");
        }
    }

    #[test]
    fn invalid_request_values_are_rejected() {
        let headers = signed(&post());
        let long_path = format!("/{}", "a".repeat(MAX_PATH));
        let long_query = "a".repeat(MAX_QUERY + 1);
        for request in [
            Request { method: "post", ..post() },
            Request { method: "", ..post() },
            Request { authority: "", ..post() },
            Request { authority: "B.example.com", ..post() },
            Request { authority: "b.example.com\n\"@path\": /", ..post() },
            Request { path: "relative", ..post() },
            Request { path: "/a?b", ..post() },
            Request { path: "/a\n", ..post() },
            Request { path: &long_path, ..post() },
            Request { query: Some("a\r\nb"), ..post() },
            Request { query: Some("a#b"), ..post() },
            Request { query: Some(&long_query), ..post() },
        ] {
            assert_eq!(sign(&key(), FQDN, &request, NOW, NOW + 60, &[9; 16]), Err(E::InvalidRequest), "{request:?}");
            assert_eq!(check(&headers, &request, NOW), Err(E::InvalidRequest), "{request:?}");
        }
        for fqdn in ["", "A.example.com", "a.example.com#x", "a example"] {
            assert_eq!(sign(&key(), fqdn, &post(), NOW, NOW + 60, &[9; 16]), Err(E::InvalidRequest));
        }
    }
}
