//! Privacy notice and cookie policy. The texts are templates (Markdown with variables and conditions on the
//! active features) that adapt to the installation; the administrator completes the controller data, edits them per
//! language and publishes them as site pages (`/p/privacy`, `/p/cookie-policy`).

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod engine;
pub mod facts;
mod handlers_impl;
pub mod templates;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}
