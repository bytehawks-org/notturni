//! Links, blocks and settings in the database.
//!
//! Every change of a link or of a block runs in a transaction opened with [`begin`], which takes one
//! database lock. Checks (block, limits, uniqueness) and writes are therefore atomic across replicas.

use crate::{
    links::{self, Direction, Event, Link, Mode, Outcome, State},
    peers::PeerKind,
};
use chrono::{DateTime, Utc};
use noct_audit::{AuditActor, Entry};
use noct_core::{ApiError, AppState, RequestMeta, RouteCtx};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

/// Days after which a pending request expires.
pub const PENDING_DAYS: i32 = 30;
/// Days during which a rejected instance cannot send a new request.
pub const COOLDOWN_DAYS: i32 = 30;

/// The kind of this instance, read at run time.
pub fn local_kind(st: &AppState) -> PeerKind {
    if st.is_solo() { PeerKind::Solo } else { PeerKind::Platform }
}

/// Opens a transaction that excludes every other change of links, blocks and notices.
pub async fn begin(db: &PgPool) -> Result<Transaction<'static, Postgres>, ApiError> {
    let mut tx = db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('noct.federation.links', 0))").execute(&mut *tx).await?;
    Ok(tx)
}

/// Who causes a change, for the audit log.
#[derive(Clone)]
pub struct By {
    pub actor: AuditActor,
    pub meta: RequestMeta,
}

impl By {
    pub fn system() -> Self {
        Self { actor: AuditActor::System, meta: RequestMeta::default() }
    }

    /// The authenticated user of an administration route.
    pub async fn admin(ctx: &RouteCtx) -> Result<Self, ApiError> {
        let user = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized("Not authenticated"))?.user_id;
        let mut conn = ctx.state.db.acquire().await?;
        let actor = noct_audit::user_actor(&mut conn, user).await.map_err(ApiError::internal)?;
        Ok(Self { actor, meta: ctx.meta.clone() })
    }

    /// A verified remote instance.
    pub fn peer(fqdn: &str, meta: &RequestMeta) -> Self {
        Self { actor: AuditActor::Anonymous { label: Some(fqdn.to_string()) }, meta: meta.clone() }
    }
}

/// Adds an audit row. Payloads never hold message texts or secrets.
pub async fn audit(
    conn: &mut PgConnection,
    by: &By,
    action: &str,
    target: Option<(&str, Uuid)>,
    payload: Value,
) -> Result<(), ApiError> {
    let entry = Entry { action, actor: by.actor.clone(), target, blog_id: None, meta: &by.meta, payload };
    noct_audit::record(conn, entry).await.map_err(ApiError::internal)
}

/// A row of `federation_links`.
#[derive(Debug, Clone, FromRow)]
pub struct LinkRow {
    pub id: Uuid,
    pub peer_fqdn: String,
    direction: String,
    requested_mode: String,
    mode: Option<String>,
    peer_kind: String,
    state: String,
    pub share_out: bool,
    pub share_in: bool,
    pub message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    pub delivered: bool,
}

fn corrupt() -> ApiError {
    ApiError::internal("unknown value in federation_links")
}

impl LinkRow {
    pub fn link(&self) -> Result<Link, ApiError> {
        Ok(Link {
            direction: Direction::parse(&self.direction).ok_or_else(corrupt)?,
            state: State::parse(&self.state).ok_or_else(corrupt)?,
            requested: Mode::parse(&self.requested_mode).ok_or_else(corrupt)?,
            mode: match &self.mode {
                Some(m) => Some(Mode::parse(m).ok_or_else(corrupt)?),
                None => None,
            },
        })
    }

    pub fn peer_kind(&self) -> Result<PeerKind, ApiError> {
        kind(&self.peer_kind).ok_or_else(corrupt)
    }
}

pub(crate) fn kind(value: &str) -> Option<PeerKind> {
    [PeerKind::Solo, PeerKind::Platform].into_iter().find(|k| k.as_str() == value)
}

const COLUMNS: &str = "id, peer_fqdn, direction::text AS direction, requested_mode::text AS requested_mode,
    mode::text AS mode, peer_kind::text AS peer_kind, state::text AS state, share_out, share_in, message,
    created_at, expires_at, decided_at, delivered";

pub async fn find(conn: &mut PgConnection, id: Uuid) -> Result<Option<LinkRow>, ApiError> {
    Ok(sqlx::query_as(&format!("SELECT {COLUMNS} FROM federation_links WHERE id = $1"))
        .bind(id)
        .fetch_optional(conn)
        .await?)
}

/// The link `id` only if its peer is `peer`: an id alone never gives access.
pub async fn find_of_peer(conn: &mut PgConnection, id: Uuid, peer: &str) -> Result<Option<LinkRow>, ApiError> {
    Ok(find(conn, id).await?.filter(|row| row.peer_fqdn == peer))
}

/// Newest first.
pub async fn all(conn: &mut PgConnection) -> Result<Vec<LinkRow>, ApiError> {
    Ok(sqlx::query_as(&format!("SELECT {COLUMNS} FROM federation_links ORDER BY created_at DESC, id"))
        .fetch_all(conn)
        .await?)
}

/// The pending or active link with `peer`, if any.
pub async fn open_of_peer(conn: &mut PgConnection, peer: &str) -> Result<Option<LinkRow>, ApiError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM federation_links
         WHERE peer_fqdn = $1 AND state IN ('pending_out', 'pending_in', 'active')"
    ))
    .bind(peer)
    .fetch_optional(conn)
    .await?)
}

/// A new pending link.
pub struct NewLink<'a> {
    pub id: Uuid,
    pub peer_fqdn: &'a str,
    pub direction: Direction,
    pub mode: Mode,
    pub peer_kind: PeerKind,
    pub message: Option<&'a str>,
}

pub async fn insert(conn: &mut PgConnection, by: &By, new: NewLink<'_>) -> Result<(), ApiError> {
    let state = match new.direction {
        Direction::Outbound => State::PendingOut,
        Direction::Inbound => State::PendingIn,
    };
    sqlx::query(
        "INSERT INTO federation_links (id, peer_fqdn, direction, requested_mode, peer_kind, state, message, expires_at)
         VALUES ($1, $2, $3::federation_link_direction, $4::federation_link_mode, $5::federation_peer_kind,
                 $6::federation_link_state, $7, now() + make_interval(days => $8))",
    )
    .bind(new.id)
    .bind(new.peer_fqdn)
    .bind(new.direction.as_str())
    .bind(new.mode.as_str())
    .bind(new.peer_kind.as_str())
    .bind(state.as_str())
    .bind(new.message)
    .bind(PENDING_DAYS)
    .execute(&mut *conn)
    .await?;
    let payload = json!({"peer": new.peer_fqdn, "direction": new.direction.as_str(), "mode": new.mode.as_str()});
    audit(conn, by, "federation.link_requested", Some(("federation_link", new.id)), payload).await
}

/// Marks the cached remote results of `peer` as stale (see [`cache_epoch`]).
pub async fn bump_cache_epoch(conn: &mut PgConnection, peer: &str) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO federation_peers (fqdn, cache_epoch) VALUES ($1, 1)
         ON CONFLICT (fqdn) DO UPDATE SET cache_epoch = federation_peers.cache_epoch + 1, updated_at = now()",
    )
    .bind(peer)
    .execute(conn)
    .await?;
    Ok(())
}

/// Part of the key of every cached result of `peer`. It changes in the same transaction as a revoke
/// or a block, so a cached result of before is never found again. Read it before the cache.
pub async fn cache_epoch(db: &PgPool, peer: &str) -> Result<i64, sqlx::Error> {
    Ok(sqlx::query_scalar("SELECT cache_epoch FROM federation_peers WHERE fqdn = $1")
        .bind(peer)
        .fetch_optional(db)
        .await?
        .unwrap_or(0))
}

/// Applies `event` to `row` and writes the result with its audit row. `Ok(false)`: nothing changed.
///
/// `row` must have been read in the same transaction, opened with [`begin`]. Limits, blocks and
/// kinds are checks of the caller.
pub async fn apply(conn: &mut PgConnection, by: &By, row: &LinkRow, event: Event) -> Result<bool, ApiError> {
    let link = row.link()?;
    let outcome = links::transition(link, event)
        .map_err(|_| ApiError::conflict("Transition not allowed.").with_code("link_state"))?;
    let Outcome::Changed { state, mode, shares } = outcome else { return Ok(false) };
    // only a rejection decided here starts a cooldown: it limits requests that this instance receives
    let cooldown = event == Event::LocalReject;
    // an active link that ends here leaves a notice for the peer, unless the peer ended it or is blocked
    let local_end = matches!(event, Event::LocalRevoke | Event::Refuse);
    sqlx::query(
        "UPDATE federation_links SET state = $2::federation_link_state, mode = $3::federation_link_mode,
                share_out = $4, share_in = $5, decided_at = now(), updated_at = now(), notice_due = $6,
                notice_attempts = 0,
                cooldown_until = CASE WHEN $7 THEN now() + make_interval(days => $8) ELSE cooldown_until END
         WHERE id = $1",
    )
    .bind(row.id)
    .bind(state.as_str())
    .bind(mode.map(Mode::as_str))
    .bind(shares.share_out)
    .bind(shares.share_in)
    .bind(local_end)
    .bind(cooldown)
    .bind(COOLDOWN_DAYS)
    .execute(&mut *conn)
    .await?;
    if matches!(state, State::Revoked) || event == Event::Block {
        bump_cache_epoch(conn, &row.peer_fqdn).await?;
    }
    let action = match state {
        State::Active => "federation.link_accepted",
        State::Rejected => "federation.link_rejected",
        State::Cancelled => "federation.link_cancelled",
        State::Expired => "federation.link_expired",
        _ => "federation.link_revoked",
    };
    let payload = json!({
        "peer": row.peer_fqdn, "direction": link.direction.as_str(), "from": link.state.as_str(),
        "mode": mode.map(Mode::as_str), "share_out": shares.share_out, "share_in": shares.share_in,
    });
    audit(conn, by, action, Some(("federation_link", row.id)), payload).await?;
    Ok(true)
}

/// Expires the pending requests that are too old.
pub async fn expire_pending(conn: &mut PgConnection) -> Result<(), ApiError> {
    let due: Vec<LinkRow> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM federation_links
         WHERE state IN ('pending_out', 'pending_in') AND expires_at <= now()"
    ))
    .fetch_all(&mut *conn)
    .await?;
    for row in due {
        apply(conn, &By::system(), &row, Event::Expire).await?;
    }
    Ok(())
}

/// `true` if one more link with a peer of kind `peer` stays within the limits. The link `except` is
/// not counted. Active links count; own pending requests count too if `with_pending`.
pub async fn within_limits(
    st: &AppState,
    conn: &mut PgConnection,
    peer: PeerKind,
    except: Uuid,
    with_pending: bool,
) -> Result<bool, ApiError> {
    let (total, same_kind): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE peer_kind = $1::federation_peer_kind) FROM federation_links
         WHERE id <> $2 AND (state = 'active' OR ($3 AND state = 'pending_out'))",
    )
    .bind(peer.as_str())
    .bind(except)
    .bind(with_pending)
    .fetch_one(conn)
    .await?;
    let limits = st.config.federation_limits;
    let below = |count: i64, max: u32| count < i64::from(max);
    Ok(match local_kind(st) {
        PeerKind::Solo => below(total, limits.max_joins),
        PeerKind::Platform => {
            let per_kind = match peer {
                PeerKind::Platform => limits.max_platform_links,
                PeerKind::Solo => limits.max_solo_links,
            };
            below(total, limits.max_links) && below(same_kind, per_kind)
        }
    })
}

/// The block flag, read inside the transaction of a change.
pub async fn blocked(conn: &mut PgConnection, fqdn: &str) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar("SELECT blocked FROM federation_peers WHERE fqdn = $1")
        .bind(fqdn)
        .fetch_optional(conn)
        .await?
        .unwrap_or(false))
}

/// The kind that the last verification of `fqdn` found.
pub async fn verified_kind(conn: &mut PgConnection, fqdn: &str) -> Result<Option<PeerKind>, ApiError> {
    let value: Option<Option<String>> = sqlx::query_scalar("SELECT kind::text FROM federation_peers WHERE fqdn = $1")
        .bind(fqdn)
        .fetch_optional(conn)
        .await?;
    Ok(value.flatten().as_deref().and_then(kind))
}

/// An active link that may be used now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveLink {
    pub id: Uuid,
    pub peer_fqdn: String,
    pub peer_kind: PeerKind,
    pub mode: Mode,
    /// Answer the searches of this peer.
    pub share_out: bool,
    /// Query this peer.
    pub share_in: bool,
}

/// The only source of truth for search in both directions: active links whose peer is not blocked
/// and whose combination is allowed with the current kinds of both instances. A platform that became
/// `solo` therefore loses every link in which it would query the peer.
pub async fn effective_links(st: &AppState) -> Result<Vec<EffectiveLink>, ApiError> {
    effective(st, &mut *st.db.acquire().await?).await
}

pub(crate) async fn effective(st: &AppState, conn: &mut PgConnection) -> Result<Vec<EffectiveLink>, ApiError> {
    let rows: Vec<LinkRow> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM federation_links l WHERE state = 'active'
           AND NOT EXISTS (SELECT 1 FROM federation_peers p WHERE p.fqdn = l.peer_fqdn AND p.blocked)
         ORDER BY peer_fqdn"
    ))
    .fetch_all(&mut *conn)
    .await?;
    let local = local_kind(st);
    let mut out = Vec::new();
    for row in rows {
        let link = row.link()?;
        let Some(mode) = link.mode else { continue };
        // the peer must be allowed both as it was and as it is now
        let accepted = row.peer_kind()?;
        let current = verified_kind(conn, &row.peer_fqdn).await?.unwrap_or(accepted);
        if [accepted, current].into_iter().all(|k| links::link_allowed(link.direction, local, k, mode)) {
            out.push(EffectiveLink {
                id: row.id,
                peer_fqdn: row.peer_fqdn,
                peer_kind: current,
                mode,
                share_out: row.share_out,
                share_in: row.share_in,
            });
        }
    }
    Ok(out)
}

/// The setting `accept_solo_joins`.
pub async fn accept_solo_joins(conn: &mut PgConnection) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar("SELECT accept_solo_joins FROM federation_settings WHERE id = 1")
        .fetch_optional(conn)
        .await?
        .unwrap_or(false))
}

/// `true` if requests of solo instances are accepted: the setting, and never on a solo instance.
pub async fn solo_joins_open(st: &AppState) -> Result<bool, ApiError> {
    Ok(!st.is_solo() && accept_solo_joins(&mut *st.db.acquire().await?).await?)
}

/// Saves the setting and returns the previous value. A solo instance cannot switch it on.
pub async fn save_accept_solo_joins(st: &AppState, conn: &mut PgConnection, new: bool) -> Result<bool, ApiError> {
    if new && st.is_solo() {
        return Err(ApiError::conflict("A solo instance accepts no links.").with_code("kind_not_allowed"));
    }
    let old = accept_solo_joins(conn).await?;
    sqlx::query(
        "INSERT INTO federation_settings (id, accept_solo_joins) VALUES (1, $1)
         ON CONFLICT (id) DO UPDATE SET accept_solo_joins = EXCLUDED.accept_solo_joins, updated_at = now()",
    )
    .bind(new)
    .execute(conn)
    .await?;
    Ok(old)
}
