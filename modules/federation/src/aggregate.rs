//! The public federated search: fan-out to the linked peers, circuit breaker and
//! transient cache. Remote results live only in the [`Cache`](noct_core::cache::Cache).
//!
//! Nothing about the user goes to a peer: only the search text, the page size and the offset. The
//! search text can be personal data: it is never logged, and cache keys hold only its SHA-256.

use crate::{
    client::{self, PeerRequest, SendError},
    hub::{self, PeerPage, Source},
    jobs,
    peers::{self, PeerError},
    remote,
    store::{self, EffectiveLink},
    wire::{MAX_QUERY_CHARS, RemotePost},
};
use axum::{
    body::Bytes,
    http::{HeaderValue, header},
    response::Response,
};
use noct_core::Timestamp;
use noct_core::{
    ApiError, AppState, RouteCtx,
    http::outbound::{Method, StatusCode, Url},
};
use noct_security::token::sha256_hex;
use serde::Serialize;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{
    sync::Semaphore,
    task::JoinSet,
    time::{Instant, timeout, timeout_at},
};
use uuid::Uuid;

const REQUEST_CONCURRENCY: usize = 16;
/// Requests to peers that the whole process runs at once.
static PROCESS_PERMITS: Semaphore = Semaphore::const_new(64);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
/// Longest time for one peer, verification included.
const PEER_TIMEOUT: Duration = Duration::from_secs(2);
/// Longest time of the whole fan-out.
const DEADLINE: Duration = Duration::from_millis(2500);
/// Searches sent to one peer in each minute. A peer accepts 60 signed requests per minute in fixed
/// windows: two of ours can fall into one of its windows, and other signed requests need room.
const PEER_BUDGET: u32 = 25;
/// Share of [`PEER_BUDGET`] that anonymous callers may use: the rest stays for signed-in users, so a few
/// anonymous IPs (20 searches a minute each) cannot exhaust a peer for everyone.
const ANONYMOUS_PEER_BUDGET: u32 = 15;
const BUDGET_WINDOW: Duration = Duration::from_secs(60);
const BREAKER_FAILURES: u64 = 3;
/// Window in which failures are counted, and time for which a peer is then skipped.
const BREAKER_TIME: Duration = Duration::from_secs(300);
/// Longest wait to record a failure after the answer of a peer.
const RECORD_TIMEOUT: Duration = Duration::from_millis(200);
const MEMORY_TTL: Duration = Duration::from_secs(15 * 60);
const REDIS_TTL: Duration = Duration::from_secs(60 * 60);

/// Lifetime of cached results with the cache `backend`.
fn cache_ttl(backend: &str) -> Duration {
    if backend == "redis" { REDIS_TTL } else { MEMORY_TTL }
}

#[derive(Serialize)]
struct Item {
    /// Name of the instance that sent the item, set here.
    source: String,
    #[serde(flatten)]
    post: RemotePost,
}

#[derive(Serialize)]
struct SearchPage {
    items: Vec<Item>,
    next_cursor: Option<String>,
    /// Peers that failed or were skipped.
    partial: Vec<String>,
}

/// One peer to ask.
struct Target {
    link: Uuid,
    fqdn: String,
    epoch: i64,
    offset: u32,
}

fn breaker_key(fqdn: &str) -> String {
    format!("fed:search:open:{fqdn}")
}

async fn record_failure(st: &AppState, fqdn: &str) {
    let record = async {
        let cache = &st.services.cache;
        let hit = cache.incr_window(&format!("fed:search:failures:{fqdn}"), BREAKER_TIME).await?;
        if hit.count >= BREAKER_FAILURES {
            cache.set(&breaker_key(fqdn), "open", Some(BREAKER_TIME)).await?;
        }
        Ok::<_, noct_core::cache::CacheError>(())
    };
    if !matches!(timeout(RECORD_TIMEOUT, record).await, Ok(Ok(()))) {
        tracing::warn!(peer = fqdn, "federation search failure not recorded");
    }
}

/// Why a peer gave no page.
enum Miss {
    /// Not asked, or stopped by a local condition: it says nothing about the peer.
    Skipped,
    /// `403 link_inactive`: the peer works, but does not see the link as usable. It may not have
    /// learned of the acceptance yet, or it ended the link and the notice was lost.
    Inactive,
    Failed,
}

/// Asks the peer once.
async fn request(st: &AppState, target: &Target, q: &str) -> Result<PeerPage, Miss> {
    let mut url = Url::parse("https://query.invalid/").map_err(|_| Miss::Skipped)?;
    url.query_pairs_mut()
        .append_pair("q", q)
        .append_pair("limit", &hub::PAGE.to_string())
        .append_pair("offset", &target.offset.to_string());
    let request = PeerRequest {
        method: Method::GET,
        path: "/api/v1/federation/search/posts",
        query: url.query(),
        body: Bytes::new(),
    };
    let response =
        client::send_within(st, &target.fqdn, request, CONNECT_TIMEOUT, PEER_TIMEOUT).await.map_err(|e| match e {
            SendError::Outbound(_) | SendError::Peer(PeerError::Unverified | PeerError::UnknownKey) => Miss::Failed,
            _ => Miss::Skipped,
        })?;
    if remote::is_link_inactive(response.status.as_u16(), &response.body) {
        return Err(Miss::Inactive);
    }
    if response.status != StatusCode::OK {
        return Err(Miss::Failed);
    }
    hub::parse_page(&response.body, &target.fqdn, peers::allow_private(st), Timestamp::now()).ok_or(Miss::Failed)
}

/// What [`page_of`] learned about one peer.
struct Fetched {
    page: Option<PeerPage>,
    /// The peer answered `link_inactive`: the caller asks for the status of the link.
    inactive: bool,
}

/// The page of one peer from the cache or from the peer, never later than `deadline`.
async fn page_of(
    st: AppState,
    target: Arc<Target>,
    q: Arc<str>,
    permits: Arc<Semaphore>,
    deadline: Instant,
    anonymous: bool,
) -> Fetched {
    let cache = st.services.cache.clone();
    // the epoch changes with every revoke and block: older entries are never found again
    let key = format!(
        "fed:search:page:{}:{}:{}:{}:{}",
        target.fqdn,
        target.link,
        target.epoch,
        sha256_hex(&q),
        target.offset
    );
    let work = async {
        if let Ok(Some(cached)) = cache.get(&key).await
            && let Ok(page) = serde_json::from_str::<PeerPage>(&cached)
        {
            return Ok(page);
        }
        // a breaker that cannot be read counts as open
        if !matches!(cache.get(&breaker_key(&target.fqdn)).await, Ok(None)) {
            return Err(Miss::Skipped);
        }
        let _local = permits.acquire().await.map_err(|_| Miss::Skipped)?;
        let _process = PROCESS_PERMITS.acquire().await.map_err(|_| Miss::Skipped)?;
        if anonymous {
            let share = format!("fed:search:out:anon:{}", target.fqdn);
            if st.limiter.check_closed(&share, ANONYMOUS_PEER_BUDGET, BUDGET_WINDOW).await.is_err() {
                return Err(Miss::Skipped);
            }
        }
        let budget = format!("fed:search:out:{}", target.fqdn);
        if st.limiter.check_closed(&budget, PEER_BUDGET, BUDGET_WINDOW).await.is_err() {
            return Err(Miss::Skipped);
        }
        // a peer is at fault for a timeout only if it had its whole time
        let full_time = deadline.saturating_duration_since(Instant::now()) >= PEER_TIMEOUT;
        let end = deadline.min(Instant::now() + PEER_TIMEOUT);
        let page = match timeout_at(end, request(&st, &target, &q)).await {
            Ok(result) => result?,
            Err(_) if full_time => return Err(Miss::Failed),
            Err(_) => return Err(Miss::Skipped),
        };
        match serde_json::to_string(&page) {
            Ok(value) => {
                if cache.set(&key, &value, Some(cache_ttl(cache.backend()))).await.is_err() {
                    tracing::warn!(peer = target.fqdn, "federation search result not cached");
                }
            }
            Err(_) => tracing::warn!(peer = target.fqdn, "federation search result not cached"),
        }
        Ok(page)
    };
    let (page, inactive) = match timeout_at(deadline, work).await {
        Ok(Ok(page)) => (Some(page), false),
        Ok(Err(Miss::Failed)) => {
            record_failure(&st, &target.fqdn).await;
            (None, false)
        }
        // no breaker; the status of the link, never this answer, decides whether it ends
        Ok(Err(Miss::Inactive)) => (None, true),
        Ok(Err(Miss::Skipped)) | Err(_) => (None, false),
    };
    Fetched { page, inactive }
}

/// The links that this instance may query now, by peer name.
async fn queryable(st: &AppState) -> Result<HashMap<String, EffectiveLink>, ApiError> {
    let links = store::effective_links(st).await?;
    Ok(links.into_iter().filter(|l| l.share_in).map(|l| (l.peer_fqdn.clone(), l)).collect())
}

/// `GET /federation/search`. It reads only links of this instance and asks the origin route of each
/// peer, which never forwards: results cannot travel over more than one link.
pub async fn federated_search(ctx: RouteCtx) -> Result<Response, ApiError> {
    let st = &ctx.state;
    let q = ctx.query.get("q").map(|q| q.trim()).unwrap_or_default();
    if q.is_empty() || q.chars().count() > MAX_QUERY_CHARS || q.chars().any(char::is_control) {
        return Err(ApiError::bad_request(noct_core::tr!("federation.query_length")).with_code("invalid_request"));
    }
    // the origin ignores case
    let q: Arc<str> = q.to_ascii_lowercase().into();
    let cursor = match ctx.query.get("cursor") {
        None => None,
        Some(raw) => Some(hub::decode_cursor(raw).ok_or_else(|| {
            ApiError::bad_request(noct_core::tr!("federation.cursor_invalid")).with_code("invalid_cursor")
        })?),
    };

    // only names of effective links are ever used: the cursor just selects and positions them
    let mut links: Vec<EffectiveLink> = queryable(st)
        .await?
        .into_values()
        .filter(|l| cursor.as_ref().is_none_or(|c| c.contains_key(&l.peer_fqdn)))
        .collect();
    links.sort_by(|a, b| a.peer_fqdn.cmp(&b.peer_fqdn));
    let max = ctx.config_int("max_fanout").map_or(hub::MAX_PEERS, |n| n.clamp(0, hub::MAX_PEERS as i64) as usize);
    let mut partial: Vec<String> = links.split_off(max.min(links.len())).into_iter().map(|l| l.peer_fqdn).collect();

    let mut targets = Vec::with_capacity(links.len());
    for link in links {
        // read before the cache
        let epoch = store::cache_epoch(&st.db, &link.peer_fqdn).await?;
        let offset = cursor.as_ref().and_then(|c| c.get(&link.peer_fqdn)).copied().unwrap_or(0);
        targets.push(Arc::new(Target { link: link.id, fqdn: link.peer_fqdn, epoch, offset }));
    }

    let deadline = Instant::now() + DEADLINE;
    let permits = Arc::new(Semaphore::new(REQUEST_CONCURRENCY));
    // dropping the set (caller gone) stops the requests
    let mut tasks = JoinSet::new();
    let anonymous = ctx.actor.is_none();
    for target in &targets {
        let (st, target, q, permits) = (st.clone(), target.clone(), q.clone(), permits.clone());
        tasks.spawn(async move { (target.fqdn.clone(), page_of(st, target, q, permits, deadline, anonymous).await) });
    }
    let mut pages = HashMap::new();
    while let Some(done) = tasks.join_next().await {
        // a task that panicked leaves its peer without a page
        if let Ok((fqdn, fetched)) = done {
            pages.insert(fqdn, fetched);
        }
    }

    // a revoke or block during the fan-out applies to this answer too
    let current = queryable(st).await?;
    let mut sources = Vec::with_capacity(targets.len());
    let mut unconfirmed = Vec::new();
    for target in targets {
        if current.get(&target.fqdn).is_none_or(|l| l.id != target.link)
            || store::cache_epoch(&st.db, &target.fqdn).await? != target.epoch
        {
            continue;
        }
        let fetched = pages.remove(&target.fqdn);
        if fetched.as_ref().is_some_and(|f| f.inactive) {
            unconfirmed.push(target.link);
        }
        let page = fetched.and_then(|f| f.page);
        if page.is_none() {
            partial.push(target.fqdn.clone());
        }
        sources.push(Source { fqdn: target.fqdn.clone(), offset: target.offset, page });
    }
    // only now: a check that ends a link must not change which peers this answer reports
    for link in unconfirmed {
        drop(jobs::confirm_in_background(st.clone(), link));
    }
    partial.sort();
    let merged = hub::merge(sources);
    let page = SearchPage {
        items: merged.items.into_iter().map(|(source, post)| Item { source, post }).collect(),
        next_cursor: merged.next.as_ref().and_then(hub::encode_cursor),
        partial,
    };
    let mut response = noct_core::json_response(200, &page);
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redis_keeps_results_longer_than_memory() {
        assert_eq!(cache_ttl("memory"), Duration::from_secs(900));
        assert_eq!(cache_ttl("redis"), Duration::from_secs(3600));
        assert_eq!(cache_ttl("unknown"), Duration::from_secs(900));
    }
}
