//! Directory: registration, caps, signed snapshot and housekeeping on the authority; registration
//! client, verified copy, administration view and takeover on the other instances.
//!
//! Real instances and fake peers on the loopback interface with a fake DNS server. All names and keys
//! are synthetic.

mod common;

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::State,
    http::{Method, Request, StatusCode, header},
    routing::get,
};
use common::*;
use noct_core::Timestamp;
use noct_core::{AppState, ConfigValue, bus::Message};
use noct_directory::{jobs, snapshot, store};
use noct_federation::{
    client::{self, PeerRequest},
    directory_client,
    directory_format::{self, Entry, EntryKind, EntryStatus, SignedSnapshot, Snapshot},
    directory_replica,
    peers::PeerKey,
    store::By,
};
use noct_security::fedkey::{InstanceKey, PublicKey};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use tokio::{
    net::{TcpListener, UdpSocket},
    sync::{Semaphore, SemaphorePermit},
};

const SECRETS_KEY: &str = "synthetic-federation-secrets-key-0123456789";
const REGISTER: &str = "/api/v1/federation/authority/registrations";
const DELIST: &str = "/api/v1/federation/authority/registrations/self";
const SNAPSHOT: &str = "/federation/authority/snapshot";
const BLOCKS: &str = "/admin/federation/blocks";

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

/// A served instance.
struct Node {
    env: Env,
    fqdn: String,
}

async fn node(dns: &Dns, modules: &[&str], mode: &str, publish_key: bool) -> Node {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fqdn = listener.local_addr().unwrap().to_string();
    let env = setup(modules, &[("NOCT_FEDERATION_ALLOW_PRIVATE", "true"), ("NOCT_DEPLOYMENT_MODE", mode)]).await;
    let mut config = (*env.state.config).clone();
    config.secrets_key = Some(SECRETS_KEY.into());
    config.instance_fqdn = fqdn.clone();
    config.dns_server = Some(dns.addr.clone());
    let mut state = env.state.clone().with_env_config(config.clone());
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    let env = Env { app, state, ..env };
    noct_federation::keys::ensure_first_key(&env.state).await.unwrap();
    if publish_key {
        let public: String =
            sqlx::query_scalar("SELECT public_key FROM federation_keys").fetch_one(&env.pool).await.unwrap();
        dns.add(&PublicKey::from_base64url(&public).unwrap().to_txt_record());
    }
    let served = env.app.clone();
    tokio::spawn(async move { axum::serve(listener, served).await.unwrap() });
    Node { env, fqdn }
}

async fn authority(dns: &Dns) -> Node {
    node(dns, &["federation", "directory"], "platform", true).await
}

async fn member(dns: &Dns, mode: &str) -> Node {
    node(dns, &["federation"], mode, true).await
}

impl Node {
    /// A signed request of this instance to `to`.
    async fn signed(&self, to: &Node, method: Method, path: &str, body: Value) -> (u16, Value) {
        let body = if body.is_null() { Bytes::new() } else { Bytes::from(body.to_string()) };
        let request = PeerRequest { method, path, query: None, body };
        let response = client::send(&self.env.state, &to.fqdn, request).await.unwrap();
        (response.status.as_u16(), serde_json::from_slice(&response.body).unwrap_or(Value::Null))
    }

    async fn register(&self, to: &Node, body: Value) -> (u16, Value) {
        self.signed(to, Method::POST, REGISTER, body).await
    }

    async fn count(&self, query: &str) -> i64 {
        sqlx::query_scalar(query).fetch_one(&self.env.pool).await.unwrap()
    }

    async fn sql(&self, statement: &str) {
        sqlx::query(statement).execute(&self.env.pool).await.unwrap();
    }

    async fn audits(&self, action: &str) -> i64 {
        self.count(&format!("SELECT count(*) FROM audit_log WHERE action = '{action}'")).await
    }

    /// Publishes if needed, then reads the public snapshot and verifies it with the instance keys.
    async fn snapshot(&self) -> Snapshot {
        snapshot::publish(&self.env.state).await.unwrap();
        self.served().await
    }

    async fn served(&self) -> Snapshot {
        let (status, body) = self.env.get(SNAPSHOT, None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let signed: SignedSnapshot = serde_json::from_value(body).unwrap();
        let (_, document) = self.env.get("/federation/instance", None).await;
        let keys: Vec<PeerKey> = serde_json::from_value(document["keys"].clone()).unwrap();
        signed.verify(&keys, true).unwrap()
    }

    async fn listed(&self) -> Vec<String> {
        self.snapshot().await.entries.into_iter().map(|e| e.fqdn).collect()
    }

    async fn teardown(self) {
        self.env.teardown().await;
    }
}

/// A fake instance that serves only its instance document.
#[derive(Clone)]
struct Fake {
    fqdn: String,
    document: Arc<Mutex<Value>>,
}

async fn fake(dns: &Dns) -> Fake {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fqdn = listener.local_addr().unwrap().to_string();
    let key = InstanceKey::from_seed(&[7; 32]).public_key();
    dns.add(&key.to_txt_record());
    let document = Arc::new(Mutex::new(json!({
        "fqdn": fqdn, "kind": "platform", "name": "Fake", "protocol_versions": [1], "software_version": "9.9",
        "keys": [{ "kid": key.kid(), "pub": key.to_base64url() }],
    })));
    let handler = |State(d): State<Arc<Mutex<Value>>>| async move { Json(d.lock().unwrap().clone()) };
    let app = Router::new().route("/api/v1/federation/instance", get(handler)).with_state(document.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Fake { fqdn, document }
}

fn entry(fqdn: &str) -> Entry {
    let key = InstanceKey::from_seed(&[7; 32]).public_key();
    Entry {
        fqdn: fqdn.into(),
        kind: EntryKind::Platform,
        name: "Synthetic".into(),
        description: String::new(),
        languages: vec![],
        protocol_versions: vec![1],
        keys: vec![PeerKey { kid: key.kid(), r#pub: key.to_base64url(), not_after: None }],
        dnssec: None,
        software_version: "0.0.1".into(),
        status: EntryStatus::Active,
        last_verified_at: "2026-01-01T00:00:00Z".parse().unwrap(),
    }
}

async fn add(node: &Node, fqdn: &str, max: i64) -> Result<(), u16> {
    store::register(&node.env.state, &By::system(), &entry(fqdn), max).await.map_err(|e| e.status.as_u16())
}

const ENTRIES: &str = "SELECT count(*) FROM directory_entries";

#[tokio::test]
async fn a_platform_registers_updates_and_delists_itself() {
    let dns = Dns::start().await;
    let (hub, a) = (authority(&dns).await, member(&dns, "platform").await);
    // the listed name is the signer, never a field of the body
    let body = json!({ "fqdn": "victim.example.com", "description": " Hello\u{202e}\n world ",
        "languages": ["it", "en", "it"] });
    let (status, answer) = a.register(&hub, body).await;
    assert_eq!((status, answer["fqdn"].as_str()), (200, Some(a.fqdn.as_str())), "{answer}");
    let first = hub.snapshot().await;
    assert_eq!((first.authority.as_str(), first.entries.len()), (hub.fqdn.as_str(), 1));
    let listed = &first.entries[0];
    assert_eq!(listed.fqdn, a.fqdn);
    assert_eq!((listed.description.as_str(), listed.languages.join(",")), ("Hello world", "it,en".to_string()));
    assert_eq!((listed.status, listed.protocol_versions.as_slice()), (EntryStatus::Active, [1].as_slice()));
    assert!(!listed.software_version.is_empty() && !listed.keys.is_empty());

    for bad in [
        json!({ "description": "a".repeat(301) }),
        json!({ "description": 1 }),
        json!({ "languages": vec!["it"; 11] }),
        json!({ "languages": ["<x>"] }),
        json!({ "languages": "it" }),
    ] {
        assert_eq!(a.register(&hub, bad.clone()).await.0, 400, "{bad}");
    }

    // an update replaces the entry and works without a body
    assert_eq!(a.register(&hub, Value::Null).await.0, 200);
    assert_eq!(hub.count(ENTRIES).await, 1);
    let second = hub.snapshot().await;
    assert_eq!((second.entries[0].description.as_str(), second.seq), ("", first.seq + 1));

    assert_eq!(a.signed(&hub, Method::DELETE, DELIST, Value::Null).await.0, 204);
    assert_eq!(a.signed(&hub, Method::DELETE, DELIST, Value::Null).await.0, 204);
    assert!(hub.listed().await.is_empty());
    assert_eq!((hub.audits("directory.registered").await, hub.audits("directory.delisted").await), (2, 1));
    for n in [hub, a] {
        n.teardown().await;
    }
}

#[tokio::test]
async fn signed_routes_reject_unsigned_requests() {
    let dns = Dns::start().await;
    let hub = authority(&dns).await;
    let manifests = hub.env.registry.manifests();
    let manifest = manifests.iter().find(|m| m.module.module.name == "directory").unwrap();
    let mut checked = 0;
    for route in &manifest.api.routes {
        // administration routes ask for a session
        if route.path.starts_with("/admin/") {
            let method = format!("{:?}", route.method).to_uppercase();
            let request = Request::builder()
                .method(method.as_str())
                .uri(format!("/api/v1{}", route.path))
                .body(Body::empty())
                .unwrap();
            let (status, _, body) = hub.env.send(request).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {}: {body}", route.path);
            continue;
        }
        assert!(route.path.starts_with("/federation/authority/"), "{}", route.path);
        if route.path == SNAPSHOT {
            continue;
        }
        let method = format!("{:?}", route.method).to_uppercase();
        let request = Request::builder()
            .method(method.as_str())
            .uri(format!("/api/v1{}", route.path))
            .header("notturni-federation-version", "1")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let (status, _, body) = hub.env.send(request).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {}: {body}", route.path);
        assert_eq!(body["code"], "federation_unauthorized");
        checked += 1;
    }
    assert_eq!(checked, 2);
    assert_eq!(hub.count(ENTRIES).await, 0);
    hub.teardown().await;
}

#[tokio::test]
async fn solo_instances_and_unverifiable_signers_are_refused() {
    let dns = Dns::start().await;
    let (hub, alone) = (authority(&dns).await, member(&dns, "solo").await);
    let (status, body) = alone.register(&hub, Value::Null).await;
    assert_eq!((status, body["code"].as_str()), (403, Some("kind_not_allowed")), "{body}");
    // its key is not in DNS
    let hidden = node(&dns, &["federation"], "platform", false).await;
    let (status, body) = hidden.register(&hub, Value::Null).await;
    assert_eq!((status, body["code"].as_str()), (401, Some("federation_unauthorized")), "{body}");
    assert_eq!(hub.count(ENTRIES).await, 0);
    for n in [hub, alone, hidden] {
        n.teardown().await;
    }
}

#[tokio::test]
async fn a_solo_authority_and_a_disabled_module_are_inactive() {
    let dns = Dns::start().await;
    let hub = node(&dns, &["federation", "directory"], "solo", true).await;
    noct_directory::startup::run(hub.env.state.clone()).await.unwrap();
    assert_eq!(snapshot::publish(&hub.env.state).await.unwrap(), None);
    // an entry that is due stays untouched
    hub.sql(
        "INSERT INTO directory_entries (fqdn, domain, name, languages, protocol_versions, keys, last_verified_at,
                checked_at)
         VALUES ('a.example.com', 'example.com', 'A', '[]', '[1]', '[]', now(), now() - interval '2 days')",
    )
    .await;
    let message = Message {
        kind: noct_core::bus::Kind::Job,
        subject: "directory.housekeeping".into(),
        id: "synthetic".into(),
        payload: json!({}),
        delivered: 1,
    };
    jobs::housekeeping(hub.env.state.clone(), message).await.unwrap();
    assert_eq!(
        hub.count("SELECT count(*) FROM directory_entries WHERE checked_at < now() - interval '1 day'").await,
        1
    );
    assert_eq!(hub.count("SELECT count(*) FROM directory_snapshots").await, 0);
    let a = member(&dns, "platform").await;
    assert_eq!(a.register(&hub, Value::Null).await.0, 404);
    assert_eq!(a.signed(&hub, Method::DELETE, DELIST, Value::Null).await.0, 404);
    assert_eq!(hub.env.get(SNAPSHOT, None).await.0, StatusCode::NOT_FOUND);
    // module off: no route at all
    assert_eq!(a.env.get(SNAPSHOT, None).await.0, StatusCode::NOT_FOUND);
    for n in [hub, a] {
        n.teardown().await;
    }
}

#[tokio::test]
async fn a_blocked_instance_leaves_and_returns_only_with_a_new_registration() {
    let dns = Dns::start().await;
    let (hub, a) = (authority(&dns).await, member(&dns, "platform").await);
    let admin = hub.env.user("root", "super_admin").await;
    assert_eq!(a.register(&hub, Value::Null).await.0, 200);
    assert_eq!(hub.listed().await, std::slice::from_ref(&a.fqdn));

    let (status, body) = hub.env.post(BLOCKS, Some(admin), json!({ "fqdn": a.fqdn })).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(a.register(&hub, Value::Null).await.0, 403);
    assert_eq!(add(&hub, &a.fqdn, 5).await, Err(403));
    // unblocked before any job ran: the entry must not come back
    assert_eq!(hub.env.delete(&format!("{BLOCKS}/{}", a.fqdn), Some(admin)).await, StatusCode::NO_CONTENT);
    assert!(hub.listed().await.is_empty());
    assert_eq!((hub.count(ENTRIES).await, hub.audits("directory.removed").await), (0, 1));

    assert_eq!(a.register(&hub, Value::Null).await.0, 200);
    assert_eq!(hub.listed().await, std::slice::from_ref(&a.fqdn));
    // a block also removes the entry in the housekeeping job
    hub.env.post(BLOCKS, Some(admin), json!({ "fqdn": a.fqdn })).await;
    jobs::run_housekeeping(&hub.env.state).await.unwrap();
    assert_eq!(hub.count(ENTRIES).await, 0);
    for n in [hub, a] {
        n.teardown().await;
    }
}

#[tokio::test]
async fn the_cap_per_registrable_domain_holds_under_concurrency() {
    let dns = Dns::start().await;
    let hub = authority(&dns).await;
    let mut tasks = tokio::task::JoinSet::new();
    for i in 0..12 {
        let state: AppState = hub.env.state.clone();
        tasks.spawn(async move {
            let e = entry(&format!("n{i}.example.com"));
            store::register(&state, &By::system(), &e, 3).await.map_err(|e| (e.status.as_u16(), e.code))
        });
    }
    let results = tasks.join_all().await;
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 3);
    assert!(results.iter().filter_map(|r| r.as_ref().err()).all(|e| *e == (409, Some("domain_limit"))));
    // another domain has its own count; an update is never refused
    assert_eq!(add(&hub, "other.example.org", 3).await, Ok(()));
    let known: String = sqlx::query_scalar("SELECT fqdn FROM directory_entries WHERE domain = 'example.com' LIMIT 1")
        .fetch_one(&hub.env.pool)
        .await
        .unwrap();
    assert_eq!(add(&hub, &known, 1).await, Ok(()));
    assert_eq!(add(&hub, "new.example.com", 3).await, Err(409));
    hub.teardown().await;
}

#[tokio::test]
async fn snapshots_are_signed_numbered_and_pruned() {
    let dns = Dns::start().await;
    let hub = authority(&dns).await;
    // published at startup or now; unchanged entries publish nothing
    let first = hub.snapshot().await;
    assert_eq!((first.previous_authority.as_deref(), first.entries.len()), (None, 0));
    assert_eq!((first.expires_at - first.generated_at).whole_days(), 7);
    assert_eq!(snapshot::publish(&hub.env.state).await.unwrap(), None);

    let body: String = sqlx::query_scalar("SELECT body FROM directory_snapshots ORDER BY seq DESC LIMIT 1")
        .fetch_one(&hub.env.pool)
        .await
        .unwrap();
    add(&hub, "a.example.com", 5).await.unwrap();
    let second = hub.snapshot().await;
    assert_eq!((second.seq, second.entries.len()), (first.seq + 1, 1));
    use sha2::{Digest, Sha256};
    let hash: String = Sha256::digest(body.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(second.previous_sha256, Some(hash));

    // age alone renews it; only the newest 24 stay
    let mut last = second.seq;
    for _ in 0..30 {
        hub.sql("UPDATE directory_snapshots SET created_at = now() - interval '61 minutes'").await;
        let seq = snapshot::publish(&hub.env.state).await.unwrap().unwrap();
        assert_eq!(seq, last + 1);
        last = seq;
    }
    assert_eq!(hub.count("SELECT count(*) FROM directory_snapshots").await, 24);
    assert_eq!(hub.served().await.seq, last);

    // concurrent publishers produce one snapshot
    hub.sql("UPDATE directory_snapshots SET created_at = now() - interval '61 minutes'").await;
    let (x, y) = tokio::join!(snapshot::publish(&hub.env.state), snapshot::publish(&hub.env.state));
    assert_eq!([x.unwrap(), y.unwrap()].into_iter().flatten().collect::<Vec<_>>(), [last + 1]);
    hub.teardown().await;
}

#[tokio::test]
async fn a_snapshot_of_another_authority_can_be_imported_and_continued() {
    let dns = Dns::start().await;
    let hub = authority(&dns).await;
    add(&hub, "a.example.com", 5).await.unwrap();
    let mut other = hub.snapshot().await;
    other.authority = "old.example.com".into();
    other.entries.push(entry("b.example.com"));
    other.entries.push(entry(&hub.fqdn));
    let mut tx = store::begin(&hub.env.state.db).await.unwrap();
    assert_eq!(store::import_entries(&hub.env.state, &mut tx, &other).await.unwrap(), 1);
    tx.commit().await.unwrap();
    assert_eq!(hub.listed().await, ["a.example.com", "b.example.com"]);

    // what a takeover stores: the next snapshot names the previous authority and goes on
    other.seq = 100;
    sqlx::query("INSERT INTO directory_snapshots (seq, body, signature, kid) VALUES (100, $1, 'x', 'x')")
        .bind(serde_json::to_string(&other).unwrap())
        .execute(&hub.env.pool)
        .await
        .unwrap();
    for _ in 0..2 {
        let next = hub.snapshot().await;
        assert_eq!(next.previous_authority.as_deref(), Some("old.example.com"));
        assert!(next.seq >= 101);
        hub.sql("UPDATE directory_snapshots SET created_at = now() - interval '61 minutes'").await;
    }
    hub.teardown().await;
}

/// Makes every entry due again, with its failures started `days` days ago.
async fn due(hub: &Node, days: Option<i32>) {
    sqlx::query(
        "UPDATE directory_entries SET checked_at = now() - interval '25 hours',
                failing_since = coalesce(now() - make_interval(days => $1), failing_since)",
    )
    .bind(days)
    .execute(&hub.env.pool)
    .await
    .unwrap();
    jobs::run_housekeeping(&hub.env.state).await.unwrap();
}

async fn state_of(hub: &Node) -> Option<(String, bool)> {
    sqlx::query_as("SELECT status::text, failing_since IS NOT NULL FROM directory_entries")
        .fetch_optional(&hub.env.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn housekeeping_marks_after_seven_days_and_removes_after_thirty() {
    let dns = Dns::start().await;
    let hub = authority(&dns).await;
    let peer = fake(&dns).await;
    add(&hub, &peer.fqdn, 5).await.unwrap();
    // not due: nothing is fetched
    jobs::run_housekeeping(&hub.env.state).await.unwrap();
    let name = "SELECT count(*) FROM directory_entries WHERE name = 'Fake' AND software_version = '9.9'";
    assert_eq!(hub.count(name).await, 0);
    due(&hub, None).await;
    assert_eq!(hub.count(name).await, 1);

    // another document name: the verification fails
    peer.document.lock().unwrap()["fqdn"] = json!("other.example.com");
    due(&hub, None).await;
    assert_eq!(state_of(&hub).await, Some(("active".into(), true)));
    due(&hub, Some(8)).await;
    assert_eq!(state_of(&hub).await, Some(("unreachable".into(), true)));
    assert_eq!(hub.snapshot().await.entries[0].status, EntryStatus::Unreachable);

    // a success restores it
    peer.document.lock().unwrap()["fqdn"] = json!(peer.fqdn);
    due(&hub, None).await;
    assert_eq!(state_of(&hub).await, Some(("active".into(), false)));

    peer.document.lock().unwrap()["fqdn"] = json!("other.example.com");
    due(&hub, Some(31)).await;
    assert_eq!(state_of(&hub).await, None);
    assert_eq!(hub.audits("directory.removed").await, 1);
    hub.teardown().await;
}

#[tokio::test]
async fn housekeeping_removes_entries_that_are_no_longer_valid_at_once() {
    let dns = Dns::start().await;
    let hub = authority(&dns).await;
    let (solo, long) = (fake(&dns).await, fake(&dns).await);
    solo.document.lock().unwrap()["kind"] = json!("solo");
    long.document.lock().unwrap()["name"] = json!("n".repeat(121));
    for fqdn in [&solo.fqdn, &long.fqdn, &hub.fqdn] {
        add(&hub, fqdn, 5).await.unwrap();
    }
    due(&hub, None).await;
    assert_eq!(hub.count(ENTRIES).await, 0);
    assert_eq!(hub.audits("directory.removed").await, 3);
    hub.teardown().await;
}

// ---- client: registration, copy, administration and takeover ----------------------------------------------------------

const COPY: &str = "/federation/directory/snapshot";
const ADMIN: &str = "/admin/federation/directory";
const TAKEOVER: &str = "/admin/federation/directory/takeover";

impl Node {
    /// Changes the configuration of the federation module, as a restart with other variables would.
    fn configure(&mut self, values: &[(&str, ConfigValue)]) {
        let mut all = (*self.env.state.module_config).clone();
        let federation = all.get_mut("federation").unwrap();
        for (key, value) in values {
            federation.insert(key.to_string(), value.clone());
        }
        self.env.state.module_config = Arc::new(all);
        self.env.app = noct_api::app(&self.env.registry, &self.env.enabled, self.env.state.clone());
    }

    /// Points the instance to the authority `fqdn`, with or without the registration opt-in.
    fn follow(&mut self, fqdn: &str, register: bool) {
        self.configure(&[
            ("directory_url", ConfigValue::String(format!("http://{fqdn}"))),
            ("directory_register", ConfigValue::Bool(register)),
        ]);
    }

    async fn sync(&self) {
        directory_client::sync(&self.env.state, true).await.unwrap();
    }

    /// One update of the copy from the configured authority.
    async fn refresh(&self) -> Result<(), &'static str> {
        let authority = directory_client::authority(&self.env.state).unwrap().unwrap();
        directory_replica::refresh(&self.env.state, &authority).await
    }

    async fn copy(&self) -> (StatusCode, Value) {
        self.env.get(COPY, None).await
    }

    async fn registrations(&self) -> Vec<(String, bool, Option<String>)> {
        sqlx::query_as(
            "SELECT authority, registered_at IS NOT NULL, last_error FROM federation_directory_registrations
             ORDER BY authority",
        )
        .fetch_all(&self.env.pool)
        .await
        .unwrap()
    }
}

/// A fake authority: instance document, a snapshot answer chosen by the test, and a count of the
/// requests to its directory routes.
#[derive(Clone)]
struct FakeAuthority {
    fqdn: String,
    answer: Arc<Mutex<(u16, String)>>,
    hits: Arc<AtomicUsize>,
}

async fn fake_authority(dns: &Dns) -> FakeAuthority {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fqdn = listener.local_addr().unwrap().to_string();
    let key = InstanceKey::from_seed(&[7; 32]).public_key();
    dns.add(&key.to_txt_record());
    let document = json!({
        "fqdn": fqdn, "kind": "platform", "name": "Authority", "protocol_versions": [1],
        "keys": [{ "kid": key.kid(), "pub": key.to_base64url() }],
    });
    let fake = FakeAuthority { fqdn, answer: Arc::new(Mutex::new((503, String::new()))), hits: Arc::default() };
    let shared = fake.clone();
    let app = Router::new().route("/api/v1/federation/instance", get(move || async move { Json(document) })).fallback(
        move || async move {
            shared.hits.fetch_add(1, Ordering::SeqCst);
            let (status, body) = shared.answer.lock().unwrap().clone();
            (StatusCode::from_u16(status).unwrap(), body)
        },
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    fake
}

impl FakeAuthority {
    /// A valid snapshot of this authority.
    fn document(&self, seq: i64) -> Snapshot {
        let now = Timestamp::now().trunc_subsecs();
        Snapshot {
            v: 1,
            authority: self.fqdn.clone(),
            seq,
            generated_at: now,
            expires_at: now + time::Duration::days(7),
            previous_authority: None,
            previous_sha256: None,
            entries: vec![entry("a.example.com")],
        }
    }

    fn serve(&self, document: &Snapshot) {
        let key = InstanceKey::from_seed(&[7; 32]);
        let text = serde_json::to_string(document).unwrap();
        let signed = SignedSnapshot {
            signature: noct_security::snapshot::sign(&key, text.as_bytes()),
            kid: key.public_key().kid(),
            snapshot: text,
        };
        self.serve_raw(&signed);
    }

    fn serve_raw(&self, signed: &SignedSnapshot) {
        *self.answer.lock().unwrap() = (200, serde_json::to_string(signed).unwrap());
    }

    fn served(&self) -> SignedSnapshot {
        serde_json::from_str(&self.answer.lock().unwrap().1).unwrap()
    }
}

#[tokio::test]
async fn nothing_is_sent_without_the_opt_in_and_nothing_at_all_in_solo() {
    let dns = Dns::start().await;
    let fake = fake_authority(&dns).await;
    let (mut a, mut alone) = (member(&dns, "platform").await, member(&dns, "solo").await);
    // an empty URL: no request and no copy
    a.sync().await;
    assert_eq!(a.copy().await.0, StatusCode::NOT_FOUND);
    assert_eq!(fake.hits.load(Ordering::SeqCst), 0);

    alone.follow(&fake.fqdn, true);
    alone.sync().await;
    noct_federation::startup::run(alone.env.state.clone()).await.unwrap();
    let admin = alone.env.user("root", "super_admin").await;
    assert_eq!(alone.copy().await.0, StatusCode::NOT_FOUND);
    assert_eq!(alone.env.get(ADMIN, Some(admin)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(fake.hits.load(Ordering::SeqCst), 0);
    assert!(alone.registrations().await.is_empty());

    // without the opt-in the only request is the download of the copy
    a.follow(&fake.fqdn, false);
    fake.serve(&fake.document(1));
    a.sync().await;
    assert_eq!(fake.hits.load(Ordering::SeqCst), 1);
    assert!(a.registrations().await.is_empty());
    // not due: no new request
    directory_client::sync(&a.env.state, false).await.unwrap();
    assert_eq!(fake.hits.load(Ordering::SeqCst), 1);
    for n in [a, alone] {
        n.teardown().await;
    }
}

#[tokio::test]
async fn an_instance_registers_and_removes_its_entry_when_the_opt_in_ends() {
    let dns = Dns::start().await;
    let (hub, mut a) = (authority(&dns).await, member(&dns, "platform").await);
    a.follow(&hub.fqdn, true);
    a.configure(&[
        ("directory_description", ConfigValue::String("Synthetic platform".into())),
        ("directory_languages", ConfigValue::String("it, en".into())),
    ]);
    hub.snapshot().await;
    a.sync().await;
    assert_eq!(a.registrations().await, [(hub.fqdn.clone(), true, None)]);
    let listed = hub.snapshot().await.entries;
    assert_eq!((listed[0].description.as_str(), listed[0].languages.join(",")), ("Synthetic platform", "it,en".into()));
    assert_eq!(a.audits("federation.directory_registered").await, 1);
    // not due: the renewal waits a day
    directory_client::sync(&a.env.state, false).await.unwrap();
    assert_eq!(hub.audits("directory.registered").await, 1);

    a.follow(&hub.fqdn, false);
    a.sync().await;
    assert!(a.registrations().await.is_empty());
    assert_eq!(hub.count(ENTRIES).await, 0);

    // invalid texts are reported and never sent
    a.follow(&hub.fqdn, true);
    a.configure(&[("directory_languages", ConfigValue::String("<x>".into()))]);
    a.sync().await;
    assert_eq!(a.registrations().await, [(hub.fqdn.clone(), false, Some("config_invalid".into()))]);
    assert_eq!(hub.count(ENTRIES).await, 0);
    for n in [hub, a] {
        n.teardown().await;
    }
}

#[tokio::test]
async fn a_failed_removal_is_retried_and_does_not_stop_the_new_registration() {
    let dns = Dns::start().await;
    let old = fake_authority(&dns).await;
    let (hub, mut a) = (authority(&dns).await, member(&dns, "platform").await);
    *old.answer.lock().unwrap() = (200, "{}".into());
    a.follow(&old.fqdn, true);
    a.sync().await;
    *old.answer.lock().unwrap() = (503, r#"{"code":"federation_unavailable"}"#.into());

    a.follow(&hub.fqdn, true);
    a.sync().await;
    let rows = a.registrations().await;
    assert!(rows.contains(&(hub.fqdn.clone(), true, None)), "{rows:?}");
    assert!(rows.contains(&(old.fqdn.clone(), true, Some("federation_unavailable".into()))), "{rows:?}");

    *old.answer.lock().unwrap() = (204, String::new());
    directory_client::sync(&a.env.state, false).await.unwrap();
    assert_eq!(a.registrations().await, [(hub.fqdn.clone(), true, None)]);
    assert_eq!(a.audits("federation.directory_unregistered").await, 1);
    for n in [hub, a] {
        n.teardown().await;
    }
}

#[tokio::test]
async fn the_copy_accepts_only_newer_snapshots_signed_by_the_authority() {
    let dns = Dns::start().await;
    let fake = fake_authority(&dns).await;
    let mut a = member(&dns, "platform").await;
    a.follow(&fake.fqdn, false);
    assert_eq!(a.copy().await.0, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(a.refresh().await, Err("http_status"));

    fake.serve(&fake.document(5));
    assert_eq!(a.refresh().await, Ok(()));
    let first = fake.served();
    let (status, body) = a.copy().await;
    assert_eq!((status, body["stale"].as_bool()), (StatusCode::OK, Some(false)), "{body}");
    assert_eq!(body["snapshot"].as_str(), Some(first.snapshot.as_str()));
    assert_eq!(body["signature"].as_str(), Some(first.signature.as_str()));
    assert_eq!(body["authority"].as_str(), Some(fake.fqdn.as_str()));
    // the same snapshot again is fine
    assert_eq!(a.refresh().await, Ok(()));

    let mut changed = fake.document(5);
    changed.entries.clear();
    let mut expired = fake.document(9);
    expired.generated_at -= time::Duration::days(8);
    expired.expires_at -= time::Duration::days(8);
    let mut foreign = fake.document(9);
    foreign.authority = "other.example.com".into();
    for (document, reason) in [
        (fake.document(4), "rollback"),
        (changed, "seq_conflict"),
        (expired, "expired"),
        (foreign, "authority_mismatch"),
    ] {
        fake.serve(&document);
        assert_eq!(a.refresh().await, Err(reason));
    }
    fake.serve(&fake.document(9));
    let mut forged = fake.served();
    forged.snapshot.push(' ');
    fake.serve_raw(&forged);
    assert_eq!(a.refresh().await, Err("bad_signature"));
    *fake.answer.lock().unwrap() = (200, "x".repeat(directory_format::MAX_RESPONSE_BYTES + 1));
    assert_eq!(a.refresh().await, Err("too_large"));
    *fake.answer.lock().unwrap() = (200, "{}".into());
    assert_eq!(a.refresh().await, Err("malformed"));

    // the pin
    let other = InstanceKey::from_seed(&[8; 32]).public_key().to_base64url();
    a.configure(&[("directory_authority_key", ConfigValue::String(other))]);
    fake.serve(&fake.document(9));
    assert_eq!(a.refresh().await, Err("key_pin_mismatch"));
    a.sync().await;
    // every failure kept the copy
    assert_eq!(a.copy().await.1["snapshot"].as_str(), Some(first.snapshot.as_str()));
    let error: Option<String> =
        sqlx::query_scalar("SELECT last_error FROM federation_directory_sync").fetch_one(&a.env.pool).await.unwrap();
    assert_eq!(error.as_deref(), Some("key_pin_mismatch"));
    let pin = InstanceKey::from_seed(&[7; 32]).public_key().to_base64url();
    a.configure(&[("directory_authority_key", ConfigValue::String(pin))]);
    assert_eq!(a.refresh().await, Ok(()));

    // an expired copy is served as stale
    let mut old = fake.document(9);
    old.generated_at -= time::Duration::days(8);
    old.expires_at -= time::Duration::days(8);
    sqlx::query("UPDATE federation_directory_replica SET body = $1")
        .bind(serde_json::to_string(&old).unwrap())
        .execute(&a.env.pool)
        .await
        .unwrap();
    assert_eq!(a.copy().await.1["stale"].as_bool(), Some(true));

    // another configured authority starts its own numbering
    let next = fake_authority(&dns).await;
    next.serve(&next.document(1));
    a.follow(&next.fqdn, false);
    assert_eq!(a.refresh().await, Ok(()));
    assert_eq!(a.copy().await.1["authority"].as_str(), Some(next.fqdn.as_str()));
    a.teardown().await;
}

#[tokio::test]
async fn the_administrator_sees_the_status_without_blocked_instances() {
    let dns = Dns::start().await;
    let fake = fake_authority(&dns).await;
    let mut a = member(&dns, "platform").await;
    a.follow(&fake.fqdn, false);
    let mut document = fake.document(3);
    document.entries.push(entry("blocked.example.com"));
    fake.serve(&document);
    a.refresh().await.unwrap();
    // development names only are valid peers here, so the row is written directly
    a.sql("INSERT INTO federation_peers (fqdn, blocked) VALUES ('blocked.example.com', true)").await;

    let user = a.env.user("anna", "amministratore").await;
    assert_eq!(a.env.get(ADMIN, Some(user)).await.0, StatusCode::FORBIDDEN);
    let admin = a.env.user("root", "super_admin").await;
    let (status, body) = a.env.get(ADMIN, Some(admin)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["registration"]["status"], "disabled");
    assert_eq!(body["config"]["is_authority"], false);
    assert_eq!((body["replica"]["seq"].as_i64(), body["replica"]["entries"].as_i64()), (Some(3), Some(2)));
    assert_eq!(body["replica"]["stale"], false);
    assert_eq!(body["entries_source"], "replica");
    let listed: Vec<&str> = body["entries"].as_array().unwrap().iter().map(|e| e["fqdn"].as_str().unwrap()).collect();
    assert_eq!(listed, ["a.example.com"]);
    a.teardown().await;
}

#[tokio::test]
async fn a_takeover_continues_the_directory_and_the_others_follow_it() {
    let dns = Dns::start().await;
    let hub = authority(&dns).await;
    let mut next = authority(&dns).await;
    let mut third = member(&dns, "platform").await;
    third.follow(&hub.fqdn, true);
    hub.snapshot().await;
    third.sync().await;
    for name in ["a.example.com", "b.example.com", "c.example.com", "gone.example.org"] {
        add(&hub, name, 5).await.unwrap();
    }
    let source = hub.snapshot().await;

    let admin = next.env.user("root", "super_admin").await;
    let (status, body) = next.env.post(TAKEOVER, Some(admin), Value::Null).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("directory_no_replica")), "{body}");

    // the copy is made before the module `directory` is switched on
    next.follow(&hub.fqdn, false);
    let mut follower = next.env.state.clone();
    follower.modules = Arc::new(["federation".to_string()].into());
    directory_client::sync(&follower, true).await.unwrap();
    next.sql("INSERT INTO federation_peers (fqdn, blocked) VALUES ('gone.example.org', true)").await;

    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1{TAKEOVER}"))
        .header(header::AUTHORIZATION, format!("Bearer {}", next.env.access_token(admin)))
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = next.env.send(request).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::FORBIDDEN, Some("step_up_required")), "{body}");

    // at most two entries per domain on the new authority
    let max = noct_directory::takeover::run(&next.env.state, &By::system(), 2).await.unwrap();
    assert_eq!((max.previous_seq, max.seq), (source.seq, source.seq + 1));
    assert_eq!((max.skipped_blocked, max.skipped_domain_limit, max.replica_expired), (1, 1, false));
    // the third node has a development name, a domain of its own
    assert_eq!(max.imported, 3);
    let taken = next.served().await;
    assert_eq!((taken.authority.as_str(), taken.seq), (next.fqdn.as_str(), source.seq + 1));
    assert_eq!(taken.previous_authority.as_deref(), Some(hub.fqdn.as_str()));
    assert!(taken.previous_sha256.is_some());
    assert_eq!(taken.entries.len(), 3);
    assert_eq!(next.audits("directory.takeover").await, 1);
    assert_eq!(next.copy().await.1["authority"].as_str(), Some(next.fqdn.as_str()));
    let (status, body) = next.env.post(TAKEOVER, Some(admin), Value::Null).await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("already_taken_over")), "{body}");
    // later snapshots keep the chain
    next.sql("UPDATE directory_snapshots SET created_at = now() - interval '61 minutes'").await;
    let later = next.snapshot().await;
    assert_eq!((later.seq, later.previous_authority.as_deref()), (taken.seq + 1, Some(hub.fqdn.as_str())));

    third.follow(&next.fqdn, true);
    third.sync().await;
    assert_eq!(third.registrations().await, [(next.fqdn.clone(), true, None)]);
    assert_eq!(hub.count("SELECT count(*) FROM directory_entries WHERE domain NOT LIKE 'example.%'").await, 0);
    assert_eq!(third.copy().await.1["authority"].as_str(), Some(next.fqdn.as_str()));
    for n in [hub, next, third] {
        n.teardown().await;
    }
}
