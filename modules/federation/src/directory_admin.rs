//! The public copy of the directory snapshot and the administrator view of the directory.
//! Both exist on platforms only.

use crate::{
    AdminFederationDirectory, FederationDirectorySnapshot, directory_client,
    directory_format::{Entry, Snapshot},
    directory_replica::{self, Replica},
    peers,
};
use chrono::{DateTime, Utc};
use noct_core::{ApiError, AppState, RouteCtx};
use serde_json::{Value, json};
use sqlx::PgConnection;

fn require_platform(ctx: &RouteCtx) -> Result<(), ApiError> {
    match ctx.state.is_solo() {
        false => Ok(()),
        true => Err(ApiError::not_found(noct_core::tr!("federation.not_found")).with_code("directory_inactive")),
    }
}

/// The latest snapshot published by this instance as authority: text, signature and key identifier.
/// The table belongs to the module `directory`: read it only when [`directory_client::is_authority`].
async fn own_latest(conn: &mut PgConnection) -> Result<Option<(String, String, String)>, ApiError> {
    Ok(sqlx::query_as("SELECT body, signature, kid FROM directory_snapshots ORDER BY seq DESC LIMIT 1")
        .fetch_optional(conn)
        .await?)
}

fn parse(st: &AppState, text: &str) -> Option<Snapshot> {
    Snapshot::parse(text, peers::allow_private(st)).ok()
}

pub async fn replica_snapshot(ctx: RouteCtx) -> Result<FederationDirectorySnapshot, ApiError> {
    require_platform(&ctx)?;
    let st = &ctx.state;
    let unavailable =
        || ApiError::new(503, noct_core::tr!("federation.snapshot_missing")).with_code("directory_unavailable");
    let mut conn = st.db.acquire().await?;
    let (snapshot, signature, kid) = if directory_client::is_authority(st) {
        own_latest(&mut conn).await?.ok_or_else(unavailable)?
    } else {
        if directory_client::authority(st) == Ok(None) {
            return Err(ApiError::not_found(noct_core::tr!("federation.not_found")).with_code("directory_disabled"));
        }
        let copy = directory_replica::stored(&mut conn).await?.ok_or_else(unavailable)?;
        (copy.body, copy.signature, copy.kid)
    };
    let parsed = parse(st, &snapshot).ok_or_else(unavailable)?;
    Ok(FederationDirectorySnapshot {
        stale: parsed.is_expired(Utc::now()),
        authority: parsed.authority,
        snapshot,
        signature,
        kid,
    })
}

fn replica_view(st: &AppState, copy: &Replica, now: DateTime<Utc>) -> Value {
    json!({
        "authority": copy.authority,
        "seq": copy.seq,
        "generated_at": copy.generated_at,
        "expires_at": copy.expires_at,
        "fetched_at": copy.fetched_at,
        "age_seconds": now.signed_duration_since(copy.generated_at).num_seconds().max(0),
        "stale": copy.expires_at <= now,
        "entries": parse(st, &copy.body).map_or(0, |s| s.entries.len()),
    })
}

type Time = Option<DateTime<Utc>>;

pub async fn admin_directory(ctx: RouteCtx) -> Result<AdminFederationDirectory, ApiError> {
    require_platform(&ctx)?;
    let st = &ctx.state;
    let mut conn = st.db.acquire().await?;
    let (target, url_error) = match directory_client::authority(st) {
        Ok(target) => (target.map(|a| a.fqdn), None),
        Err(code) => (None, Some(code)),
    };
    let register = directory_client::opted_in(st);
    let is_authority = directory_client::is_authority(st);

    let rows: Vec<(String, Time, Time, Option<String>)> = sqlx::query_as(
        "SELECT authority, registered_at, last_attempt_at, last_error
         FROM federation_directory_registrations ORDER BY authority",
    )
    .fetch_all(&mut *conn)
    .await?;
    let wanted = target.as_ref().filter(|_| register);
    let mut registration = json!({
        "status": if wanted.is_some() { "pending" } else { "disabled" },
        "authority": wanted, "registered_at": null, "last_attempt_at": null, "last_error": null,
    });
    let mut removals = Vec::new();
    for (authority, registered_at, last_attempt_at, last_error) in rows {
        if Some(&authority) == wanted {
            let status = match (&last_error, registered_at) {
                (Some(_), _) => "failed",
                (None, Some(_)) => "registered",
                (None, None) => "pending",
            };
            registration = json!({
                "status": status, "authority": authority, "registered_at": registered_at,
                "last_attempt_at": last_attempt_at, "last_error": last_error,
            });
        } else {
            removals.push(json!({
                "authority": authority, "last_attempt_at": last_attempt_at, "last_error": last_error,
            }));
        }
    }

    let copy = directory_replica::stored(&mut conn).await?;
    let sync: Option<(Time, Time, Option<String>)> = sqlx::query_as(
        "SELECT last_attempt_at, next_attempt_at, last_error FROM federation_directory_sync WHERE id = 1",
    )
    .fetch_optional(&mut *conn)
    .await?;
    let (source, text) = if is_authority {
        ("authority", own_latest(&mut conn).await?.map(|s| s.0))
    } else {
        ("replica", copy.as_ref().map(|c| c.body.clone()))
    };
    let listed = text.and_then(|t| parse(st, &t));
    let entries_source = listed.as_ref().map(|_| source.to_string());
    let blocked: Vec<String> =
        sqlx::query_scalar("SELECT fqdn FROM federation_peers WHERE blocked").fetch_all(&mut *conn).await?;
    let entries: Vec<Entry> =
        listed.map_or_else(Vec::new, |s| s.entries.into_iter().filter(|e| !blocked.contains(&e.fqdn)).collect());

    Ok(AdminFederationDirectory {
        config: json!({
            "url": st.module_config_str("federation", "directory_url").unwrap_or_default(),
            "url_error": url_error,
            "register": register,
            "description": directory_client::description(st),
            "languages": directory_client::languages(st),
            "authority_key": st.module_config_str("federation", "directory_authority_key"),
            "is_authority": is_authority,
        }),
        registration,
        pending_removals: Value::Array(removals),
        replica: copy.as_ref().map(|c| replica_view(st, c, Utc::now())),
        sync: sync.map(
            |(last, next, error)| json!({ "last_attempt_at": last, "next_attempt_at": next, "last_error": error }),
        ),
        entries_source,
        entries: serde_json::to_value(entries).map_err(ApiError::internal)?,
    })
}
