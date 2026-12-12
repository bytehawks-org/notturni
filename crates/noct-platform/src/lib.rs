//! Platform settings. This crate exposes the reading (with lazy creation
//! of the default row); the administration routes arrive with the operations phase.
//! The settings saved from the web live in [`settings`].

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod handlers_impl;
pub mod retention;
pub mod rules;
pub mod settings;

pub mod handlers {
    //! Handlers of the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

pub use handlers_impl::texts_of;

use noct_core::ApiError;
pub use retention::{AuditRetention, audit_retention};
use sqlx::{FromRow, PgConnection, PgPool};

#[derive(Debug, Clone, FromRow)]
pub struct PlatformConfig {
    pub default_locale: String,
    pub registration_mode: String,
    pub reserved_blog_names: Vec<String>,
    pub moderation_threshold: f64,
    pub max_blogs_per_user: i32,
    pub max_blog_storage_mb: Option<i32>,
    pub audit_retention_days: i32,
    pub audit_archive_retention_days: i32,
    pub reader_signup_enabled: bool,
}

const SELECT: &str = "SELECT default_locale, registration_mode, reserved_blog_names, moderation_threshold, max_blogs_per_user, max_blog_storage_mb, audit_retention_days, audit_archive_retention_days, reader_signup_enabled FROM platform_config WHERE id = 1";

/// The current configuration. On a new installation the row is created with the defaults
/// (`ON CONFLICT DO NOTHING`: two concurrent first requests do not block each other).
pub async fn get(db: &PgPool) -> Result<PlatformConfig, ApiError> {
    sqlx::query("INSERT INTO platform_config (id) VALUES (1) ON CONFLICT (id) DO NOTHING").execute(db).await?;
    Ok(sqlx::query_as::<_, PlatformConfig>(SELECT).fetch_one(db).await?)
}

/// Like [`get`], inside an already open transaction.
pub async fn get_in(conn: &mut PgConnection) -> Result<PlatformConfig, ApiError> {
    sqlx::query("INSERT INTO platform_config (id) VALUES (1) ON CONFLICT (id) DO NOTHING").execute(&mut *conn).await?;
    Ok(sqlx::query_as::<_, PlatformConfig>(SELECT).fetch_one(&mut *conn).await?)
}
