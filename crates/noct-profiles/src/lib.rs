//! User profile: public and private personal data, avatar, social links, email change in three steps,
//! directory of users and public blogs/posts of a user. The verification seal is computed
//! on reading (`rules::verification_tier`), it is not a column to keep aligned.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod handlers_impl;
pub mod jobs;
pub mod personal_data;
pub mod rules;
mod view;

pub mod handlers {
    //! Handler for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Purposes used to derive the email change codes (see `noct_core::security::otp`): one per step,
/// so the code of the old mailbox is not valid for the new one.
pub const PURPOSE_EMAIL_OLD: &str = "email_change_old";
pub const PURPOSE_EMAIL_NEW: &str = "email_change_new";
/// Validity of each code.
pub const EMAIL_CODE_TTL_MINUTES: i64 = 10;

pub mod admin_sections;
