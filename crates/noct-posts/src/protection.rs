//! Password of a single post (WordPress-style).
//!
//! * the password is stored as an Argon2id hash in `posts.password_hash`;
//! * `POST /posts/{id}/unlock` checks it and returns a short-lived token, sent back by the reader in the
//!   [`UNLOCK_HEADER`] header of the post reads;
//! * the token is `<post id>.<expiry unix>.<hex HMAC-SHA256>`: no table, and the signature also covers the
//!   current hash, so a new or removed password invalidates every token already issued;
//! * without a valid token, those who cannot write in the Space get the post *locked* (see
//!   [`crate::out::redact`]): title and metadata, never text, subtitle or the fields of the modules.

use hmac::{Hmac, KeyInit, Mac};
use noct_core::{AppState, Timestamp};
use sha2::Sha256;
use uuid::Uuid;

/// Header of the post reads that carries the unlock token.
pub const UNLOCK_HEADER: &str = "x-noct-post-unlock";
/// Validity of an unlock token.
pub const TOKEN_TTL_SECS: i64 = 12 * 3600;
/// Shortest and longest password accepted.
pub const MIN_LEN: usize = 4;
pub const MAX_LEN: usize = 200;

const PURPOSE: &[u8] = b"posts.unlock.v1";

fn key(st: &AppState) -> [u8; 32] {
    noct_security::secrets::derive_purpose_key(st.config.secrets_key.as_deref(), &st.config.jwt_secret, PURPOSE)
}

fn mac(key: &[u8; 32], post: Uuid, expires: i64, hash: &str) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accetta qualunque lunghezza di chiave");
    m.update(post.as_bytes());
    m.update(&expires.to_be_bytes());
    m.update(hash.as_bytes());
    m
}

fn sign(key: &[u8; 32], post: Uuid, expires: i64, hash: &str) -> String {
    format!("{post}.{expires}.{}", hex::encode(mac(key, post, expires, hash).finalize().into_bytes()))
}

fn check(key: &[u8; 32], post: Uuid, hash: &str, token: &str, now: i64) -> bool {
    let mut parts = token.trim().splitn(3, '.');
    let (Some(id), Some(exp), Some(sig)) = (parts.next(), parts.next(), parts.next()) else { return false };
    let (Ok(id), Ok(exp), Ok(sig)) = (Uuid::parse_str(id), exp.parse::<i64>(), hex::decode(sig)) else {
        return false;
    };
    id == post && exp > now && mac(key, post, exp, hash).verify_slice(&sig).is_ok()
}

/// A token for `post`, valid [`TOKEN_TTL_SECS`] from now, and its expiry.
pub fn issue(st: &AppState, post: Uuid, hash: &str) -> (String, Timestamp) {
    let expires = Timestamp::now().unix() + TOKEN_TTL_SECS;
    (sign(&key(st), post, expires, hash), Timestamp::from_unix(expires).unwrap_or_else(Timestamp::now))
}

/// `true` if `token` opens `post`, protected with `hash` now.
pub fn verify(st: &AppState, post: Uuid, hash: &str, token: &str) -> bool {
    check(&key(st), post, hash, token, Timestamp::now().unix())
}

/// Validates a new password (length only, as the account passwords) and returns its hash.
pub fn hash(plain: &str) -> Result<String, String> {
    let n = plain.chars().count();
    if !(MIN_LEN..=MAX_LEN).contains(&n) || plain.trim().is_empty() {
        return Err(noct_core::tr!("posts.password_invalid", min = MIN_LEN, max = MAX_LEN));
    }
    noct_security::password::hash_password(plain).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_bound_to_post_hash_and_expiry() {
        let k = [7u8; 32];
        let post = Uuid::new_v4();
        let t = sign(&k, post, 1_000, "h1");
        assert!(check(&k, post, "h1", &t, 999));
        assert!(!check(&k, post, "h1", &t, 1_000), "expired");
        assert!(!check(&k, post, "h2", &t, 999), "the password changed");
        assert!(!check(&k, Uuid::new_v4(), "h1", &t, 999), "another post");
        assert!(!check(&[8u8; 32], post, "h1", &t, 999), "another key");
        let forged = t.replacen(".1000.", ".9999.", 1);
        assert!(!check(&k, post, "h1", &forged, 999), "the expiry is signed");
        assert!(!check(&k, post, "h1", "garbage", 0));
    }
}
