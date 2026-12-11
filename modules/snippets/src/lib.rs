//! Snippets and short-tags.
//!
//! * `model` — definitions (base ones from `base/*.toml`, saved ones) and parameter binding;
//! * `engine` — sandboxed minijinja rendering and the public data functions;
//! * `expand` — name resolution, limits and cache; [`expand::render_document`] for newsletters
//!   and [`expand::expand`] for other modules (pages);
//! * `extensions` — `snippets` in the post response;
//! * `handlers_impl` — management of the Space and platform snippets, preview;
//! * `admin_sections` — the Space snippets in the full export of a Space.
//!
//! The tag syntax lives in `noct_markdown::snippet`, shared with the excerpts.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod admin_sections;
pub mod email;
pub mod engine;
pub mod expand;
pub mod extensions;
mod handlers_impl;
pub mod model;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Most snippets in one Space.
pub const MAX_SPACE_SNIPPETS: i64 = 50;
/// Most platform snippets.
pub const MAX_PLATFORM_SNIPPETS: i64 = 100;
