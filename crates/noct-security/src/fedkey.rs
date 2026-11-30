//! Ed25519 instance keys for federation: key identifiers and the DNS TXT record
//! (`v=nf1; k=ed25519; kid=..; p=..`) that publishes a public key.
//!
//! No I/O. The only external input is the operating system random generator used by
//! [`InstanceKey::generate`].

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

/// Length of a key identifier, in base64url characters.
pub const KID_LENGTH: usize = 16;
/// Upper bound for a TXT value that the parser accepts, in bytes.
pub const MAX_TXT_LENGTH: usize = 512;
/// A 32 byte public key in unpadded base64url.
const PUBLIC_KEY_LENGTH: usize = 43;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KeyError {
    #[error("invalid Ed25519 public key")]
    InvalidPublicKey,
    #[error("malformed federation TXT record")]
    MalformedRecord,
    #[error("unsupported federation TXT record version or key type")]
    UnsupportedRecord,
    #[error("key identifier does not match the public key")]
    KidMismatch,
}

/// A private instance key. It does not implement `Debug`; the key material is wiped on drop.
pub struct InstanceKey(SigningKey);

impl InstanceKey {
    /// A new random key. Panics only if the operating system random generator fails.
    pub fn generate() -> Self {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).expect("operating system random generator unavailable");
        Self::from_seed(&seed)
    }

    /// Rebuilds a key from the 32 byte secret returned by [`InstanceKey::seed`].
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        Self(SigningKey::from_bytes(seed))
    }

    /// The secret to store. Seal it before it leaves memory.
    pub fn seed(&self) -> [u8; 32] {
        self.0.to_bytes()
    }

    pub fn public_key(&self) -> PublicKey {
        PublicKey(self.0.verifying_key())
    }

    pub(crate) fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.0.sign(message).to_bytes()
    }
}

/// A validated public key. Weak (small order) keys cannot be constructed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicKey(VerifyingKey);

impl PublicKey {
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, KeyError> {
        let key = VerifyingKey::from_bytes(bytes).map_err(|_| KeyError::InvalidPublicKey)?;
        if key.is_weak() {
            return Err(KeyError::InvalidPublicKey);
        }
        Ok(Self(key))
    }

    /// Parses the unpadded base64url form.
    pub fn from_base64url(value: &str) -> Result<Self, KeyError> {
        if value.len() != PUBLIC_KEY_LENGTH {
            return Err(KeyError::InvalidPublicKey);
        }
        let bytes = URL_SAFE_NO_PAD.decode(value).map_err(|_| KeyError::InvalidPublicKey)?;
        Self::from_bytes(&bytes.try_into().map_err(|_| KeyError::InvalidPublicKey)?)
    }

    pub fn to_base64url(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0.as_bytes())
    }

    /// The key identifier: the first 16 characters of `base64url(sha256(public key))`.
    pub fn kid(&self) -> String {
        let mut kid = URL_SAFE_NO_PAD.encode(Sha256::digest(self.0.as_bytes()));
        kid.truncate(KID_LENGTH);
        kid
    }

    /// The value of the `_notturni-federation.<fqdn>` TXT record.
    pub fn to_txt_record(&self) -> String {
        format!("v=nf1; k=ed25519; kid={}; p={}", self.kid(), self.to_base64url())
    }

    /// Parses a TXT value (all its character strings already concatenated).
    ///
    /// `v=nf1` must come first. `k`, `kid` and `p` are required, and `kid` must match `p`.
    /// Repeated tags are rejected; unknown tags are ignored so that the format can grow.
    pub fn from_txt_record(record: &str) -> Result<Self, KeyError> {
        if record.len() > MAX_TXT_LENGTH || !record.bytes().all(|b| (0x20..0x7f).contains(&b)) {
            return Err(KeyError::MalformedRecord);
        }
        let body = record.trim_matches(' ');
        let body = body.strip_suffix(';').unwrap_or(body);
        let mut tags: Vec<(&str, &str)> = Vec::new();
        for part in body.split(';') {
            let (name, value) = part.trim_matches(' ').split_once('=').ok_or(KeyError::MalformedRecord)?;
            let valid_name = !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
            if !valid_name || value.is_empty() || value.contains(' ') || tags.iter().any(|(n, _)| *n == name) {
                return Err(KeyError::MalformedRecord);
            }
            tags.push((name, value));
        }
        if tags.first() != Some(&("v", "nf1")) {
            return Err(KeyError::UnsupportedRecord);
        }
        let tag = |name: &str| tags.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
        if tag("k").ok_or(KeyError::MalformedRecord)? != "ed25519" {
            return Err(KeyError::UnsupportedRecord);
        }
        let kid = tag("kid").ok_or(KeyError::MalformedRecord)?;
        let key = Self::from_base64url(tag("p").ok_or(KeyError::MalformedRecord)?)?;
        if key.kid() != kid {
            return Err(KeyError::KidMismatch);
        }
        Ok(key)
    }

    /// Strict verification: rejects non-canonical signatures and small order components.
    pub(crate) fn verify(&self, message: &[u8], signature: &[u8; 64]) -> bool {
        self.0.verify_strict(message, &Signature::from_bytes(signature)).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> PublicKey {
        InstanceKey::from_seed(&[7; 32]).public_key()
    }

    #[test]
    fn generated_keys_differ_and_round_trip_through_the_seed() {
        let a = InstanceKey::generate();
        assert_ne!(a.public_key(), InstanceKey::generate().public_key());
        assert_eq!(InstanceKey::from_seed(&a.seed()).public_key(), a.public_key());
    }

    #[test]
    fn kid_is_a_truncated_hash_of_the_public_key() {
        let key = key();
        let full = URL_SAFE_NO_PAD.encode(Sha256::digest(key.0.as_bytes()));
        assert_eq!(key.kid(), full[..16]);
        assert_eq!(PublicKey::from_base64url(&key.to_base64url()), Ok(key));
    }

    #[test]
    fn weak_and_malformed_public_keys_are_rejected() {
        // the identity point has small order
        let mut identity = [0u8; 32];
        identity[0] = 1;
        assert_eq!(PublicKey::from_bytes(&identity), Err(KeyError::InvalidPublicKey));
        let encoded = key().to_base64url();
        for bad in ["", "AAAA", &encoded[1..], &format!("{encoded}="), &"*".repeat(43)] {
            assert_eq!(PublicKey::from_base64url(bad), Err(KeyError::InvalidPublicKey), "{bad}");
        }
    }

    #[test]
    fn txt_record_round_trips() {
        let key = key();
        let record = key.to_txt_record();
        assert_eq!(record, format!("v=nf1; k=ed25519; kid={}; p={}", key.kid(), key.to_base64url()));
        assert_eq!(PublicKey::from_txt_record(&record), Ok(key));
        let compact = format!("v=nf1;p={};kid={};k=ed25519;future=x;", key.to_base64url(), key.kid());
        assert_eq!(PublicKey::from_txt_record(&compact), Ok(key));
    }

    #[test]
    fn invalid_txt_records_are_rejected() {
        use KeyError::*;
        let key = key();
        let (kid, p) = (key.kid(), key.to_base64url());
        let good = key.to_txt_record();
        for (record, error) in [
            (String::new(), MalformedRecord),
            ("v=spf1 -all".into(), MalformedRecord),
            (format!("v=nf2; k=ed25519; kid={kid}; p={p}"), UnsupportedRecord),
            (format!("k=ed25519; v=nf1; kid={kid}; p={p}"), UnsupportedRecord),
            (format!("v=nf1; k=rsa; kid={kid}; p={p}"), UnsupportedRecord),
            (format!("v=nf1; kid={kid}; p={p}"), MalformedRecord),
            (format!("v=nf1; k=ed25519; p={p}"), MalformedRecord),
            (format!("v=nf1; k=ed25519; kid={kid}"), MalformedRecord),
            (format!("{good}; p={p}"), MalformedRecord),
            (format!("{good}; v=nf1"), MalformedRecord),
            (format!("{good};;"), MalformedRecord),
            (format!("{good}\n"), MalformedRecord),
            (format!("{good}; x={}", "a".repeat(MAX_TXT_LENGTH)), MalformedRecord),
            (format!("v=nf1; k=ed25519; kid=AAAAAAAAAAAAAAAA; p={p}"), KidMismatch),
            (format!("v=nf1; k=ed25519; kid={kid}; p=abc"), InvalidPublicKey),
        ] {
            assert_eq!(PublicKey::from_txt_record(&record), Err(error), "{record}");
        }
    }
}
