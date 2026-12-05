//! Footnotes of posts and the notes library of a blog. The `notes` field of create, update and
//! translation of posts, and the `notes` of the responses, come from the extension (`extensions.rs`).

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod extensions;
mod handlers_impl;
pub mod rules;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

pub mod admin_sections;
