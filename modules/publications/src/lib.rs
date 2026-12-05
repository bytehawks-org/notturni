//! Publications: collections of posts as chapters. `publication_id` on input and
//! `publication`/`chapter_order` on output of posts come from the extension (`extensions.rs`).

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod extensions;
mod handlers_impl;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}
