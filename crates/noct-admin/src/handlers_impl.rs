//! Custom handlers of the crate, grouped by area in the files.

pub use crate::audit_log::list_audit_log;
pub use crate::blogs::{create_blog_for_user, list_blogs, list_posts, update_blog, update_post};
pub use crate::config::{get_config, update_config};
pub use crate::modules::{disable_module, enable_module, list_modules};
pub use crate::overview::admin_overview;
pub use crate::settings::{
    delete_backup_s3_settings, delete_smtp_settings, delete_sso_settings, delete_storage_settings,
    delete_turnstile_settings, get_backup_s3_settings, get_smtp_settings, get_sso_settings, get_storage_settings,
    get_turnstile_settings, put_backup_s3_settings, put_smtp_settings, put_sso_settings, put_storage_settings,
    put_turnstile_settings, test_backup_s3_settings, test_smtp_settings, test_storage_settings,
};
pub use crate::site_texts::put_site_texts;
pub use crate::step_up::step_up;
pub use crate::users::{create_user, list_users, reset_user_password, update_user};

use noct_audit::{AuditActor, Entry, user_actor};
use noct_core::{ApiError, RouteCtx, parse_uuid};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

pub(crate) fn actor_id(ctx: &RouteCtx) -> Result<Uuid, ApiError> {
    ctx.actor
        .as_ref()
        .map(|a| a.user_id)
        .ok_or_else(|| ApiError::unauthorized(noct_core::tr!("admin.authentication_required")))
}

pub(crate) fn is_super_admin(ctx: &RouteCtx) -> bool {
    ctx.actor.as_ref().is_some_and(|a| a.platform_role == "super_admin")
}

pub(crate) fn path_uuid_free(ctx: &RouteCtx, name: &str) -> String {
    ctx.path.get(name).cloned().unwrap_or_default()
}

pub(crate) fn path_uuid(ctx: &RouteCtx, name: &str) -> Result<Uuid, ApiError> {
    parse_uuid(ctx.path.get(name).map(String::as_str).unwrap_or_default())
}

/// Every action that changes the state of a user, blog or post requires a note that ends up in the
/// log (`payload.note`).
pub(crate) fn require_note(note: Option<&str>) -> Result<String, ApiError> {
    let cleaned = note.unwrap_or_default().trim();
    if cleaned.chars().count() < 3 {
        return Err(ApiError::bad_request(noct_core::tr!("admin.audit_note_required")));
    }
    Ok(cleaned.chars().take(1000).collect())
}

/// Text filter: literal substring, case insensitive (`%` and `_` are not wildcards).
pub(crate) fn text_filter(ctx: &RouteCtx, key: &str) -> Option<String> {
    ctx.query.get(key).map(|q| q.trim().to_string()).filter(|q| !q.is_empty())
}

pub(crate) struct Target<'a> {
    pub kind: &'a str,
    pub id: Uuid,
    pub blog: Option<Uuid>,
}

pub(crate) async fn audit(
    conn: &mut PgConnection,
    ctx: &RouteCtx,
    action: &str,
    target: Option<Target<'_>>,
    payload: Value,
) -> Result<(), ApiError> {
    let actor: AuditActor = user_actor(&mut *conn, actor_id(ctx)?).await.map_err(ApiError::internal)?;
    let (target, blog_id) = match target {
        Some(t) => (Some((t.kind, t.id)), t.blog),
        None => (None, None),
    };
    noct_audit::record(conn, Entry { action, actor, target, blog_id, meta: &ctx.meta, payload })
        .await
        .map_err(ApiError::internal)
}
