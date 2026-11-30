//! `custom` handlers. The signed ones authenticate the caller with [`verify_peer`]: the listed name
//! is always the verified signer, never a field of the body.

use crate::{
    AdminDirectoryTakeover, DirectoryRegistration, DirectoryRegistrationIn, DirectorySignedSnapshot, store, takeover,
};
use noct_core::{ApiError, RouteCtx, require_step_up};
use noct_federation::{
    directory_format as format,
    inbound::verify_peer,
    peers::{self, FreshBudget, PeerKind, clean_text},
    store::By,
};
use serde_json::Value;

/// In `solo` mode the routes do not exist for the caller.
fn require_active(ctx: &RouteCtx) -> Result<(), ApiError> {
    match crate::active(&ctx.state) {
        true => Ok(()),
        false => Err(ApiError::not_found("Not found.").with_code("directory_inactive")),
    }
}

fn invalid() -> ApiError {
    ApiError::new(400, "Invalid request.").with_code("federation_invalid")
}

fn kind_not_allowed() -> ApiError {
    ApiError::new(403, "Only platform instances are listed.").with_code("kind_not_allowed")
}

/// The description, without control and invisible characters.
fn description(value: Option<&Value>) -> Result<String, ApiError> {
    let raw = match value {
        None | Some(Value::Null) => return Ok(String::new()),
        Some(Value::String(s)) => s,
        Some(_) => return Err(invalid()),
    };
    let clean = clean_text(raw);
    if clean.chars().count() > format::MAX_DESCRIPTION_CHARS {
        return Err(invalid());
    }
    Ok(clean)
}

/// The language tags, without control characters and repetitions.
fn languages(value: Option<&Value>) -> Result<Vec<String>, ApiError> {
    let list = match value {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(list)) if list.len() <= format::MAX_LANGUAGES => list,
        Some(_) => return Err(invalid()),
    };
    let mut out: Vec<String> = Vec::new();
    for item in list {
        let tag = clean_text(item.as_str().ok_or_else(invalid)?);
        if !format::is_language(&tag) {
            return Err(invalid());
        }
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    Ok(out)
}

pub async fn register_instance(
    ctx: RouteCtx,
    body: DirectoryRegistrationIn,
) -> Result<DirectoryRegistration, ApiError> {
    require_active(&ctx)?;
    let peer = verify_peer(&ctx).await?;
    if peer.kind != PeerKind::Platform {
        return Err(kind_not_allowed());
    }
    let description = description(body.description.as_ref())?;
    let languages = languages(body.languages.as_ref())?;
    // not the cache: the entry shows what the instance publishes now
    let instance = peers::verify_fresh(&ctx.state, &peer.fqdn, FreshBudget::Registration).await?;
    let entry = store::entry_of(&instance, description, languages).map_err(|reason| match reason {
        store::Unlistable::Kind => kind_not_allowed(),
        store::Unlistable::Name => invalid(),
    })?;
    let max = ctx.config_int("max_per_domain").unwrap_or(0);
    store::register(&ctx.state, &By::peer(&peer.fqdn, &ctx.meta), &entry, max).await?;
    Ok(DirectoryRegistration { fqdn: entry.fqdn, status: "active".into() })
}

/// Idempotent: an instance without an entry gets the same answer.
pub async fn delist_instance(ctx: RouteCtx) -> Result<(), ApiError> {
    require_active(&ctx)?;
    let peer = verify_peer(&ctx).await?;
    store::delist(&ctx.state, &By::peer(&peer.fqdn, &ctx.meta), &peer.fqdn).await?;
    Ok(())
}

pub async fn directory_snapshot(ctx: RouteCtx) -> Result<DirectorySignedSnapshot, ApiError> {
    require_active(&ctx)?;
    let latest: Option<(String, String, String)> =
        sqlx::query_as("SELECT body, signature, kid FROM directory_snapshots ORDER BY seq DESC LIMIT 1")
            .fetch_optional(&ctx.state.db)
            .await?;
    let (snapshot, signature, kid) =
        latest.ok_or_else(|| ApiError::new(503, "No snapshot available yet.").with_code("directory_unavailable"))?;
    Ok(DirectorySignedSnapshot { snapshot, signature, kid })
}

/// Administration (`super_admin` and step-up): see [`takeover::run`].
pub async fn directory_takeover(ctx: RouteCtx) -> Result<AdminDirectoryTakeover, ApiError> {
    require_active(&ctx)?;
    require_step_up(&ctx).await?;
    let by = By::admin(&ctx).await?;
    let max = ctx.config_int("max_per_domain").unwrap_or(0);
    let report = takeover::run(&ctx.state, &by, max).await?;
    Ok(AdminDirectoryTakeover {
        seq: report.seq,
        previous_authority: report.previous_authority,
        previous_seq: report.previous_seq,
        imported: report.imported as i64,
        skipped_blocked: report.skipped_blocked as i64,
        skipped_domain_limit: report.skipped_domain_limit as i64,
        replica_age_seconds: report.replica_age_seconds,
        replica_expired: report.replica_expired,
    })
}
