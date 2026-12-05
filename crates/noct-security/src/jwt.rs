//! Minimal HS256 JWT, only what the platform needs: access tokens and
//! challenges. Deliberately small and strict implementation:
//! * accepts **only** `alg = HS256` (never `none`, never asymmetric algorithms);
//! * the signature is verified in constant time before reading the claims;
//! * `exp` is required and `type` is checked, so a token of one type is not
//!   usable as another.
//!
//! Compatible with the tokens issued by PyJWT (`sub`, `type`, `iat`, `exp`).

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// Clock tolerance for `iat` in the future (seconds).
const LEEWAY_SECS: i64 = 30;
const HEADER: &str = r#"{"alg":"HS256","typ":"JWT"}"#;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JwtError {
    #[error("token non valido o scaduto")]
    Invalid,
    #[error("token di tipo inatteso")]
    WrongType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    #[serde(rename = "type")]
    pub typ: String,
    /// Issue time and expiry, in Unix seconds.
    pub iat: i64,
    pub exp: i64,
    /// Extra claims of the token type (for example the method of an MFA challenge); empty for access tokens.
    #[serde(flatten, default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

fn mac(secret: &[u8]) -> HmacSha256 {
    // HMAC accepts keys of any length
    HmacSha256::new_from_slice(secret).expect("HMAC accetta qualunque lunghezza di chiave")
}

/// Issues a token of type `typ` for `sub`, valid for `ttl_secs` from `now`.
pub fn encode(secret: &[u8], typ: &str, sub: Uuid, now: i64, ttl_secs: i64) -> String {
    encode_with(secret, typ, sub, now, ttl_secs, serde_json::Map::new())
}

/// Like [`encode`], with extra claims. The reserved names (`sub`, `type`, `iat`, `exp`) cannot be
/// overwritten: the standard claims take precedence.
pub fn encode_with(
    secret: &[u8],
    typ: &str,
    sub: Uuid,
    now: i64,
    ttl_secs: i64,
    mut extra: serde_json::Map<String, serde_json::Value>,
) -> String {
    for reserved in ["sub", "type", "iat", "exp"] {
        extra.remove(reserved);
    }
    let claims = Claims { sub, typ: typ.to_string(), iat: now, exp: now + ttl_secs, extra };
    let payload = serde_json::to_vec(&claims).expect("claims serializzabili");
    let signing_input = format!("{}.{}", URL_SAFE_NO_PAD.encode(HEADER), URL_SAFE_NO_PAD.encode(payload));
    let mut m = mac(secret);
    m.update(signing_input.as_bytes());
    format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(m.finalize().into_bytes()))
}

/// Checks signature, algorithm, expiry and type; returns the claims.
pub fn decode(secret: &[u8], token: &str, expected_type: &str, now: i64) -> Result<Claims, JwtError> {
    let mut parts = token.split('.');
    let (Some(h), Some(p), Some(s), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(JwtError::Invalid);
    };
    let header: serde_json::Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(h).map_err(|_| JwtError::Invalid)?)
        .map_err(|_| JwtError::Invalid)?;
    if header.get("alg").and_then(|a| a.as_str()) != Some("HS256") {
        return Err(JwtError::Invalid);
    }
    let signature = URL_SAFE_NO_PAD.decode(s).map_err(|_| JwtError::Invalid)?;
    let mut m = mac(secret);
    m.update(format!("{h}.{p}").as_bytes());
    m.verify_slice(&signature).map_err(|_| JwtError::Invalid)?;

    let claims: Claims = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(p).map_err(|_| JwtError::Invalid)?)
        .map_err(|_| JwtError::Invalid)?;
    if claims.exp <= now || claims.iat > now + LEEWAY_SECS {
        return Err(JwtError::Invalid);
    }
    if claims.typ != expected_type {
        return Err(JwtError::WrongType);
    }
    Ok(claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"un-segreto-di-test-lungo-almeno-32-byte!!";

    fn user() -> Uuid {
        Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap()
    }

    #[test]
    fn extra_claims_round_trip_but_cannot_override_the_standard_ones() {
        let mut extra = serde_json::Map::new();
        extra.insert("method".into(), "totp".into());
        extra.insert("sub".into(), "00000000-0000-0000-0000-000000000000".into());
        extra.insert("exp".into(), 9_999_999_999i64.into());
        let token = encode_with(SECRET, "mfa_challenge", user(), 1_000, 300, extra);
        let claims = decode(SECRET, &token, "mfa_challenge", 1_100).unwrap();
        assert_eq!((claims.sub, claims.exp), (user(), 1_300));
        assert_eq!(claims.extra.get("method").and_then(|v| v.as_str()), Some("totp"));
        assert_eq!(claims.extra.len(), 1, "i nomi riservati sono scartati");
        // an access token carries no extra claims
        let plain = decode(SECRET, &encode(SECRET, "access", user(), 1_000, 300), "access", 1_100).unwrap();
        assert!(plain.extra.is_empty());
    }

    #[test]
    fn roundtrip() {
        let t = encode(SECRET, "access", user(), 1_000, 900);
        let c = decode(SECRET, &t, "access", 1_500).unwrap();
        assert_eq!((c.sub, c.typ.as_str(), c.iat, c.exp), (user(), "access", 1_000, 1_900));
    }

    #[test]
    fn expiry_is_enforced() {
        let t = encode(SECRET, "access", user(), 1_000, 900);
        assert!(decode(SECRET, &t, "access", 1_899).is_ok());
        assert_eq!(decode(SECRET, &t, "access", 1_900), Err(JwtError::Invalid));
        assert_eq!(decode(SECRET, &t, "access", 5_000), Err(JwtError::Invalid));
    }

    #[test]
    fn tokens_from_the_future_are_rejected_beyond_leeway() {
        let t = encode(SECRET, "access", user(), 10_000, 900);
        assert!(decode(SECRET, &t, "access", 9_980).is_ok(), "entro la tolleranza");
        assert_eq!(decode(SECRET, &t, "access", 9_000), Err(JwtError::Invalid));
    }

    #[test]
    fn wrong_secret_and_wrong_type_are_rejected() {
        let t = encode(SECRET, "access", user(), 1_000, 900);
        assert_eq!(decode(b"un-altro-segreto-un-altro-segreto-!!", &t, "access", 1_100), Err(JwtError::Invalid));
        assert_eq!(decode(SECRET, &t, "mfa_challenge", 1_100), Err(JwtError::WrongType));
    }

    #[test]
    fn tampering_is_detected() {
        let t = encode(SECRET, "access", user(), 1_000, 900);
        let parts: Vec<&str> = t.split('.').collect();
        // altered payload (same sub, much later exp) with the original signature
        let forged =
            Claims { sub: user(), typ: "access".into(), iat: 1_000, exp: 99_999_999, extra: Default::default() };
        let forged_p = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&forged).unwrap());
        assert_eq!(
            decode(SECRET, &format!("{}.{forged_p}.{}", parts[0], parts[2]), "access", 1_100),
            Err(JwtError::Invalid)
        );
        // truncated or empty signature
        assert_eq!(decode(SECRET, &format!("{}.{}.", parts[0], parts[1]), "access", 1_100), Err(JwtError::Invalid));
        assert_eq!(decode(SECRET, &format!("{}.{}.AAAA", parts[0], parts[1]), "access", 1_100), Err(JwtError::Invalid));
    }

    #[test]
    fn alg_none_and_other_algorithms_are_rejected() {
        let payload = URL_SAFE_NO_PAD.encode(
            serde_json::to_vec(&Claims {
                sub: user(),
                typ: "access".into(),
                iat: 1_000,
                exp: 99_999,
                extra: Default::default(),
            })
            .unwrap(),
        );
        for alg in ["none", "HS512", "RS256", "hs256"] {
            let h = URL_SAFE_NO_PAD.encode(format!(r#"{{"alg":"{alg}","typ":"JWT"}}"#));
            assert_eq!(decode(SECRET, &format!("{h}.{payload}."), "access", 1_100), Err(JwtError::Invalid), "{alg}");
            assert_eq!(
                decode(SECRET, &format!("{h}.{payload}.AAAA"), "access", 1_100),
                Err(JwtError::Invalid),
                "{alg}"
            );
        }
    }

    #[test]
    fn malformed_input_never_panics() {
        for t in ["", ".", "..", "a.b", "a.b.c.d", "!!!.???.***", "eyJhbGciOiJIUzI1NiJ9.e30.x"] {
            assert!(decode(SECRET, t, "access", 1).is_err(), "{t:?}");
        }
    }

    #[test]
    fn tokens_issued_by_pyjwt_decode() {
        // generated with PyJWT: jwt.encode({"sub": ..., "type": "access", "iat": 1000, "exp": 1900}, SECRET, "HS256")
        let t = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMTExMTExMS0yMjIyLTMzMzMtNDQ0NC01NTU1NTU1NTU1NTUiLCJ0eXBlIjoiYWNjZXNzIiwiaWF0IjoxMDAwLCJleHAiOjE5MDB9.mcwdDJ8UU3wtIOb0nCWJfzBc3MujictmCDt1oCGmOGM";
        let c = decode(SECRET, t, "access", 1_500).unwrap();
        assert_eq!((c.sub, c.iat, c.exp), (user(), 1_000, 1_900));
        // and vice versa: our token has exactly the same signature as PyJWT with the same header and claims
        assert_eq!(encode(SECRET, "access", user(), 1_000, 900).rsplit('.').next(), t.rsplit('.').next());
    }
}
