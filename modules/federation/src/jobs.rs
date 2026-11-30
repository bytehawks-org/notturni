//! The periodic job (`[jobs.reconcile]` in module.toml).

use crate::{
    keys,
    links::{self, Direction, Event, State},
    remote::{self, Answer, MAX_NOTICE_ATTEMPTS},
    store::{self, By},
};
use noct_core::{
    ApiError, AppState,
    bus::{HandlerError, Message},
};
use std::time::Duration;
use tokio::task::JoinHandle;
use uuid::Uuid;

/// Shortest time between two status requests that searches cause for one link.
const CONFIRM_INTERVAL: Duration = Duration::from_secs(30);

pub async fn reconcile(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    run(&st).await.map_err(|e| HandlerError::Retry(e.detail))
}

pub async fn keys_maintenance(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    keys::erase_expired(&st).await.map(|_| ()).map_err(|e| HandlerError::Retry(e.detail))
}

pub async fn directory_sync(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    crate::directory_client::sync(&st, false).await.map_err(|e| HandlerError::Retry(e.detail))
}

/// One reconciliation: activation of a published pending key, expiry, decisions on own requests, remote revocations and pending notices.
/// Idempotent and safe between replicas.
pub async fn run(st: &AppState) -> Result<(), ApiError> {
    // a key that cannot be activated yet must not stop the links
    if let Err(error) = keys::activate_if_published(st).await {
        tracing::warn!(error = %error.detail, "federation pending key not activated");
    }
    let mut tx = store::begin(&st.db).await?;
    store::expire_pending(&mut tx).await?;
    tx.commit().await?;

    // own requests, and active links in both directions
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM federation_links l WHERE state IN ('pending_out', 'active')
           AND NOT EXISTS (SELECT 1 FROM federation_peers p WHERE p.fqdn = l.peer_fqdn AND p.blocked)
         ORDER BY updated_at, id",
    )
    .fetch_all(&st.db)
    .await?;
    for id in ids {
        // one broken link must not stop the others
        if let Err(error) = one(st, id).await {
            tracing::warn!(link = %id, error = %error.detail, "federation link not reconciled");
        }
    }

    let notices: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, peer_fqdn FROM federation_links l WHERE notice_due AND notice_attempts < $1
           AND NOT EXISTS (SELECT 1 FROM federation_peers p WHERE p.fqdn = l.peer_fqdn AND p.blocked)",
    )
    .bind(MAX_NOTICE_ATTEMPTS)
    .fetch_all(&st.db)
    .await?;
    for (id, peer) in notices {
        remote::notify_revoke(st, &peer, id).await;
    }
    Ok(())
}

async fn one(st: &AppState, id: Uuid) -> Result<(), ApiError> {
    let Some(row) = store::find(&mut *st.db.acquire().await?, id).await? else { return Ok(()) };
    let link = row.link()?;
    let answer = match (link.state, row.delivered) {
        // the peer may never have received the request: send it again (idempotent by id)
        (State::PendingOut, false) => match remote::request_link(st, &row).await {
            Answer::Status { state: State::PendingIn, .. } => return mark_delivered(st, id).await,
            Answer::Status { .. } => {
                mark_delivered(st, id).await?;
                return Ok(());
            }
            // a request that was never confirmed cannot be inactive
            Answer::Inactive => return Ok(()),
            other => other,
        },
        (State::PendingOut | State::Active, _) => remote::link_status(st, &row.peer_fqdn, id).await,
        _ => return Ok(()),
    };
    decide(st, id, answer).await
}

/// Asks the peer for the state of one link now, because a search showed that the two sides may
/// disagree. The search itself proves nothing: only the answer of the peer changes the link, as in
/// [`run`]. At most one request for each link in [`CONFIRM_INTERVAL`], across replicas with a shared
/// cache. The task continues if the caller stops waiting.
pub(crate) fn confirm_in_background(st: AppState, id: Uuid) -> JoinHandle<()> {
    tokio::spawn(async move {
        // never unlocked: the lock is the rate bound; without a cache nothing is asked
        match st.services.cache.try_lock(&format!("fed:confirm:{id}"), CONFIRM_INTERVAL).await {
            Ok(Some(_)) => {}
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(link = %id, %error, "federation link check not bounded, skipped");
                return;
            }
        }
        if let Err(error) = confirm(&st, id).await {
            tracing::warn!(link = %id, error = %error.detail, "federation link not checked");
        }
    })
}

async fn confirm(st: &AppState, id: Uuid) -> Result<(), ApiError> {
    let Some(row) = store::find(&mut *st.db.acquire().await?, id).await? else { return Ok(()) };
    let state = row.link()?.state;
    if !matches!(state, State::PendingOut | State::Active) {
        return Ok(());
    }
    let answer = remote::link_status(st, &row.peer_fqdn, id).await;
    // a request that was never confirmed cannot be inactive: the job sends it again
    if state == State::PendingOut && !row.delivered && answer == Answer::Inactive {
        return Ok(());
    }
    decide(st, id, answer).await
}

async fn mark_delivered(st: &AppState, id: Uuid) -> Result<(), ApiError> {
    sqlx::query("UPDATE federation_links SET delivered = true, updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(&st.db)
        .await?;
    Ok(())
}

/// Applies the answer of the peer to the link as it is now.
pub(crate) async fn decide(st: &AppState, id: Uuid, answer: Answer) -> Result<(), ApiError> {
    let mut tx = store::begin(&st.db).await?;
    store::expire_pending(&mut tx).await?;
    // read again under the lock: an administrator may have acted while the request was running
    let Some(row) = store::find(&mut tx, id).await? else { return Ok(()) };
    let link = row.link()?;
    let pending_out = link.state == State::PendingOut;
    if !link.state.is_open() || store::blocked(&mut tx, &row.peer_fqdn).await? {
        tx.commit().await?;
        return Ok(());
    }
    let event = match answer {
        Answer::Inactive => Some(Event::RemoteRevoke),
        Answer::Refused(_) if pending_out && !row.delivered => Some(Event::RemoteReject),
        Answer::Status { state, mode } => match state {
            // only the receiver of a request decides it
            State::Active if pending_out && link.direction == Direction::Outbound => {
                match mode {
                    Some(mode) if links::transition(link, Event::RemoteAccept(mode)).is_ok() => {
                        let local = store::local_kind(st);
                        let current = store::verified_kind(&mut tx, &row.peer_fqdn).await?;
                        let kind = current.unwrap_or(row.peer_kind()?);
                        let fits = links::link_allowed(link.direction, local, kind, mode)
                            && store::within_limits(st, &mut tx, kind, id, false).await?;
                        Some(if fits { Event::RemoteAccept(mode) } else { Event::Refuse })
                    }
                    // wider than requested
                    _ => None,
                }
            }
            State::Rejected => Some(Event::RemoteReject),
            State::Cancelled | State::Revoked => Some(Event::RemoteRevoke),
            State::Expired => Some(Event::RemoteExpired),
            State::Active | State::PendingIn | State::PendingOut => None,
        },
        Answer::Refused(_) | Answer::Unknown => None,
    };
    let mut refused = false;
    if let Some(event) = event {
        refused = store::apply(&mut tx, &By::system(), &row, event).await? && event == Event::Refuse;
    }
    // a status answer proves that the peer has the request
    if matches!(answer, Answer::Status { .. }) {
        sqlx::query("UPDATE federation_links SET delivered = true WHERE id = $1").bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    if refused {
        remote::notify_revoke(st, &row.peer_fqdn, id).await;
    }
    Ok(())
}
