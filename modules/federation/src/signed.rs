//! Signed routes called by other instances.
//!
//! The first call of every handler is [`verify_peer`], which only authenticates. Each handler then
//! authorises: a link is visible to its peer alone, and an unknown id gets the same answer as the id
//! of another peer.

use crate::{
    FederationBlockNotice, FederationLinkRequest, FederationLinkStatus,
    inbound::verify_peer,
    links::{self, Direction, Event, Mode, State},
    peers::{self, clean_text},
    store::{self, By, LinkRow, NewLink},
};
use noct_core::{ApiError, RouteCtx};
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

/// Longest message of a link request, in characters.
pub const MAX_MESSAGE_CHARS: usize = 500;
/// Requests waiting for a local decision, all peers together.
pub const MAX_PENDING_IN: i64 = 50;
/// Requests that one instance can create in 24 hours.
pub const MAX_REQUESTS_PER_DAY: i64 = 10;
/// Block notices kept for one sender.
pub const MAX_NOTICES_PER_PEER: i64 = 100;
/// Block notices accepted from one sender in each hour.
pub const NOTICES_PER_HOUR: u32 = 10;

fn refused(status: u16, code: &'static str, detail: &str) -> ApiError {
    ApiError::new(status, detail).with_code(code)
}

/// The one answer for a link that does not exist for the caller.
fn inactive() -> ApiError {
    refused(403, "link_inactive", "No such link.")
}

fn invalid() -> ApiError {
    refused(400, "federation_invalid", "Invalid request.")
}

fn blocked() -> ApiError {
    refused(403, "federation_forbidden", "Request refused.")
}

/// The plain text of an optional message: at most [`MAX_MESSAGE_CHARS`], without control and
/// bidirectional characters. `Err` if too long.
pub(crate) fn clean_message(raw: Option<&str>) -> Result<Option<String>, ()> {
    let Some(raw) = raw else { return Ok(None) };
    if raw.chars().count() > MAX_MESSAGE_CHARS {
        return Err(());
    }
    Ok(Some(clean_text(raw)).filter(|m| !m.is_empty()))
}

fn status(row: &LinkRow) -> Result<FederationLinkStatus, ApiError> {
    let link = row.link()?;
    Ok(FederationLinkStatus { id: row.id, state: link.state.wire().into(), mode: link.mode.map(|m| m.as_str().into()) })
}

pub async fn receive_link_request(
    ctx: RouteCtx,
    body: FederationLinkRequest,
) -> Result<FederationLinkStatus, ApiError> {
    let peer = verify_peer(&ctx).await?;
    let st = &ctx.state;
    let text = |v: &Option<Value>| v.as_ref().and_then(Value::as_str).map(str::to_string);
    let id = text(&body.link_id).and_then(|v| Uuid::parse_str(&v).ok()).ok_or_else(invalid)?;
    let mode = text(&body.mode).as_deref().and_then(Mode::parse).ok_or_else(invalid)?;
    let declared = text(&body.kind).as_deref().and_then(store::kind).ok_or_else(invalid)?;
    let message = match &body.message {
        None | Some(Value::Null) => None,
        Some(Value::String(m)) => clean_message(Some(m)).map_err(|()| invalid())?,
        Some(_) => return Err(invalid()),
    };
    let local = store::local_kind(st);
    // the verified kind decides; the declared one must agree with it
    if declared != peer.kind || !links::kinds_allowed(peer.kind, local, mode) {
        return Err(refused(403, "kind_not_allowed", "This kind of link is not allowed."));
    }

    let by = By::peer(&peer.fqdn, &ctx.meta);
    let mut tx = store::begin(&st.db).await?;
    if store::blocked(&mut tx, &peer.fqdn).await? {
        return Err(blocked());
    }
    store::expire_pending(&mut tx).await?;
    let conflict = || refused(409, "link_conflict", "A link conflicts with this request.");
    if let Some(row) = store::find(&mut tx, id).await? {
        // a repeated request gets the current state; anything else gets the same refusal
        let link = row.link()?;
        let repeated = row.peer_fqdn == peer.fqdn && link.direction == Direction::Inbound && link.requested == mode;
        if !repeated {
            return Err(conflict());
        }
        tx.commit().await?;
        return status(&row);
    }
    if peer.kind == crate::peers::PeerKind::Solo && !store::accept_solo_joins(&mut tx).await? {
        return Err(refused(403, "solo_joins_closed", "This instance accepts no joins."));
    }
    if store::open_of_peer(&mut tx, &peer.fqdn).await?.is_some() {
        return Err(conflict());
    }
    let (cooling, recent, pending): (bool, i64, i64) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM federation_links WHERE peer_fqdn = $1 AND cooldown_until > now()),
                (SELECT count(*) FROM federation_links
                 WHERE peer_fqdn = $1 AND direction = 'inbound' AND created_at > now() - interval '1 day'),
                (SELECT count(*) FROM federation_links WHERE state = 'pending_in')",
    )
    .bind(&peer.fqdn)
    .fetch_one(&mut *tx)
    .await?;
    if cooling {
        return Err(refused(409, "link_cooldown", "A recent request was rejected. Retry later."));
    }
    if recent >= MAX_REQUESTS_PER_DAY || pending >= MAX_PENDING_IN {
        return Err(refused(429, "too_many_pending", "Too many requests. Retry later."));
    }
    let new = NewLink {
        id,
        peer_fqdn: &peer.fqdn,
        direction: Direction::Inbound,
        mode,
        peer_kind: peer.kind,
        message: message.as_deref(),
    };
    store::insert(&mut tx, &by, new).await?;
    tx.commit().await?;
    Ok(FederationLinkStatus { id, state: State::PendingIn.wire().into(), mode: None })
}

fn path_id(ctx: &RouteCtx) -> Result<Uuid, ApiError> {
    ctx.path.get("id").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(inactive)
}

pub async fn get_link_status(ctx: RouteCtx) -> Result<FederationLinkStatus, ApiError> {
    let peer = verify_peer(&ctx).await?;
    let id = path_id(&ctx)?;
    let mut tx = store::begin(&ctx.state.db).await?;
    store::expire_pending(&mut tx).await?;
    let row = store::find_of_peer(&mut tx, id, &peer.fqdn).await?;
    tx.commit().await?;
    status(&row.ok_or_else(inactive)?)
}

pub async fn receive_link_revoke(ctx: RouteCtx) -> Result<FederationLinkStatus, ApiError> {
    let peer = verify_peer(&ctx).await?;
    let id = path_id(&ctx)?;
    let mut tx = store::begin(&ctx.state.db).await?;
    let row = store::find_of_peer(&mut tx, id, &peer.fqdn).await?.ok_or_else(inactive)?;
    store::apply(&mut tx, &By::peer(&peer.fqdn, &ctx.meta), &row, Event::RemoteRevoke).await?;
    let row = store::find(&mut tx, id).await?.ok_or_else(inactive)?;
    tx.commit().await?;
    status(&row)
}

/// Stores the notice as a proposal. Nothing is applied and nothing is sent to anybody.
pub async fn receive_block_notice(ctx: RouteCtx, body: FederationBlockNotice) -> Result<(), ApiError> {
    let peer = verify_peer(&ctx).await?;
    let st = &ctx.state;
    st.limiter
        .check_closed(&format!("fed:notice:{}", peer.fqdn), NOTICES_PER_HOUR, Duration::from_secs(3600))
        .await
        .map_err(|_| refused(429, "federation_rate_limited", "Too many requests."))?;
    let mut tx = store::begin(&st.db).await?;
    if store::blocked(&mut tx, &peer.fqdn).await? {
        return Err(blocked());
    }
    if !store::effective(st, &mut tx).await?.iter().any(|l| l.peer_fqdn == peer.fqdn) {
        return Err(inactive());
    }
    let name = body.fqdn.as_ref().and_then(Value::as_str).ok_or_else(invalid)?;
    let name = match peers::remote_name(st, name) {
        Ok(name) => name,
        // a notice about this instance has nothing to propose
        Err(peers::PeerError::LocalInstance) => return Ok(()),
        Err(_) => return Err(invalid()),
    };
    if name == peer.fqdn || store::blocked(&mut tx, &name).await? {
        return Ok(());
    }
    let (known, count): (bool, i64) = sqlx::query_as(
        "SELECT coalesce(bool_or(blocked_fqdn = $2), false), count(*) FROM federation_block_notices
         WHERE sender_fqdn = $1",
    )
    .bind(&peer.fqdn)
    .bind(&name)
    .fetch_one(&mut *tx)
    .await?;
    if known {
        return Ok(());
    }
    if count >= MAX_NOTICES_PER_PEER {
        return Err(refused(429, "too_many_notices", "Too many notices."));
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO federation_block_notices (sender_fqdn, blocked_fqdn) VALUES ($1, $2) RETURNING id",
    )
    .bind(&peer.fqdn)
    .bind(&name)
    .fetch_one(&mut *tx)
    .await?;
    let payload = json!({"peer": peer.fqdn, "blocked": name});
    store::audit(
        &mut tx,
        &By::peer(&peer.fqdn, &ctx.meta),
        "federation.block_notice_received",
        Some(("federation_block_notice", id)),
        payload,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
