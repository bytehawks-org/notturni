//! Federation instance keys: rotation, expiry, emergency revocation and the DNSSEC signal.
//!
//! Real instances served on the loopback interface with a fake DNS server. Time passes by moving
//! database timestamps. All keys and names are synthetic.

mod common;

use axum::{
    body::{Body, Bytes},
    http::{HeaderMap, Method, Request, StatusCode, Uri, header},
};
use common::*;
use noct_federation::{
    client::{self, PeerRequest, SendError},
    inbound::{self, InboundRequest},
    jobs, keys, peers,
};
use noct_security::{
    fedkey::{InstanceKey, PublicKey},
    httpsig,
};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use tokio::{
    net::{TcpListener, UdpSocket},
    sync::{Semaphore, SemaphorePermit},
};
use uuid::Uuid;

const SECRETS_KEY: &str = "synthetic-federation-secrets-key-0123456789";
const OTHER_SECRETS_KEY: &str = "another-synthetic-secrets-key-9876543210abc";
const KEYS: &str = "/admin/federation/keys";
const ROTATE: &str = "/admin/federation/keys/rotate";
const ACTIVATE: &str = "/admin/federation/keys/activate";
const COMPROMISE: &str = "/admin/federation/keys/compromise";

type Records = Arc<Mutex<Vec<(String, String)>>>;

/// Tests that run instances at the same time (see `federation_links`).
static RUNNING: Semaphore = Semaphore::const_new(3);

/// UDP DNS server: every TXT record published for the asked name, NXDOMAIN without records.
#[derive(Clone)]
struct Dns {
    addr: String,
    records: Records,
    /// The slot of the test in [`RUNNING`]: every test starts one server, before its instances.
    _slot: Arc<SemaphorePermit<'static>>,
    /// Set the AD flag in the answers to queries that ask for it.
    authentic: Arc<AtomicBool>,
}

impl Dns {
    async fn start() -> Dns {
        let slot = Arc::new(RUNNING.acquire().await.unwrap());
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = socket.local_addr().unwrap().to_string();
        let records: Records = Arc::default();
        let shared = records.clone();
        let authentic: Arc<AtomicBool> = Arc::default();
        let ad_flag = authentic.clone();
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
                let ad = if ad_flag.load(Ordering::SeqCst) && buf[3] & 0x20 != 0 { 0x20 } else { 0 };
                reply.extend_from_slice(&[0x81, ad | if found.is_empty() { 0x83 } else { 0x80 }, 0, 1, 0]);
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
        Dns { addr, records, _slot: slot, authentic }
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

/// The same instance with another `NOCT_SECRETS_KEY`.
fn with_secrets(env: Env, fqdn: &str, dns: &str, secrets: Option<&str>) -> Env {
    let mut config = (*env.state.config).clone();
    config.secrets_key = secrets.map(str::to_string);
    config.instance_fqdn = fqdn.into();
    config.dns_server = Some(dns.into());
    let mut state = env.state.clone().with_env_config(config.clone());
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    Env { app, state, ..env }
}

/// An instance whose first key is published in the fake DNS.
async fn node(dns: &Dns) -> Node {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fqdn = listener.local_addr().unwrap().to_string();
    let env = setup(&["federation"], &[("NOCT_FEDERATION_ALLOW_PRIVATE", "true")]).await;
    let env = with_secrets(env, &fqdn, &dns.addr, Some(SECRETS_KEY));
    keys::ensure_first_key(&env.state).await.unwrap();
    let served = env.app.clone();
    tokio::spawn(async move { axum::serve(listener, served).await.unwrap() });
    let admin = env.user("root", "super_admin").await;
    let node = Node { env, fqdn, admin };
    let first = node.active().await;
    dns.add(&node.txt(&first).await);
    node
}

impl Node {
    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.env.post(path, Some(self.admin), body).await
    }

    async fn rotate(&self) -> Value {
        let (status, body) = self.post(ROTATE, json!({})).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        body
    }

    async fn compromise(&self, kid: &str) -> (StatusCode, Value) {
        self.post(COMPROMISE, json!({ "kid": kid })).await
    }

    async fn text(&self, query: &str) -> String {
        sqlx::query_scalar(query).fetch_one(&self.env.pool).await.unwrap()
    }

    async fn count(&self, query: &str) -> i64 {
        sqlx::query_scalar(query).fetch_one(&self.env.pool).await.unwrap()
    }

    async fn sql(&self, statement: &str) {
        sqlx::query(statement).execute(&self.env.pool).await.unwrap();
    }

    async fn active(&self) -> String {
        self.text("SELECT kid FROM federation_keys WHERE state = 'active'").await
    }

    async fn state(&self, kid: &str) -> String {
        self.text(&format!("SELECT state::text FROM federation_keys WHERE kid = '{kid}'")).await
    }

    async fn erased(&self, kid: &str) -> bool {
        let query = format!("SELECT count(*) FROM federation_keys WHERE kid = '{kid}' AND sealed_private_key IS NULL");
        self.count(&query).await == 1
    }

    async fn txt(&self, kid: &str) -> String {
        let query = format!("SELECT public_key FROM federation_keys WHERE kid = '{kid}'");
        PublicKey::from_base64url(&self.text(&query).await).unwrap().to_txt_record()
    }

    /// The private key as somebody who stole it would hold it.
    async fn private(&self, kid: &str) -> InstanceKey {
        let query = format!("SELECT sealed_private_key FROM federation_keys WHERE kid = '{kid}'");
        let secrets = self.env.state.config.web_settings_open_keys().unwrap();
        keys::open(&secrets, kid, &self.text(&query).await).unwrap()
    }

    /// The identifiers in the public instance document, sorted.
    async fn published(&self) -> Vec<String> {
        let (status, doc) = self.env.get("/federation/instance", None).await;
        assert_eq!(status, StatusCode::OK, "{doc}");
        sorted(doc["keys"].as_array().unwrap().iter().map(|k| k["kid"].as_str().unwrap().to_string()).collect())
    }

    /// A request signed by the instance itself: `403 link_inactive` means that `to` accepted the signature.
    async fn call(&self, to: &Node) -> u16 {
        let path = format!("/api/v1/federation/links/{}", Uuid::new_v4());
        let request = PeerRequest { method: Method::GET, path: &path, query: None, body: Bytes::new() };
        client::send(&self.env.state, &to.fqdn, request).await.unwrap().status.as_u16()
    }

    /// `true` if this instance accepts a signature of `key` in the name of `from`.
    async fn accepts(&self, from: &Node, key: &InstanceKey) -> bool {
        let path = "/api/v1/federation/links/x";
        let signed = httpsig::Request { method: "GET", authority: &self.fqdn, path, query: None, body: b"" };
        let now = noct_core::Timestamp::now().unix();
        let nonce = *Uuid::new_v4().as_bytes();
        let out = httpsig::sign(key, &from.fqdn, &signed, now, now + 300, &nonce).unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("notturni-federation-version", "1".parse().unwrap());
        headers.insert("signature-input", out.signature_input.parse().unwrap());
        headers.insert("signature", out.signature.parse().unwrap());
        let uri: Uri = path.parse().unwrap();
        let request = InboundRequest { method: &Method::GET, uri: &uri, headers: &headers, body: b"" };
        inbound::verify_request(&self.env.state, request).await.is_ok()
    }

    /// As one hour later: the cached verification of the peers is over, and no failure is cached.
    async fn next_refresh(&self, of: &Node) {
        self.sql(
            "UPDATE federation_peers SET verified_at = now() - interval '3601 seconds',
                    last_refresh_attempt = now() - interval '3601 seconds'",
        )
        .await;
        self.env.state.services.cache.delete(&format!("fed:verify:failed:{}", of.fqdn)).await.unwrap();
    }

    async fn teardown(self) {
        self.env.teardown().await;
    }
}

fn sorted(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values
}

fn kid(key: &Value) -> String {
    key["kid"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_rotation_keeps_both_keys_valid_until_the_old_one_expires() {
    let dns = Dns::start().await;
    let (a, b) = (node(&dns).await, node(&dns).await);
    let old = a.active().await;
    let old_key = a.private(&old).await;
    assert_eq!(a.call(&b).await, 403);

    let pending = a.rotate().await;
    let new = kid(&pending);
    assert_eq!(pending["state"], "pending");
    assert_eq!(pending["usable"], true);
    // the TXT name never has the port of the instance FQDN
    assert_eq!(pending["dns_name"], "_notturni-federation.127.0.0.1");
    assert_eq!(pending["txt_value"], a.txt(&new).await.as_str());
    // pending: not published, never signs, not activated without its record
    assert_eq!(a.published().await, std::slice::from_ref(&old));
    let (status, body) = a.post(ACTIVATE, json!({})).await;
    assert_eq!((status, &body["code"]), (StatusCode::CONFLICT, &json!("txt_not_visible")), "{body}");
    jobs::run(&a.env.state).await.unwrap();
    assert_eq!(a.state(&new).await, "pending");
    b.next_refresh(&a).await;
    assert_eq!(a.call(&b).await, 403);
    assert!(!b.accepts(&a, &a.private(&new).await).await);

    dns.add(pending["txt_value"].as_str().unwrap());
    jobs::run(&a.env.state).await.unwrap();
    assert_eq!(a.state(&new).await, "active");
    assert_eq!(a.state(&old).await, "retiring");
    let week = "SELECT count(*) FROM federation_keys WHERE state = 'retiring'
                AND not_after BETWEEN now() + interval '7 days' - interval '1 minute' AND now() + interval '7 days'";
    assert_eq!(a.count(week).await, 1);
    assert_eq!(a.published().await, sorted(vec![old.clone(), new.clone()]));
    // the unknown key forces a new verification, at most once every five minutes
    b.sql("UPDATE federation_peers SET last_refresh_attempt = now() - interval '301 seconds'").await;
    assert_eq!(a.call(&b).await, 403);
    assert!(b.accepts(&a, &old_key).await);
    let peer = peers::resolve(&b.env.state, &a.fqdn, None).await.unwrap();
    assert_eq!(sorted(peer.keys.iter().map(|k| k.kid.clone()).collect()), sorted(vec![old.clone(), new.clone()]));

    // before the expiry nothing is erased
    assert_eq!(keys::erase_expired(&a.env.state).await.unwrap(), 0);
    assert!(!a.erased(&old).await);
    a.sql("UPDATE federation_keys SET not_after = now() - interval '1 second' WHERE state = 'retiring'").await;
    assert_eq!(keys::erase_expired(&a.env.state).await.unwrap(), 1);
    assert_eq!(keys::erase_expired(&a.env.state).await.unwrap(), 0);
    assert!(a.erased(&old).await && !a.erased(&new).await);
    assert_eq!(a.published().await, std::slice::from_ref(&new));
    b.next_refresh(&a).await;
    assert_eq!(a.call(&b).await, 403);
    assert!(!b.accepts(&a, &old_key).await);

    assert_eq!(a.count("SELECT count(*) FROM audit_log WHERE action = 'federation.key_rotated'").await, 1);
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn a_compromised_key_is_erased_and_refused_after_the_next_refresh() {
    let dns = Dns::start().await;
    let (a, b) = (node(&dns).await, node(&dns).await);
    let old = a.active().await;
    let stolen = a.private(&old).await;
    assert!(b.accepts(&a, &stolen).await);
    let pending = kid(&a.rotate().await);

    let (status, list) = a.compromise(&old).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let new = a.active().await;
    assert!(new != old && new != pending);
    assert_eq!(a.state(&old).await, "compromised");
    assert!(a.erased(&old).await);
    // the pending key stored next to the revoked one is gone
    assert_eq!(a.count("SELECT count(*) FROM federation_keys").await, 2);
    assert_eq!(a.published().await, std::slice::from_ref(&new));
    assert_eq!(a.compromise(&old).await.0, StatusCode::CONFLICT);
    assert_eq!(a.compromise("unknown").await.0, StatusCode::NOT_FOUND);
    assert_eq!(a.active().await, new);

    // window: the cache of the peer still trusts the old key
    assert!(b.accepts(&a, &stolen).await);
    // after the refresh, without the new record, neither key is accepted
    b.next_refresh(&a).await;
    assert!(!b.accepts(&a, &stolen).await);
    assert!(!b.accepts(&a, &a.private(&new).await).await);
    dns.add(&a.txt(&new).await);
    b.next_refresh(&a).await;
    assert_eq!(a.call(&b).await, 403);
    // refused although its record is still in DNS
    assert!(!b.accepts(&a, &stolen).await);

    // a retiring key can be revoked too: no replacement
    let next = a.rotate().await;
    dns.add(next["txt_value"].as_str().unwrap());
    assert_eq!(a.post(ACTIVATE, json!({})).await.0, StatusCode::OK);
    assert_eq!(a.compromise(&new).await.0, StatusCode::OK);
    assert!(a.erased(&new).await);
    assert_eq!(a.active().await, kid(&next));
    assert_eq!(a.published().await, [kid(&next)]);

    let audit =
        a.text("SELECT json_agg(row_to_json(x))::text FROM audit_log x WHERE action LIKE 'federation.key%'").await;
    assert!(audit.contains("federation.key_compromised") && audit.contains(&old), "{audit}");
    let seed = base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, stolen.seed());
    assert!(!audit.contains(&seed) && !audit.contains("enc:v") && !audit.contains("private"), "{audit}");
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn key_routes_ask_for_the_super_admin_and_a_step_up() {
    let dns = Dns::start().await;
    let a = node(&dns).await;
    let first = a.active().await;
    let admin = a.env.user("admin", "amministratore").await;
    for path in [ROTATE, ACTIVATE, COMPROMISE] {
        let body = json!({ "kid": first });
        assert_eq!(a.env.post(path, None, body.clone()).await.0, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(a.env.post(path, Some(admin), body.clone()).await.0, StatusCode::FORBIDDEN, "{path}");
        let request = Request::builder()
            .method(Method::POST)
            .uri(format!("/api/v1{path}"))
            .header(header::AUTHORIZATION, format!("Bearer {}", a.env.access_token(a.admin)))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let (status, _, answer) = a.env.send(request).await;
        assert_eq!((status, &answer["code"]), (StatusCode::FORBIDDEN, &json!("step_up_required")), "{path}");
    }
    assert_eq!(a.count("SELECT count(*) FROM federation_keys WHERE state = 'active'").await, 1);
    assert_eq!(a.count("SELECT count(*) FROM federation_keys").await, 1);
    let (status, body) = a.post(ACTIVATE, json!({})).await;
    assert_eq!((status, &body["code"]), (StatusCode::CONFLICT, &json!("no_pending_key")), "{body}");
    a.teardown().await;
}

#[tokio::test]
async fn concurrent_changes_keep_one_pending_and_one_active_key() {
    let dns = Dns::start().await;
    let a = node(&dns).await;
    let four = |path: &'static str, body: Value| {
        let (a, body) = (&a, body);
        async move {
            let calls = tokio::join!(
                a.post(path, body.clone()),
                a.post(path, body.clone()),
                a.post(path, body.clone()),
                a.post(path, body.clone())
            );
            let statuses = [calls.0.0, calls.1.0, calls.2.0, calls.3.0];
            let conflicts = statuses.iter().filter(|s| **s == StatusCode::CONFLICT).count();
            assert_eq!(conflicts, 3, "{path}: {statuses:?}");
        }
    };
    four(ROTATE, json!({})).await;
    assert_eq!(a.count("SELECT count(*) FROM federation_keys WHERE state = 'pending'").await, 1);
    let pending = a.text("SELECT kid FROM federation_keys WHERE state = 'pending'").await;
    dns.add(&a.txt(&pending).await);
    four(ACTIVATE, json!({})).await;
    assert_eq!(a.active().await, pending);
    assert_eq!(a.count("SELECT count(*) FROM audit_log WHERE action = 'federation.key_rotated'").await, 1);
    four(COMPROMISE, json!({ "kid": pending })).await;
    assert_eq!(a.count("SELECT count(*) FROM federation_keys WHERE state = 'active'").await, 1);

    // peers accept a limited number of keys
    a.sql(
        "INSERT INTO federation_keys (kid, public_key, state, not_after)
         SELECT 'old' || n, 'x', 'retiring', now() + interval '1 day' FROM generate_series(1, 6) n",
    )
    .await;
    let (status, body) = a.post(ROTATE, json!({})).await;
    assert_eq!((status, &body["code"]), (StatusCode::CONFLICT, &json!("too_many_keys")), "{body}");
    a.teardown().await;
}

#[tokio::test]
async fn a_changed_secrets_key_is_recovered_by_rotation_or_revocation() {
    let dns = Dns::start().await;
    let (mut a, b) = (node(&dns).await, node(&dns).await);
    let first = a.active().await;
    let stale = kid(&a.rotate().await);
    dns.add(&a.txt(&stale).await);
    a.env = with_secrets(a.env, &a.fqdn, &dns.addr, Some(OTHER_SECRETS_KEY));

    let list = a.env.get(KEYS, Some(a.admin)).await.1;
    assert!(list.as_array().unwrap().iter().all(|k| k["usable"] == false), "{list}");
    let path = format!("/api/v1/federation/links/{}", Uuid::new_v4());
    let request = PeerRequest { method: Method::GET, path: &path, query: None, body: Bytes::new() };
    assert!(matches!(client::send(&a.env.state, &b.fqdn, request).await, Err(SendError::LocalKey)));
    // a pending key that cannot sign never replaces the active one
    let (status, body) = a.post(ACTIVATE, json!({})).await;
    assert_eq!((status, &body["code"]), (StatusCode::CONFLICT, &json!("key_unusable")), "{body}");
    assert!(detail(&body).contains("NOCT_SECRETS_KEY"), "{body}");
    assert!(jobs::run(&a.env.state).await.is_ok());
    assert_eq!(a.active().await, first);

    // rotation discards the unusable pending key
    let next = a.rotate().await;
    assert!(kid(&next) != stale && next["usable"] == true);
    assert_eq!(a.count("SELECT count(*) FROM federation_keys").await, 2);
    dns.add(next["txt_value"].as_str().unwrap());
    assert_eq!(a.post(ACTIVATE, json!({})).await.0, StatusCode::OK);
    assert_eq!(a.call(&b).await, 403);

    // revocation of an active key that does not open
    a.env = with_secrets(a.env, &a.fqdn, &dns.addr, Some(SECRETS_KEY));
    assert_eq!(a.compromise(&kid(&next)).await.0, StatusCode::OK);
    let replacement = a.active().await;
    assert!(a.private(&replacement).await.public_key().kid() == replacement);

    // without a secrets key nothing changes
    a.env = with_secrets(a.env, &a.fqdn, &dns.addr, None);
    assert_eq!(a.post(ROTATE, json!({})).await.0, StatusCode::CONFLICT);
    let (status, body) = a.compromise(&replacement).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(detail(&body).contains("NOCT_SECRETS_KEY"), "{body}");
    assert_eq!(a.active().await, replacement);
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn the_dnssec_flag_is_only_a_signal() {
    let dns = Dns::start().await;
    let (a, b) = (node(&dns).await, node(&dns).await);
    let (status, link) = a.post("/admin/federation/links", json!({ "fqdn": b.fqdn, "mode": "one_way" })).await;
    assert_eq!(status, StatusCode::CREATED, "{link}");
    assert_eq!(link["dnssec"], false);
    for expected in [true, false] {
        dns.authentic.store(expected, Ordering::SeqCst);
        a.next_refresh(&b).await;
        let peer = peers::resolve(&a.env.state, &b.fqdn, None).await.unwrap();
        assert_eq!(peer.keys.len(), 1);
        let links = a.env.get("/admin/federation/links", Some(a.admin)).await.1;
        assert_eq!(links[0]["dnssec"], expected, "{links}");
    }
    a.sql("UPDATE federation_peers SET dnssec = NULL").await;
    let links = a.env.get("/admin/federation/links", Some(a.admin)).await.1;
    assert_eq!(links[0]["dnssec"], Value::Null);
    a.teardown().await;
    b.teardown().await;
}
