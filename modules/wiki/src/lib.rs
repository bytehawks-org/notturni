//! Wiki and documentation spaces: page tree, internal links with backlinks and revision history.
//! The `parent_id`, `position` and `revision_summary` fields of posts come
//! from the extension (`extensions.rs`); the non-CRUD logic is in `handlers_impl.rs`, the pure rules
//! (links, diffs, tree validation) are in `rules.rs`.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod extensions;
mod handlers_impl;
pub mod personal_data;
pub mod rules;
pub mod tree;
pub mod versions;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
    pub use crate::versions::{
        create_version, delete_version, get_version_outline, get_version_page, list_versions, update_version,
        update_version_page,
    };
}
