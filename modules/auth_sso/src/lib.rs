//! Sign-in with external providers (OAuth2/OIDC).
//!
//! The identity comes only from a direct exchange of the code with the provider (state and PKCE bound
//! to the browser by an httpOnly cookie) and from its userinfo. An identity links to an existing
//! account only if the provider guarantees the email, and after MFA verification if the account has MFA.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod gates;
mod handlers_impl;
pub mod personal_data;
pub mod providers;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

pub mod admin_sections;
