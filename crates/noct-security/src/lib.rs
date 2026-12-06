//! Security primitives without I/O: password hashing, JWT tokens, opaque tokens,
//! OTP codes, cookies and username/password/email validation.
//!
//! All code is safe (`unsafe` is forbidden at workspace level).

pub mod cookie;
pub mod fedkey;
pub mod httpsig;
pub mod i18n;
pub mod jwt;
pub mod net;
pub mod otp;
pub mod password;
pub mod secrets;
pub mod snapshot;
pub mod token;
pub mod validate;

rust_i18n::i18n!("locales", fallback = "it");

/// Confronto a tempo costante di due stringhe (token, codici, CSRF).
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    use subtle::ConstantTimeEq;
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn constant_time_eq_compares_content_and_length() {
        assert!(super::constant_time_eq("abc", "abc"));
        assert!(!super::constant_time_eq("abc", "abd"));
        assert!(!super::constant_time_eq("abc", "abcd"));
        assert!(super::constant_time_eq("", ""));
    }
}
