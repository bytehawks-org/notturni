//! Activation and deactivation of the optional modules (`/admin/modules`).
//!
//! This code writes only the **desired state** (`noct_modules`) and increments the version. Each
//! replica, API or worker, checks it at intervals (and this one at once, through `modules_changed`),
//! applies the missing migrations, rebuilds the router and the consumers, and swaps the old ones. For this
//! reason the response distinguishes `enabled` (wanted) from `active` (running in this replica).

use crate::handlers_impl::{Target, audit, path_uuid_free};
use noct_core::{ApiError, AppState, ModuleInfo, RouteCtx, require_step_up};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// Desired state of each module: the core ones always; the others from the table, or, if there is no row
/// (installation without a supervisor, tests), from what is active in this process.
async fn desired(conn: &mut PgConnection, st: &AppState) -> Result<BTreeMap<String, bool>, ApiError> {
    let rows: Vec<(String, bool)> = sqlx::query_as("SELECT name, enabled FROM noct_modules").fetch_all(conn).await?;
    let rows: BTreeMap<String, bool> = rows.into_iter().collect();
    Ok(st
        .catalog
        .iter()
        .map(|m| {
            let on = m.is_core() || rows.get(&m.name).copied().unwrap_or_else(|| st.module_enabled(&m.name));
            (m.name.clone(), on)
        })
        .collect())
}

use noct_core::OFF_IN_SOLO;

/// Modules fixed by the environment (`NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED`, Helm `modules.enabled` /
/// `modules.disabled`): the start-up reapplies them, so the web UI cannot change them. The start-up already
/// refused invalid lists: here an error only means an empty map.
fn locked(st: &AppState) -> BTreeMap<String, bool> {
    noct_core::locked_modules(&st.catalog, &st.config.modules_enabled, &st.config.modules_disabled).unwrap_or_default()
}

fn item(st: &AppState, m: &ModuleInfo, want: &BTreeMap<String, bool>, error: Option<&str>) -> Value {
    let locked = locked(st).contains_key(&m.name);
    let enabled = want.get(&m.name).copied().unwrap_or(false);
    let running = st.module_enabled(&m.name);
    let off_in_solo = st.is_solo() && OFF_IN_SOLO.contains(&m.name.as_str());
    let active = running && !off_in_solo;
    let required_by: Vec<&str> = st
        .catalog
        .iter()
        .filter(|o| o.requires.contains(&m.name) && want.get(&o.name).copied().unwrap_or(false))
        .map(|o| o.name.as_str())
        .collect();
    json!({
        "name": m.name, "version": m.version, "kind": m.kind, "description": m.description,
        "requires": m.requires, "default_enabled": m.default_enabled, "enabled": enabled, "active": active,
        "pending": enabled != running, "error": if enabled != running { error } else { None },
        "required_by": required_by, "off_in_solo": off_in_solo, "locked": locked,
    })
}

async fn last_error(conn: &mut PgConnection) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar("SELECT last_error FROM noct_module_state WHERE id = 1")
        .fetch_optional(conn)
        .await?
        .flatten())
}

pub async fn list_modules(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let mut conn = ctx.state.db.acquire().await?;
    let want = desired(&mut conn, &ctx.state).await?;
    let error = last_error(&mut conn).await?;
    Ok(ctx.state.catalog.iter().map(|m| item(&ctx.state, m, &want, error.as_deref())).collect())
}

async fn set_module(ctx: RouteCtx, enable: bool) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let name = path_uuid_free(&ctx, "name");
    let info = st
        .catalog
        .iter()
        .find(|m| m.name == name)
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("admin.module_not_found")))?;
    if info.is_core() {
        return Err(ApiError::bad_request(noct_core::tr!("admin.core_module_always_on")));
    }
    if locked(st).get(&info.name).is_some_and(|on| *on != enable) {
        return Err(ApiError::conflict(noct_core::tr!("admin.module_locked", name = info.name.as_str())));
    }
    let mut tx = st.db.begin().await?;
    sqlx::query("INSERT INTO noct_module_state (id) VALUES (1) ON CONFLICT (id) DO NOTHING").execute(&mut *tx).await?;
    // serializes concurrent changes: the dependency checks apply to the state being written
    sqlx::query("SELECT version FROM noct_module_state WHERE id = 1 FOR UPDATE").execute(&mut *tx).await?;
    let mut want = desired(&mut tx, st).await?;
    if want[&info.name] != enable {
        if enable {
            let missing: Vec<&str> =
                info.requires.iter().filter(|r| !want.get(*r).copied().unwrap_or(false)).map(String::as_str).collect();
            if !missing.is_empty() {
                return Err(ApiError::bad_request(noct_core::tr!(
                    "admin.module_requires_modules",
                    name = info.name.as_str(),
                    modules = missing.join(", ")
                )));
            }
        } else {
            let users: Vec<&str> = st
                .catalog
                .iter()
                .filter(|o| o.requires.contains(&info.name) && want.get(&o.name).copied().unwrap_or(false))
                .map(|o| o.name.as_str())
                .collect();
            if !users.is_empty() {
                return Err(ApiError::bad_request(noct_core::tr!(
                    "admin.module_needed_by_active",
                    name = info.name.as_str(),
                    modules = users.join(", ")
                )));
            }
        }
        // every switch changes what the platform does for everyone (turning off the module that checks the
        // second factor removes it from every access): always a fresh confirmation
        require_step_up(&ctx).await?;
        let admin = crate::handlers_impl::actor_id(&ctx)?;
        sqlx::query(
            "INSERT INTO noct_modules (name, enabled, updated_by_id) VALUES ($1, $2, $3)
             ON CONFLICT (name) DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = now(), updated_by_id = EXCLUDED.updated_by_id",
        )
        .bind(&info.name)
        .bind(enable)
        .bind(admin)
        .execute(&mut *tx)
        .await?;
        // a new change makes the error of the previous one obsolete
        sqlx::query("UPDATE noct_module_state SET version = version + 1, last_error = NULL WHERE id = 1")
            .execute(&mut *tx)
            .await?;
        audit(
            &mut tx,
            &ctx,
            if enable { "module.enabled" } else { "module.disabled" },
            Some(Target { kind: "module", id: uuid::Uuid::nil(), blog: None }),
            json!({"module": info.name}),
        )
        .await?;
        want.insert(info.name.clone(), enable);
        tx.commit().await?;
        st.modules_changed.notify_one();
    } else {
        tx.rollback().await?;
    }
    let mut conn = st.db.acquire().await?;
    let error = last_error(&mut conn).await?;
    Ok(item(st, info, &want, error.as_deref()))
}

pub async fn enable_module(ctx: RouteCtx) -> Result<Value, ApiError> {
    set_module(ctx, true).await
}

pub async fn disable_module(ctx: RouteCtx) -> Result<Value, ApiError> {
    set_module(ctx, false).await
}
