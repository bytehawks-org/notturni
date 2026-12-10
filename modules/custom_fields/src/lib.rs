//! Custom fields per Space.
//!
//! * `model` — field types and the validation/normalization of the values;
//! * `handlers_impl` — definitions of the fields (owner) and reading of the values of a post;
//! * `extensions` — `custom_fields` in post create/update/translation and in the post response
//!   (public fields only);
//! * `admin_sections` — the definitions in the full export of a Space.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod admin_sections;
pub mod extensions;
mod handlers_impl;
pub mod model;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Most custom fields in one Space.
pub const MAX_FIELDS: i64 = 30;
