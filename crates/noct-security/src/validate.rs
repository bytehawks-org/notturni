//! Validation rules for username, password and email (same as v1).

use regex::Regex;
use std::sync::LazyLock;

/// Message translated to the request language (catalog: `locales/`).
macro_rules! tr {
    ($key:literal $(, $name:ident = $val:expr)* $(,)?) => {
        rust_i18n::t!($key, locale = crate::i18n::locale() $(, $name = $val)*).into_owned()
    };
}

pub const PASSWORD_MIN_LENGTH: usize = 10;
/// Beyond this length the hashing becomes a DoS vector, not an extra security.
pub const PASSWORD_MAX_BYTES: usize = 1024;
pub const USERNAME_MIN_LENGTH: usize = 3;
pub const USERNAME_MAX_LENGTH: usize = 32;
pub const EMAIL_MAX_LENGTH: usize = 255;

/// Reserved to avoid ambiguity with fixed path segments (for example `/users/me`)
/// or with system terms.
pub const RESERVED_USERNAMES: &[&str] = &[
    "me",
    "admin",
    "api",
    "www",
    "root",
    "system",
    "notturni",
    "support",
    "help",
    "moderator",
    "moderatore",
    "null",
    "undefined",
    "search",
    "users",
];

static USERNAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:[-_][a-z0-9]+)*$").expect("regex statica"));

pub fn validate_username(username: &str) -> Result<(), String> {
    let len = username.chars().count();
    if !(USERNAME_MIN_LENGTH..=USERNAME_MAX_LENGTH).contains(&len) {
        return Err(tr!("security.username_length", min = USERNAME_MIN_LENGTH, max = USERNAME_MAX_LENGTH));
    }
    if !USERNAME_RE.is_match(username) {
        return Err(tr!("security.username_charset"));
    }
    if RESERVED_USERNAMES.contains(&username) {
        return Err(tr!("security.username_reserved"));
    }
    Ok(())
}

pub fn validate_password_policy(password: &str) -> Result<(), String> {
    if password.chars().count() < PASSWORD_MIN_LENGTH {
        return Err(tr!("security.password_too_short", min = PASSWORD_MIN_LENGTH));
    }
    if password.len() > PASSWORD_MAX_BYTES {
        return Err(tr!("security.password_too_long", max = PASSWORD_MAX_BYTES));
    }
    Ok(())
}

/// Lowercase and without spaces at the edges: the email is an identifier, not a text.
pub fn normalize_email(raw: &str) -> String {
    raw.trim().to_lowercase()
}

/// Format check (not existence: only sending a code proves that).
pub fn validate_email(email: &str) -> Result<(), String> {
    let err = || tr!("security.email_invalid");
    if email.len() > EMAIL_MAX_LENGTH || email.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(err());
    }
    let (local, domain) = email.rsplit_once('@').ok_or_else(err)?;
    let local_ok = !local.is_empty()
        && local.len() <= 64
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..");
    let labels: Vec<&str> = domain.split('.').collect();
    let domain_ok = labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars().all(|c| c.is_alphanumeric() || c == '-')
        });
    if local_ok && domain_ok && !local.contains('@') { Ok(()) } else { Err(err()) }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn messages_follow_the_request_locale() {
        assert_eq!(validate_email("x").unwrap_err(), "Indirizzo email non valido.");
        let en = crate::i18n::scope("en", async { validate_password_policy("short").unwrap_err() }).await;
        assert_eq!(en, "The password must be at least 10 characters long.");
    }

    use super::*;

    #[test]
    fn usernames() {
        for ok in ["anna", "mario-rossi", "a_b_c", "u123", "abc"] {
            assert!(validate_username(ok).is_ok(), "{ok}");
        }
        for bad in ["ab", "Anna", "-anna", "anna-", "an--na", "an na", "anna!", "admin", "me", &"x".repeat(33)] {
            assert!(validate_username(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn password_policy_bounds() {
        assert!(validate_password_policy("0123456789").is_ok());
        assert!(validate_password_policy("012345678").is_err());
        assert!(validate_password_policy(&"x".repeat(1024)).is_ok());
        assert!(validate_password_policy(&"x".repeat(1025)).is_err());
        assert!(validate_password_policy("àèìòùàèìòù").is_ok(), "si contano i caratteri, non i byte");
    }

    #[test]
    fn emails() {
        for ok in ["a@example.com", "mario.rossi+tag@sub.example.co.uk", "u_1@exam-ple.eu"] {
            assert!(validate_email(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "a",
            "a@",
            "@example.com",
            "a@example",
            "a b@example.com",
            "a@@example.com",
            ".a@example.com",
            "a..b@example.com",
            "a@-x.com",
            "a@x..com",
        ] {
            assert!(validate_email(bad).is_err(), "{bad}");
        }
        assert_eq!(normalize_email("  Anna@Example.COM "), "anna@example.com");
    }
}
