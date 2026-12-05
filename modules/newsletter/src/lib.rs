//! Newsletter: double opt-in subscription to a blog or to the platform digest, unsubscribe
//! and erasure without login, automatic notification of new posts, and manual campaigns.
//!
//! No secret passes through the outbox or the bus: the confirmation and unsubscribe links are derived with the
//! server key (`tokens`) in the job that sends the email. The mail of a blog leaves through the SMTP chosen by
//! [`mailer`].

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod content;
mod events;
mod handlers_impl;
pub mod jobs;
pub mod mailer;
pub mod personal_data;
pub mod smtp_guard;
pub mod smtp_settings;
pub mod tokens;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
    pub use crate::smtp_settings::{
        delete_blog_smtp, delete_my_smtp, get_blog_smtp, get_my_smtp, put_blog_smtp, put_my_smtp, test_blog_smtp,
        test_my_smtp,
    };
}

/// Validity of the confirmation link.
pub const CONFIRM_TTL_HOURS: i64 = 48;

/// List key: `blog:<id>` or `platform` (digest).
pub fn list_key(blog: Option<uuid::Uuid>) -> String {
    match blog {
        Some(id) => format!("blog:{id}"),
        None => "platform".to_string(),
    }
}
