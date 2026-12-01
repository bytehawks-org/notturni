//! Federation links, limits, blocks, block notices and reconciliation.
//!
//! Real instances served on the loopback interface with a fake DNS server. All names are synthetic.

mod common;
#[path = "federation_hub/search.rs"]
mod hub_search;

use axum::{
    body::{Body, Bytes},
    http::{Method, Request, StatusCode, header},
};
use common::*;
use noct_core::{AppState, FederationLimits};
use noct_federation::{
    client::{self, PeerRequest},
    jobs, store,
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::{
    net::{TcpListener, UdpSocket},
    sync::{Semaphore, SemaphorePermit},
};
use uuid::Uuid;

const SECRETS_KEY: &str = "synthetic-federation-secrets-key-0123456789";
const LINKS: &str = "/admin/federation/links";
const BLOCKS: &str = "/admin/federation/blocks";
const NOTICES: &str = "/admin/federation/notices";

type Records = Arc<Mutex<Vec<(String, String)>>>;

/// Tests that run instances at the same time. Each instance holds up to 7 database connections and a
/// test runs up to 4 instances: without a bound the tests exhaust the 100 connections of a default
/// PostgreSQL, and peers fail for a reason that no test is about.
static RUNNING: Semaphore = Semaphore::const_new(3);

/// UDP DNS server: every TXT record published for the asked name, NXDOMAIN without records.
#[derive(Clone)]
struct Dns {
    addr: String,
    records: Records,
    /// The slot of the test in [`RUNNING`]: every test starts one server, before its instances.
    _slot: Arc<SemaphorePermit<'static>>,
}

impl Dns {
    async fn start() -> Dns {
        let slot = Arc::new(RUNNING.acquire().await.unwrap());
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = socket.local_addr().unwrap().to_string();
        let records: Records = Arc::default();
        let shared = records.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 512];
            loop {
                let Ok((_, from)) = socket.recv_from(&mut buf).await else { return };
                let (mut labels, mut i) = (Vec::new(), 12);
                while buf[i] != 0 {
                    let len = buf[i] as usize;
                    labels.push(String::from_utf8_lossy(&buf[i + 1..i + 1 + len]).to_lowercase());
                    i += len + 1;
                }
                let name = labels.join(".");
                let found: Vec<String> =
                    shared.lock().unwrap().iter().filter(|(n, _)| *n == name).map(|(_, v)| v.clone()).collect();
                let mut reply = buf[..2].to_vec();
                reply.extend_from_slice(&[0x81, if found.is_empty() { 0x83 } else { 0x80 }, 0, 1, 0]);
                reply.extend_from_slice(&[found.len() as u8, 0, 0, 0, 0]);
                reply.extend_from_slice(&buf[12..i + 5]);
                for txt in &found {
                    reply.extend_from_slice(&[0xC0, 0x0C, 0, 16, 0, 1, 0, 0, 0, 30]);
                    reply.extend_from_slice(&((txt.len() + 1) as u16).to_be_bytes());
                    reply.push(txt.len() as u8);
                    reply.extend_from_slice(txt.as_bytes());
                }
                let _ = socket.send_to(&reply, from).await;
            }
        });
        Dns { addr, records, _slot: slot }
    }

    fn add(&self, record: &str) {
        self.records.lock().unwrap().push(("_notturni-federation.127.0.0.1".into(), record.into()));
    }
}

/// A served instance with its super administrator.
struct Node {
    env: Env,
    fqdn: String,
    admin: Uuid,
}

async fn node(dns: &Dns, mode: &str, limits: FederationLimits) -> Node {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fqdn = listener.local_addr().unwrap().to_string();
    let env =
        setup(&["federation"], &[("NOCT_FEDERATION_ALLOW_PRIVATE", "true"), ("NOCT_DEPLOYMENT_MODE", mode)]).await;
    let mut config = (*env.state.config).clone();
    config.secrets_key = Some(SECRETS_KEY.into());
    config.instance_fqdn = fqdn.clone();
    config.dns_server = Some(dns.addr.clone());
    config.federation_limits = limits;
    let mut state = env.state.clone().with_env_config(config.clone());
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    let env = Env { app, state, ..env };
    noct_federation::keys::ensure_first_key(&env.state).await.unwrap();
    let public: String =
        sqlx::query_scalar("SELECT public_key FROM federation_keys").fetch_one(&env.pool).await.unwrap();
    // every instance runs on `127.0.0.1`: one name, one record per key
    dns.add(&noct_security::fedkey::PublicKey::from_base64url(&public).unwrap().to_txt_record());
    let served = env.app.clone();
    tokio::spawn(async move { axum::serve(listener, served).await.unwrap() });
    let admin = env.user("root", "super_admin").await;
    Node { env, fqdn, admin }
}

async fn platform(dns: &Dns) -> Node {
    node(dns, "platform", FederationLimits::default()).await
}

async fn solo(dns: &Dns) -> Node {
    node(dns, "solo", FederationLimits::default()).await
}

impl Node {
    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.env.post(path, Some(self.admin), body).await
    }

    async fn get(&self, path: &str) -> Value {
        let (status, body) = self.env.get(path, Some(self.admin)).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }

    /// Requests a link and returns its id.
    async fn request(&self, to: &Node, mode: &str) -> String {
        let (status, body) = self.post(LINKS, json!({ "fqdn": to.fqdn, "mode": mode })).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        body["id"].as_str().unwrap().to_string()
    }

    async fn act(&self, id: &str, action: &str, body: Value) -> (StatusCode, Value) {
        self.post(&format!("{LINKS}/{id}/{action}"), body).await
    }

    async fn accept(&self, id: &str, mode: &str) {
        let (status, body) = self.act(id, "accept", json!({ "mode": mode })).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    async fn link(&self, id: &str) -> Value {
        let all = self.get(LINKS).await;
        all.as_array().unwrap().iter().find(|l| l["id"] == id).cloned().unwrap_or(Value::Null)
    }

    async fn state(&self, id: &str) -> String {
        self.link(id).await["state"].as_str().unwrap_or("missing").to_string()
    }

    /// `(share_out, share_in)` of the effective link `id`.
    async fn effective(&self, id: &str) -> Option<(bool, bool)> {
        let links = store::effective_links(&self.env.state).await.unwrap();
        links.iter().find(|l| l.id.to_string() == id).map(|l| (l.share_out, l.share_in))
    }

    async fn reconcile(&self) {
        jobs::run(&self.env.state).await.unwrap();
    }

    async fn sql(&self, statement: &str) {
        sqlx::query(statement).execute(&self.env.pool).await.unwrap();
    }

    async fn count(&self, query: &str) -> i64 {
        sqlx::query_scalar(query).fetch_one(&self.env.pool).await.unwrap()
    }

    async fn epoch(&self, peer: &Node) -> i64 {
        store::cache_epoch(&self.env.pool, &peer.fqdn).await.unwrap()
    }

    /// A signed request of this instance to `to`.
    async fn signed(&self, to: &Node, method: Method, path: &str, body: Value) -> (u16, Value) {
        let body = if body.is_null() { Bytes::new() } else { Bytes::from(body.to_string()) };
        let request = PeerRequest { method, path, query: None, body };
        let response = client::send(&self.env.state, &to.fqdn, request).await.unwrap();
        (response.status.as_u16(), serde_json::from_slice(&response.body).unwrap_or(Value::Null))
    }

    async fn teardown(self) {
        self.env.teardown().await;
    }
}

/// An active link requested by `a` and accepted by `b`, known to both.
async fn linked(a: &Node, b: &Node, mode: &str) -> String {
    let id = a.request(b, mode).await;
    b.accept(&id, mode).await;
    a.reconcile().await;
    assert_eq!(a.state(&id).await, "active");
    id
}

// ---- default of the primary space -----------------------------------------------------------------------------------

/// A primary space of `owner`, as `solo` creates it.
async fn primary(node: &Node, owner: Uuid) {
    let blog = node.env.blog("home", owner, "public").await;
    sqlx::query("UPDATE platform_config SET primary_blog_id = $1 WHERE id = 1")
        .bind(blog)
        .execute(&node.env.pool)
        .await
        .unwrap();
}

async fn open_to_solo(node: &Node) {
    node.sql("INSERT INTO federation_settings (id, accept_solo_joins) VALUES (1, true)").await;
}

async fn shared_slugs(node: &Node) -> Vec<String> {
    let spaces = noct_federation::spaces::shared_spaces(&node.env.state).await.unwrap();
    spaces.into_iter().map(|s| s.slug).collect()
}

const SPACE_AUDIT: &str = "SELECT count(*) FROM audit_log WHERE action = 'federation.space_sharing_changed'";

#[tokio::test]
async fn a_solo_join_shares_the_primary_space_and_never_overrides_off() {
    let dns = Dns::start().await;
    let (a, b, c) = (solo(&dns).await, platform(&dns).await, platform(&dns).await);
    primary(&a, a.admin).await;
    primary(&b, b.admin).await;
    // a refused request shares nothing
    let (status, body) = a.post(LINKS, json!({ "fqdn": b.fqdn, "mode": "one_way" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(a.count(SPACE_AUDIT).await, 0);
    open_to_solo(&b).await;
    open_to_solo(&c).await;
    assert!(shared_slugs(&a).await.is_empty(), "nothing is shared before a join");

    let id = a.request(&b, "one_way").await;
    assert_eq!(shared_slugs(&a).await, ["home"]);
    assert_eq!(a.count(SPACE_AUDIT).await, 1);
    // the platform default stays off, on both sides of the link
    b.accept(&id, "one_way").await;
    assert!(shared_slugs(&b).await.is_empty());

    let (status, body) = a.env.put("/blogs/home/federation", Some(a.admin), json!({ "shared": false })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    a.request(&c, "one_way").await;
    assert!(shared_slugs(&a).await.is_empty());
    assert_eq!(a.count(SPACE_AUDIT).await, 2);
    assert_eq!(b.count(SPACE_AUDIT).await + c.count(SPACE_AUDIT).await, 0);
    for node in [a, b, c] {
        node.teardown().await;
    }
}

#[tokio::test]
async fn a_solo_join_shares_nothing_that_is_not_shareable_or_not_owned_by_the_requester() {
    let dns = Dns::start().await;
    let (a, b, c) = (solo(&dns).await, solo(&dns).await, platform(&dns).await);
    primary(&a, a.admin).await;
    a.sql("UPDATE blogs SET search_indexing_enabled = false").await;
    let other = b.env.user("other", "utente").await;
    primary(&b, other).await;
    open_to_solo(&c).await;
    for node in [&a, &b] {
        node.request(&c, "one_way").await;
        assert_eq!(node.count("SELECT count(*) FROM federation_space_settings").await, 0);
    }
    for node in [a, b, c] {
        node.teardown().await;
    }
}

// ---- modes and kinds ------------------------------------------------------------------------------------------------

#[tokio::test]
async fn platforms_link_in_both_modes_with_downgrade_and_revoke() {
    let dns = Dns::start().await;
    let (a, b) = (platform(&dns).await, platform(&dns).await);
    // (requested, granted, flags of the requester, flags of the receiver)
    for (round, (requested, granted, requester, receiver)) in [
        ("one_way", "one_way", (true, false), (false, true)),
        ("two_way", "two_way", (true, true), (true, true)),
        ("two_way", "one_way", (true, false), (false, true)),
    ]
    .into_iter()
    .enumerate()
    {
        let id = a.request(&b, requested).await;
        assert_eq!((a.state(&id).await, b.state(&id).await), ("pending_out".into(), "pending_in".into()));
        assert_eq!(a.link(&id).await["delivered"], true);
        a.reconcile().await;
        assert_eq!(a.state(&id).await, "pending_out", "a pending answer decides nothing");
        // a received request cannot be revoked, an own request cannot be accepted
        assert_eq!(b.act(&id, "revoke", json!({})).await.0, StatusCode::CONFLICT);
        assert_eq!(a.act(&id, "accept", json!({ "mode": requested })).await.0, StatusCode::CONFLICT);
        if requested == "one_way" {
            assert_eq!(b.act(&id, "accept", json!({ "mode": "two_way" })).await.0, StatusCode::CONFLICT);
        }
        b.accept(&id, granted).await;
        b.accept(&id, granted).await;
        assert_eq!(a.effective(&id).await, None, "nothing before the requester learns the decision");
        a.reconcile().await;
        a.reconcile().await;
        b.reconcile().await;
        assert_eq!(a.effective(&id).await, Some(requester), "requester {requested} {granted}");
        assert_eq!(b.effective(&id).await, Some(receiver), "receiver {requested} {granted}");
        let downgraded = requested != granted;
        assert_eq!(a.link(&id).await["downgraded"], downgraded);
        assert_eq!(b.link(&id).await["downgraded"], false);

        // revoke from each side in turn
        let (first, second) = if round % 2 == 0 { (&a, &b) } else { (&b, &a) };
        let before = (first.epoch(second).await, second.epoch(first).await);
        assert_eq!(first.act(&id, "revoke", json!({})).await.0, StatusCode::OK);
        assert_eq!(first.act(&id, "revoke", json!({})).await.0, StatusCode::OK);
        for node in [&a, &b] {
            assert_eq!(node.state(&id).await, "revoked");
            assert_eq!(node.effective(&id).await, None);
        }
        assert!(first.epoch(second).await > before.0 && second.epoch(first).await > before.1);
        assert_eq!(first.count("SELECT count(*) FROM federation_links WHERE notice_due").await, 0);
        // a closed link never reopens
        assert_eq!(b.act(&id, "accept", json!({ "mode": granted })).await.0, StatusCode::CONFLICT);
        a.reconcile().await;
        assert_eq!(a.state(&id).await, "revoked");
    }
    let leaked = "SELECT count(*) FROM audit_log WHERE action LIKE 'federation.%' AND payload::text LIKE '%message%'";
    assert_eq!(a.count(leaked).await, 0);
    for action in ["link_requested", "link_accepted", "link_revoked"] {
        let query = format!("SELECT count(*) FROM audit_log WHERE action = 'federation.{action}'");
        assert!(a.count(&query).await > 0 && b.count(&query).await > 0, "{action}");
    }
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn solo_joins_need_the_setting_and_other_kinds_are_forbidden() {
    let dns = Dns::start().await;
    let (s, t, p) = (solo(&dns).await, solo(&dns).await, platform(&dns).await);
    let document = || async { p.env.get("/federation/instance", None).await.1 };
    assert_eq!(document().await["accepts"]["solo_joins"], false);
    let (status, body) = s.post(LINKS, json!({ "fqdn": p.fqdn, "mode": "one_way" })).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("peer_refused")), "{body}");
    assert_eq!(s.count("SELECT count(*) FROM federation_links").await, 0);

    let on = json!({ "accept_solo_joins": true });
    let settings = "/admin/federation/settings";
    assert_eq!(p.env.patch(settings, Some(p.admin), on).await.0, StatusCode::OK);
    assert_eq!(document().await["accepts"]["solo_joins"], true);

    // forbidden: two ways from a solo to a platform, a platform towards a solo, one way between solos
    for (from, to, mode) in [(&s, &p, "two_way"), (&p, &s, "one_way"), (&p, &s, "two_way"), (&s, &t, "one_way")] {
        let (status, body) = from.post(LINKS, json!({ "fqdn": to.fqdn, "mode": mode })).await;
        assert_eq!((status, body["code"].as_str()), (StatusCode::FORBIDDEN, Some("kind_not_allowed")), "{body}");
    }
    // and the receiver refuses them itself
    for (from, to, mode, kind) in [
        (&s, &p, "two_way", "solo"),
        (&s, &p, "one_way", "platform"),
        (&p, &s, "one_way", "platform"),
        (&s, &t, "one_way", "solo"),
    ] {
        let body = json!({ "link_id": Uuid::new_v4(), "mode": mode, "kind": kind });
        let (status, answer) = from.signed(to, Method::POST, "/api/v1/federation/links", body).await;
        assert_eq!((status, answer["code"].as_str()), (403, Some("kind_not_allowed")), "{answer}");
    }

    let id = s.request(&p, "one_way").await;
    assert_eq!(p.act(&id, "accept", json!({ "mode": "two_way" })).await.0, StatusCode::FORBIDDEN);
    // switching the setting off also stops the acceptance
    p.env.patch(settings, Some(p.admin), json!({ "accept_solo_joins": false })).await;
    let (status, body) = p.act(&id, "accept", json!({ "mode": "one_way" })).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("solo_joins_closed")));
    p.env.patch(settings, Some(p.admin), json!({ "accept_solo_joins": true })).await;
    p.accept(&id, "one_way").await;
    s.reconcile().await;
    // the solo shares with the platform and queries nothing
    assert_eq!(s.effective(&id).await, Some((true, false)));
    assert_eq!(p.effective(&id).await, Some((false, true)));
    assert_eq!(s.act(&id, "revoke", json!({})).await.0, StatusCode::OK);
    assert_eq!(p.state(&id).await, "revoked");
    for node in [s, t, p] {
        node.teardown().await;
    }
}

#[tokio::test]
async fn a_platform_that_becomes_solo_keeps_only_links_in_which_it_queries_nobody() {
    let dns = Dns::start().await;
    let (a, b, c, d) = (platform(&dns).await, platform(&dns).await, platform(&dns).await, platform(&dns).await);
    let two_way = linked(&a, &b, "two_way").await;
    let sharing = linked(&a, &c, "one_way").await;
    let querying = linked(&d, &a, "one_way").await;
    assert_eq!(store::effective_links(&a.env.state).await.unwrap().len(), 3);
    assert_eq!(a.effective(&querying).await, Some((false, true)));

    let lookup = |k: &str| (k == "NOCT_DEPLOYMENT_MODE").then(|| "solo".to_string());
    let modules = a.env.registry.module_configs(&a.env.enabled, &lookup).unwrap();
    let base = &a.env.state;
    let fresh = AppState::new(base.db.clone(), (*base.config).clone(), base.services.clone(), modules);
    let changed = a.env.registry.wire(&a.env.enabled, fresh).unwrap();
    assert!(changed.is_solo());
    let left = store::effective_links(&changed).await.unwrap();
    assert_eq!(left.iter().map(|l| l.id.to_string()).collect::<Vec<_>>(), vec![sharing]);
    assert!(left[0].share_out && !left[0].share_in);
    assert!(a.link(&two_way).await["state"] == "active", "the rows stay as they are");
    for node in [a, b, c, d] {
        node.teardown().await;
    }
}

// ---- signed routes --------------------------------------------------------------------------------------------------

#[tokio::test]
async fn every_signed_route_rejects_unsigned_requests() {
    let dns = Dns::start().await;
    let a = platform(&dns).await;
    let manifests = a.env.registry.manifests();
    let manifest = manifests.iter().find(|m| m.module.module.name == "federation").unwrap();
    let mut checked = 0;
    for route in &manifest.api.routes {
        // the instance document, the public search and the directory copy of a platform are not signed
        let public = ["/federation/instance", "/federation/search", "/federation/directory/snapshot"];
        if !route.path.starts_with("/federation/") || public.contains(&route.path.as_str()) {
            continue;
        }
        let method = format!("{:?}", route.method).to_uppercase();
        let path = route.path.replace("{id}", &Uuid::new_v4().to_string());
        let request = Request::builder()
            .method(method.as_str())
            .uri(format!("/api/v1{path}"))
            .header("notturni-federation-version", "1")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let (status, _, body) = a.env.send(request).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}: {body}");
        assert_eq!(body["code"], "federation_unauthorized", "{method} {path}");
        checked += 1;
    }
    assert_eq!(checked, 6);
    a.teardown().await;
}

#[tokio::test]
async fn a_link_is_visible_to_its_peer_only_and_requests_are_idempotent() {
    let dns = Dns::start().await;
    let (a, b, c) = (platform(&dns).await, platform(&dns).await, platform(&dns).await);
    let links = "/api/v1/federation/links";
    let id = Uuid::new_v4().to_string();
    let request =
        |mode: &str, message: &str| json!({"link_id": id, "mode": mode, "kind": "platform", "message": message});

    let long = "x".repeat(501);
    for body in [request("one_way", &long), request("both", "hi"), json!({}), json!({ "link_id": id })] {
        assert_eq!(a.signed(&b, Method::POST, links, body).await.0, 400);
    }
    let dirty = "  Hello\u{202e}\u{0007}\nworld\u{200b}  ";
    let (status, answer) = a.signed(&b, Method::POST, links, request("one_way", dirty)).await;
    assert_eq!((status, answer["state"].as_str()), (202, Some("pending")), "{answer}");
    let message = b.link(&id).await["message"].as_str().unwrap().to_string();
    assert!(message.starts_with("Hello") && message.chars().all(|c| !c.is_control()), "{message:?}");
    assert!(!message.contains('\u{202e}') && !message.contains('\u{200b}'));

    // repeated: same answer; changed, or a second link: conflict
    assert_eq!(a.signed(&b, Method::POST, links, request("one_way", "again")).await.0, 202);
    assert_eq!(a.signed(&b, Method::POST, links, request("two_way", "")).await.0, 409);
    let second = json!({"link_id": Uuid::new_v4(), "mode": "one_way", "kind": "platform"});
    assert_eq!(a.signed(&b, Method::POST, links, second).await.0, 409);
    // another instance cannot take the id
    assert_eq!(c.signed(&b, Method::POST, links, request("one_way", "")).await.0, 409);
    b.accept(&id, "one_way").await;

    let unknown = Uuid::new_v4().to_string();
    for (method, suffix) in [(Method::GET, ""), (Method::POST, "/revoke")] {
        let foreign = c.signed(&b, method.clone(), &format!("{links}/{id}{suffix}"), Value::Null).await;
        let missing = c.signed(&b, method.clone(), &format!("{links}/{unknown}{suffix}"), Value::Null).await;
        let malformed = c.signed(&b, method, &format!("{links}/nothing{suffix}"), Value::Null).await;
        assert_eq!((foreign.0, foreign.1["code"].as_str()), (403, Some("link_inactive")));
        assert_eq!((&foreign, &foreign), (&missing, &malformed));
    }
    assert_eq!(b.state(&id).await, "active");
    let status = a.signed(&b, Method::GET, &format!("{links}/{id}"), Value::Null).await;
    assert_eq!(
        (status.0, status.1["state"].as_str(), status.1["mode"].as_str()),
        (200, Some("active"), Some("one_way"))
    );
    for _ in 0..2 {
        let revoked = a.signed(&b, Method::POST, &format!("{links}/{id}/revoke"), Value::Null).await;
        assert_eq!((revoked.0, revoked.1["state"].as_str()), (200, Some("revoked")));
    }
    // the replayed decision of a revoked link reopens nothing
    assert_eq!(a.signed(&b, Method::POST, links, request("one_way", "")).await.1["state"], "revoked");
    assert_eq!(b.state(&id).await, "revoked");

    // the database refuses a second open link with a peer
    let insert = "INSERT INTO federation_links (id, peer_fqdn, direction, requested_mode, peer_kind, state, expires_at)
        VALUES (gen_random_uuid(), 'peer.example.com', 'inbound', 'one_way', 'platform', 'pending_in', now())";
    b.sql(insert).await;
    assert!(sqlx::query(insert).execute(&b.env.pool).await.is_err());
    for node in [a, b, c] {
        node.teardown().await;
    }
}

#[tokio::test]
async fn pending_requests_are_capped() {
    let dns = Dns::start().await;
    let (a, b) = (platform(&dns).await, platform(&dns).await);
    b.sql(
        "INSERT INTO federation_links (id, peer_fqdn, direction, requested_mode, peer_kind, state, expires_at)
         SELECT gen_random_uuid(), 'peer' || n || '.example.com', 'inbound', 'one_way', 'platform', 'pending_in',
                now() + interval '1 day' FROM generate_series(1, 50) n",
    )
    .await;
    let body = json!({"link_id": Uuid::new_v4(), "mode": "one_way", "kind": "platform"});
    let (status, answer) = a.signed(&b, Method::POST, "/api/v1/federation/links", body).await;
    assert_eq!((status, answer["code"].as_str()), (429, Some("too_many_pending")), "{answer}");
    // an unclear refusal keeps the own request pending, to be sent again
    let id = a.request(&b, "one_way").await;
    assert_eq!(a.link(&id).await["delivered"], false);
    b.sql("DELETE FROM federation_links WHERE peer_fqdn LIKE '%.example.com'").await;
    a.reconcile().await;
    assert_eq!(a.link(&id).await["delivered"], true);
    assert_eq!(b.state(&id).await, "pending_in");
    a.teardown().await;
    b.teardown().await;
}

// ---- rejection, expiry, reconciliation ------------------------------------------------------------------------------

#[tokio::test]
async fn rejection_starts_a_cooldown_and_pending_requests_expire() {
    let dns = Dns::start().await;
    let (a, b) = (platform(&dns).await, platform(&dns).await);
    let id = a.request(&b, "two_way").await;
    assert_eq!(b.act(&id, "reject", json!({})).await.0, StatusCode::OK);
    a.reconcile().await;
    assert_eq!(a.state(&id).await, "rejected");
    let (status, body) = a.post(LINKS, json!({ "fqdn": b.fqdn, "mode": "one_way" })).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("peer_refused")), "{body}");
    assert!(body["detail"].as_str().unwrap().contains("link_cooldown"));
    // the rejection limits the rejected side only
    let back = b.request(&a, "one_way").await;
    assert_eq!(b.act(&back, "revoke", json!({})).await.0, StatusCode::OK);
    assert_eq!((a.state(&back).await, b.state(&back).await), ("cancelled".into(), "cancelled".into()));

    b.sql("UPDATE federation_links SET cooldown_until = now() - interval '1 second'").await;
    let id = a.request(&b, "one_way").await;
    let days = "SELECT (extract(epoch FROM max(expires_at) - now()) / 86400)::bigint FROM federation_links";
    assert!((29..=30).contains(&a.count(days).await));
    let expire = "UPDATE federation_links SET expires_at = now() - interval '1 second' WHERE state LIKE 'pending%'";
    let expire = expire.replace("state LIKE", "state::text LIKE");
    b.sql(&expire).await;
    assert_eq!(b.act(&id, "accept", json!({ "mode": "one_way" })).await.0, StatusCode::CONFLICT);
    assert_eq!(b.state(&id).await, "expired");
    a.reconcile().await;
    assert_eq!(a.state(&id).await, "expired");
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn only_a_clear_answer_changes_a_link() {
    let dns = Dns::start().await;
    let (a, b) = (platform(&dns).await, platform(&dns).await);
    let id = linked(&a, &b, "two_way").await;
    // the peer cannot be verified: nothing changes
    let records = dns.records.lock().unwrap().clone();
    dns.records.lock().unwrap().clear();
    a.sql("UPDATE federation_peers SET verified_at = now() - interval '2 hours'").await;
    a.reconcile().await;
    assert_eq!(a.state(&id).await, "active");
    *dns.records.lock().unwrap() = records;
    a.env.state.services.cache.delete(&format!("fed:verify:failed:{}", b.fqdn)).await.unwrap();

    // a lost notice is sent again
    b.sql("UPDATE federation_links SET state = 'revoked', share_out = false, share_in = false, notice_due = true")
        .await;
    b.reconcile().await;
    assert_eq!(a.state(&id).await, "revoked");
    assert_eq!(b.count("SELECT count(*) FROM federation_links WHERE notice_due").await, 0);

    // a link that the peer does not know is revoked
    let id = linked(&a, &b, "one_way").await;
    b.sql(&format!("DELETE FROM federation_links WHERE id = '{id}'")).await;
    a.reconcile().await;
    assert_eq!(a.state(&id).await, "revoked");

    // deletion revokes on both sides and removes the local row
    let id = linked(&a, &b, "one_way").await;
    assert_eq!(a.env.delete(&format!("{LINKS}/{id}"), Some(a.admin)).await, StatusCode::NO_CONTENT);
    assert_eq!((a.state(&id).await, b.state(&id).await), ("missing".into(), "revoked".into()));
    assert_eq!(a.count("SELECT count(*) FROM audit_log WHERE action = 'federation.link_deleted'").await, 1);
    a.teardown().await;
    b.teardown().await;
}

// ---- limits ---------------------------------------------------------------------------------------------------------

#[tokio::test]
async fn limits_hold_under_concurrency_and_at_activation() {
    let dns = Dns::start().await;
    let one = FederationLimits { max_platform_links: 1, ..Default::default() };
    let (a, b) = (node(&dns, "platform", one).await, node(&dns, "platform", one).await);
    let (c, d) = (platform(&dns).await, platform(&dns).await);

    // two creations at once on the requester side
    let create = |to: &Node| json!({ "fqdn": to.fqdn, "mode": "one_way" });
    let (x, y) = tokio::join!(a.post(LINKS, create(&c)), a.post(LINKS, create(&d)));
    let mut statuses = [x.0.as_u16(), y.0.as_u16()];
    statuses.sort();
    assert_eq!(statuses, [201, 409], "{x:?} {y:?}");

    // two creations at once towards one peer
    let (x, y) = tokio::join!(c.post(LINKS, create(&d)), c.post(LINKS, create(&d)));
    let mut statuses = [x.0.as_u16(), y.0.as_u16()];
    statuses.sort();
    assert_eq!(statuses, [201, 409], "{x:?} {y:?}");

    // two acceptances at once on the receiver side
    let first = c.request(&b, "one_way").await;
    let second = d.request(&b, "one_way").await;
    let accept = json!({ "mode": "one_way" });
    let (x, y) = tokio::join!(b.act(&first, "accept", accept.clone()), b.act(&second, "accept", accept.clone()));
    let mut statuses = [x.0.as_u16(), y.0.as_u16()];
    statuses.sort();
    assert_eq!(statuses, [200, 409], "{x:?} {y:?}");
    assert_eq!(b.count("SELECT count(*) FROM federation_links WHERE state = 'active'").await, 1);

    // the requester is over its limit when it learns the acceptance: both sides end revoked
    let (e, f) = (platform(&dns).await, platform(&dns).await);
    let id = e.request(&f, "one_way").await;
    f.accept(&id, "one_way").await;
    let mut tight = e.env.state.clone();
    let mut config = (*tight.config).clone();
    config.federation_limits.max_links = 0;
    tight.config = Arc::new(config);
    jobs::run(&tight).await.unwrap();
    assert_eq!((e.state(&id).await, f.state(&id).await), ("revoked".into(), "revoked".into()));

    // a solo instance counts its joins
    let s = node(&dns, "solo", FederationLimits { max_joins: 0, ..Default::default() }).await;
    let (status, body) = s.post(LINKS, create(&f)).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("link_limit")), "{body}");
    for node in [a, b, c, d, e, f, s] {
        node.teardown().await;
    }
}

// ---- blocks and notices ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn a_block_is_local_and_a_notice_is_only_a_proposal() {
    let dns = Dns::start().await;
    let (a, b, c, d) = (platform(&dns).await, platform(&dns).await, platform(&dns).await, platform(&dns).await);
    let ab = linked(&a, &b, "two_way").await;
    let ac = linked(&c, &a, "two_way").await;
    let bc = linked(&b, &c, "two_way").await;
    // d is a peer of b only: a notice must never reach it through b
    let bd = linked(&b, &d, "two_way").await;

    let before = a.epoch(&c).await;
    let (status, body) = a.post(BLOCKS, json!({ "fqdn": c.fqdn })).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(a.post(BLOCKS, json!({ "fqdn": c.fqdn })).await.0, StatusCode::CREATED);
    assert_eq!((a.state(&ac).await, a.effective(&ac).await), ("revoked".into(), None));
    assert!(a.epoch(&c).await > before);
    assert_eq!(a.get(BLOCKS).await[0]["fqdn"], c.fqdn.as_str());
    // the blocked instance is refused and cannot be linked
    let (status, body) = c.signed(&a, Method::GET, &format!("/api/v1/federation/links/{ac}"), Value::Null).await;
    assert_eq!((status, body["code"].as_str()), (403, Some("federation_forbidden")));
    let (status, body) = a.post(LINKS, json!({ "fqdn": c.fqdn, "mode": "one_way" })).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("peer_blocked")));

    // only the direct peer b got a proposal, and applied nothing
    let notices = b.get(NOTICES).await;
    assert_eq!(notices.as_array().unwrap().len(), 1);
    assert_eq!(
        (notices[0]["sender_fqdn"].as_str(), notices[0]["blocked_fqdn"].as_str(), notices[0]["state"].as_str()),
        (Some(a.fqdn.as_str()), Some(c.fqdn.as_str()), Some("proposed"))
    );
    for node in [&c, &d] {
        assert_eq!(node.get(NOTICES).await, json!([]));
    }
    assert_eq!(b.get(BLOCKS).await, json!([]));
    assert_eq!(b.effective(&bc).await, Some((true, true)));
    b.reconcile().await;
    assert_eq!(b.state(&bc).await, "active");

    // repeated notices are stored once; without an active link they are refused
    let path = "/api/v1/federation/notices/block";
    assert_eq!(a.signed(&b, Method::POST, path, json!({ "fqdn": c.fqdn })).await.0, 202);
    assert_eq!(a.signed(&b, Method::POST, path, json!({ "fqdn": "not a name" })).await.0, 400);
    for ignored in [&a.fqdn, &b.fqdn] {
        assert_eq!(a.signed(&b, Method::POST, path, json!({ "fqdn": ignored })).await.0, 202);
    }
    let (status, body) = c.signed(&d, Method::POST, path, json!({ "fqdn": b.fqdn })).await;
    assert_eq!((status, body["code"].as_str()), (403, Some("link_inactive")));
    assert_eq!(b.get(NOTICES).await.as_array().unwrap().len(), 1);

    // confirmation applies the block here and sends nothing further
    let notice = format!("{NOTICES}/{}", notices[0]["id"].as_str().unwrap());
    let (status, body) = b.post(&format!("{notice}/confirm"), json!({})).await;
    assert_eq!((status, body["state"].as_str()), (StatusCode::OK, Some("confirmed")), "{body}");
    assert_eq!(b.post(&format!("{notice}/dismiss"), json!({})).await.0, StatusCode::CONFLICT);
    assert_eq!(b.state(&bc).await, "revoked");
    assert_eq!(b.get(BLOCKS).await[0]["fqdn"], c.fqdn.as_str());
    for node in [&a, &d] {
        assert_eq!(node.get(NOTICES).await, json!([]), "nothing is forwarded");
    }
    assert_eq!((a.state(&ab).await, d.state(&bd).await), ("active".into(), "active".into()));

    // a dismissed notice stays dismissed
    assert_eq!(a.signed(&b, Method::POST, path, json!({ "fqdn": "spam.example.com" })).await.0, 202);
    let all = b.get(NOTICES).await;
    let open = all.as_array().unwrap().iter().find(|n| n["state"] == "proposed").unwrap();
    let notice = format!("{NOTICES}/{}", open["id"].as_str().unwrap());
    assert_eq!(b.post(&format!("{notice}/dismiss"), json!({})).await.1["state"], "dismissed");
    assert_eq!(b.post(&format!("{notice}/confirm"), json!({})).await.0, StatusCode::CONFLICT);
    assert_eq!(a.signed(&b, Method::POST, path, json!({ "fqdn": "spam.example.com" })).await.0, 202);
    assert_eq!(b.count("SELECT count(*) FROM federation_peers WHERE blocked").await, 1);
    assert_eq!(b.count("SELECT count(*) FROM federation_block_notices WHERE state = 'proposed'").await, 0);

    assert_eq!(a.env.delete(&format!("{BLOCKS}/{}", c.fqdn), Some(a.admin)).await, StatusCode::NO_CONTENT);
    assert_eq!(a.env.delete(&format!("{BLOCKS}/{}", c.fqdn), Some(a.admin)).await, StatusCode::NOT_FOUND);
    assert_eq!(a.state(&ac).await, "revoked", "unblocking restores no link");
    for node in [a, b, c, d] {
        node.teardown().await;
    }
}

// ---- administration -------------------------------------------------------------------------------------------------

#[tokio::test]
async fn admin_routes_ask_for_the_role_and_for_a_step_up() {
    let dns = Dns::start().await;
    let a = platform(&dns).await;
    let others = [a.env.user("anna", "utente").await, a.env.user("adam", "amministratore").await];
    let manifests = a.env.registry.manifests();
    let manifest = manifests.iter().find(|m| m.module.module.name == "federation").unwrap();
    let step_up = [
        "update_federation_settings",
        "create_federation_link",
        "accept_federation_link",
        "delete_federation_link",
        "create_federation_block",
        "delete_federation_block",
        "confirm_federation_notice",
        "rotate_federation_key",
        "activate_federation_key",
        "compromise_federation_key",
    ];
    let mut checked = 0;
    for route in manifest.api.routes.iter().filter(|r| r.path.starts_with("/admin/federation/")) {
        let method = format!("{:?}", route.method).to_uppercase();
        let path = route.path.replace("{id}", &Uuid::new_v4().to_string()).replace("{fqdn}", "peer.example.com");
        let body = json!({"accept_solo_joins": true, "fqdn": "peer.example.com", "mode": "one_way", "kid": "unknown"});
        let request = |who: Option<Uuid>| {
            let mut request = Request::builder()
                .method(method.as_str())
                .uri(format!("/api/v1{path}"))
                .header(header::CONTENT_TYPE, "application/json");
            if let Some(user) = who {
                request = request.header(header::AUTHORIZATION, format!("Bearer {}", a.env.access_token(user)));
            }
            request.body(Body::from(body.to_string())).unwrap()
        };
        assert_eq!(a.env.send(request(None)).await.0, StatusCode::UNAUTHORIZED, "{method} {path}");
        for user in others {
            assert_eq!(a.env.send(request(Some(user))).await.0, StatusCode::FORBIDDEN, "{method} {path}");
        }
        let (status, _, answer) = a.env.send(request(Some(a.admin))).await;
        if step_up.contains(&route.id.as_str()) {
            assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}: {answer}");
            assert!(answer.to_string().contains("step_up"), "{answer}");
        } else {
            assert_ne!(status, StatusCode::FORBIDDEN, "{method} {path}: {answer}");
        }
        checked += 1;
    }
    assert_eq!(checked, 19);
    assert_eq!(a.count("SELECT count(*) FROM federation_links").await, 0);

    // the same setting through the platform settings
    let patch = json!({ "federation_accept_solo_joins": true });
    let (status, body) = a.env.patch("/admin/config", Some(a.admin), patch).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(a.get("/admin/federation/settings").await["accept_solo_joins"], true);
    assert_eq!(a.env.get("/federation/instance", None).await.1["accepts"]["solo_joins"], true);
    a.teardown().await;
}

// ---- origin side search and shared spaces ---------------------------------------------------------------------------

// ---- links between solo instances -----------------------------------------------------------------------------------

#[tokio::test]
async fn two_solo_instances_link_in_two_ways_and_search_each_other() {
    let dns = Dns::start().await;
    let (a, b, p) = (solo(&dns).await, solo(&dns).await, platform(&dns).await);
    for (node, slug) in [(&a, "from-a"), (&b, "from-b")] {
        primary(node, node.admin).await;
        let blog: Uuid = sqlx::query_scalar("SELECT primary_blog_id FROM platform_config WHERE id = 1")
            .fetch_one(&node.env.pool)
            .await
            .unwrap();
        publish(node, blog, node.admin, slug, "needle", 1, "").await;
    }
    let settings = "/admin/federation/settings";
    let create = json!({ "fqdn": b.fqdn, "mode": "two_way" });

    // off by default
    assert_eq!(b.get(settings).await["accept_solo_joins"], false);
    let (status, body) = a.post(LINKS, create.clone()).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("peer_refused")), "{body}");
    assert!(body.to_string().contains("solo_joins_closed"), "{body}");
    assert_eq!(a.count("SELECT count(*) FROM federation_links").await, 0);
    assert_eq!(b.count("SELECT count(*) FROM federation_links").await, 0);
    assert!(shared_slugs(&a).await.is_empty());

    let (status, body) = b.env.patch(settings, Some(b.admin), json!({ "accept_solo_joins": true })).await;
    assert_eq!((status, &body["accept_solo_joins"]), (StatusCode::OK, &json!(true)), "{body}");
    let document = b.env.get("/federation/instance", None).await.1;
    assert_eq!(document["accepts"], json!({ "platform_links": false, "solo_joins": true }));

    // the setting admits no platform, not even one that declares itself as solo
    let (status, body) = p.post(LINKS, create.clone()).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::FORBIDDEN, Some("kind_not_allowed")), "{body}");
    for (mode, kind) in [("one_way", "platform"), ("two_way", "platform"), ("two_way", "solo")] {
        let body = json!({ "link_id": Uuid::new_v4(), "mode": mode, "kind": kind });
        let (status, answer) = p.signed(&b, Method::POST, "/api/v1/federation/links", body).await;
        assert_eq!((status, answer["code"].as_str()), (403, Some("kind_not_allowed")), "{answer}");
    }
    // and a solo cannot ask a solo for one way
    let body = json!({ "link_id": Uuid::new_v4(), "mode": "one_way", "kind": "solo" });
    let (status, answer) = a.signed(&b, Method::POST, "/api/v1/federation/links", body).await;
    assert_eq!((status, answer["code"].as_str()), (403, Some("kind_not_allowed")), "{answer}");

    let id = a.request(&b, "two_way").await;
    assert_eq!(b.state(&id).await, "pending_in", "the setting accepts nothing by itself");
    assert!(shared_slugs(&b).await.is_empty());
    let (status, body) = b.act(&id, "accept", json!({ "mode": "one_way" })).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::FORBIDDEN, Some("kind_not_allowed")), "{body}");
    b.accept(&id, "two_way").await;
    a.reconcile().await;
    for node in [&a, &b] {
        assert_eq!(node.state(&id).await, "active");
        assert_eq!(node.effective(&id).await, Some((true, true)));
    }
    assert_eq!(shared_slugs(&a).await, ["home"]);
    assert_eq!(shared_slugs(&b).await, ["home"]);

    // the public search of each side returns the posts of the other
    for (node, peer, slug) in [(&a, &b, "from-b"), (&b, &a, "from-a")] {
        let (status, body) = node.env.get("/federation/search?q=needle", None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let items = body["items"].as_array().unwrap();
        assert_eq!((items.len(), &body["partial"]), (1, &json!([])), "{body}");
        assert_eq!(items[0]["source"], peer.fqdn.as_str());
        assert!(items[0]["url"].as_str().unwrap().ends_with(slug), "{body}");
    }

    assert_eq!(b.act(&id, "revoke", json!({})).await.0, StatusCode::OK);
    for node in [&a, &b] {
        assert_eq!(node.state(&id).await, "revoked");
        assert_eq!(node.effective(&id).await, None);
        let (status, body) = node.env.get("/federation/search?q=needle", None).await;
        assert_eq!((status, &body["items"], &body["partial"]), (StatusCode::OK, &json!([]), &json!([])), "{body}");
    }
    refused(&a, &b, 403, "link_inactive").await;
    refused(&b, &a, 403, "link_inactive").await;
    for node in [a, b, p] {
        node.teardown().await;
    }
}

#[tokio::test]
async fn a_solo_receiver_stops_accepting_when_the_setting_goes_off() {
    let dns = Dns::start().await;
    let (a, b) = (solo(&dns).await, solo(&dns).await);
    open_to_solo(&b).await;
    let id = a.request(&b, "two_way").await;
    let off = json!({ "federation_accept_solo_joins": false });
    let (status, body) = b.env.patch("/admin/config", Some(b.admin), off).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = b.act(&id, "accept", json!({ "mode": "two_way" })).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("solo_joins_closed")), "{body}");
    assert_eq!(b.state(&id).await, "pending_in");
    a.teardown().await;
    b.teardown().await;
}

const SEARCH: &str = "/api/v1/federation/search/posts";
const SPACES: &str = "/api/v1/federation/spaces";

/// A signed GET of `from` to `to` with a raw, already encoded query.
async fn fetch(from: &Node, to: &Node, path: &str, query: &str) -> (u16, Value) {
    let query = Some(query).filter(|q| !q.is_empty());
    let request = PeerRequest { method: Method::GET, path, query, body: Bytes::new() };
    let response = client::send(&from.env.state, &to.fqdn, request).await.unwrap();
    assert!(response.body.len() < client::MAX_RESPONSE_BYTES);
    (response.status.as_u16(), serde_json::from_slice(&response.body).unwrap_or(Value::Null))
}

/// The post slugs (last segment of the URL) that `from` finds on `to`.
async fn found(from: &Node, to: &Node, query: &str) -> Vec<String> {
    let (status, body) = fetch(from, to, SEARCH, query).await;
    assert_eq!(status, 200, "{query}: {body}");
    let items: Vec<noct_federation::wire::RemotePost> = serde_json::from_value(body).unwrap();
    items.iter().map(|p| p.url.rsplit('/').next().unwrap().to_string()).collect()
}

/// Both signed routes refuse `from` with this status and code.
async fn refused(from: &Node, to: &Node, status: u16, code: &str) {
    for (path, query) in [(SEARCH, "q=needle"), (SPACES, "")] {
        let (got, body) = fetch(from, to, path, query).await;
        assert_eq!((got, body["code"].as_str()), (status, Some(code)), "{path}: {body}");
    }
}

async fn space(node: &Node, slug: &str, owner: Uuid) -> Uuid {
    node.env.blog(slug, owner, "public").await
}

async fn share(node: &Node, slug: &str, owner: Uuid, shared: bool) {
    let path = format!("/blogs/{slug}/federation");
    let (status, body) = node.env.put(&path, Some(owner), json!({ "shared": shared })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// A post published `age` hours ago; `change` is applied afterwards.
async fn publish(node: &Node, blog: Uuid, author: Uuid, slug: &str, content: &str, age: i32, change: &str) {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO posts (blog_id, author_id, author_display_name, translation_group_id, title, slug, content,
                            status, published_at)
         VALUES ($1, $2, 'Stale name', gen_random_uuid(), $3, $3, $4, 'published', now() - make_interval(hours => $5))
         RETURNING id",
    )
    .bind(blog)
    .bind(author)
    .bind(slug)
    .bind(content)
    .bind(age)
    .fetch_one(&node.env.pool)
    .await
    .unwrap();
    if !change.is_empty() {
        sqlx::query(&format!("UPDATE posts SET {change} WHERE id = $1"))
            .bind(id)
            .execute(&node.env.pool)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn only_peers_that_this_instance_shares_with_can_search() {
    let dns = Dns::start().await;
    let (a, b, c) = (platform(&dns).await, platform(&dns).await, platform(&dns).await);
    for node in [&a, &b] {
        let blog = space(node, "space", node.admin).await;
        share(node, "space", node.admin, true).await;
        publish(node, blog, node.admin, "hello", "needle", 1, "").await;
    }
    refused(&b, &a, 403, "link_inactive").await;
    let pending = a.request(&b, "one_way").await;
    refused(&b, &a, 403, "link_inactive").await;
    b.accept(&pending, "one_way").await;
    a.reconcile().await;

    // one way: the requester answers, the receiver does not
    assert_eq!(found(&b, &a, "q=needle").await, ["hello"]);
    assert_eq!(fetch(&b, &a, SPACES, "").await.0, 200);
    refused(&a, &b, 403, "link_inactive").await;
    refused(&c, &a, 403, "link_inactive").await;

    // revoked by the origin, then by the other side
    assert_eq!(a.act(&pending, "revoke", json!({})).await.0, StatusCode::OK);
    refused(&b, &a, 403, "link_inactive").await;
    let second = linked(&a, &b, "two_way").await;
    assert_eq!(found(&b, &a, "q=needle").await, ["hello"]);
    assert_eq!(found(&a, &b, "q=needle").await, ["hello"]);
    assert_eq!(b.act(&second, "revoke", json!({})).await.0, StatusCode::OK);
    refused(&b, &a, 403, "link_inactive").await;
    refused(&a, &b, 403, "link_inactive").await;

    linked(&a, &b, "one_way").await;
    assert_eq!(found(&b, &a, "q=needle").await, ["hello"]);
    assert_eq!(a.post(BLOCKS, json!({ "fqdn": b.fqdn })).await.0, StatusCode::CREATED);
    // every node runs on 127.0.0.1 with its own port, so the block covers `b` only
    refused(&b, &a, 403, "federation_forbidden").await;
    refused(&c, &a, 403, "link_inactive").await;
    for node in [a, b, c] {
        node.teardown().await;
    }
}

#[tokio::test]
async fn only_public_content_of_shared_spaces_is_sent() {
    let dns = Dns::start().await;
    let (a, b) = (platform(&dns).await, platform(&dns).await);
    linked(&a, &b, "one_way").await;
    let owner = a.env.user("owner", "utente").await;
    let good = space(&a, "good", owner).await;
    share(&a, "good", owner, true).await;
    publish(&a, good, owner, "visible", "needle", 2, "").await;
    for (slug, change) in [
        ("draft", "status = 'draft', published_at = NULL"),
        ("review", "status = 'pending_review', published_at = NULL"),
        ("scheduled", "published_at = now() + interval '1 day'"),
        ("undated", "published_at = NULL"),
        ("hidden", "is_hidden = true"),
        ("noindex", "search_indexing_enabled = false"),
    ] {
        publish(&a, good, owner, slug, "needle", 1, change).await;
    }
    let silent = space(&a, "silent", owner).await;
    publish(&a, silent, owner, "not-shared", "needle", 1, "").await;
    assert_eq!(found(&b, &a, "q=needle").await, ["visible"]);

    // every change applies to the next request
    for change in ["visibility = 'private'", "visibility = 'members'", "is_suspended = true", "deleted_at = now()"] {
        a.sql(&format!("UPDATE blogs SET {change} WHERE slug = 'good'")).await;
        assert!(found(&b, &a, "q=needle").await.is_empty(), "{change}");
        assert_eq!(fetch(&b, &a, SPACES, "").await.1, json!([]), "{change}");
        a.sql("UPDATE blogs SET visibility = 'public', is_suspended = false, deleted_at = NULL").await;
    }
    assert_eq!(found(&b, &a, "q=needle").await, ["visible"]);
    share(&a, "good", owner, false).await;
    assert!(found(&b, &a, "q=needle").await.is_empty());
    assert_eq!(fetch(&b, &a, SPACES, "").await.1, json!([]));
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn items_carry_only_the_public_fields() {
    let dns = Dns::start().await;
    let (a, b) = (platform(&dns).await, platform(&dns).await);
    linked(&a, &b, "one_way").await;
    let owner = a.env.user("owner", "utente").await;
    let blog = space(&a, "journal", owner).await;
    share(&a, "journal", owner, true).await;
    a.sql("UPDATE blogs SET title = E'A\\n  journal\\u202E' WHERE slug = 'journal'").await;
    let content = "## Head\n\nA needle in [text](https://evil.example/) ![x](https://img.example/s.png)\n\n<img src=x>";
    publish(&a, blog, owner, "entry", content, 1, "cover_image_url = 'https://img.example/c.png'").await;
    // a custom domain never appears: the URL stays on the instance
    sqlx::query(
        "UPDATE users SET verified_domain = 'blog.example.org', post_author_name_style = 'verified_domain'
         WHERE id = $1",
    )
    .bind(owner)
    .execute(&a.env.pool)
    .await
    .unwrap();

    let (status, body) = fetch(&b, &a, SEARCH, "q=needle&unknown=1").await;
    assert_eq!(status, 200, "{body}");
    let item = &body[0];
    let post: Uuid = sqlx::query_scalar("SELECT id FROM posts").fetch_one(&a.env.pool).await.unwrap();
    let base = format!("https://{}/api/v1/federation", a.fqdn);
    let space = json!({"id": format!("{base}/spaces/{blog}"), "slug": "journal", "title": "A journal", "kind": "blog"});
    let published_at = item["published_at"].clone();
    assert!(published_at.is_string());
    assert_eq!(
        body,
        json!([{
            "id": format!("{base}/posts/{post}"), "space": space, "title": "entry",
            "excerpt": "Head A needle in text", "author_display_name": "blog.example.org", "locale": item["locale"],
            "published_at": published_at,
            // development switch: plain http
            "url": format!("http://{}/journal/entry", a.fqdn),
        }])
    );
    assert_eq!(fetch(&b, &a, SPACES, "").await.1, json!([space]));

    // the same name as the public view, never the stored one
    let author = || async { fetch(&b, &a, SEARCH, "q=needle").await.1[0]["author_display_name"].clone() };
    a.sql("UPDATE users SET post_author_name_style = 'username'").await;
    assert_eq!(author().await, "owner");
    a.sql("UPDATE blogs SET default_author_display_name = 'Editorial desk'").await;
    assert_eq!(author().await, "Editorial desk");
    a.env.member(blog, owner, "co_autore").await;
    a.sql("UPDATE blog_memberships SET author_display_name = 'Pen name'").await;
    assert_eq!(author().await, "Pen name");
    let all = fetch(&b, &a, SEARCH, "q=needle").await.1.to_string();
    assert!(!all.contains("@example.com") && !all.contains("owner"), "{all}");
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn queries_are_literal_and_bounded() {
    let dns = Dns::start().await;
    let (a, b) = (platform(&dns).await, platform(&dns).await);
    linked(&a, &b, "one_way").await;
    let blog = space(&a, "space", a.admin).await;
    share(&a, "space", a.admin, true).await;
    publish(&a, blog, a.admin, "percent", r"100% a_b c\d", 30, "").await;
    for n in 0..24 {
        publish(&a, blog, a.admin, &format!("p{n:02}"), "common 100 axb", n + 1, "").await;
    }
    assert_eq!(found(&b, &a, "q=100%25").await, ["percent"]);
    assert_eq!(found(&b, &a, "q=a_b").await, ["percent"]);
    assert_eq!(found(&b, &a, "q=c%5Cd").await, ["percent"]);
    assert_eq!(found(&b, &a, "q=%25").await, ["percent"]);

    let all = found(&b, &a, "q=common").await;
    assert_eq!((all.len(), all[0].as_str()), (20, "p00"), "newest first");
    assert_eq!(found(&b, &a, "q=common&limit=1000").await.len(), 20);
    assert_eq!(found(&b, &a, "q=common&limit=0").await, ["p00"]);
    assert_eq!(found(&b, &a, "q=common&limit=2&offset=1").await, ["p01", "p02"]);
    assert_eq!(found(&b, &a, "q=common&offset=-5&limit=1").await, ["p00"]);
    assert!(found(&b, &a, "q=common&offset=1001").await.is_empty());
    assert!(found(&b, &a, &format!("q={}", "x".repeat(200))).await.is_empty());
    assert_eq!(found(&b, &a, "q=%20common%20&limit=1").await, ["p00"]);

    let long = format!("q={}", "x".repeat(201));
    for query in ["", "q=", "q=%20%20", "q=a%00b", &long, "q=common&limit=x", "q=common&offset=99999999999999999999"] {
        let (status, body) = fetch(&b, &a, SEARCH, query).await;
        assert_eq!((status, body["code"].as_str()), (400, Some("invalid_request")), "{query}: {body}");
    }

    for slug in ["alpha", "beta"] {
        space(&a, slug, a.admin).await;
        share(&a, slug, a.admin, true).await;
    }
    let slugs = |body: Value| body.as_array().unwrap().iter().map(|s| s["slug"].clone()).collect::<Vec<_>>();
    assert_eq!(slugs(fetch(&b, &a, SPACES, "").await.1), ["alpha", "beta", "space"]);
    assert_eq!(slugs(fetch(&b, &a, SPACES, "limit=1&offset=1").await.1), ["beta"]);
    assert_eq!(fetch(&b, &a, SPACES, "offset=10001").await.1, json!([]));
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn a_solo_instance_links_its_primary_space_at_the_site_root() {
    let dns = Dns::start().await;
    let (a, b) = (solo(&dns).await, platform(&dns).await);
    primary(&a, a.admin).await;
    open_to_solo(&b).await;
    linked(&a, &b, "one_way").await;
    let home: Uuid =
        sqlx::query_scalar("SELECT id FROM blogs WHERE slug = 'home'").fetch_one(&a.env.pool).await.unwrap();
    publish(&a, home, a.admin, "root", "needle", 1, "").await;
    let other = space(&a, "other", a.admin).await;
    share(&a, "other", a.admin, true).await;
    publish(&a, other, a.admin, "side", "needle", 2, "").await;

    let (status, body) = fetch(&b, &a, SEARCH, "q=needle").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body[0]["url"], format!("http://{}/post/root", a.fqdn));
    assert_eq!(body[1]["url"], format!("http://{}/other/side", a.fqdn));
    refused(&a, &b, 403, "link_inactive").await;
    a.teardown().await;
    b.teardown().await;
}
