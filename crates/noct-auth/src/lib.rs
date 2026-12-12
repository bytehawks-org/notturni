//! Autenticazione: registrazione, sessioni, password, API token.
//!
//! * **Access token**: short-lived HS256 JWT, in the response body (the
//!   frontend keeps it in memory).
//! * **Refresh token**: opaque, only the hash is in the DB, in an `httpOnly` cookie with a
//!   restricted path; rotated on every use; requests protected by CSRF double-submit.
//! * **Password**: Argon2id; a change or reset revokes every session and invalidates
//!   the access tokens already issued (`users.credentials_changed_at`).
//! * **Reset OTP**: derived from HMAC, never stored nor queued.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod accounts;
pub mod domain_handoff;
mod handlers_impl;
pub mod personal_data;
mod settings;
mod util;

pub mod handlers {
    //! Handler for the `custom` routes of api.toml.
    pub use crate::domain_handoff::{create_domain_handoff, redeem_domain_handoff};
    pub use crate::handlers_impl::*;
}

/// Session issuance, for the modules that complete a login (MFA, SSO).
pub mod session {
    pub use crate::handlers_impl::{IssuedSession, issue_session, session_response};
    pub use crate::util::{clear_refresh_cookie, cookie_value, set_session_cookies};
}
pub use handlers_impl::enqueue_password_reset;
pub mod jobs;
pub mod startup;

pub use settings::AuthSettings;
