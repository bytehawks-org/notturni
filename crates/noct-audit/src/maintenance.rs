//! Log maintenance: archives to storage the completed ISO weeks and deletes what exceeds
//! the retention. Idempotent: it can be run again at any time.

use bytes::Bytes;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use noct_core::{AppState, Timestamp};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use std::io::{Read, Write};
use time::Duration;
use uuid::Uuid;

const PRUNE_BATCH: i64 = 5000;
/// Tappo di sicurezza: dieci anni di settimane per giro.
const MAX_WEEKS_PER_RUN: usize = 520;
/// Less than one week of retention is not a sensible policy: the deletion is skipped.
const MIN_RETENTION_DAYS: i32 = 7;

#[derive(Debug, thiserror::Error)]
pub enum MaintenanceError {
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error("storage: {0}")]
    Storage(String),
    #[error("archivio non valido: {0}")]
    Archive(String),
    #[error("{0}")]
    Platform(String),
}

#[derive(Debug, Default)]
pub struct Report {
    pub archived_weeks: Vec<String>,
    pub deleted_rows: u64,
    pub expired_archives: Vec<String>,
}

/// (start, end, label) of the ISO week that contains `dt`: Monday at midnight UTC,
/// the following Monday (half-open interval) and `AAAAwSS`.
pub fn iso_week_bounds(dt: Timestamp) -> (Timestamp, Timestamp, String) {
    let start = dt.iso_week_start();
    (start, start + Duration::days(7), start.iso_week_label())
}

fn archive_key(st: &AppState, label: &str) -> String {
    format!("{}/audit-archive/{label}.jsonl.gz", st.config.site_slug)
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    occurred_at: Timestamp,
    actor_type: String,
    actor_id: Option<Uuid>,
    actor_label: Option<String>,
    action: String,
    target_type: Option<String>,
    target_id: Option<Uuid>,
    blog_id: Option<Uuid>,
    ip: Option<String>,
    user_agent: Option<String>,
    payload: Value,
}

fn to_json(r: &Row) -> Value {
    json!({
        "id": r.id, "occurred_at": r.occurred_at.to_rfc3339(), "actor_type": r.actor_type, "actor_id": r.actor_id,
        "actor_label": r.actor_label, "action": r.action, "target_type": r.target_type, "target_id": r.target_id,
        "blog_id": r.blog_id, "ip": r.ip, "user_agent": r.user_agent, "payload": r.payload,
    })
}

async fn archive_week(st: &AppState, start: Timestamp, end: Timestamp, label: &str) -> Result<usize, MaintenanceError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, occurred_at, actor_type::text AS actor_type, actor_id, actor_label, action, target_type, target_id,
                blog_id, ip, user_agent, payload
         FROM audit_log WHERE occurred_at >= $1 AND occurred_at < $2 ORDER BY occurred_at, id",
    )
    .bind(start)
    .bind(end)
    .fetch_all(&st.db)
    .await?;
    let (mut key, mut digest, mut size) = (None, None, 0_i64);
    if !rows.is_empty() {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        for r in &rows {
            let mut line = serde_json::to_vec(&to_json(r)).map_err(|e| MaintenanceError::Archive(e.to_string()))?;
            line.push(b'\n');
            enc.write_all(&line).map_err(|e| MaintenanceError::Archive(e.to_string()))?;
        }
        let blob = enc.finish().map_err(|e| MaintenanceError::Archive(e.to_string()))?;
        digest = Some(hex::encode(Sha256::digest(&blob)));
        size = blob.len() as i64;
        let (bucket, k) = (&st.config.storage.bucket_audit, archive_key(st, label));
        let storage = &st.services.storage;
        storage.ensure_bucket(bucket).await.map_err(|e| MaintenanceError::Storage(e.to_string()))?;
        storage
            .put(bucket, &k, Bytes::from(blob), "application/gzip")
            .await
            .map_err(|e| MaintenanceError::Storage(e.to_string()))?;
        key = Some(k);
    }
    sqlx::query(
        "INSERT INTO audit_archive_runs (period_start, period_end, week_label, object_key, storage_backend, row_count, byte_size, sha256)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT ON CONSTRAINT uq_audit_archive_week DO NOTHING",
    )
    .bind(start)
    .bind(end)
    .bind(label)
    .bind(key)
    .bind(st.services.storage.backend())
    .bind(rows.len() as i32)
    .bind(size)
    .bind(digest)
    .execute(&st.db)
    .await?;
    Ok(rows.len())
}

/// Archives the completed weeks not yet archived, from the watermark onwards.
pub async fn archive(st: &AppState, now: Timestamp) -> Result<Vec<String>, MaintenanceError> {
    let watermark: Option<Timestamp> =
        sqlx::query_scalar("SELECT max(period_end) FROM audit_archive_runs").fetch_one(&st.db).await?;
    let mut week_start = match watermark {
        Some(w) => w,
        None => {
            let earliest: Option<Timestamp> =
                sqlx::query_scalar("SELECT min(occurred_at) FROM audit_log").fetch_one(&st.db).await?;
            match earliest {
                Some(e) => iso_week_bounds(e).0,
                None => return Ok(Vec::new()),
            }
        }
    };
    let current = iso_week_bounds(now).0;
    let mut done = Vec::new();
    while week_start < current && done.len() < MAX_WEEKS_PER_RUN {
        let (start, end, label) = iso_week_bounds(week_start);
        let n = archive_week(st, start, end, &label).await?;
        tracing::info!(week = %label, rows = n, "settimana di audit archiviata");
        done.push(label);
        week_start = end;
    }
    Ok(done)
}

/// Deletes the events beyond the retention, in batches, never newer than the last archived week.
pub async fn prune(st: &AppState, now: Timestamp, archive_enabled: bool) -> Result<u64, MaintenanceError> {
    let days = retention(st).await?.hot_days;
    if days < MIN_RETENTION_DAYS {
        tracing::warn!(days, "audit_retention_days sotto una settimana: cancellazione saltata");
        return Ok(0);
    }
    let mut floor = now - Duration::days(i64::from(days));
    if archive_enabled {
        let watermark: Option<Timestamp> =
            sqlx::query_scalar("SELECT max(period_end) FROM audit_archive_runs").fetch_one(&st.db).await?;
        let Some(w) = watermark else {
            tracing::warn!("archiviazione attiva ma nessuna settimana archiviata: cancellazione saltata");
            return Ok(0);
        };
        floor = floor.min(w);
    }
    let mut total = 0;
    loop {
        let n = sqlx::query(
            "DELETE FROM audit_log WHERE id IN (SELECT id FROM audit_log WHERE occurred_at < $1 ORDER BY occurred_at LIMIT $2)",
        )
        .bind(floor)
        .bind(PRUNE_BATCH)
        .execute(&st.db)
        .await?
        .rows_affected();
        total += n;
        if (n as i64) < PRUNE_BATCH {
            return Ok(total);
        }
    }
}

async fn retention(st: &AppState) -> Result<noct_platform::AuditRetention, MaintenanceError> {
    let p = noct_platform::get(&st.db).await.map_err(|e| MaintenanceError::Platform(e.detail))?;
    Ok(noct_platform::audit_retention(st, &p))
}

/// Deletes from storage the weekly archives whose week ended more than `archive_days` ago. The
/// row in `audit_archive_runs` stays, with `purged_at`: it keeps the watermark and the proof of
/// the deletion, and holds no personal data. Returns the labels of the weeks deleted.
pub async fn expire_archives(st: &AppState, now: Timestamp) -> Result<Vec<String>, MaintenanceError> {
    let days = retention(st).await?.archive_days;
    let due: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT id, week_label, object_key FROM audit_archive_runs
         WHERE purged_at IS NULL AND period_end <= $1 ORDER BY period_end",
    )
    .bind(now - Duration::days(i64::from(days)))
    .fetch_all(&st.db)
    .await?;
    let mut done = Vec::new();
    for (id, label, key) in due {
        if let Some(key) = key {
            st.services
                .storage
                .delete(&st.config.storage.bucket_audit, &key)
                .await
                .map_err(|e| MaintenanceError::Storage(e.to_string()))?;
        }
        sqlx::query("UPDATE audit_archive_runs SET purged_at = now() WHERE id = $1").bind(id).execute(&st.db).await?;
        tracing::info!(week = %label, "archivio di audit scaduto e cancellato");
        done.push(label);
    }
    Ok(done)
}

pub async fn run_once(st: &AppState, archive_enabled: bool) -> Result<Report, MaintenanceError> {
    let now = Timestamp::now();
    let archived_weeks = if archive_enabled { archive(st, now).await? } else { Vec::new() };
    let deleted_rows = prune(st, now, archive_enabled).await?;
    // also with archiving off: archives written earlier still expire
    let expired_archives = expire_archives(st, now).await?;
    Ok(Report { archived_weeks, deleted_rows, expired_archives })
}

/// Restores to the database the events of an archived week (`2026w36`). The ids already present are not
/// toccano: ritorna quanti ne ha reinseriti.
pub async fn restore_week(st: &AppState, label: &str) -> Result<usize, MaintenanceError> {
    if label.len() > 10 || !label.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(MaintenanceError::Archive(format!("etichetta non valida: `{label}`")));
    }
    let purged: Option<Timestamp> =
        sqlx::query_scalar("SELECT purged_at FROM audit_archive_runs WHERE week_label = $1 AND purged_at IS NOT NULL")
            .bind(label)
            .fetch_optional(&st.db)
            .await?;
    if let Some(at) = purged {
        return Err(MaintenanceError::Archive(format!(
            "l'archivio `{label}` è scaduto ed è stato cancellato il {}",
            at.to_rfc3339()
        )));
    }
    let object = st
        .services
        .storage
        .get(&st.config.storage.bucket_audit, &archive_key(st, label))
        .await
        .map_err(|e| MaintenanceError::Storage(e.to_string()))?
        .ok_or_else(|| MaintenanceError::Archive(format!("nessun archivio per `{label}`")))?;
    let mut text = String::new();
    GzDecoder::new(&object.data[..]).read_to_string(&mut text).map_err(|e| MaintenanceError::Archive(e.to_string()))?;
    let mut tx = st.db.begin().await?;
    let mut inserted = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).map_err(|e| MaintenanceError::Archive(e.to_string()))?;
        let text_of = |k: &str| v[k].as_str().map(str::to_string);
        let uuid_of = |k: &str| v[k].as_str().and_then(|s| Uuid::parse_str(s).ok());
        let at = text_of("occurred_at")
            .and_then(|s| s.parse::<Timestamp>().ok())
            .ok_or_else(|| MaintenanceError::Archive("riga senza `occurred_at`".into()))?;
        inserted += sqlx::query(
            "INSERT INTO audit_log (id, occurred_at, actor_type, actor_id, actor_label, action, target_type, target_id, blog_id, ip, user_agent, payload)
             VALUES ($1, $2, $3::audit_actor_type, $4, $5, $6, $7, $8, $9, $10, $11, $12) ON CONFLICT (id) DO NOTHING",
        )
        .bind(uuid_of("id").ok_or_else(|| MaintenanceError::Archive("riga senza `id`".into()))?)
        .bind(at)
        .bind(text_of("actor_type").unwrap_or_default())
        .bind(uuid_of("actor_id"))
        .bind(text_of("actor_label"))
        .bind(text_of("action").unwrap_or_default())
        .bind(text_of("target_type"))
        .bind(uuid_of("target_id"))
        .bind(uuid_of("blog_id"))
        .bind(text_of("ip"))
        .bind(text_of("user_agent"))
        .bind(v["payload"].clone())
        .execute(&mut *tx)
        .await?
        .rows_affected() as usize;
    }
    tx.commit().await?;
    Ok(inserted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::{Date, Month};

    pub(super) fn utc(y: i32, m: u32, d: u32, h: u32, mi: u32, s: u32) -> Timestamp {
        let month = Month::try_from(m as u8).unwrap();
        Timestamp::from(
            Date::from_calendar_date(y, month, d as u8)
                .unwrap()
                .with_hms(h as u8, mi as u8, s as u8)
                .unwrap()
                .assume_utc(),
        )
    }

    #[test]
    fn iso_weeks_start_on_monday_and_follow_the_iso_year() {
        let at = |y, m, d, h| utc(y, m, d, h, 30, 0);
        // Wednesday 2026-09-02 → week 36 starting Monday 2026-08-31
        let (s, e, l) = iso_week_bounds(at(2026, 9, 2, 14));
        assert_eq!(
            (s, e, l.as_str()),
            (at(2026, 8, 31, 0) - Duration::minutes(30), at(2026, 9, 7, 0) - Duration::minutes(30), "2026w36")
        );
        // Sunday evening and Monday morning are in different weeks
        assert_eq!(iso_week_bounds(at(2026, 9, 6, 23)).2, "2026w36");
        assert_eq!(iso_week_bounds(at(2026, 9, 7, 0)).2, "2026w37");
        // The ISO year does not match the calendar year: 1 January 2027 is a Friday of week 53 of 2026
        assert_eq!(iso_week_bounds(at(2027, 1, 1, 12)).2, "2026w53");
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::tests::utc;
    use super::*;

    fn bounds(y: i32, m: u32, d: u32, h: u32, mi: u32, s: u32) -> (String, String, String) {
        let (a, b, l) = iso_week_bounds(utc(y, m, d, h, mi, s));
        (a.to_rfc3339(), b.to_rfc3339(), l)
    }

    #[test]
    fn weekly_archive_boundaries() {
        // Sunday 23:59:59Z belongs to the week that started on the previous Monday
        let (s, e, l) = bounds(2026, 9, 6, 23, 59, 59);
        assert_eq!(
            (s.as_str(), e.as_str(), l.as_str()),
            ("2026-08-31T00:00:00+00:00", "2026-09-07T00:00:00+00:00", "2026w36")
        );
        // Monday 00:00:00Z opens the next week
        let (s, e, l) = bounds(2026, 9, 7, 0, 0, 0);
        assert_eq!(
            (s.as_str(), e.as_str(), l.as_str()),
            ("2026-09-07T00:00:00+00:00", "2026-09-14T00:00:00+00:00", "2026w37")
        );
        // Year change: Thursday 2026-12-31 and Friday 2027-01-01 are both in 2026w53
        let (s, e, l) = bounds(2026, 12, 31, 12, 0, 0);
        assert_eq!(
            (s.as_str(), e.as_str(), l.as_str()),
            ("2026-12-28T00:00:00+00:00", "2027-01-04T00:00:00+00:00", "2026w53")
        );
        assert_eq!(bounds(2027, 1, 1, 0, 0, 0).2, "2026w53");
        assert_eq!(bounds(2027, 1, 4, 0, 0, 0).2, "2027w01");
        // Early January that belongs to the previous ISO year
        assert_eq!(bounds(2024, 12, 30, 0, 0, 0).2, "2025w01");
        // Leap day 2028-02-29 is a Tuesday
        let (s, e, l) = bounds(2028, 2, 29, 10, 0, 0);
        assert_eq!(
            (s.as_str(), e.as_str(), l.as_str()),
            ("2028-02-28T00:00:00+00:00", "2028-03-06T00:00:00+00:00", "2028w09")
        );
        // Week spanning the leap day end of Feb into March
        assert_eq!(bounds(2028, 3, 5, 23, 59, 59).0, "2028-02-28T00:00:00+00:00");
    }

    #[test]
    fn archive_line_timestamp_format() {
        let r = Row {
            id: Uuid::nil(),
            occurred_at: utc(2026, 3, 4, 5, 6, 7) + Duration::microseconds(123_456),
            actor_type: "user".into(),
            actor_id: None,
            actor_label: None,
            action: "x".into(),
            target_type: None,
            target_id: None,
            blog_id: None,
            ip: None,
            user_agent: None,
            payload: json!({}),
        };
        assert_eq!(to_json(&r)["occurred_at"], "2026-03-04T05:06:07.123456+00:00");
    }
}
