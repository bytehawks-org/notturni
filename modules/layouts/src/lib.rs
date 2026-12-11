//! Visual builder: block layouts of the pages of a Space (owner) and of the platform
//! (administrators), the newsletter frame and the live preview of a draft.
//!
//! * `model` — the pages, the block types and the validation of a layout;
//! * `email` — the email rendering of the `newsletter` layout (used by the newsletter module);
//! * `handlers_impl` — read (public), save, reset and preview;
//! * `admin_sections` — the Space layouts in the full export of a Space.
//!
//! The frontend renders the blocks of the web pages; without a saved layout it shows the default page.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod admin_sections;
pub mod email;
mod handlers_impl;
pub mod model;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}
