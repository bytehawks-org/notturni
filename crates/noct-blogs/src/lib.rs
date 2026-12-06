//! Blogs: creation, detail, editing, collaborators, invitations, lifecycle
//! (pause, deletion with a grace period, transfer) and presentation configuration.
//!
//! The fields that belong to optional modules come from the extensions
//! (`noct_core::EntityExtension`); cover, favicon and the media library belong to the `media` crate.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod handlers_impl;
pub mod jobs;
pub mod personal_data;
pub mod primary;
pub mod rules;
pub mod view;

pub use handlers_impl::create_space_as_admin;

pub mod handlers {
    //! Handlers of the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Days during which a deleted blog can still be restored before final deletion.
pub const BLOG_DELETE_GRACE_DAYS: i64 = 30;
/// Roles assignable from this interface (author and reviewer only through other paths).
pub const INVITABLE_ROLES: &[&str] = &["co_autore", "mediatore"];
