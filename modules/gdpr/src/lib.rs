//! GDPR rights. Export and erasure of personal data do not know the modules: each
//! active module exposes them with [`noct_core::PersonalData`] and this module collects them.
//!
//! **Erasure = anonymization**, not a `DELETE` of the user row. A user can be
//! the owner of blogs with other collaborators or have written on other blogs: deleting the row
//! would force blocking the operation or cascading the deletion to third-party content. Art. 17.3
//! allows keeping what is needed to protect the rights of others: personal data disappear,
//! blogs, posts and comments remain with the author "Deleted user".

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod handlers_impl;
pub mod jobs;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

pub use handlers_impl::{anonymize_account, build_export, delete_objects};

/// Art. 12: response within one month of receipt.
pub const DEADLINE_DAYS: i64 = 30;
pub const ANONYMIZED_NAME: &str = "Utente eliminato";
