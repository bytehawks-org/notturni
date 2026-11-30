//! What this instance asks and tells its peers.
//!
//! Responses are not signed. Only a well formed answer about the same link, with an allowed
//! transition, changes a state; a network error or an unreadable answer changes nothing.

use crate::{
    client::{self, PeerRequest},
    links::{Mode, State},
    store::{self, LinkRow},
};
use axum::body::Bytes;
use noct_core::{AppState, http::outbound::Method};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use uuid::Uuid;

/// Longest wait for one request to a peer, including its verification.
const TIMEOUT: Duration = Duration::from_secs(20);
/// Deliveries of a revocation notice before giving up.
pub const MAX_NOTICE_ATTEMPTS: i32 = 5;
/// Refusal codes that end a request for good.
const FINAL_REFUSALS: [&str; 5] =
    ["kind_not_allowed", "solo_joins_closed", "link_conflict", "link_cooldown", "federation_forbidden"];

/// What a peer said about a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// A well formed status of the same link. `state` is `PendingIn` for "pending".
    Status { state: State, mode: Option<Mode> },
    /// `403 link_inactive`.
    Inactive,
    /// A final refusal with a known code.
    Refused(&'static str),
    /// Anything else: nothing can be concluded.
    Unknown,
}

#[derive(Deserialize)]
struct Status {
    id: Uuid,
    state: String,
    mode: Option<String>,
}

#[derive(Deserialize)]
struct Problem {
    code: String,
}

/// Reads the answer about the link `id`.
fn read(id: Uuid, success: u16, status: u16, body: &[u8]) -> Answer {
    if status == success {
        let Ok(answer) = serde_json::from_slice::<Status>(body) else { return Answer::Unknown };
        let state = match answer.state.as_str() {
            "pending" => State::PendingIn,
            "active" => State::Active,
            "rejected" => State::Rejected,
            "cancelled" => State::Cancelled,
            "expired" => State::Expired,
            "revoked" => State::Revoked,
            _ => return Answer::Unknown,
        };
        let mode = match answer.mode.as_deref().map(Mode::parse) {
            Some(None) => return Answer::Unknown,
            mode => mode.flatten(),
        };
        return match answer.id == id && (state != State::Active || mode.is_some()) {
            true => Answer::Status { state, mode },
            false => Answer::Unknown,
        };
    }
    if !matches!(status, 403 | 409) {
        return Answer::Unknown;
    }
    let Ok(problem) = serde_json::from_slice::<Problem>(body) else { return Answer::Unknown };
    if is_link_inactive(status, body) {
        return Answer::Inactive;
    }
    FINAL_REFUSALS.into_iter().find(|c| *c == problem.code).map_or(Answer::Unknown, Answer::Refused)
}

/// `true` for the answer `403 link_inactive`.
pub(crate) fn is_link_inactive(status: u16, body: &[u8]) -> bool {
    status == 403 && serde_json::from_slice::<Problem>(body).is_ok_and(|p| p.code == "link_inactive")
}

async fn send(st: &AppState, fqdn: &str, method: Method, path: &str, body: Bytes) -> Option<(u16, Bytes)> {
    let request = PeerRequest { method, path, query: None, body };
    match tokio::time::timeout(TIMEOUT, client::send(st, fqdn, request)).await {
        Ok(Ok(response)) => Some((response.status.as_u16(), response.body)),
        Ok(Err(error)) => {
            tracing::info!(peer = fqdn, %error, "federation request not delivered");
            None
        }
        Err(_) => {
            tracing::info!(peer = fqdn, "federation request timed out");
            None
        }
    }
}

/// Sends the request of the pending outbound link `row`.
pub async fn request_link(st: &AppState, row: &LinkRow) -> Answer {
    let Ok(link) = row.link() else { return Answer::Unknown };
    let body = json!({
        "link_id": row.id, "mode": link.requested.as_str(), "kind": store::local_kind(st).as_str(),
        "message": row.message,
    });
    match send(st, &row.peer_fqdn, Method::POST, "/api/v1/federation/links", body.to_string().into()).await {
        Some((status, body)) => read(row.id, 202, status, &body),
        None => Answer::Unknown,
    }
}

/// Asks the peer for the state of a link.
pub async fn link_status(st: &AppState, fqdn: &str, id: Uuid) -> Answer {
    match send(st, fqdn, Method::GET, &format!("/api/v1/federation/links/{id}"), Bytes::new()).await {
        Some((status, body)) => read(id, 200, status, &body),
        None => Answer::Unknown,
    }
}

/// Tells the peer that this instance ended the link, and records the outcome. Best effort.
pub async fn notify_revoke(st: &AppState, fqdn: &str, id: Uuid) {
    let path = format!("/api/v1/federation/links/{id}/revoke");
    let delivered = match send(st, fqdn, Method::POST, &path, Bytes::new()).await {
        Some((status, body)) => matches!(read(id, 200, status, &body), Answer::Status { .. } | Answer::Inactive),
        None => false,
    };
    let result = sqlx::query(
        "UPDATE federation_links SET notice_due = NOT $2, notice_attempts = notice_attempts + 1, updated_at = now()
         WHERE id = $1 AND notice_due",
    )
    .bind(id)
    .bind(delivered)
    .execute(&st.db)
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "federation revocation notice not recorded");
    }
}

/// Tells each of `recipients` that this instance blocked `blocked`. Best effort, one attempt.
pub async fn send_block_notices(st: &AppState, recipients: Vec<String>, blocked: &str) {
    let body = Bytes::from(json!({ "fqdn": blocked }).to_string());
    let mut tasks = tokio::task::JoinSet::new();
    for peer in recipients.into_iter().filter(|p| p != blocked) {
        let (st, body) = (st.clone(), body.clone());
        tasks.spawn(async move {
            let status = send(&st, &peer, Method::POST, "/api/v1/federation/notices/block", body).await;
            if status.as_ref().is_none_or(|(s, _)| *s != 202) {
                tracing::info!(peer, status = status.map(|(s, _)| s), "federation block notice not accepted");
            }
        });
    }
    while tasks.join_next().await.is_some() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_well_formed_answers_about_the_same_link_count() {
        let id = Uuid::from_u128(1);
        let ok = |state: &str, mode: &str| format!(r#"{{"id":"{id}","state":"{state}","mode":{mode},"x":1}}"#);
        let read200 = |body: &str| read(id, 200, 200, body.as_bytes());
        assert_eq!(read200(&ok("pending", "null")), Answer::Status { state: State::PendingIn, mode: None });
        assert_eq!(
            read200(&ok("active", "\"one_way\"")),
            Answer::Status { state: State::Active, mode: Some(Mode::OneWay) }
        );
        for body in [
            ok("active", "null"),
            ok("active", "\"all\""),
            ok("pending_out", "null"),
            ok("revoked", "null").replace(&id.to_string(), &Uuid::from_u128(2).to_string()),
            "{}".into(),
            "<html>".into(),
        ] {
            assert_eq!(read200(&body), Answer::Unknown, "{body}");
        }
        let code = |status, code: &str| read(id, 200, status, format!(r#"{{"code":"{code}"}}"#).as_bytes());
        assert_eq!(code(403, "link_inactive"), Answer::Inactive);
        assert_eq!(code(409, "link_cooldown"), Answer::Refused("link_cooldown"));
        for (status, name) in [(404, "link_inactive"), (409, "link_inactive"), (500, "link_conflict"), (403, "other")] {
            assert_eq!(code(status, name), Answer::Unknown, "{status} {name}");
        }
        assert_eq!(read(id, 200, 403, b"Forbidden"), Answer::Unknown);
        assert_eq!(read(id, 202, 200, ok("revoked", "null").as_bytes()), Answer::Unknown);
    }
}
