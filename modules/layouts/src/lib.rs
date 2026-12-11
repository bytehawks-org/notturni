//! Visual builder: block layouts of the Space home (owner) and of the platform home
//! (administrators).
//!
//! * `model` — the block types and the validation of a layout;
//! * `handlers_impl` — read (public), save and reset;
//! * `admin_sections` — the Space layouts in the full export of a Space.
//!
//! The frontend renders the blocks; without a saved layout it shows the default home.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod admin_sections;
mod handlers_impl;
pub mod model;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}
