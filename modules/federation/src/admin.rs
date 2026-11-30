//! Administration routes (`super_admin`). Changes that open, widen or erase something ask for a
//! step-up; every change is audited.

use crate::{
    AdminFederationAccept, AdminFederationBlock, AdminFederationBlockIn, AdminFederationCompromiseIn,
    AdminFederationKey, AdminFederationLink, AdminFederationLinkIn, AdminFederationNotice, AdminFederationSettings,
    AdminFederationSettingsIn,
    handlers_impl::key_list,
    keys,
    links::{self, Direction, Event, Mode, State},
    peers::{self, PeerError, PeerKind},
    remote::{self, Answer},
    signed::clean_message,
    spaces,
    store::{self, By, LinkRow, NewLink},
};
use noct_core::{ApiError, RouteCtx, require_step_up};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

async fn by(ctx: &RouteCtx) -> Result<By, ApiError> {
    let user = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized("Not authenticated"))?.user_id;
    let actor = noct_audit::user_actor(&mut *ctx.state.db.acquire().await?, user).await.map_err(ApiError::internal)?;
    Ok(By { actor, meta: ctx.meta.clone() })
}

fn path_id(ctx: &RouteCtx, what: &str) -> Result<Uuid, ApiError> {
    ctx.path.get("id").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| ApiError::not_found(what.to_string()))
}

fn link_not_found() -> ApiError {
    ApiError::not_found("Collegamento non trovato.")
}

fn coded(status: u16, code: &'static str, detail: &str) -> ApiError {
    ApiError::new(status, detail).with_code(code)
}

fn peer_error(e: PeerError) -> ApiError {
    match e {
        PeerError::InvalidName | PeerError::LocalInstance => {
            coded(400, "peer_invalid", "Nome dell'istanza non valido.")
        }
        PeerError::Blocked => coded(409, "peer_blocked", "L'istanza è bloccata."),
        PeerError::Throttled => coded(429, "peer_throttled", "Troppe verifiche, riprova più tardi."),
        _ => coded(502, "peer_unverified", "Non è stato possibile verificare l'istanza."),
    }
}

fn limit_reached() -> ApiError {
    coded(409, "link_limit", "Limite dei collegamenti raggiunto.")
}

fn kind_not_allowed() -> ApiError {
    coded(403, "kind_not_allowed", "Questo tipo di collegamento non è consentito.")
}

fn mode(value: &str) -> Result<Mode, ApiError> {
    Mode::parse(value).ok_or_else(|| ApiError::bad_request("`mode` deve essere `one_way` o `two_way`."))
}

// ---- settings -------------------------------------------------------------------------------------------------------

async fn settings(ctx: &RouteCtx) -> Result<AdminFederationSettings, ApiError> {
    let st = &ctx.state;
    let limits = st.config.federation_limits;
    Ok(AdminFederationSettings {
        kind: store::local_kind(st).as_str().into(),
        accept_solo_joins: store::solo_joins_open(st).await?,
        limits: json!({
            "max_links": limits.max_links, "max_platform_links": limits.max_platform_links,
            "max_solo_links": limits.max_solo_links, "max_joins": limits.max_joins,
        }),
    })
}

pub async fn get_federation_settings(ctx: RouteCtx) -> Result<AdminFederationSettings, ApiError> {
    settings(&ctx).await
}

pub async fn update_federation_settings(
    ctx: RouteCtx,
    body: AdminFederationSettingsIn,
) -> Result<AdminFederationSettings, ApiError> {
    require_step_up(&ctx).await?;
    let by = by(&ctx).await?;
    let new = body.accept_solo_joins;
    let mut tx = store::begin(&ctx.state.db).await?;
    let old = store::save_accept_solo_joins(&ctx.state, &mut tx, new).await?;
    if old != new {
        let payload = json!({"changes": {"accept_solo_joins": {"from": old, "to": new}}});
        store::audit(&mut tx, &by, "federation.settings_updated", None, payload).await?;
    }
    tx.commit().await?;
    settings(&ctx).await
}

// ---- keys -----------------------------------------------------------------------------------------------------------

pub async fn rotate_federation_key(ctx: RouteCtx) -> Result<AdminFederationKey, ApiError> {
    require_step_up(&ctx).await?;
    let kid = keys::rotate(&ctx.state, &by(&ctx).await?).await?;
    let all = key_list(&ctx.state).await?;
    all.into_iter().find(|k| k.kid == kid).ok_or_else(|| ApiError::conflict("La rotazione è cambiata, riprova."))
}

pub async fn activate_federation_key(ctx: RouteCtx) -> Result<Vec<AdminFederationKey>, ApiError> {
    require_step_up(&ctx).await?;
    keys::activate(&ctx.state, &by(&ctx).await?).await?;
    key_list(&ctx.state).await
}

pub async fn compromise_federation_key(
    ctx: RouteCtx,
    body: AdminFederationCompromiseIn,
) -> Result<Vec<AdminFederationKey>, ApiError> {
    require_step_up(&ctx).await?;
    keys::compromise(&ctx.state, &by(&ctx).await?, &body.kid).await?;
    key_list(&ctx.state).await
}

// ---- links ----------------------------------------------------------------------------------------------------------

/// The rows as the administrator sees them.
async fn views(
    ctx: &RouteCtx,
    conn: &mut PgConnection,
    rows: Vec<LinkRow>,
) -> Result<Vec<AdminFederationLink>, ApiError> {
    let effective: Vec<Uuid> = store::effective(&ctx.state, conn).await?.into_iter().map(|l| l.id).collect();
    let peers: Vec<String> = rows.iter().map(|r| r.peer_fqdn.clone()).collect();
    let dnssec: Vec<(String, bool)> =
        sqlx::query_as("SELECT fqdn, dnssec FROM federation_peers WHERE fqdn = ANY($1) AND dnssec IS NOT NULL")
            .bind(peers)
            .fetch_all(conn)
            .await?;
    rows.into_iter()
        .map(|row| {
            let link = row.link()?;
            Ok(AdminFederationLink {
                effective: effective.contains(&row.id),
                dnssec: dnssec.iter().find(|(fqdn, _)| *fqdn == row.peer_fqdn).map(|(_, d)| *d),
                downgraded: link.direction == Direction::Outbound
                    && link.requested == Mode::TwoWay
                    && link.mode == Some(Mode::OneWay),
                direction: link.direction.as_str().into(),
                requested_mode: link.requested.as_str().into(),
                mode: link.mode.map(|m| m.as_str().into()),
                peer_kind: row.peer_kind()?.as_str().into(),
                state: link.state.as_str().into(),
                id: row.id,
                peer_fqdn: row.peer_fqdn,
                share_out: row.share_out,
                share_in: row.share_in,
                delivered: row.delivered,
                message: row.message,
                created_at: row.created_at,
                expires_at: row.expires_at,
                decided_at: row.decided_at,
            })
        })
        .collect()
}

async fn view(ctx: &RouteCtx, id: Uuid) -> Result<AdminFederationLink, ApiError> {
    let mut conn = ctx.state.db.acquire().await?;
    let row = store::find(&mut conn, id).await?.ok_or_else(link_not_found)?;
    views(ctx, &mut conn, vec![row]).await?.pop().ok_or_else(link_not_found)
}

pub async fn list_federation_links(ctx: RouteCtx) -> Result<Vec<AdminFederationLink>, ApiError> {
    let mut tx = store::begin(&ctx.state.db).await?;
    store::expire_pending(&mut tx).await?;
    let rows = store::all(&mut tx).await?;
    let out = views(&ctx, &mut tx, rows).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn create_federation_link(
    ctx: RouteCtx,
    body: AdminFederationLinkIn,
) -> Result<AdminFederationLink, ApiError> {
    require_step_up(&ctx).await?;
    let st = &ctx.state;
    let by = by(&ctx).await?;
    let mode = mode(&body.mode)?;
    let message = clean_message(body.message.as_deref())
        .map_err(|()| ApiError::bad_request("Il messaggio supera i 500 caratteri."))?;
    let fqdn = peers::remote_name(st, &body.fqdn).map_err(peer_error)?;
    let local = store::local_kind(st);
    // no remote instance can receive what a solo instance asks with two ways
    if !links::kinds_allowed(local, PeerKind::Platform, mode) {
        return Err(kind_not_allowed());
    }
    let peer = peers::resolve(st, &fqdn, None).await.map_err(peer_error)?;
    if !links::kinds_allowed(local, peer.kind, mode) {
        return Err(kind_not_allowed());
    }

    let id = Uuid::new_v4();
    let mut tx = store::begin(&st.db).await?;
    if store::blocked(&mut tx, &fqdn).await? {
        return Err(peer_error(PeerError::Blocked));
    }
    store::expire_pending(&mut tx).await?;
    if store::open_of_peer(&mut tx, &fqdn).await?.is_some() {
        return Err(coded(409, "link_exists", "Esiste già un collegamento aperto con questa istanza."));
    }
    if !store::within_limits(st, &mut tx, peer.kind, id, true).await? {
        return Err(limit_reached());
    }
    let new = NewLink {
        id,
        peer_fqdn: &fqdn,
        direction: Direction::Outbound,
        mode,
        peer_kind: peer.kind,
        message: message.as_deref(),
    };
    store::insert(&mut tx, &by, new).await?;
    let row = store::find(&mut tx, id).await?.ok_or_else(link_not_found)?;
    tx.commit().await?;

    // without a clear answer the request stays pending and the reconciliation sends it again
    match remote::request_link(st, &row).await {
        Answer::Status { .. } => {
            sqlx::query("UPDATE federation_links SET delivered = true WHERE id = $1").bind(id).execute(&st.db).await?;
        }
        Answer::Refused(code) => {
            let mut tx = store::begin(&st.db).await?;
            let removed = sqlx::query("DELETE FROM federation_links WHERE id = $1 AND state = 'pending_out'")
                .bind(id)
                .execute(&mut *tx)
                .await?
                .rows_affected();
            if removed == 1 {
                let payload = json!({"peer": fqdn, "reason": code});
                store::audit(&mut tx, &by, "federation.link_refused", Some(("federation_link", id)), payload).await?;
            }
            tx.commit().await?;
            return Err(coded(409, "peer_refused", &format!("L'istanza ha rifiutato la richiesta: {code}.")));
        }
        Answer::Inactive | Answer::Unknown => {}
    }
    // the peer did not refuse: a solo instance that joins shares its primary space by default
    if local == PeerKind::Solo
        && let Some(user) = ctx.actor.as_ref().map(|a| a.user_id)
        && let Err(error) = spaces::share_primary_on_join(st, &by, user).await
    {
        // the link exists already; without the default nothing is shared
        tracing::warn!(error = %error.detail, "primary space not shared at join");
    }
    view(&ctx, id).await
}

pub async fn accept_federation_link(
    ctx: RouteCtx,
    body: AdminFederationAccept,
) -> Result<AdminFederationLink, ApiError> {
    require_step_up(&ctx).await?;
    let st = &ctx.state;
    let by = by(&ctx).await?;
    let id = path_id(&ctx, "Collegamento non trovato.")?;
    let granted = mode(&body.mode)?;
    let mut tx = store::begin(&st.db).await?;
    store::expire_pending(&mut tx).await?;
    let row = store::find(&mut tx, id).await?.ok_or_else(link_not_found)?;
    let link = row.link()?;
    if link.state == State::PendingIn {
        if store::blocked(&mut tx, &row.peer_fqdn).await? {
            return Err(peer_error(PeerError::Blocked));
        }
        let accepted = row.peer_kind()?;
        let current = store::verified_kind(&mut tx, &row.peer_fqdn).await?.unwrap_or(accepted);
        let local = store::local_kind(st);
        if ![accepted, current].into_iter().all(|k| links::link_allowed(link.direction, local, k, granted)) {
            return Err(kind_not_allowed());
        }
        if current == PeerKind::Solo && !store::accept_solo_joins(&mut tx).await? {
            return Err(coded(409, "solo_joins_closed", "Le adesioni delle istanze solo sono disattivate."));
        }
        if !store::within_limits(st, &mut tx, current, id, true).await? {
            return Err(limit_reached());
        }
    }
    store::apply(&mut tx, &by, &row, Event::LocalAccept(granted)).await?;
    tx.commit().await?;
    view(&ctx, id).await
}

/// Applies a local event; the result says if the peer must be told.
async fn local_event(ctx: &RouteCtx, event: Event) -> Result<(Uuid, String, bool), ApiError> {
    let by = by(ctx).await?;
    let id = path_id(ctx, "Collegamento non trovato.")?;
    let mut tx = store::begin(&ctx.state.db).await?;
    store::expire_pending(&mut tx).await?;
    let row = store::find(&mut tx, id).await?.ok_or_else(link_not_found)?;
    let changed = store::apply(&mut tx, &by, &row, event).await?;
    tx.commit().await?;
    Ok((id, row.peer_fqdn, changed))
}

pub async fn reject_federation_link(ctx: RouteCtx) -> Result<AdminFederationLink, ApiError> {
    let (id, ..) = local_event(&ctx, Event::LocalReject).await?;
    view(&ctx, id).await
}

pub async fn revoke_federation_link(ctx: RouteCtx) -> Result<AdminFederationLink, ApiError> {
    let (id, peer, changed) = local_event(&ctx, Event::LocalRevoke).await?;
    if changed {
        remote::notify_revoke(&ctx.state, &peer, id).await;
    }
    view(&ctx, id).await
}

pub async fn delete_federation_link(ctx: RouteCtx) -> Result<(), ApiError> {
    require_step_up(&ctx).await?;
    let by = by(&ctx).await?;
    let id = path_id(&ctx, "Collegamento non trovato.")?;
    let mut tx = store::begin(&ctx.state.db).await?;
    let row = store::find(&mut tx, id).await?.ok_or_else(link_not_found)?;
    let link = row.link()?;
    if link.state.is_open() {
        let event = if link.state == State::PendingIn { Event::LocalReject } else { Event::LocalRevoke };
        store::apply(&mut tx, &by, &row, event).await?;
    }
    sqlx::query("DELETE FROM federation_links WHERE id = $1").bind(id).execute(&mut *tx).await?;
    let payload = json!({"peer": row.peer_fqdn, "direction": link.direction.as_str(), "state": link.state.as_str()});
    store::audit(&mut tx, &by, "federation.link_deleted", Some(("federation_link", id)), payload).await?;
    tx.commit().await?;
    // the row is gone: one attempt only; the peer learns it anyway from its next status request
    if link.state.is_open() {
        remote::notify_revoke(&ctx.state, &row.peer_fqdn, id).await;
    }
    Ok(())
}

// ---- blocks ---------------------------------------------------------------------------------------------------------

pub async fn list_federation_blocks(ctx: RouteCtx) -> Result<Vec<AdminFederationBlock>, ApiError> {
    Ok(sqlx::query_as("SELECT fqdn, blocked_at FROM federation_peers WHERE blocked ORDER BY fqdn")
        .fetch_all(&ctx.state.db)
        .await?)
}

/// Blocks `fqdn` and ends its open link, in the transaction `conn`. `false` if it was blocked already.
async fn block(conn: &mut PgConnection, by: &By, fqdn: &str) -> Result<bool, ApiError> {
    if store::blocked(conn, fqdn).await? {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO federation_peers (fqdn, blocked, blocked_at) VALUES ($1, true, now())
         ON CONFLICT (fqdn) DO UPDATE SET blocked = true, blocked_at = now(), updated_at = now()",
    )
    .bind(fqdn)
    .execute(&mut *conn)
    .await?;
    if let Some(row) = store::open_of_peer(conn, fqdn).await? {
        store::apply(conn, by, &row, Event::Block).await?;
    }
    // a blocked peer receives nothing, not even a pending revocation notice
    sqlx::query("UPDATE federation_links SET notice_due = false WHERE peer_fqdn = $1")
        .bind(fqdn)
        .execute(&mut *conn)
        .await?;
    store::bump_cache_epoch(conn, fqdn).await?;
    // open proposals about this instance are answered by the block
    sqlx::query(
        "UPDATE federation_block_notices SET state = 'confirmed', decided_at = now(), updated_at = now()
         WHERE blocked_fqdn = $1 AND state = 'proposed'",
    )
    .bind(fqdn)
    .execute(&mut *conn)
    .await?;
    store::audit(conn, by, "federation.peer_blocked", None, json!({"peer": fqdn})).await?;
    Ok(true)
}

pub async fn create_federation_block(
    ctx: RouteCtx,
    body: AdminFederationBlockIn,
) -> Result<AdminFederationBlock, ApiError> {
    require_step_up(&ctx).await?;
    let st = &ctx.state;
    let by = by(&ctx).await?;
    let fqdn = peers::remote_name(st, &body.fqdn).map_err(peer_error)?;
    let mut tx = store::begin(&st.db).await?;
    let new = block(&mut tx, &by, &fqdn).await?;
    // only the direct peers of this instance, read before anything else can change
    let recipients: Vec<String> = match new {
        true => store::effective(st, &mut tx).await?.into_iter().map(|l| l.peer_fqdn).collect(),
        false => Vec::new(),
    };
    let out: AdminFederationBlock = sqlx::query_as("SELECT fqdn, blocked_at FROM federation_peers WHERE fqdn = $1")
        .bind(&fqdn)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    remote::send_block_notices(st, recipients, &fqdn).await;
    Ok(out)
}

pub async fn delete_federation_block(ctx: RouteCtx) -> Result<(), ApiError> {
    require_step_up(&ctx).await?;
    let by = by(&ctx).await?;
    let missing = || ApiError::not_found("Blocco non trovato.");
    let fqdn = ctx.path.get("fqdn").ok_or_else(missing)?.to_ascii_lowercase();
    let mut tx = store::begin(&ctx.state.db).await?;
    let done = sqlx::query(
        "UPDATE federation_peers SET blocked = false, blocked_at = NULL, updated_at = now()
         WHERE fqdn = $1 AND blocked",
    )
    .bind(&fqdn)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if done == 0 {
        return Err(missing());
    }
    store::audit(&mut tx, &by, "federation.peer_unblocked", None, json!({"peer": fqdn})).await?;
    tx.commit().await?;
    Ok(())
}

// ---- block notices --------------------------------------------------------------------------------------------------

const NOTICE: &str = "SELECT id, sender_fqdn, blocked_fqdn, state::text AS state, created_at, decided_at
     FROM federation_block_notices";

pub async fn list_federation_notices(ctx: RouteCtx) -> Result<Vec<AdminFederationNotice>, ApiError> {
    Ok(sqlx::query_as(&format!("{NOTICE} ORDER BY state, created_at DESC, id")).fetch_all(&ctx.state.db).await?)
}

/// Confirms (`apply`) or dismisses a proposal. A repeated decision changes nothing.
async fn decide_notice(ctx: &RouteCtx, apply: bool) -> Result<AdminFederationNotice, ApiError> {
    let st = &ctx.state;
    let by = by(ctx).await?;
    let missing = || ApiError::not_found("Avviso non trovato.");
    let id = path_id(ctx, "Avviso non trovato.")?;
    let query = format!("{NOTICE} WHERE id = $1");
    let mut tx = store::begin(&st.db).await?;
    let notice: AdminFederationNotice =
        sqlx::query_as(&query).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let target = if apply { "confirmed" } else { "dismissed" };
    if notice.state == "proposed" {
        sqlx::query(
            "UPDATE federation_block_notices SET state = $2::federation_notice_state, decided_at = now(),
                    updated_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(target)
        .execute(&mut *tx)
        .await?;
        let action = if apply { "federation.block_notice_confirmed" } else { "federation.block_notice_dismissed" };
        let payload = json!({"peer": notice.sender_fqdn, "blocked": notice.blocked_fqdn});
        store::audit(&mut tx, &by, action, Some(("federation_block_notice", id)), payload).await?;
        if apply {
            // a confirmed notice is not passed on: no block travels further without a new decision
            let fqdn = peers::remote_name(st, &notice.blocked_fqdn).map_err(peer_error)?;
            block(&mut tx, &by, &fqdn).await?;
        }
    } else if notice.state != target {
        return Err(coded(409, "notice_decided", "L'avviso è già stato deciso."));
    }
    let out = sqlx::query_as(&query).bind(id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn confirm_federation_notice(ctx: RouteCtx) -> Result<AdminFederationNotice, ApiError> {
    require_step_up(&ctx).await?;
    decide_notice(&ctx, true).await
}

pub async fn dismiss_federation_notice(ctx: RouteCtx) -> Result<AdminFederationNotice, ApiError> {
    decide_notice(&ctx, false).await
}
