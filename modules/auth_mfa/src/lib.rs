//! Two-factor authentication. At login, after the password, the `MfaGate` login gate (module `gates`) answers with
//! a challenge if the user has MFA enabled; `POST /auth/mfa/verify` completes it and issues the session.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod gates;
mod handlers_impl;
pub mod jobs;
pub mod personal_data;
pub mod totp;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Purpose used to derive the email code (see `noct_core::security::otp`).
pub const PURPOSE_MFA_EMAIL: &str = "mfa_email";
/// Validity of the email code.
pub const EMAIL_CODE_TTL_MINUTES: i32 = 10;
/// Validity of the challenge issued at login.
pub const CHALLENGE_TTL_SECS: i64 = 300;
pub const CHALLENGE_TYPE: &str = "mfa_challenge";
