//! Retention of the audit log, which holds IP addresses and user agents (personal data, GDPR
//! Art. 5.1.e): `hot` days in the database, then the weekly archives on the private bucket
//! (`cold`) until `archive` days, after which the archive objects are deleted.
//!
//! Each value comes from the environment (`NOCT_AUDIT_RETENTION_DAYS`,
//! `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS`, config of the `audit` module) when set — then the admin
//! panel shows it read-only — otherwise from `platform_config`.

use crate::PlatformConfig;
use noct_core::{AppState, ConfigValue};
use serde::Serialize;

pub const HOT_MIN_DAYS: i32 = 7;
pub const HOT_MAX_DAYS: i32 = 3650;
pub const ARCHIVE_MIN_DAYS: i32 = 30;
pub const ARCHIVE_MAX_DAYS: i32 = 3650;
/// Keys of the `audit` module config (module.toml).
pub const ENV_HOT_KEY: &str = "retention_days";
pub const ENV_ARCHIVE_KEY: &str = "archive_retention_days";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AuditRetention {
    /// Days in the database.
    pub hot_days: i32,
    /// Days of the archives on storage, counted from the end of the archived week; never shorter than `hot_days`.
    pub archive_days: i32,
    /// The value comes from the environment: the admin panel cannot change it.
    pub hot_from_env: bool,
    pub archive_from_env: bool,
}

fn env_days(st: &AppState, key: &str) -> Option<i64> {
    match st.module_config.get("audit")?.get(key)? {
        ConfigValue::Int(n) => Some(*n),
        _ => None,
    }
}

/// Checks a pair of values: bounds, and the archive at least as long as the database retention.
pub fn validate(hot: i64, archive: i64) -> Result<(), String> {
    if !(i64::from(HOT_MIN_DAYS)..=i64::from(HOT_MAX_DAYS)).contains(&hot) {
        return Err(format!("conservazione dell'audit fuori intervallo: {hot} ({HOT_MIN_DAYS}-{HOT_MAX_DAYS} giorni)"));
    }
    if !(i64::from(ARCHIVE_MIN_DAYS)..=i64::from(ARCHIVE_MAX_DAYS)).contains(&archive) {
        return Err(format!(
            "conservazione degli archivi dell'audit fuori intervallo: {archive} ({ARCHIVE_MIN_DAYS}-{ARCHIVE_MAX_DAYS} giorni)"
        ));
    }
    if archive < hot {
        return Err(format!("gli archivi ({archive} giorni) non possono durare meno del database ({hot} giorni)"));
    }
    Ok(())
}

/// Checks the environment values alone (startup of the `audit` module): a wrong value blocks the boot.
pub fn validate_env(st: &AppState) -> Result<(), String> {
    let (hot, archive) = (env_days(st, ENV_HOT_KEY), env_days(st, ENV_ARCHIVE_KEY));
    // a value missing from the environment is replaced by one always valid against the other
    let hot_check = hot.unwrap_or(i64::from(HOT_MIN_DAYS));
    let archive_check = archive.unwrap_or(i64::from(ARCHIVE_MAX_DAYS).max(hot_check));
    validate(hot_check, archive_check)
        .map_err(|e| format!("NOCT_AUDIT_RETENTION_DAYS / NOCT_AUDIT_ARCHIVE_RETENTION_DAYS: {e}"))
}

/// Effective values: environment first, then the saved settings.
pub fn audit_retention(st: &AppState, p: &PlatformConfig) -> AuditRetention {
    effective(st, p.audit_retention_days, p.audit_archive_retention_days)
}

/// Like [`audit_retention`], from the two saved values.
pub fn effective(st: &AppState, saved_hot: i32, saved_archive: i32) -> AuditRetention {
    resolve(env_days(st, ENV_HOT_KEY), env_days(st, ENV_ARCHIVE_KEY), saved_hot, saved_archive)
}

fn resolve(env_hot: Option<i64>, env_archive: Option<i64>, saved_hot: i32, saved_archive: i32) -> AuditRetention {
    let hot_days = env_hot.map_or(saved_hot, |v| v as i32);
    let archive_days = env_archive.map_or(saved_archive, |v| v as i32).max(hot_days);
    AuditRetention { hot_days, archive_days, hot_from_env: env_hot.is_some(), archive_from_env: env_archive.is_some() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_wins_and_the_archive_never_ends_before_the_database() {
        assert_eq!(
            resolve(None, None, 35, 365),
            AuditRetention { hot_days: 35, archive_days: 365, hot_from_env: false, archive_from_env: false }
        );
        let r = resolve(Some(400), None, 35, 365);
        assert_eq!((r.hot_days, r.archive_days, r.hot_from_env, r.archive_from_env), (400, 400, true, false));
        let r = resolve(None, Some(90), 35, 365);
        assert_eq!((r.hot_days, r.archive_days, r.archive_from_env), (35, 90, true));
    }

    #[test]
    fn bounds_and_order_are_checked() {
        assert!(validate(35, 365).is_ok());
        assert!(validate(6, 365).is_err());
        assert!(validate(35, 29).is_err());
        assert!(validate(100, 90).is_err());
        assert!(validate(3650, 3650).is_ok());
        assert!(validate(35, 3651).is_err());
    }
}
