//! Portal identity and SEO: icon and favicon, sharing image, meta tags per language and search engine verifications.
//! The validation lives in `rules`, the icon generation in `icons`.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod handlers_impl;
pub mod icons;
pub mod rules;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}
