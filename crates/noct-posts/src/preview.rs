//! Preview links of a post that is not published yet (draft, in review, scheduled).
//!
//! * `POST /posts/{id}/preview` (who can write in the Space) returns a short-lived token;
//! * `GET /post-previews/{token}` (public) returns the post as a reader would see it, whatever its status:
//!   the token is the permission, so the author can also share the link with a reviewer;
//! * the token is `<post id>.<expiry unix>.<hex HMAC-SHA256>`, as the unlock tokens of [`crate::protection`]:
//!   no table, a purpose key of its own, so an unlock token is never a preview token.

use hmac::{Hmac, KeyInit, Mac};
use noct_core::{AppState, Timestamp};
use sha2::Sha256;
use uuid::Uuid;

/// Validity of a preview token.
pub const TOKEN_TTL_SECS: i64 = 2 * 3600;

const PURPOSE: &[u8] = b"posts.preview.v1";

fn key(st: &AppState) -> [u8; 32] {
    noct_security::secrets::derive_purpose_key(st.config.secrets_key.as_deref(), &st.config.jwt_secret, PURPOSE)
}

fn mac(key: &[u8; 32], post: Uuid, expires: i64) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accetta qualunque lunghezza di chiave");
    m.update(post.as_bytes());
    m.update(&expires.to_be_bytes());
    m
}

fn sign(key: &[u8; 32], post: Uuid, expires: i64) -> String {
    format!("{post}.{expires}.{}", hex::encode(mac(key, post, expires).finalize().into_bytes()))
}

/// The post of a valid, unexpired token.
fn check(key: &[u8; 32], token: &str, now: i64) -> Option<Uuid> {
    let mut parts = token.trim().splitn(3, '.');
    let (id, exp, sig) = (parts.next()?, parts.next()?, parts.next()?);
    let (Ok(id), Ok(exp), Ok(sig)) = (Uuid::parse_str(id), exp.parse::<i64>(), hex::decode(sig)) else {
        return None;
    };
    (exp > now && mac(key, id, exp).verify_slice(&sig).is_ok()).then_some(id)
}

/// A preview token for `post`, valid [`TOKEN_TTL_SECS`] from now, and its expiry.
pub fn issue(st: &AppState, post: Uuid) -> (String, Timestamp) {
    let expires = Timestamp::now().unix() + TOKEN_TTL_SECS;
    (sign(&key(st), post, expires), Timestamp::from_unix(expires).unwrap_or_else(Timestamp::now))
}

/// The post that `token` opens, `None` if the token is not valid or has expired.
pub fn verify(st: &AppState, token: &str) -> Option<Uuid> {
    check(&key(st), token, Timestamp::now().unix())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_open_only_their_post_until_expiry() {
        let k = [7u8; 32];
        let post = Uuid::new_v4();
        let t = sign(&k, post, 1_000);
        assert_eq!(check(&k, &t, 999), Some(post));
        assert_eq!(check(&k, &t, 1_000), None, "scaduto");
        assert_eq!(check(&[8u8; 32], &t, 999), None, "altra chiave");
        let other = Uuid::new_v4();
        let forged = t.replacen(&post.to_string(), &other.to_string(), 1);
        assert_eq!(check(&k, &forged, 999), None, "id cambiato");
        let longer = t.replacen(".1000.", ".9999.", 1);
        assert_eq!(check(&k, &longer, 999), None, "scadenza cambiata");
        assert_eq!(check(&k, "garbage", 0), None);
        assert_eq!(check(&k, "", 0), None);
    }
}
