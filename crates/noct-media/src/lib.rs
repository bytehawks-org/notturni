//! Blog images: upload for the editor with media library, cover and favicon.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod edit;
mod handlers_impl;
pub mod jobs;
pub mod metadata;
pub mod private;
pub mod upload;
mod usage;
pub use usage::image_tags_by_post;
pub mod variants;

pub mod handlers {
    //! Handler for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}
