//! Post comments. The mode fields (`comments_mode`, `effective_comments_mode`,
//! `comments_auto_close_days`) of blogs and posts come from the extensions (`extensions.rs`).

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod extensions;
mod handlers_impl;
pub mod jobs;
pub mod personal_data;
pub mod rules;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

pub mod admin_sections;
