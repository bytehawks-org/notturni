//! Opaque tokens: random generation and hashing. Only the sha256 hash is
//! persisted; the plaintext value is shown only once.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

pub const API_TOKEN_PREFIX: &str = "noct_";
pub const REFRESH_TOKEN_PREFIX: &str = "noct_sess_";
/// Plaintext token characters kept to recognize it in lists.
pub const PREFIX_DISPLAY_LENGTH: usize = 16;

/// Hexadecimal SHA-256. Sufficient for values that already have high entropy (tokens generated
/// here); do not use it for passwords or low-entropy codes.
pub fn sha256_hex(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

/// `num_bytes` bytes from the operating system generator, in url-safe base64.
/// The system generator does not fail in practice; if it did, a panic is better
/// than a predictable token.
pub fn random_secret(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    getrandom::fill(&mut buf).expect("generatore casuale del sistema operativo non disponibile");
    URL_SAFE_NO_PAD.encode(buf)
}

/// An API token: `(plaintext value, identifying prefix, hash)`.
pub fn generate_api_token() -> (String, String, String) {
    let plaintext = format!("{API_TOKEN_PREFIX}{}", random_secret(32));
    let prefix = plaintext[..PREFIX_DISPLAY_LENGTH].to_string();
    let hash = sha256_hex(&plaintext);
    (plaintext, prefix, hash)
}

/// A session refresh token: `(plaintext value, hash)`.
pub fn generate_refresh_token() -> (String, String) {
    let plaintext = format!("{REFRESH_TOKEN_PREFIX}{}", random_secret(32));
    let hash = sha256_hex(&plaintext);
    (plaintext, hash)
}

/// Session tokens share the `noct_` prefix with the API tokens:
/// a `noct_sess_…` bearer is never an API token.
pub fn is_api_token(bearer: &str) -> bool {
    bearer.starts_with(API_TOKEN_PREFIX) && !bearer.starts_with(REFRESH_TOKEN_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_random_url_safe_and_long_enough() {
        let a = random_secret(32);
        let b = random_secret(32);
        assert_ne!(a, b);
        assert_eq!(a.len(), 43);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn api_token_shape_and_hash() {
        let (plain, prefix, hash) = generate_api_token();
        assert!(plain.starts_with("noct_") && plain.len() > 40);
        assert_eq!(prefix, &plain[..16]);
        assert_eq!(hash, sha256_hex(&plain));
        assert_eq!(hash.len(), 64);
        assert!(is_api_token(&plain));
    }

    #[test]
    fn refresh_tokens_are_not_api_tokens() {
        let (plain, hash) = generate_refresh_token();
        assert!(plain.starts_with("noct_sess_"));
        assert_eq!(hash, sha256_hex(&plain));
        assert!(!is_api_token(&plain));
        assert!(!is_api_token("eyJhbGciOi..."));
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(sha256_hex("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
