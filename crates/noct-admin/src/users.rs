use crate::ADMIN_ROLES;
use crate::handlers_impl::{Target, actor_id, audit, is_super_admin, path_uuid, require_note, text_filter};
use noct_core::Timestamp;
use noct_core::{ApiError, RouteCtx, require_step_up};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

/// Only a Super Admin assigns or removes these roles: an Administrator does not create other administrators.
const PRIVILEGED: &[&str] = &["amministratore", "super_admin"];
const ROLES: &[&str] = &["utente", "moderatore", "amministratore", "super_admin"];

#[derive(FromRow)]
struct UserRow {
    id: Uuid,
    username: String,
    email: String,
    platform_role: String,
    is_active: bool,
    mfa_enabled: bool,
    created_at: Timestamp,
    blogs_count: i64,
    last_seen_at: Option<Timestamp>,
}

const SELECT: &str =
    "SELECT u.id, u.username, u.email, u.platform_role::text AS platform_role, u.is_active, u.mfa_enabled,
        u.created_at, (SELECT count(*) FROM blogs b WHERE b.owner_id = u.id) AS blogs_count,
        (SELECT max(s.last_used_at) FROM user_sessions s WHERE s.user_id = u.id) AS last_seen_at
    FROM users u";

fn out(r: UserRow) -> Value {
    json!({
        "id": r.id, "username": r.username, "email": r.email, "platform_role": r.platform_role,
        "is_active": r.is_active, "mfa_enabled": r.mfa_enabled, "created_at": r.created_at,
        "blogs_count": r.blogs_count, "last_seen_at": r.last_seen_at,
    })
}

pub async fn list_users(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let q = text_filter(&ctx, "q");
    let rows: Vec<UserRow> = sqlx::query_as(&format!(
        "{SELECT} WHERE $1::text IS NULL OR position(lower($1) IN lower(u.username)) > 0
            OR position(lower($1) IN lower(u.email)) > 0
         ORDER BY u.created_at, u.id"
    ))
    .bind(q)
    .fetch_all(&ctx.state.db)
    .await?;
    Ok(rows.into_iter().map(out).collect())
}

/// Creates an account for a collaborator. Works in `solo` and `platform` mode; `register` is untouched.
pub async fn create_user(ctx: RouteCtx, body: crate::AdminUserCreate) -> Result<Value, ApiError> {
    let actor = noct_audit::user_actor(&mut *ctx.state.db.acquire().await?, actor_id(&ctx)?)
        .await
        .map_err(ApiError::internal)?;
    let (password, generated) = match body.password {
        Some(p) => (p, None),
        None => {
            let p = noct_core::security::token::random_secret(18);
            (p.clone(), Some(p))
        }
    };
    let created = noct_auth::accounts::create_user(
        &ctx.state.db,
        noct_auth::accounts::NewUser { username: body.username, email: body.email, password },
        actor,
        &ctx.meta,
        "api",
    )
    .await?;
    Ok(json!({
        "id": created.id, "username": created.username, "email": created.email,
        "platform_role": created.platform_role, "is_active": true, "generated_password": generated,
    }))
}

pub async fn update_user(ctx: RouteCtx, body: crate::AdminUserUpdate) -> Result<Value, ApiError> {
    let admin = actor_id(&ctx)?;
    let id = path_uuid(&ctx, "user_id")?;
    let mut tx = ctx.state.db.begin().await?;
    let target: Option<(String, bool)> =
        sqlx::query_as("SELECT platform_role::text, is_active FROM users WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (role, active) = target.ok_or_else(|| ApiError::not_found(noct_core::tr!("admin.user_not_found")))?;

    let new_role = body.platform_role.as_deref();
    if let Some(r) = new_role
        && !ROLES.contains(&r)
    {
        return Err(ApiError::bad_request(noct_core::tr!("admin.role_invalid")));
    }
    let role_changes = new_role.is_some_and(|r| r != role);
    let active_changes = body.is_active.is_some_and(|a| a != active);
    // assigning, removing or (de)activating a Super Admin or an Administrator requires step-up
    let privileged = |r: &str| matches!(r, "super_admin" | "amministratore");
    let sensitive = (role_changes && (privileged(&role) || new_role.is_some_and(privileged)))
        || (active_changes && privileged(&role));
    // checks that need no confirmation come first: a refusal never asks for the step-up
    if id == admin && body.is_active == Some(false) && active_changes {
        return Err(ApiError::bad_request(noct_core::tr!("admin.cannot_deactivate_self")));
    }
    if sensitive {
        if !is_super_admin(&ctx) {
            return Err(if role_changes {
                ApiError::forbidden(noct_core::tr!("admin.only_super_admin_manages_roles"))
            } else {
                ApiError::forbidden(noct_core::tr!("admin.only_super_admin_deactivates_admin"))
            });
        }
        require_step_up(&ctx).await?;
    }
    let note = if role_changes || active_changes { Some(require_note(body.note.as_deref())?) } else { None };

    if let Some(r) = new_role {
        if (PRIVILEGED.contains(&r) || PRIVILEGED.contains(&role.as_str())) && !is_super_admin(&ctx) {
            return Err(ApiError::forbidden(noct_core::tr!("admin.only_super_admin_manages_roles")));
        }
        if role_changes {
            // the last Super Admin cannot be demoted: without one, the platform cannot be administered
            if role == "super_admin" {
                let others: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM users WHERE platform_role = 'super_admin' AND is_active AND id <> $1",
                )
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
                if others == 0 {
                    return Err(ApiError::bad_request(noct_core::tr!("admin.last_super_admin_demote")));
                }
            }
            audit(
                &mut tx,
                &ctx,
                "user.role_change",
                Some(Target { kind: "user", id, blog: None }),
                json!({"from": role, "to": r, "note": note}),
            )
            .await?;
            sqlx::query("UPDATE users SET platform_role = $2::platform_role, updated_at = now() WHERE id = $1")
                .bind(id)
                .bind(r)
                .execute(&mut *tx)
                .await?;
        }
    }
    if let Some(a) = body.is_active
        && active_changes
    {
        if id == admin && !a {
            return Err(ApiError::bad_request(noct_core::tr!("admin.cannot_deactivate_self")));
        }
        // an Administrator does not deactivate another administrator
        if PRIVILEGED.contains(&role.as_str()) && !is_super_admin(&ctx) {
            return Err(ApiError::forbidden(noct_core::tr!("admin.only_super_admin_deactivates_admin")));
        }
        audit(
            &mut tx,
            &ctx,
            if a { "user.activated" } else { "user.deactivated" },
            Some(Target { kind: "user", id, blog: None }),
            json!({"note": note}),
        )
        .await?;
        // deactivating also revokes the sessions and invalidates the tokens already issued
        sqlx::query(
            "UPDATE users SET is_active = $2, updated_at = now(),
                    credentials_changed_at = CASE WHEN $2 THEN credentials_changed_at ELSE now() END WHERE id = $1",
        )
        .bind(id)
        .bind(a)
        .execute(&mut *tx)
        .await?;
        if !a {
            sqlx::query("UPDATE user_sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    let row: UserRow = sqlx::query_as(&format!("{SELECT} WHERE u.id = $1")).bind(id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(out(row))
}

/// Forced reset: same email cycle as "forgot password", started by an administrator.
pub async fn reset_user_password(ctx: RouteCtx) -> Result<(), ApiError> {
    let id = path_uuid(&ctx, "user_id")?;
    let mut tx = ctx.state.db.begin().await?;
    let active: Option<bool> =
        sqlx::query_scalar("SELECT is_active FROM users WHERE id = $1").bind(id).fetch_optional(&mut *tx).await?;
    match active {
        None => return Err(ApiError::not_found(noct_core::tr!("admin.user_not_found"))),
        Some(false) => return Err(ApiError::bad_request(noct_core::tr!("admin.user_inactive"))),
        Some(true) => {}
    }
    // an Administrator cannot have the password of another administrator reset
    let role: String =
        sqlx::query_scalar("SELECT platform_role::text FROM users WHERE id = $1").bind(id).fetch_one(&mut *tx).await?;
    if ADMIN_ROLES.contains(&role.as_str()) && !is_super_admin(&ctx) && id != actor_id(&ctx)? {
        return Err(ApiError::forbidden(noct_core::tr!("admin.only_super_admin_resets_admin_password")));
    }
    // a reset hands the account to whoever reads its mailbox: a fresh confirmation of the admin first
    require_step_up(&ctx).await?;
    audit(&mut tx, &ctx, "user.password_reset_triggered", Some(Target { kind: "user", id, blog: None }), json!({}))
        .await?;
    noct_auth::enqueue_password_reset(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}
