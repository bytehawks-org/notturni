//! Platform interests. The user's choice of interests belongs to the profile.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod handlers_impl;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

pub mod admin_sections;
pub mod startup;
