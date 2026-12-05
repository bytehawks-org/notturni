//! The user's personal domain, verified with a TXT record in DNS (as on Bluesky).
//! A verified domain gives the "bronze" seal (computed from the profile) and makes the profile reachable
//! from the domain too; the username always stays resolvable.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod dns;
pub mod extensions;
mod handlers_impl;
pub mod personal_data;
pub mod rules;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}
