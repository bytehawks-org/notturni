//! Detached Ed25519 signature of a directory snapshot.
//!
//! The signature covers the exact bytes of the snapshot (no canonicalisation), preceded by a
//! domain separation prefix. The prefix lets an authority reuse its instance key: a snapshot
//! signature is never valid as an HTTP request signature, and the reverse.
//!
//! Only the signature is checked here. Sequence numbers, expiry and size limits belong to the caller.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

use crate::fedkey::{InstanceKey, PublicKey};

const DOMAIN: &[u8] = b"notturni-directory-snapshot-v1\n";
/// A 64 byte signature in unpadded base64url.
const SIGNATURE_LENGTH: usize = 86;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SnapshotError {
    #[error("malformed snapshot signature")]
    Malformed,
    #[error("snapshot signature verification failed")]
    Invalid,
}

fn message(body: &[u8]) -> Vec<u8> {
    [DOMAIN, body].concat()
}

/// The detached signature of `body`, in unpadded base64url.
pub fn sign(key: &InstanceKey, body: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(key.sign(&message(body)))
}

/// Verifies a signature produced by [`sign`]. Surrounding whitespace is not accepted.
pub fn verify(key: &PublicKey, body: &[u8], signature: &str) -> Result<(), SnapshotError> {
    if signature.len() != SIGNATURE_LENGTH {
        return Err(SnapshotError::Malformed);
    }
    let bytes = URL_SAFE_NO_PAD.decode(signature).map_err(|_| SnapshotError::Malformed)?;
    let bytes: [u8; 64] = bytes.try_into().map_err(|_| SnapshotError::Malformed)?;
    if key.verify(&message(body), &bytes) { Ok(()) } else { Err(SnapshotError::Invalid) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &[u8] = br#"{"v":1,"authority":"directory.example.com","seq":1,"entries":[]}"#;

    #[test]
    fn a_signature_covers_the_exact_bytes() {
        let key = InstanceKey::from_seed(&[1; 32]);
        let signature = sign(&key, BODY);
        assert_eq!(verify(&key.public_key(), BODY, &signature), Ok(()));
        let mut changed = BODY.to_vec();
        changed.push(b'\n');
        for body in [&changed[..], &BODY[1..], b""] {
            assert_eq!(verify(&key.public_key(), body, &signature), Err(SnapshotError::Invalid));
        }
        let other = InstanceKey::from_seed(&[2; 32]).public_key();
        assert_eq!(verify(&other, BODY, &signature), Err(SnapshotError::Invalid));
    }

    #[test]
    fn the_domain_prefix_is_required() {
        let key = InstanceKey::from_seed(&[1; 32]);
        let unprefixed = URL_SAFE_NO_PAD.encode(key.sign(BODY));
        assert_eq!(verify(&key.public_key(), BODY, &unprefixed), Err(SnapshotError::Invalid));
        let manual = [b"notturni-directory-snapshot-v1\n".as_slice(), BODY].concat();
        assert_eq!(sign(&key, BODY), URL_SAFE_NO_PAD.encode(key.sign(&manual)));
    }

    #[test]
    fn malformed_signatures_are_rejected() {
        let key = InstanceKey::from_seed(&[1; 32]);
        let good = sign(&key, BODY);
        for bad in ["", "AAAA", &good[1..], &format!("{good}\n"), &"*".repeat(86), &"A".repeat(4096)] {
            assert_eq!(verify(&key.public_key(), BODY, bad), Err(SnapshotError::Malformed));
        }
    }
}
