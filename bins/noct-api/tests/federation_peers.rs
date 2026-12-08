//! Federation module: peer verification, incoming signature verification and signed requests.
//!
//! Local services only: a fake DNS server, fake peers on the loopback interface and, for the last
//! tests, two real instances. All keys and names are synthetic.

mod common;

use async_trait::async_trait;
use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::IntoResponse,
    routing::any,
};
use common::*;
use noct_core::{
    ApiError, AppState, RateLimiter, RequestMeta, RouteCtx,
    cache::{Cache, CacheError, LockToken, WindowHit},
};
use noct_federation::{
    client::{self, PeerRequest, SendError},
    inbound::{self, InboundRequest, VerifiedPeer},
    peers::{self, PeerError, PeerKind},
};
use noct_security::{
    fedkey::InstanceKey,
    httpsig::{self, SignedHeaders},
};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::net::{TcpListener, UdpSocket};

const SECRETS_KEY: &str = "synthetic-federation-secrets-key-0123456789";
const LOCAL: &str = "node.example.com";
const PATH: &str = "/api/v1/federation/links";
const BODY: &[u8] = br#"{"foo":"bar"}"#;

type Records = Arc<Mutex<Vec<(String, String)>>>;

/// UDP DNS server: every TXT record published for the asked name, NXDOMAIN without records.
#[derive(Clone)]
struct Dns {
    addr: String,
    records: Records,
}

impl Dns {
    async fn start() -> Dns {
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
        Dns { addr, records }
    }

    /// Replaces the keys published for the host `127.0.0.1`.
    fn publish(&self, keys: &[&InstanceKey]) {
        let mut records = self.records.lock().unwrap();
        records.clear();
        for key in keys {
            records.push(("_notturni-federation.127.0.0.1".into(), key.public_key().to_txt_record()));
        }
    }

    fn add(&self, key: &InstanceKey) {
        let record = ("_notturni-federation.127.0.0.1".into(), key.public_key().to_txt_record());
        self.records.lock().unwrap().push(record);
    }
}

struct PeerState {
    document: Mutex<Value>,
    hits: AtomicUsize,
    delay_ms: AtomicU32,
    broken: AtomicBool,
}

/// A fake remote instance that serves only its instance document.
struct Fake {
    fqdn: String,
    key: InstanceKey,
    state: Arc<PeerState>,
}

fn key(seed: u8) -> InstanceKey {
    InstanceKey::from_seed(&[seed; 32])
}

fn document(fqdn: &str, keys: &[&InstanceKey]) -> Value {
    let keys: Vec<Value> =
        keys.iter().map(|k| json!({ "kid": k.public_key().kid(), "pub": k.public_key().to_base64url() })).collect();
    json!({ "fqdn": fqdn, "kind": "solo", "name": "Fake peer", "protocol_versions": [1], "keys": keys })
}

async fn serve_document(State(state): State<Arc<PeerState>>) -> impl IntoResponse {
    state.hits.fetch_add(1, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(state.delay_ms.load(Ordering::SeqCst).into())).await;
    let status = if state.broken.load(Ordering::SeqCst) { StatusCode::BAD_GATEWAY } else { StatusCode::OK };
    (status, Json(state.document.lock().unwrap().clone()))
}

async fn listen() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    // not `localhost`: the resolver answers for that name itself (RFC 6761)
    let fqdn = listener.local_addr().unwrap().to_string();
    (listener, fqdn)
}

impl Fake {
    async fn start(dns: &Dns) -> Fake {
        let (listener, fqdn) = listen().await;
        let key = key(1);
        dns.publish(&[&key]);
        let state = Arc::new(PeerState {
            document: Mutex::new(document(&fqdn, &[&key])),
            hits: AtomicUsize::new(0),
            delay_ms: AtomicU32::new(0),
            broken: AtomicBool::new(false),
        });
        let app = Router::new().route("/api/v1/federation/instance", any(serve_document)).with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Fake { fqdn, key, state }
    }

    fn hits(&self) -> usize {
        self.state.hits.load(Ordering::SeqCst)
    }

    fn signed(&self, request: &httpsig::Request<'_>) -> SignedHeaders {
        let now = noct_core::Timestamp::now().unix();
        sign(&self.key, &self.fqdn, request, now)
    }
}

fn sign(key: &InstanceKey, fqdn: &str, request: &httpsig::Request<'_>, created: i64) -> SignedHeaders {
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    httpsig::sign(key, fqdn, request, created, created + 300, &nonce).unwrap()
}

fn outgoing(method: &'static str, body: &'static [u8]) -> httpsig::Request<'static> {
    httpsig::Request { method, authority: LOCAL, path: PATH, query: Some("a=1&b=2"), body }
}

fn headers(signed: &SignedHeaders) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert("notturni-federation-version", "1".parse().unwrap());
    headers.insert("signature-input", signed.signature_input.parse().unwrap());
    headers.insert("signature", signed.signature.parse().unwrap());
    if let Some(digest) = &signed.content_digest {
        headers.insert("content-digest", digest.parse().unwrap());
    }
    // the authority must come from the configuration, whatever the client claims
    headers.insert("host", "attacker.example.com".parse().unwrap());
    headers
}

/// Verifies a received request: method, path with query, headers and body.
async fn receive(
    state: &AppState,
    method: &str,
    uri: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<VerifiedPeer, ApiError> {
    let method = Method::from_bytes(method.as_bytes()).unwrap();
    let uri: Uri = uri.parse().unwrap();
    inbound::verify_request(state, InboundRequest { method: &method, uri: &uri, headers, body }).await
}

const URI: &str = "/api/v1/federation/links?a=1&b=2";

async fn deliver(state: &AppState, signed: &SignedHeaders, method: &str, body: &[u8]) -> Result<(), u16> {
    receive(state, method, URI, &headers(signed), body).await.map(|_| ()).map_err(|e| e.status.as_u16())
}

/// An instance named `fqdn` that uses the fake DNS server in development mode.
async fn instance(dns: &Dns, fqdn: &str, allow_private: &str) -> Env {
    let env = setup(&["federation"], &[("NOCT_FEDERATION_ALLOW_PRIVATE", allow_private)]).await;
    let mut config = (*env.state.config).clone();
    config.secrets_key = Some(SECRETS_KEY.into());
    config.instance_fqdn = fqdn.into();
    config.dns_server = Some(dns.addr.clone());
    let mut state = env.state.clone().with_env_config(config.clone());
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    Env { app, state, ..env }
}

async fn world() -> (Dns, Fake, Env) {
    let dns = Dns::start().await;
    let fake = Fake::start(&dns).await;
    let env = instance(&dns, LOCAL, "true").await;
    (dns, fake, env)
}

async fn sql(env: &Env, statement: &str) {
    sqlx::query(statement).execute(&env.pool).await.unwrap();
}

async fn rows(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM federation_peers").fetch_one(&env.pool).await.unwrap()
}

const EXPIRE: &str = "UPDATE federation_peers SET verified_at = now() - interval '3601 seconds'";
const AGE_ATTEMPT: &str = "UPDATE federation_peers SET last_refresh_attempt = now() - interval '301 seconds'";

/// Drops the cached failure, as its expiry would.
async fn forget_failure(env: &Env, fqdn: &str) {
    env.state.services.cache.delete(&format!("fed:verify:failed:{fqdn}")).await.unwrap();
}

async fn resolve(env: &Env, fqdn: &str, kid: Option<&str>) -> Result<peers::Peer, PeerError> {
    peers::resolve(&env.state, fqdn, kid).await
}

// ---- verification ---------------------------------------------------------------------------------------------------

#[tokio::test]
async fn a_verified_peer_is_stored_and_cached() {
    let (_dns, fake, env) = world().await;
    for _ in 0..3 {
        let peer = resolve(&env, &fake.fqdn.to_uppercase(), None).await.unwrap();
        assert_eq!((peer.fqdn.as_str(), peer.kind), (fake.fqdn.as_str(), PeerKind::Solo));
        assert_eq!(peer.keys[0].kid, fake.key.public_key().kid());
    }
    assert_eq!((fake.hits(), rows(&env).await), (1, 1));
    env.teardown().await;
}

#[tokio::test]
async fn txt_and_document_must_agree_and_failures_are_cached() {
    let (dns, fake, env) = world().await;
    dns.publish(&[&key(2)]);
    for _ in 0..3 {
        assert_eq!(resolve(&env, &fake.fqdn, None).await.unwrap_err(), PeerError::Unverified);
    }
    // one fetch, and no row for a name that never verified
    assert_eq!((fake.hits(), rows(&env).await), (1, 0));

    // without a TXT record there is no HTTP request at all
    forget_failure(&env, &fake.fqdn).await;
    dns.publish(&[]);
    assert_eq!(resolve(&env, &fake.fqdn, None).await.unwrap_err(), PeerError::Unverified);
    assert_eq!(fake.hits(), 1);

    forget_failure(&env, &fake.fqdn).await;
    dns.publish(&[&fake.key]);
    *fake.state.document.lock().unwrap() = document("other.example.com", &[&fake.key]);
    assert_eq!(resolve(&env, &fake.fqdn, None).await.unwrap_err(), PeerError::Unverified);

    forget_failure(&env, &fake.fqdn).await;
    let mut huge = document(&fake.fqdn, &[&fake.key]);
    huge["padding"] = json!("x".repeat(40_000));
    *fake.state.document.lock().unwrap() = huge;
    assert_eq!(resolve(&env, &fake.fqdn, None).await.unwrap_err(), PeerError::Unverified);
    assert_eq!(rows(&env).await, 0);
    env.teardown().await;
}

#[tokio::test]
async fn an_expired_cache_is_not_trusted_after_a_failed_refresh() {
    let (_dns, fake, env) = world().await;
    resolve(&env, &fake.fqdn, None).await.unwrap();
    fake.state.broken.store(true, Ordering::SeqCst);
    // still valid: no fetch
    resolve(&env, &fake.fqdn, None).await.unwrap();
    assert_eq!(fake.hits(), 1);

    sql(&env, EXPIRE).await;
    let kid = fake.key.public_key().kid();
    for wanted in [None, Some(kid.as_str())] {
        assert_eq!(resolve(&env, &fake.fqdn, wanted).await.unwrap_err(), PeerError::Unverified);
    }
    assert_eq!(fake.hits(), 2);
    let (failures, reason): (i32, String) =
        sqlx::query_as("SELECT consecutive_failures, last_failure FROM federation_peers")
            .fetch_one(&env.pool)
            .await
            .unwrap();
    assert_eq!((failures, reason.as_str()), (1, "http_status"));

    fake.state.broken.store(false, Ordering::SeqCst);
    forget_failure(&env, &fake.fqdn).await;
    resolve(&env, &fake.fqdn, None).await.unwrap();
    assert_eq!(fake.hits(), 3);
    env.teardown().await;
}

#[tokio::test]
async fn an_unknown_key_forces_one_refresh_every_five_minutes() {
    let (dns, fake, env) = world().await;
    resolve(&env, &fake.fqdn, None).await.unwrap();
    let new = key(2);
    let kid = new.public_key().kid();
    dns.add(&new);
    *fake.state.document.lock().unwrap() = document(&fake.fqdn, &[&fake.key, &new]);

    // the last fetch is too recent
    assert_eq!(resolve(&env, &fake.fqdn, Some(&kid)).await.unwrap_err(), PeerError::UnknownKey);
    assert_eq!(fake.hits(), 1);

    sql(&env, AGE_ATTEMPT).await;
    assert_eq!(resolve(&env, &fake.fqdn, Some(&kid)).await.unwrap().keys.len(), 2);
    assert_eq!(fake.hits(), 2);

    for _ in 0..3 {
        let result = resolve(&env, &fake.fqdn, Some(&key(3).public_key().kid())).await;
        assert_eq!(result.unwrap_err(), PeerError::UnknownKey);
    }
    assert_eq!(fake.hits(), 2);

    // a failed forced refresh keeps the still valid keys
    sql(&env, AGE_ATTEMPT).await;
    fake.state.broken.store(true, Ordering::SeqCst);
    let result = resolve(&env, &fake.fqdn, Some(&key(3).public_key().kid())).await;
    assert_eq!(result.unwrap_err(), PeerError::Unverified);
    resolve(&env, &fake.fqdn, Some(&kid)).await.unwrap();
    assert_eq!(fake.hits(), 3);
    env.teardown().await;
}

#[tokio::test]
async fn concurrent_requests_cause_one_fetch() {
    for broken in [false, true] {
        let (_dns, fake, env) = world().await;
        fake.state.delay_ms.store(300, Ordering::SeqCst);
        fake.state.broken.store(broken, Ordering::SeqCst);
        let calls: Vec<_> = (0..8)
            .map(|_| {
                let (state, fqdn) = (env.state.clone(), fake.fqdn.clone());
                tokio::spawn(async move { peers::resolve(&state, &fqdn, None).await.is_ok() })
            })
            .collect();
        for call in calls {
            assert_eq!(call.await.unwrap(), !broken);
        }
        assert_eq!(fake.hits(), 1);
        env.teardown().await;
    }
}

#[tokio::test]
async fn verifications_are_limited_per_peer_and_globally() {
    let (_dns, fake, env) = world().await;
    fake.state.broken.store(true, Ordering::SeqCst);
    for _ in 0..peers::PEER_BUDGET {
        forget_failure(&env, &fake.fqdn).await;
        assert_eq!(resolve(&env, &fake.fqdn, None).await.unwrap_err(), PeerError::Unverified);
    }
    forget_failure(&env, &fake.fqdn).await;
    assert_eq!(resolve(&env, &fake.fqdn, None).await.unwrap_err(), PeerError::Throttled);
    assert_eq!(fake.hits(), peers::PEER_BUDGET as usize);

    // different names without any record exhaust the budget of new peers
    let mut throttled = 0;
    for port in 1..=peers::GLOBAL_BUDGET {
        let result = resolve(&env, &format!("unknown-{port}.invalid"), None).await;
        if matches!(result, Err(PeerError::Throttled)) {
            throttled += 1;
        }
    }
    assert_eq!(throttled, peers::PEER_BUDGET);
    env.teardown().await;
}

#[tokio::test]
async fn the_strict_mode_accepts_no_ip_port_or_private_peer() {
    let dns = Dns::start().await;
    let fake = Fake::start(&dns).await;
    let env = instance(&dns, LOCAL, "false").await;
    for name in [
        fake.fqdn.as_str(),
        "localhost",
        "localhost:8000",
        "127.0.0.1",
        "peer.example.com:443",
        "http://peer.example.com",
    ] {
        assert_eq!(resolve(&env, name, None).await.unwrap_err(), PeerError::InvalidName, "{name}");
        let request = PeerRequest { method: Method::GET, path: PATH, query: None, body: Bytes::new() };
        let error = client::send(&env.state, name, request).await.unwrap_err();
        assert!(matches!(error, SendError::Peer(PeerError::InvalidName)), "{name}: {error}");
    }
    assert_eq!(resolve(&env, LOCAL, None).await.unwrap_err(), PeerError::LocalInstance);
    // a valid name with a published key that resolves to the loopback interface is not contacted
    let private = "localhost.localdomain";
    dns.records
        .lock()
        .unwrap()
        .push((format!("_notturni-federation.{private}"), fake.key.public_key().to_txt_record()));
    assert_eq!(resolve(&env, private, None).await.unwrap_err(), PeerError::Unverified);
    assert_eq!((fake.hits(), rows(&env).await), (0, 0));
    env.teardown().await;
}

// ---- incoming requests ----------------------------------------------------------------------------------------------

#[tokio::test]
async fn a_signed_request_is_accepted_once() {
    let (_dns, fake, env) = world().await;
    let signed = fake.signed(&outgoing("POST", BODY));
    let peer = receive(&env.state, "POST", URI, &headers(&signed), BODY).await.unwrap();
    assert_eq!((peer.fqdn, peer.kid), (fake.fqdn.clone(), fake.key.public_key().kid()));
    assert_eq!(deliver(&env.state, &signed, "POST", BODY).await, Err(401));

    let get = fake.signed(&outgoing("GET", b""));
    assert_eq!(deliver(&env.state, &get, "GET", b"").await, Ok(()));
    assert_eq!(deliver(&env.state, &get, "GET", b"").await, Err(401));
    assert_eq!(fake.hits(), 1);
    env.teardown().await;
}

#[tokio::test]
async fn the_route_wrapper_verifies_the_context_of_a_handler() {
    let (_dns, fake, env) = world().await;
    let signed = fake.signed(&outgoing("POST", BODY));
    let ctx = RouteCtx {
        state: env.state.clone(),
        actor: None,
        token: None,
        blog: None,
        method: Method::POST,
        uri: URI.parse().unwrap(),
        path: Default::default(),
        query: Default::default(),
        headers: headers(&signed),
        body: Bytes::from_static(BODY),
        meta: RequestMeta::default(),
        module: "federation",
    };
    assert_eq!(inbound::verify_peer(&ctx).await.unwrap().fqdn, fake.fqdn);
    env.teardown().await;
}

#[tokio::test]
async fn concurrent_replays_are_accepted_once() {
    let (_dns, fake, env) = world().await;
    let signed = fake.signed(&outgoing("POST", BODY));
    let calls: Vec<_> = (0..8)
        .map(|_| {
            let (state, signed) = (env.state.clone(), signed.clone());
            tokio::spawn(async move { deliver(&state, &signed, "POST", BODY).await })
        })
        .collect();
    let mut accepted = 0;
    for call in calls {
        match call.await.unwrap() {
            Ok(()) => accepted += 1,
            Err(status) => assert_eq!(status, 401),
        }
    }
    assert_eq!(accepted, 1);
    env.teardown().await;
}

#[tokio::test]
async fn tampered_requests_are_rejected_and_consume_no_nonce() {
    let (_dns, fake, env) = world().await;
    let request = outgoing("POST", BODY);
    let signed = fake.signed(&request);
    let base = headers(&signed);
    for (method, uri, body) in [
        ("PUT", URI, BODY),
        ("POST", "/api/v1/federation/other?a=1&b=2", BODY),
        ("POST", "/api/v1/federation/links?b=2&a=1", BODY),
        ("POST", "/api/v1/federation/links", BODY),
        ("POST", URI, br#"{"foo":"baz"}"#.as_slice()),
        ("POST", URI, b"".as_slice()),
    ] {
        let error = receive(&env.state, method, uri, &base, body).await.unwrap_err();
        assert_eq!(error.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
    // a signature for another instance
    let other = fake.signed(&httpsig::Request { authority: "other.example.com", ..request });
    assert_eq!(deliver(&env.state, &other, "POST", BODY).await, Err(401));
    // a digest that matches the new body does not match the signature
    let mut forged = signed.clone();
    forged.content_digest = Some(httpsig::content_digest(b"other"));
    assert_eq!(deliver(&env.state, &forged, "POST", b"other").await, Err(401));
    // a body without a digest
    let mut missing = signed.clone();
    missing.content_digest = None;
    assert_eq!(deliver(&env.state, &missing, "POST", BODY).await, Err(401));
    // signed by a key that is not the one it names
    let mut impostor = sign(&key(2), &fake.fqdn, &request, noct_core::Timestamp::now().unix());
    impostor.signature_input =
        impostor.signature_input.replace(&key(2).public_key().kid(), &fake.key.public_key().kid());
    assert_eq!(deliver(&env.state, &impostor, "POST", BODY).await, Err(401));
    // the original request is still acceptable
    assert_eq!(deliver(&env.state, &signed, "POST", BODY).await, Ok(()));
    env.teardown().await;
}

#[tokio::test]
async fn cheap_checks_reject_without_any_fetch() {
    let (_dns, fake, env) = world().await;
    let request = outgoing("POST", BODY);
    let signed = fake.signed(&request);
    let now = noct_core::Timestamp::now().unix();
    for created in [now - 400, now + 400] {
        let stale = sign(&fake.key, &fake.fqdn, &request, created);
        assert_eq!(deliver(&env.state, &stale, "POST", BODY).await, Err(401), "{created}");
    }
    for version in [None, Some("2")] {
        let mut h = headers(&signed);
        h.remove("notturni-federation-version");
        if let Some(v) = version {
            h.insert("notturni-federation-version", v.parse().unwrap());
        }
        let error = receive(&env.state, "POST", URI, &h, BODY).await.unwrap_err();
        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert!(error.detail.contains("Supported versions: 1"), "{}", error.detail);
    }
    for (name, status) in
        [("notturni-federation-version", 400), ("signature-input", 401), ("signature", 401), ("content-digest", 401)]
    {
        let mut h = headers(&signed);
        let value = h[name].clone();
        h.append(name, value);
        let error = receive(&env.state, "POST", URI, &h, BODY).await.unwrap_err();
        assert_eq!(error.status.as_u16(), status, "duplicate {name}");
    }
    for name in ["signature-input", "signature"] {
        let mut h = headers(&signed);
        h.remove(name);
        assert_eq!(receive(&env.state, "POST", URI, &h, BODY).await.unwrap_err().status, StatusCode::UNAUTHORIZED);
    }
    // the local instance and a non canonical spelling are not peers
    for name in [LOCAL.to_string(), fake.fqdn.replace(":", ".:")] {
        let spoofed = sign(&fake.key, &name, &request, now);
        assert_eq!(deliver(&env.state, &spoofed, "POST", BODY).await, Err(401), "{name}");
    }
    let large = [b'x'; inbound::MAX_BODY_BYTES + 1];
    assert_eq!(deliver(&env.state, &signed, "POST", &large).await, Err(413));
    assert_eq!((fake.hits(), rows(&env).await), (0, 0));
    env.teardown().await;
}

#[tokio::test]
async fn a_blocked_peer_is_refused_without_a_fetch() {
    let (_dns, fake, env) = world().await;
    sqlx::query("INSERT INTO federation_peers (fqdn, blocked) VALUES ($1, true)")
        .bind(&fake.fqdn)
        .execute(&env.pool)
        .await
        .unwrap();
    let signed = fake.signed(&outgoing("POST", BODY));
    let error = receive(&env.state, "POST", URI, &headers(&signed), BODY).await.unwrap_err();
    assert_eq!(error.status, StatusCode::FORBIDDEN);
    assert!(!error.detail.to_lowercase().contains("block"), "{}", error.detail);
    assert_eq!(resolve(&env, &fake.fqdn, None).await.unwrap_err(), PeerError::Blocked);
    let request = PeerRequest { method: Method::GET, path: PATH, query: None, body: Bytes::new() };
    let sent = client::send(&env.state, &fake.fqdn, request).await.unwrap_err();
    assert!(matches!(sent, SendError::Peer(PeerError::Blocked)), "{sent}");
    assert_eq!(fake.hits(), 0);
    env.teardown().await;
}

#[tokio::test]
async fn each_peer_has_a_rate_limit() {
    let (_dns, fake, env) = world().await;
    for i in 0..=inbound::PEER_RATE {
        let signed = fake.signed(&outgoing("GET", b""));
        let expected = if i < inbound::PEER_RATE { Ok(()) } else { Err(429) };
        assert_eq!(deliver(&env.state, &signed, "GET", b"").await, expected, "request {i}");
    }
    env.teardown().await;
}

/// A cache whose replay protection, or every operation, fails.
struct Flaky {
    inner: Arc<dyn Cache>,
    all: bool,
}

impl Flaky {
    fn check(&self, key: &str) -> Result<(), CacheError> {
        if self.all || key.starts_with("fed:nonce:") { Err(CacheError::Backend("down".into())) } else { Ok(()) }
    }
}

#[async_trait]
impl Cache for Flaky {
    fn backend(&self) -> &'static str {
        "flaky"
    }
    async fn incr_window(&self, key: &str, window: Duration) -> Result<WindowHit, CacheError> {
        self.check(key)?;
        self.inner.incr_window(key, window).await
    }
    async fn get(&self, key: &str) -> Result<Option<String>, CacheError> {
        self.check(key)?;
        self.inner.get(key).await
    }
    async fn set(&self, key: &str, value: &str, ttl: Option<Duration>) -> Result<(), CacheError> {
        self.check(key)?;
        self.inner.set(key, value, ttl).await
    }
    async fn delete(&self, key: &str) -> Result<(), CacheError> {
        self.check(key)?;
        self.inner.delete(key).await
    }
    async fn try_lock(&self, key: &str, ttl: Duration) -> Result<Option<LockToken>, CacheError> {
        self.check(key)?;
        self.inner.try_lock(key, ttl).await
    }
    async fn unlock(&self, key: &str, token: &LockToken) -> Result<bool, CacheError> {
        self.check(key)?;
        self.inner.unlock(key, token).await
    }
    async fn health(&self) -> Result<(), CacheError> {
        self.check("health")
    }
}

fn flaky(env: &Env, all: bool) -> AppState {
    let mut state = env.state.clone();
    let cache: Arc<dyn Cache> = Arc::new(Flaky { inner: state.services.cache.clone(), all });
    state.services.cache = cache.clone();
    state.limiter = RateLimiter::new(cache);
    state
}

#[tokio::test]
async fn a_cache_failure_refuses_changes_and_unverified_peers() {
    let (_dns, fake, env) = world().await;
    // no cache, no limits: an unverified peer causes no fetch
    let get = fake.signed(&outgoing("GET", b""));
    assert_eq!(deliver(&flaky(&env, true), &get, "GET", b"").await, Err(503));
    assert_eq!(fake.hits(), 0);

    resolve(&env, &fake.fqdn, None).await.unwrap();
    for all in [false, true] {
        let state = flaky(&env, all);
        let post = fake.signed(&outgoing("POST", BODY));
        assert_eq!(deliver(&state, &post, "POST", BODY).await, Err(503));
        for method in ["DELETE", "PUT", "PATCH", "HEAD"] {
            let signed = fake.signed(&outgoing(method, b""));
            assert_eq!(deliver(&state, &signed, method, b"").await, Err(503), "{method}");
        }
        let get = fake.signed(&outgoing("GET", b""));
        assert_eq!(deliver(&state, &get, "GET", b"").await, Ok(()));
    }
    env.teardown().await;
}

// ---- signed requests between two instances --------------------------------------------------------------------------

type Seen = Arc<Mutex<Vec<Result<VerifiedPeer, u16>>>>;

/// Serves a real instance on the loopback interface, with one signed test endpoint.
async fn serve(dns: &Dns) -> (Env, String, Seen) {
    let (listener, fqdn) = listen().await;
    let env = instance(dns, &fqdn, "true").await;
    let seen: Seen = Arc::default();
    let (state, log) = (env.state.clone(), seen.clone());
    let signed_route = move |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| async move {
        let request = InboundRequest { method: &method, uri: &uri, headers: &headers, body: &body };
        let result = inbound::verify_request(&state, request).await.map_err(|e| e.status.as_u16());
        let status = result.as_ref().map_or_else(|s| StatusCode::from_u16(*s).unwrap(), |_| StatusCode::OK);
        log.lock().unwrap().push(result);
        status
    };
    let app = Router::new().route("/api/v1/federation/test", any(signed_route)).fallback_service(env.app.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (env, fqdn, seen)
}

#[tokio::test]
async fn an_outbound_request_verifies_on_a_second_instance() {
    let dns = Dns::start().await;
    let (a, a_name, _) = serve(&dns).await;
    let (b, b_name, seen) = serve(&dns).await;
    for env in [&a, &b] {
        noct_federation::keys::ensure_first_key(&env.state).await.unwrap();
        let public: String =
            sqlx::query_scalar("SELECT public_key FROM federation_keys").fetch_one(&env.pool).await.unwrap();
        let record = noct_security::fedkey::PublicKey::from_base64url(&public).unwrap().to_txt_record();
        // both instances run on `127.0.0.1`: one name, two records
        dns.records.lock().unwrap().push(("_notturni-federation.127.0.0.1".into(), record));
    }
    for (method, query, body) in
        [(Method::GET, Some("q=a%20b&limit=2"), &b""[..]), (Method::POST, None, BODY), (Method::GET, None, b"")]
    {
        let request = PeerRequest { method, path: "/api/v1/federation/test", query, body: Bytes::from_static(body) };
        let response = client::send(&a.state, &b_name, request).await.unwrap();
        assert_eq!(response.status, StatusCode::OK);
    }
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 3);
    for result in seen {
        let peer = result.unwrap();
        assert_eq!((peer.fqdn.as_str(), peer.kind), (a_name.as_str(), PeerKind::Platform));
    }
    for path in ["/api/v1/other", "/api/v1/federation/../admin", "/api/v1/federation/a?b=1", "/api/v1/federation/a b"] {
        let request = PeerRequest { method: Method::GET, path, query: None, body: Bytes::new() };
        let error = client::send(&a.state, &b_name, request).await.unwrap_err();
        assert!(matches!(error, SendError::InvalidRequest), "{path}: {error}");
    }
    a.teardown().await;
    b.teardown().await;
}

#[tokio::test]
async fn nothing_is_sent_to_an_unverified_peer() {
    let (dns, fake, env) = world().await;
    dns.publish(&[&key(2)]);
    let request = PeerRequest { method: Method::GET, path: PATH, query: None, body: Bytes::new() };
    let error = client::send(&env.state, &fake.fqdn, request).await.unwrap_err();
    assert!(matches!(error, SendError::Peer(PeerError::Unverified)), "{error}");
    // only the verification reached the peer
    assert_eq!(fake.hits(), 1);
    env.teardown().await;
}
