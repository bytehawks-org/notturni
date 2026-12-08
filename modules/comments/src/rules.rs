//! Domain rules of comments: effective mode and email hashes.

use noct_core::Timestamp;
use sha2::{Digest, Sha256};
use time::Duration;

pub const MODES: &[&str] = &["everyone", "members", "closed"];
pub const DEFAULT_MODE: &str = "members";

/// Effective mode: the post override, otherwise the blog mode; a post becomes `closed`
/// when `auto_close_days` have passed since publication.
pub fn effective_mode(
    post_override: Option<&str>,
    blog_mode: Option<&str>,
    auto_close_days: Option<i32>,
    published_at: Option<Timestamp>,
    now: Timestamp,
) -> String {
    let mode = post_override.or(blog_mode).unwrap_or(DEFAULT_MODE);
    if mode != "closed"
        && let (Some(days), Some(published)) = (auto_close_days.filter(|d| *d > 0), published_at)
        && published + Duration::days(i64::from(days)) <= now
    {
        return "closed".into();
    }
    mode.to_string()
}

/// Purpose label of the email HMAC key (see `noct_security::secrets::derive_purpose_key`).
const EMAIL_KEY_PURPOSE: &[u8] = b"comments.email-hash.v1";

/// The HMAC key of anonymous author emails, derived from `NOCT_SECRETS_KEY`, or from the JWT secret when
/// `NOCT_SECRETS_KEY` is not set. Rotating the secret in use makes the stored hashes of anonymous authors stop
/// matching: those blocks are lost, blocks of registered users are unaffected.
pub fn email_key(secrets_key: Option<&str>, jwt_secret: &str) -> [u8; 32] {
    noct_security::secrets::derive_purpose_key(secrets_key, jwt_secret, EMAIL_KEY_PURPOSE)
}

/// Keyed hash (HMAC-SHA256, 64 hex chars) of the trimmed, lowercased email: identifies an anonymous author
/// for blocking without storing the email, and cannot be reversed with a dictionary without the key.
pub fn email_hmac(key: &[u8; 32], email: &str) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(email.trim().to_lowercase().as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Legacy unkeyed SHA-256 hash of the normalized email: identifies a blocked anonymous user without storing the email.
pub fn email_hash(email: &str) -> String {
    hex::encode(Sha256::digest(email.trim().to_lowercase().as_bytes()))
}

/// Deliberately simple check: one at sign, a domain with a dot, no spaces.
pub fn valid_email(email: &str) -> bool {
    let e = email.trim();
    let Some((local, domain)) = e.split_once('@') else { return false };
    e.len() <= 255
        && !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !e.chars().any(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_post_overrides_the_blog_and_old_posts_close_automatically() {
        let now = Timestamp::now();
        let old = Some(now - Duration::days(40));
        assert_eq!(effective_mode(None, None, None, old, now), "members");
        assert_eq!(effective_mode(None, Some("everyone"), None, old, now), "everyone");
        assert_eq!(effective_mode(Some("closed"), Some("everyone"), None, None, now), "closed");
        assert_eq!(effective_mode(Some("everyone"), Some("closed"), None, None, now), "everyone");
        assert_eq!(effective_mode(None, Some("everyone"), Some(30), old, now), "closed");
        assert_eq!(effective_mode(None, Some("everyone"), Some(60), old, now), "everyone");
        assert_eq!(effective_mode(None, Some("everyone"), Some(30), None, now), "everyone", "non pubblicato");
        assert_eq!(effective_mode(None, Some("everyone"), Some(0), old, now), "everyone", "0 = mai");
    }

    #[test]
    fn emails_are_hashed_case_insensitively_and_checked_simply() {
        assert_eq!(email_hash(" Anna@Example.com "), email_hash("anna@example.com"));
        assert_ne!(email_hash("a@example.com"), email_hash("b@example.com"));
        assert_eq!(email_hash("a@b.it").len(), 64);
    }

    #[test]
    fn the_email_hmac_is_keyed_normalized_and_stable() {
        let key = email_key(None, "un-segreto-jwt-di-prova-abbastanza-lungo");
        let h = email_hmac(&key, " Anna@Example.com ");
        assert_eq!(h, email_hmac(&key, "anna@example.com"));
        assert_eq!(h.len(), 64);
        assert!(h.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(h, email_hash("anna@example.com"), "not the plain SHA-256");
        assert_ne!(h, email_hmac(&email_key(None, "un-altro-segreto-jwt-di-prova-lungo"), "anna@example.com"));
        for ok in ["a@example.com", "a.b+c@sub.example.org"] {
            assert!(valid_email(ok), "{ok}");
        }
        for bad in ["", "a", "a@", "@example.com", "a@b", "a b@example.com", "a@@example.com", "a@example.", "a@.com"] {
            assert!(!valid_email(bad), "{bad}");
        }
    }
}
