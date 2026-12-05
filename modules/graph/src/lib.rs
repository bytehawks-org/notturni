//! Link map: graph of posts, Spaces, tags, categories and links between posts. No table of its own,
//! everything is computed by Postgres on request (see `rules::build` for the pure part).

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod handlers_impl;
pub mod rules;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}
