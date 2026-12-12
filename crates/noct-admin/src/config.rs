//! `GET|PATCH /admin/config`: the core settings plus those that the active modules declare with
//! `AdminSection`.

use crate::handlers_impl::{actor_id, audit};
use noct_core::Timestamp;
use noct_core::{ApiError, JsonMap, RouteCtx, StorageBackend, body_map, require_step_up, revalidate};
use noct_platform::{AuditRetention, retention};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection};
use std::sync::LazyLock;

pub(crate) const LOCALES: &[&str] = &["it", "en"];
const REGISTRATION_MODES: &[&str] = &["open", "invite", "closed"];
const MAX_FOOTER_CHARS: usize = 5000;
const MAX_STORAGE_MB: i64 = 1_048_576;
const FOOTERS: [&str; 4] =
    ["footer_column1_markdown", "footer_column2_markdown", "footer_column3_markdown", "footer_bottom_bar_markdown"];

static SLUG_RE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").expect("regex statica"));

#[derive(FromRow, Clone)]
struct Row {
    default_locale: String,
    registration_mode: String,
    mfa_required_for_admins: bool,
    reader_signup_enabled: bool,
    reserved_blog_names: Vec<String>,
    moderation_threshold: f64,
    max_blogs_per_user: i32,
    audit_retention_days: i32,
    audit_archive_retention_days: i32,
    footer_column1_markdown: Option<String>,
    footer_column2_markdown: Option<String>,
    footer_column3_markdown: Option<String>,
    footer_bottom_bar_markdown: Option<String>,
    max_blog_storage_mb: Option<i32>,
    updated_at: Option<Timestamp>,
}

const SELECT: &str = "SELECT default_locale, registration_mode, mfa_required_for_admins, reserved_blog_names, moderation_threshold,
        max_blogs_per_user, audit_retention_days, audit_archive_retention_days, footer_column1_markdown, footer_column2_markdown, footer_column3_markdown,
        footer_bottom_bar_markdown, max_blog_storage_mb, reader_signup_enabled, updated_at FROM platform_config WHERE id = 1";

async fn load(conn: &mut PgConnection, lock: bool) -> Result<Row, ApiError> {
    sqlx::query("INSERT INTO platform_config (id) VALUES (1) ON CONFLICT (id) DO NOTHING").execute(&mut *conn).await?;
    Ok(sqlx::query_as(&format!("{SELECT}{}", if lock { " FOR UPDATE" } else { "" })).fetch_one(conn).await?)
}

fn retention_of(st: &noct_core::AppState, r: &Row) -> AuditRetention {
    retention::effective(st, r.audit_retention_days, r.audit_archive_retention_days)
}

async fn render(ctx: &RouteCtx, r: &Row) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let storage = &st.config.storage;
    let mut reserved: Vec<&str> = noct_blogs::rules::RESERVED_BLOG_SLUGS.to_vec();
    reserved.sort_unstable();
    // solo mode: the extra list does not exist; a value saved there stays in the DB but is not shown
    let reserved_blog_names: &[String] = if st.is_solo() { &[] } else { &r.reserved_blog_names };
    let retention = retention_of(st, r);
    let mut out = json!({
        "default_locale": r.default_locale, "registration_mode": r.registration_mode,
        "mfa_required_for_admins": r.mfa_required_for_admins, "reserved_blog_names": reserved_blog_names,
        "reserved_builtin": reserved, "moderation_threshold": r.moderation_threshold,
        "max_blogs_per_user": r.max_blogs_per_user,
        // effective values: an environment variable wins and makes the field read-only
        "audit_retention_days": retention.hot_days, "audit_retention_from_env": retention.hot_from_env,
        "audit_archive_retention_days": retention.archive_days,
        "audit_archive_retention_from_env": retention.archive_from_env,
        "footer_column1_markdown": r.footer_column1_markdown, "footer_column2_markdown": r.footer_column2_markdown,
        "footer_column3_markdown": r.footer_column3_markdown, "footer_bottom_bar_markdown": r.footer_bottom_bar_markdown,
        "max_blog_storage_mb": r.max_blog_storage_mb, "updated_at": r.updated_at,
        // read only: summary of the environment (never secrets)
        "infrastructure": {
            "deployment_mode": st.module_config_str("auth", "deployment_mode").unwrap_or("platform"),
            "instance_fqdn": st.config.instance_fqdn,
            "storage_backend": if storage.backend == StorageBackend::S3 { "s3" } else { "localstorage" },
            "s3_endpoint_url": if storage.backend == StorageBackend::S3 { storage.s3.endpoint_url.clone() } else { None },
            "moderation_service": st.config.moderation_service_url.is_some(),
            "smtp": st.config.smtp.is_some(),
            // only whether a captcha secret is set, never its value (written through /admin/settings/turnstile)
            "captcha": st.captcha_secret().is_some(),
            "nats": st.config.nats_url.is_some(),
            "redis": st.config.redis_url.is_some(),
            "subdomains_enabled": st.config.subdomains_enabled,
            "worker_inline": st.config.worker_inline,
            "local_storage_public_url": if storage.backend == StorageBackend::Local { Some(storage.local_public_url.clone()) } else { None },
            "modules": st.modules.iter().collect::<Vec<_>>(),
            "bus": st.services.bus.backend(),
            "cache": st.services.cache.backend(),
        },
    });
    if st.is_solo() {
        out["reader_signup_enabled"] = json!(r.reader_signup_enabled);
    }
    out.as_object_mut().expect("oggetto").extend(st.admin_sections.settings(st).await?);
    Ok(out)
}

pub async fn get_config(ctx: RouteCtx) -> Result<Value, ApiError> {
    let mut conn = ctx.state.db.acquire().await?;
    let row = load(&mut conn, false).await?;
    render(&ctx, &row).await
}

// ---- reading the fields ----------------------------------------------------------------------------------------------

fn text(body: &JsonMap, key: &str) -> Result<Option<String>, ApiError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(ApiError::bad_request(noct_core::tr!("admin.key_must_be_string", key = key))),
    }
}

fn int(body: &JsonMap, key: &str) -> Result<Option<i64>, ApiError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| ApiError::bad_request(noct_core::tr!("admin.key_must_be_integer", key = key))),
    }
}

fn boolean(body: &JsonMap, key: &str) -> Result<Option<bool>, ApiError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(ApiError::bad_request(noct_core::tr!("admin.key_must_be_boolean", key = key))),
    }
}

fn list(body: &JsonMap, key: &str) -> Result<Option<Vec<String>>, ApiError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| ApiError::bad_request(noct_core::tr!("admin.key_strings_only", key = key)))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        Some(_) => Err(ApiError::bad_request(noct_core::tr!("admin.key_must_be_list", key = key))),
    }
}

/// `{field: {from, to}}` for what really changed.
#[derive(Default)]
struct Changes(JsonMap);

impl Changes {
    fn set<T: Serialize + PartialEq>(&mut self, field: &str, slot: &mut T, new: T) {
        if *slot != new {
            self.0.insert(field.into(), json!({"from": slot, "to": new}));
            *slot = new;
        }
    }
}

pub async fn update_config(ctx: RouteCtx, _body: crate::AdminConfigUpdate) -> Result<Value, ApiError> {
    let admin = actor_id(&ctx)?;
    require_step_up(&ctx).await?;
    let raw = body_map(&ctx.body);
    let mut tx = ctx.state.db.begin().await?;
    let mut row = load(&mut tx, true).await?;
    let mut ch = Changes::default();

    if let Some(v) = text(&raw, "default_locale")? {
        if !LOCALES.contains(&v.as_str()) {
            return Err(ApiError::bad_request(noct_core::tr!("admin.language_unsupported")));
        }
        ch.set("default_locale", &mut row.default_locale, v);
    }
    if let Some(v) = text(&raw, "registration_mode")? {
        if !REGISTRATION_MODES.contains(&v.as_str()) {
            return Err(ApiError::bad_request(noct_core::tr!("admin.registration_mode_invalid")));
        }
        ch.set("registration_mode", &mut row.registration_mode, v);
    }
    if let Some(v) = boolean(&raw, "mfa_required_for_admins")? {
        ch.set("mfa_required_for_admins", &mut row.mfa_required_for_admins, v);
    }
    if let Some(v) = boolean(&raw, "reader_signup_enabled")? {
        if ctx.state.is_solo() {
            if v && !row.reader_signup_enabled {
                if ctx.state.config.smtp.is_none() {
                    return Err(ApiError::bad_request(noct_core::tr!("admin.reader_signup_needs_smtp")));
                }
                if ctx.state.captcha_secret().is_none() {
                    return Err(ApiError::bad_request(noct_core::tr!("admin.reader_signup_needs_captcha")));
                }
            }
            ch.set("reader_signup_enabled", &mut row.reader_signup_enabled, v);
        } else if v {
            return Err(ApiError::bad_request(noct_core::tr!("admin.reader_signup_solo_only")));
        }
    }
    if let Some(names) = list(&raw, "reserved_blog_names")? {
        let mut cleaned: Vec<String> =
            names.iter().map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect();
        cleaned.sort();
        cleaned.dedup();
        if ctx.state.is_solo() {
            // solo mode: an empty list is tolerated (the UI may send the draft), a full one is refused
            if !cleaned.is_empty() {
                return Err(ApiError::bad_request(noct_core::tr!("admin.reserved_names_solo_only")));
            }
        } else {
            let bad: Vec<&str> = cleaned.iter().filter(|n| !SLUG_RE.is_match(n)).map(String::as_str).collect();
            if !bad.is_empty() {
                return Err(ApiError::bad_request(noct_core::tr!(
                    "admin.reserved_names_invalid",
                    names = bad.join(", ")
                )));
            }
            ch.set("reserved_blog_names", &mut row.reserved_blog_names, cleaned);
        }
    }
    if let Some(v) = raw.get("moderation_threshold").filter(|v| !v.is_null()) {
        let t = v.as_f64().ok_or_else(|| ApiError::bad_request(noct_core::tr!("admin.moderation_threshold_number")))?;
        if !(t > 0.0 && t <= 1.0) {
            return Err(ApiError::bad_request(noct_core::tr!("admin.moderation_threshold_range")));
        }
        ch.set("moderation_threshold", &mut row.moderation_threshold, t);
    }
    if let Some(v) = int(&raw, "max_blogs_per_user")? {
        if !(1..=100).contains(&v) {
            return Err(ApiError::bad_request(noct_core::tr!("admin.max_blogs_range")));
        }
        ch.set("max_blogs_per_user", &mut row.max_blogs_per_user, v as i32);
    }
    // retention of the audit (IP addresses): a value set in the environment cannot change here
    let effective = retention_of(&ctx.state, &row);
    let hot = int(&raw, "audit_retention_days")?;
    let archive = int(&raw, "audit_archive_retention_days")?;
    for (value, from_env, current) in [
        (hot, effective.hot_from_env, effective.hot_days),
        (archive, effective.archive_from_env, effective.archive_days),
    ] {
        if from_env && value.is_some_and(|v| v != i64::from(current)) {
            return Err(
                ApiError::conflict(noct_core::tr!("admin.retention_set_by_env")).with_code("retention_set_by_env")
            );
        }
    }
    if hot.is_some() || archive.is_some() {
        let new_hot = hot.unwrap_or(i64::from(effective.hot_days));
        let new_archive = archive.unwrap_or(i64::from(effective.archive_days));
        retention::validate(new_hot, new_archive).map_err(|_| {
            ApiError::bad_request(noct_core::tr!(
                "admin.audit_retention_range",
                min = retention::HOT_MIN_DAYS,
                max = retention::HOT_MAX_DAYS,
                archive_min = retention::ARCHIVE_MIN_DAYS
            ))
        })?;
        if !effective.hot_from_env {
            ch.set("audit_retention_days", &mut row.audit_retention_days, new_hot as i32);
        }
        if !effective.archive_from_env {
            ch.set("audit_archive_retention_days", &mut row.audit_archive_retention_days, new_archive as i32);
        }
    }
    for field in FOOTERS {
        if let Some(v) = text(&raw, field)? {
            if v.chars().count() > MAX_FOOTER_CHARS {
                return Err(ApiError::bad_request(noct_core::tr!(
                    "admin.footer_text_too_long",
                    max = MAX_FOOTER_CHARS
                )));
            }
            // "" clears it (empty column, not shown); absent does not change it
            let slot = match field {
                "footer_column1_markdown" => &mut row.footer_column1_markdown,
                "footer_column2_markdown" => &mut row.footer_column2_markdown,
                "footer_column3_markdown" => &mut row.footer_column3_markdown,
                _ => &mut row.footer_bottom_bar_markdown,
            };
            ch.set(field, slot, Some(v).filter(|v| !v.is_empty()));
        }
    }
    if let Some(v) = int(&raw, "max_blog_storage_mb")? {
        // 0 = no limit
        let new = match v {
            0 => None,
            1..=MAX_STORAGE_MB => Some(v as i32),
            _ => {
                return Err(ApiError::bad_request(noct_core::tr!("admin.max_blog_storage_range")));
            }
        };
        ch.set("max_blog_storage_mb", &mut row.max_blog_storage_mb, new);
    }

    // the settings of the active modules, in the same transaction
    ch.0.extend(ctx.state.admin_sections.apply_settings(&mut tx, &ctx.state, &raw).await?);

    if !ch.0.is_empty() {
        sqlx::query(
            "UPDATE platform_config SET default_locale = $1, registration_mode = $2, mfa_required_for_admins = $3,
                    reserved_blog_names = $4, moderation_threshold = $5, max_blogs_per_user = $6, audit_retention_days = $7,
                    footer_column1_markdown = $8, footer_column2_markdown = $9, footer_column3_markdown = $10,
                    footer_bottom_bar_markdown = $11, max_blog_storage_mb = $12, updated_at = now(), updated_by_id = $13,
                    reader_signup_enabled = $14, audit_archive_retention_days = $15
             WHERE id = 1",
        )
        .bind(&row.default_locale)
        .bind(&row.registration_mode)
        .bind(row.mfa_required_for_admins)
        .bind(&row.reserved_blog_names)
        .bind(row.moderation_threshold)
        .bind(row.max_blogs_per_user)
        .bind(row.audit_retention_days)
        .bind(&row.footer_column1_markdown)
        .bind(&row.footer_column2_markdown)
        .bind(&row.footer_column3_markdown)
        .bind(&row.footer_bottom_bar_markdown)
        .bind(row.max_blog_storage_mb)
        .bind(admin)
        .bind(row.reader_signup_enabled)
        .bind(row.audit_archive_retention_days)
        .execute(&mut *tx)
        .await?;
        audit(&mut tx, &ctx, "platform.config_updated", None, json!({"target": "platform", "changes": ch.0})).await?;
    }
    let fresh = load(&mut tx, false).await?;
    tx.commit().await?;
    if ch.0.keys().any(|k| k.starts_with("footer_")) {
        // shown on every public platform page and on every blog: a single shared tag
        ctx.state.services.revalidate.spawn(vec![revalidate::platform_footer()]);
    }
    render(&ctx, &fresh).await
}
