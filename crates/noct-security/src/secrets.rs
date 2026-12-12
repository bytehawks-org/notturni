//! At-rest encryption of the secrets that the server must be able to read back (for example the TOTP secret, which is
//! needed in clear to check a code and therefore cannot be stored as a hash).
//!
//! ChaCha20-Poly1305 with a random nonce for each value; the stored value is `enc:v1:<base64url(nonce||ciphertext)>`.
//! A value without prefix is considered plain text (rows written before encryption was introduced):
//! it is still read and is rewritten encrypted at the first opportunity.
//!
//! The key is dedicated (`NOCT_SECRETS_KEY`) or, if absent, derived from the JWT secret with a
//! domain separation: rotating the JWT secret without a dedicated key makes the encrypted values
//! unreadable, so in production a dedicated key is recommended. Setting the dedicated key later
//! does not break the previous values: [`open_any`] reads them with the derived key,
//! as long as the JWT secret has not changed.
//!
//! With an optional salt (`NOCT_SECRETS_SALT`) the dedicated key is derived with [`derive_salted_key`];
//! changing or removing the salt makes the values encrypted with it unreadable.
//!
//! The `enc:v2:` format ([`seal_bound`], [`open_bound`]) also authenticates associated data, usually the
//! destination for which the secret was saved ([`binding`]): if these change, the value does not open.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::{
    ChaCha20Poly1305, Key, Nonce,
    aead::{Aead, KeyInit as AeadKeyInit, Payload},
};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Map, Value};
use sha2::Sha256;

const PREFIX: &str = "enc:v1:";
const BOUND_PREFIX: &str = "enc:v2:";
const NONCE_LEN: usize = 12;

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("valore cifrato non valido")]
    Malformed,
    #[error("decifratura non riuscita: chiave diversa da quella usata per cifrare")]
    Decrypt,
}

/// 32-byte key. From a dedicated key if present, otherwise derived from the JWT secret.
pub fn derive_key(dedicated: Option<&str>, jwt_secret: &str) -> [u8; 32] {
    let (ikm, info): (&[u8], &[u8]) = match dedicated {
        Some(k) if !k.is_empty() => (k.as_bytes(), b"noct:secrets:v1:dedicated"),
        _ => (jwt_secret.as_bytes(), b"noct:secrets:v1:from-jwt"),
    };
    hmac_sha256(ikm, &[info])
}

/// 32-byte key for one non-encryption purpose (for example keyed hashes of personal data), derived from the same
/// material as [`derive_key`] with a domain separation by `purpose`: different purposes give unrelated keys.
/// Rotating `NOCT_SECRETS_KEY` (or the JWT secret when no dedicated key is set) changes the key, so anything
/// computed with it before the rotation no longer matches.
pub fn derive_purpose_key(dedicated: Option<&str>, jwt_secret: &str, purpose: &[u8]) -> [u8; 32] {
    let base = derive_key(dedicated, jwt_secret);
    hmac_sha256(&base, &[b"noct:purpose:v1:", purpose])
}

/// Key from the dedicated key and the salt: HKDF-SHA256 (RFC 5869) with a single output block.
pub fn derive_salted_key(dedicated: &str, salt: &str) -> [u8; 32] {
    let prk = hmac_sha256(salt.as_bytes(), &[dedicated.as_bytes()]);
    hmac_sha256(&prk, &[b"noct:secrets:v1:dedicated-salted", &[1]])
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accetta chiavi di qualsiasi lunghezza");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

/// `true` for an encrypted value, in one of the two formats.
pub fn is_sealed(stored: &str) -> bool {
    stored.starts_with(PREFIX) || stored.starts_with(BOUND_PREFIX)
}

/// Encrypts `plaintext`; the result differs at each call (random nonce).
pub fn seal(key: &[u8; 32], plaintext: &str) -> String {
    format!("{PREFIX}{}", encrypt(key, &[], plaintext))
}

/// Like [`seal`], binding the value to `aad`: it opens only with the same associated data.
pub fn seal_bound(key: &[u8; 32], aad: &[u8], plaintext: &str) -> String {
    format!("{BOUND_PREFIX}{}", encrypt(key, aad, plaintext))
}

/// Opens a value of [`seal_bound`] with the first key of `keys` that decrypts it. The plain text and the
/// unbound format are rejected: there is no fallback.
pub fn open_bound(keys: &[[u8; 32]], aad: &[u8], stored: &str) -> Result<String, SecretError> {
    let encoded = stored.strip_prefix(BOUND_PREFIX).ok_or(SecretError::Malformed)?;
    for key in keys {
        match decrypt(key, aad, encoded) {
            Err(SecretError::Decrypt) => {}
            other => return other,
        }
    }
    Err(SecretError::Decrypt)
}

/// The associated data of [`seal_bound`]: a JSON array with the usage context, the identifiers and the
/// non-sensitive fields in name order. The `null` fields are omitted, so a field added in the future and absent
/// from the values already saved does not invalidate them.
pub fn binding(context: &str, ids: &[&str], fields: &Map<String, Value>) -> Vec<u8> {
    let mut fields: Vec<(&String, &Value)> = fields.iter().filter(|(_, v)| !v.is_null()).collect();
    fields.sort_by_key(|(name, _)| *name);
    // pairs and not an object: the order does not depend on the features of `serde_json`
    serde_json::to_vec(&(context, ids, fields)).expect("serializzazione in memoria di valori JSON")
}

fn encrypt(key: &[u8; 32], aad: &[u8], plaintext: &str) -> String {
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).expect("generatore casuale del sistema operativo non disponibile");
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let payload = Payload { msg: plaintext.as_bytes(), aad };
    let sealed = cipher.encrypt(Nonce::from_slice(&nonce), payload).expect("cifratura in memoria");
    let mut blob = nonce.to_vec();
    blob.extend(sealed);
    URL_SAFE_NO_PAD.encode(blob)
}

/// The plain value. A value without prefix (written before encryption) is returned as is;
/// a bound one ([`seal_bound`]) is rejected.
pub fn open(key: &[u8; 32], stored: &str) -> Result<String, SecretError> {
    if stored.starts_with(BOUND_PREFIX) {
        return Err(SecretError::Malformed);
    }
    let Some(encoded) = stored.strip_prefix(PREFIX) else { return Ok(stored.to_string()) };
    decrypt(key, &[], encoded)
}

fn decrypt(key: &[u8; 32], aad: &[u8], encoded: &str) -> Result<String, SecretError> {
    let blob = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| SecretError::Malformed)?;
    if blob.len() <= NONCE_LEN {
        return Err(SecretError::Malformed);
    }
    let (nonce, cipher_text) = blob.split_at(NONCE_LEN);
    let plain = ChaCha20Poly1305::new(Key::from_slice(key))
        .decrypt(Nonce::from_slice(nonce), Payload { msg: cipher_text, aad })
        .map_err(|_| SecretError::Decrypt)?;
    String::from_utf8(plain).map_err(|_| SecretError::Malformed)
}

/// Like [`open`], trying the keys in order: it is needed for the values encrypted before the
/// dedicated key or the salt were set. New values are always encrypted with the first one.
pub fn open_any(keys: &[[u8; 32]], stored: &str) -> Result<String, SecretError> {
    for key in keys {
        match open(key, stored) {
            Err(SecretError::Decrypt) => {}
            other => return other,
        }
    }
    Err(SecretError::Decrypt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purpose_keys_are_stable_and_separated() {
        let jwt = "un-segreto-jwt-di-prova-abbastanza-lungo";
        let a = derive_purpose_key(None, jwt, b"comments.email-hash.v1");
        assert_eq!(a, derive_purpose_key(None, jwt, b"comments.email-hash.v1"));
        assert_ne!(a, derive_purpose_key(None, jwt, b"other.purpose"), "different purpose, different key");
        assert_ne!(a, derive_key(None, jwt), "never the encryption key");
        assert_ne!(a, derive_purpose_key(Some("dedicated-key-0123456789"), jwt, b"comments.email-hash.v1"));
        assert_ne!(a, derive_purpose_key(None, "altro-segreto-jwt-di-prova-lungo", b"comments.email-hash.v1"));
        assert_eq!(derive_purpose_key(Some(""), jwt, b"p"), derive_purpose_key(None, jwt, b"p"), "empty = unset");
    }

    #[test]
    fn sealed_values_round_trip_and_differ_each_time() {
        let key = derive_key(None, "un-segreto-jwt-di-prova-abbastanza-lungo");
        let a = seal(&key, "JBSWY3DPEHPK3PXP");
        let b = seal(&key, "JBSWY3DPEHPK3PXP");
        assert_ne!(a, b, "nonce diverso a ogni cifratura");
        assert!(is_sealed(&a) && !a.contains("JBSWY3DP"));
        assert_eq!(open(&key, &a).unwrap(), "JBSWY3DPEHPK3PXP");
        assert_eq!(open(&key, &b).unwrap(), "JBSWY3DPEHPK3PXP");
    }

    #[test]
    fn plaintext_values_from_before_the_encryption_still_open() {
        let key = derive_key(None, "x");
        assert_eq!(open(&key, "JBSWY3DPEHPK3PXP").unwrap(), "JBSWY3DPEHPK3PXP");
        assert!(!is_sealed("JBSWY3DPEHPK3PXP"));
    }

    #[test]
    fn a_wrong_key_or_a_tampered_value_is_rejected() {
        let key = derive_key(Some("chiave-dedicata"), "jwt");
        let other = derive_key(Some("altra-chiave"), "jwt");
        let sealed = seal(&key, "segreto");
        assert!(matches!(open(&other, &sealed), Err(SecretError::Decrypt)));
        // change one character in the middle of the payload, always to a different one: the last character
        // may carry only padding bits, and replacing it with itself changed nothing (flaky test)
        let mid = sealed.len() - (sealed.len() - "enc:v1:".len()) / 2;
        let replacement = if &sealed[mid..=mid] == "A" { "B" } else { "A" };
        let tampered = format!("{}{}{}", &sealed[..mid], replacement, &sealed[mid + 1..]);
        assert_ne!(tampered, sealed);
        assert!(open(&key, &tampered).is_err());
        assert!(matches!(open(&key, "enc:v1:@@@"), Err(SecretError::Malformed)));
        assert!(matches!(open(&key, "enc:v1:AAAA"), Err(SecretError::Malformed)));
    }

    #[test]
    fn the_fallback_key_opens_older_values_only_when_it_matches() {
        let primary = derive_key(Some("chiave-dedicata"), "jwt");
        let fallback = derive_key(None, "jwt");
        for key in [&primary, &fallback] {
            assert_eq!(open_any(&[primary, fallback], &seal(key, "segreto")).unwrap(), "segreto");
        }
        // JWT secret changed or foreign key: neither of the two decrypts
        for foreign in [derive_key(None, "jwt-nuovo"), derive_key(Some("altra-chiave"), "jwt")] {
            let sealed = seal(&foreign, "segreto");
            assert!(matches!(open_any(&[primary, fallback], &sealed), Err(SecretError::Decrypt)));
        }
        assert_eq!(open_any(&[primary, fallback], "in-chiaro").unwrap(), "in-chiaro");
        assert!(matches!(open_any(&[primary, fallback], "enc:v1:AAAA"), Err(SecretError::Malformed)));
    }

    fn fields(value: serde_json::Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn a_bound_value_opens_only_with_the_same_associated_data() {
        let key = derive_key(Some("chiave-dedicata"), "jwt");
        let saved = fields(serde_json::json!({"host": "a.example.com", "port": 465, "user": null}));
        let aad = binding("test", &["one"], &saved);
        let sealed = seal_bound(&key, &aad, "segreto");
        assert!(sealed.starts_with("enc:v2:") && is_sealed(&sealed) && !sealed.contains("segreto"));
        assert_eq!(open_bound(&[key], &aad, &sealed).unwrap(), "segreto");
        for other in [
            binding("test", &["one"], &fields(serde_json::json!({"host": "b.example.com", "port": 465}))),
            binding("test", &["one"], &fields(serde_json::json!({"host": "a.example.com", "port": "465"}))),
            binding("test", &["one"], &fields(serde_json::json!({"host": "a.example.com"}))),
            binding("test", &["two"], &saved),
            binding("other", &["one"], &saved),
            Vec::new(),
        ] {
            assert!(matches!(open_bound(&[key], &other, &sealed), Err(SecretError::Decrypt)));
        }
        // no fallbacks: neither in plain text nor in the unbound format, and the prefix cannot be rewritten
        for unbound in ["segreto".to_string(), seal(&key, "segreto")] {
            assert!(matches!(open_bound(&[key], &aad, &unbound), Err(SecretError::Malformed)));
        }
        assert!(matches!(open(&key, &sealed), Err(SecretError::Malformed)));
        let relabelled = sealed.replace("enc:v2:", "enc:v1:");
        assert!(matches!(open(&key, &relabelled), Err(SecretError::Decrypt)));
        assert!(matches!(open_bound(&[], &aad, &sealed), Err(SecretError::Decrypt)));
    }

    #[test]
    fn the_binding_ignores_order_and_null_fields() {
        let mut reversed = Map::new();
        reversed.insert("b".into(), 2.into());
        reversed.insert("a".into(), 1.into());
        reversed.insert("future".into(), Value::Null);
        assert_eq!(binding("c", &[], &reversed), binding("c", &[], &fields(serde_json::json!({"a": 1, "b": 2}))));
    }

    #[test]
    fn the_salt_changes_the_key() {
        let salted = derive_salted_key("chiave-dedicata", "sale-di-prova-0123");
        assert_eq!(salted, derive_salted_key("chiave-dedicata", "sale-di-prova-0123"));
        assert_ne!(salted, derive_salted_key("chiave-dedicata", "altro-sale-0123456"));
        assert_ne!(salted, derive_salted_key("altra-chiave", "sale-di-prova-0123"));
        assert_ne!(salted, derive_key(Some("chiave-dedicata"), "jwt"));
    }

    #[test]
    fn dedicated_and_derived_keys_are_distinct_and_stable() {
        assert_eq!(derive_key(None, "jwt"), derive_key(None, "jwt"));
        assert_ne!(derive_key(None, "jwt"), derive_key(None, "jwt2"));
        assert_ne!(derive_key(Some("k"), "jwt"), derive_key(None, "jwt"));
        assert_eq!(derive_key(Some(""), "jwt"), derive_key(None, "jwt"));
    }
}
