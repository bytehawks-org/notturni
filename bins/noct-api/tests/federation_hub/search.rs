//! The public federated search of a platform, against real instances and against a hostile peer.

use super::*;
use axum::{Router, extract::ConnectInfo, extract::RawQuery, routing::get};
use noct_security::fedkey::InstanceKey;
use std::{
    net::SocketAddr,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

const HUB: &str = "/api/v1/federation/search";

/// A public search from a new client address, so that the per address limit does not interfere.
async fn search(node: &Node, query: &str) -> (StatusCode, axum::http::HeaderMap, Value) {
    static CLIENT: AtomicU32 = AtomicU32::new(1);
    let [_, _, high, low] = CLIENT.fetch_add(1, Ordering::Relaxed).to_be_bytes();
    search_from(node, query, [10, 0, high, low]).await
}

async fn search_from(node: &Node, query: &str, ip: [u8; 4]) -> (StatusCode, axum::http::HeaderMap, Value) {
    let request = Request::builder()
        .uri(format!("{HUB}?{query}"))
        .extension(ConnectInfo(SocketAddr::from((ip, 1000))))
        .body(Body::empty())
        .unwrap();
    node.env.send(request).await
}

async fn ok(node: &Node, query: &str) -> Value {
    let (status, headers, body) = search(node, query).await;
    assert_eq!(status, StatusCode::OK, "{query}: {body}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    body
}

async fn ok_as(node: &Node, query: &str, user: uuid::Uuid) -> Value {
    let request = Request::builder()
        .uri(format!("{HUB}?{query}"))
        .header(header::AUTHORIZATION, format!("Bearer {}", node.env.access_token(user)))
        .extension(ConnectInfo(SocketAddr::from(([10, 1, 0, 1], 1000))))
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = node.env.send(request).await;
    assert_eq!(status, StatusCode::OK, "{query}: {body}");
    body
}

fn slugs(body: &Value) -> Vec<String> {
    let items = body["items"].as_array().unwrap();
    items.iter().map(|i| i["url"].as_str().unwrap().rsplit('/').next().unwrap().to_string()).collect()
}

fn cursor(entries: Value) -> String {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    URL_SAFE_NO_PAD.encode(entries.to_string())
}

#[derive(Clone)]
enum Behaviour {
    Reply(u16, String),
    /// Never answers.
    Hang,
}

/// Query string and header names of each search received.
type Seen = Arc<Mutex<Vec<(String, Vec<String>)>>>;

/// A peer under the control of the test: a valid instance document and any search answer.
struct Fake {
    fqdn: String,
    behaviour: Arc<Mutex<Behaviour>>,
    seen: Seen,
}

impl Fake {
    async fn start(dns: &Dns, seed: u8) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fqdn = listener.local_addr().unwrap().to_string();
        let key = InstanceKey::from_seed(&[seed; 32]).public_key();
        dns.add(&key.to_txt_record());
        let document = json!({
            "fqdn": fqdn, "kind": "platform", "name": "Fake", "protocol_versions": [1],
            "keys": [{ "kid": key.kid(), "pub": key.to_base64url(), "not_after": null }],
        });
        let behaviour = Arc::new(Mutex::new(Behaviour::Reply(200, "[]".into())));
        let seen = Seen::default();
        let (shared, log) = (behaviour.clone(), seen.clone());
        let app =
            Router::new().route("/api/v1/federation/instance", get(move || async move { axum::Json(document) })).route(
                "/api/v1/federation/search/posts",
                get(move |RawQuery(query): RawQuery, headers: axum::http::HeaderMap| async move {
                    let names = headers.keys().map(|k| k.to_string()).collect();
                    log.lock().unwrap().push((query.unwrap_or_default(), names));
                    let behaviour = shared.lock().unwrap().clone();
                    match behaviour {
                        Behaviour::Reply(status, body) => (StatusCode::from_u16(status).unwrap(), body),
                        Behaviour::Hang => std::future::pending().await,
                    }
                }),
            );
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Fake { fqdn, behaviour, seen }
    }

    fn set(&self, behaviour: Behaviour) {
        *self.behaviour.lock().unwrap() = behaviour;
    }

    fn reply(&self, items: Vec<Value>) {
        self.set(Behaviour::Reply(200, Value::Array(items).to_string()));
    }

    fn hits(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    fn post(&self, slug: &str, age_hours: i64) -> Value {
        let base = format!("https://{}/api/v1/federation", self.fqdn);
        json!({
            "id": format!("{base}/posts/{}", Uuid::new_v4()),
            "space": { "id": format!("{base}/spaces/{}", Uuid::new_v4()), "slug": "s", "title": "S", "kind": "blog" },
            "title": slug, "excerpt": "", "author_display_name": "A", "locale": "en",
            "published_at": noct_core::Timestamp::now() - time::Duration::hours(age_hours),
            "url": format!("http://{}/s/{slug}", self.fqdn),
        })
    }

    /// An active link of `hub` in which it queries this peer (`share_in`) or only answers it.
    async fn link(&self, hub: &Node, share_in: bool) {
        let direction = if share_in { "inbound" } else { "outbound" };
        sqlx::query(
            "INSERT INTO federation_links (id, peer_fqdn, direction, requested_mode, mode, peer_kind, state,
                                           share_out, share_in, expires_at)
             VALUES (gen_random_uuid(), $1, $2::federation_link_direction, 'one_way', 'one_way', 'platform',
                     'active', NOT $3, $3, now())",
        )
        .bind(&self.fqdn)
        .bind(direction)
        .bind(share_in)
        .execute(&hub.env.pool)
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn a_hostile_peer_gets_only_its_valid_items_through() {
    let dns = Dns::start().await;
    let hub = platform(&dns).await;
    let fake = Fake::start(&dns, 1).await;
    fake.link(&hub, true).await;
    let with = |field: &str, value: Value| {
        let mut item = fake.post("bad", 1);
        item[field] = value;
        item
    };
    let mut good = fake.post("good", 1);
    good["title"] = json!("go\u{202e}od\u{7}");
    good["email"] = json!("a@example.com");
    good["source"] = json!("evil.example");
    let mut items = vec![
        with("url", json!("javascript:alert(1)")),
        with("url", json!("https://evil.example/x")),
        with("url", json!(format!("http://{}.evil.example/x", fake.fqdn))),
        with("id", json!("https://evil.example/api/v1/federation/posts/00000000-0000-0000-0000-000000000000")),
        with("title", json!("x".repeat(201))),
        with("published_at", json!("2999-01-01T00:00:00Z")),
        good,
    ];
    // items beyond the requested number are never read
    items.extend((0..30).map(|n| fake.post(&format!("p{n:02}"), 2 + n)));
    fake.reply(items);

    let body = ok(&hub, "q=%20NeedLe%20").await;
    let found = slugs(&body);
    assert_eq!((found.len(), found[0].as_str(), found[13].as_str()), (14, "good", "p12"), "{body}");
    assert_eq!(body["items"][0]["source"], fake.fqdn.as_str());
    assert_eq!(body["items"][0]["title"], "good");
    assert_eq!(body["partial"], json!([]));
    let text = body.to_string();
    assert!(!text.contains("evil") && !text.contains("email") && !text.contains("javascript"), "{text}");
    // only the search goes out: no identity, address or client header
    let (query, headers) = fake.seen.lock().unwrap()[0].clone();
    assert_eq!(query, "q=needle&limit=20&offset=0");
    let allowed = ["accept", "host", "notturni-federation-version", "signature", "signature-input"];
    assert!(headers.iter().all(|h| allowed.contains(&h.as_str())), "{headers:?}");

    // not JSON and too large answers are failures
    for (q, answer) in [("html", "<html>".to_string()), ("large", format!("[\"{}\"]", "x".repeat(200_000)))] {
        fake.set(Behaviour::Reply(200, answer));
        let body = ok(&hub, &format!("q={q}")).await;
        assert_eq!((&body["items"], &body["partial"]), (&json!([]), &json!([fake.fqdn])), "{q}");
        assert_eq!(body["next_cursor"], Value::Null);
    }
    hub.teardown().await;
}

#[tokio::test]
async fn slow_and_failing_peers_are_reported_and_the_breaker_stops_them() {
    let dns = Dns::start().await;
    let hub = platform(&dns).await;
    let (good, slow, broken) = (Fake::start(&dns, 1).await, Fake::start(&dns, 2).await, Fake::start(&dns, 3).await);
    for fake in [&good, &slow, &broken] {
        fake.link(&hub, true).await;
    }
    good.reply(vec![good.post("fine", 1)]);
    slow.set(Behaviour::Hang);
    broken.set(Behaviour::Reply(500, "[]".into()));
    let mut failing = vec![slow.fqdn.clone(), broken.fqdn.clone()];
    failing.sort();

    for round in 0..3 {
        let started = Instant::now();
        let body = ok(&hub, &format!("q=q{round}")).await;
        // the deadline is 2.5 s; the margin covers a loaded test host
        assert!(started.elapsed() < Duration::from_secs(8));
        assert_eq!((slugs(&body), &body["partial"]), (vec!["fine".to_string()], &json!(failing)), "{round}");
    }
    assert_eq!((slow.hits(), broken.hits()), (3, 3));
    let body = ok(&hub, "q=q3").await;
    assert_eq!(body["partial"], json!(failing));
    assert_eq!((slow.hits(), broken.hits(), good.hits()), (3, 3, 4), "open breakers: not asked");

    // after the breaker time (simulated) the peer is asked again; failures were never cached
    broken.reply(vec![broken.post("back", 2)]);
    let cache = &hub.env.state.services.cache;
    cache.delete(&format!("fed:search:open:{}", broken.fqdn)).await.unwrap();
    let body = ok(&hub, "q=q0").await;
    assert_eq!(slugs(&body), ["fine", "back"]);
    assert_eq!(body["partial"], json!([slow.fqdn]));
    assert_eq!(good.hits(), 4, "the result of the first q0 is cached");
    hub.teardown().await;
}

#[tokio::test]
async fn results_are_cached_and_the_outgoing_budget_is_kept() {
    let dns = Dns::start().await;
    let hub = platform(&dns).await;
    let fake = Fake::start(&dns, 1).await;
    fake.link(&hub, true).await;
    fake.reply(vec![fake.post("one", 1)]);
    assert_eq!(slugs(&ok(&hub, "q=same").await), ["one"]);
    fake.reply(vec![]);
    assert_eq!(slugs(&ok(&hub, "q=SAME").await), ["one"]);
    assert_eq!(fake.hits(), 1);

    // anonymous callers use at most 15 of the 25 searches a minute: the rest stays for signed-in users
    for n in 1..15 {
        assert_eq!(ok(&hub, &format!("q=n{n}")).await["partial"], json!([]), "{n}");
    }
    assert_eq!(ok(&hub, "q=anon-over").await["partial"], json!([fake.fqdn]));
    let reader = hub.env.user("lettore", "utente").await;
    for n in 15..25 {
        assert_eq!(ok_as(&hub, &format!("q=n{n}"), reader).await["partial"], json!([]), "{n}");
    }
    let body = ok_as(&hub, "q=over", reader).await;
    assert_eq!(body["partial"], json!([fake.fqdn]));
    assert_eq!(fake.hits(), 25);
    assert_eq!(slugs(&ok(&hub, "q=same").await), ["one"], "the cache needs no budget");
    hub.teardown().await;
}

#[tokio::test]
async fn a_cursor_never_reaches_a_host_without_a_link_that_allows_the_search() {
    let dns = Dns::start().await;
    let hub = platform(&dns).await;
    let (linked, stranger, one_way) =
        (Fake::start(&dns, 1).await, Fake::start(&dns, 2).await, Fake::start(&dns, 3).await);
    linked.link(&hub, true).await;
    one_way.link(&hub, false).await;
    let forged = cursor(json!({ (&stranger.fqdn): 0, (&one_way.fqdn): 0, "169.254.169.254": 0 }));
    let body = ok(&hub, &format!("q=a&cursor={forged}")).await;
    assert_eq!(body, json!({ "items": [], "next_cursor": null, "partial": [] }));
    assert_eq!((linked.hits(), stranger.hits(), one_way.hits()), (0, 0, 0));
    let body = ok(&hub, "q=a").await;
    assert_eq!(body["partial"], json!([]));
    assert_eq!((linked.hits(), stranger.hits(), one_way.hits()), (1, 0, 0));
    let forged = cursor(json!({ (&linked.fqdn): 40 }));
    ok(&hub, &format!("q=a&cursor={forged}")).await;
    assert_eq!(linked.seen.lock().unwrap()[1].0, "q=a&limit=20&offset=40");

    let long = "x".repeat(201);
    let huge = format!("q=a&cursor={}", "A".repeat(13_000));
    let far = format!("q=a&cursor={}", cursor(json!({ (&linked.fqdn): 1001 })));
    let negative = format!("q=a&cursor={}", cursor(json!({ (&linked.fqdn): -1 })));
    let long = format!("q={long}");
    for query in ["", "q=%20", "q=a%00b", &long, "q=a&cursor=%21", "q=a&cursor=", &huge, &far, &negative] {
        let (status, _, body) = search(&hub, query).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query:.80}: {body}");
    }
    assert_eq!(linked.hits(), 2);
    hub.teardown().await;
}

#[tokio::test]
async fn the_search_is_limited_per_address_and_empty_on_a_solo_without_links() {
    let dns = Dns::start().await;
    let (hub, alone) = (platform(&dns).await, solo(&dns).await);
    for n in 0..20 {
        assert_eq!(search_from(&hub, "q=a", [10, 9, 9, 9]).await.0, StatusCode::OK, "{n}");
    }
    assert_eq!(search_from(&hub, "q=a", [10, 9, 9, 9]).await.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(ok(&alone, "q=a").await, json!({ "items": [], "next_cursor": null, "partial": [] }));
    hub.teardown().await;
    alone.teardown().await;
}

#[tokio::test]
async fn real_instances_page_one_way_without_transitivity_and_forget_on_revoke_and_block() {
    let dns = Dns::start().await;
    let (a, b, c) = (platform(&dns).await, platform(&dns).await, platform(&dns).await);
    let mut blogs = Vec::new();
    for (node, name) in [(&a, "a"), (&b, "b"), (&c, "c")] {
        let blog = space(node, "space", node.admin).await;
        share(node, "space", node.admin, true).await;
        publish(node, blog, node.admin, &format!("{name}00"), "needle", 1, "").await;
        blogs.push(blog);
    }
    for n in 1..25 {
        publish(&a, blogs[0], a.admin, &format!("a{n:02}"), "needle", 2 * n + 1, "").await;
        publish(&c, blogs[2], c.admin, &format!("c{n:02}"), "needle", 2 * n + 2, "").await;
    }
    // b queries a, and a queries c: one way each
    let ab = linked(&a, &b, "one_way").await;
    linked(&c, &a, "one_way").await;

    // b gets nothing of c through a
    let first = ok(&b, "q=needle").await;
    assert_eq!(slugs(&first), (0..20).map(|n| format!("a{n:02}")).collect::<Vec<_>>());
    assert_eq!(first["items"][0]["source"], a.fqdn.as_str());
    let next = first["next_cursor"].as_str().unwrap();
    let second = ok(&b, &format!("q=needle&cursor={next}")).await;
    assert_eq!(slugs(&second), (20..25).map(|n| format!("a{n:02}")).collect::<Vec<_>>());
    assert_eq!(second["next_cursor"], Value::Null);
    // the direction is respected
    assert_eq!(slugs(&ok(&a, "q=needle").await)[0], "c00");
    assert_eq!(ok(&c, "q=needle").await["items"], json!([]));

    // with two sources, all pages together hold every post once, newest first
    linked(&c, &b, "one_way").await;
    let mut all = Vec::new();
    let mut query = "q=needle".to_string();
    for _ in 0..5 {
        let body = ok(&b, &query).await;
        // a missing peer would break the order of the pages
        assert_eq!(body["partial"], json!([]));
        all.extend(body["items"].as_array().unwrap().clone());
        let Some(next) = body["next_cursor"].as_str() else { break };
        query = format!("q=needle&cursor={next}");
    }
    assert_eq!(all.len(), 50);
    let ids: std::collections::HashSet<&str> = all.iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 50);
    let dates: Vec<noct_core::Timestamp> =
        all.iter().map(|i| serde_json::from_value(i["published_at"].clone()).unwrap()).collect();
    assert!(dates.windows(2).all(|w| w[0] >= w[1]));

    let from_a =
        |body: &Value| body["items"].as_array().unwrap().iter().filter(|i| i["source"] == a.fqdn.as_str()).count();
    // cached: a change at the origin is not seen yet
    a.sql("UPDATE posts SET is_hidden = true").await;
    assert_eq!(from_a(&ok(&b, "q=needle").await), 10);
    // a revoke by the origin ends the use of the cache
    assert_eq!(a.act(&ab, "revoke", json!({})).await.0, StatusCode::OK);
    let body = ok(&b, "q=needle").await;
    assert_eq!((from_a(&body), &body["partial"]), (0, &json!([])));
    // a new link does not bring the old entries back
    linked(&a, &b, "one_way").await;
    assert_eq!(from_a(&ok(&b, "q=needle").await), 0);
    a.sql("UPDATE posts SET is_hidden = false").await;
    assert_eq!(b.post(BLOCKS, json!({ "fqdn": c.fqdn })).await.0, StatusCode::CREATED);
    let body = ok(&b, "q=needle").await;
    assert!(body["items"].as_array().unwrap().iter().all(|i| i["source"] != c.fqdn.as_str()), "{body}");
    assert_eq!(body["partial"], json!([]));
    for node in [a, b, c] {
        node.teardown().await;
    }
}

// ---- a link that one side does not know about yet -------------------------------------------------------------------

#[tokio::test]
async fn an_accepted_link_is_searchable_at_once() {
    let dns = Dns::start().await;
    let (a, hub) = (platform(&dns).await, platform(&dns).await);
    let blog = space(&a, "space", a.admin).await;
    share(&a, "space", a.admin, true).await;
    publish(&a, blog, a.admin, "hello", "needle", 1, "").await;
    let id = a.request(&hub, "one_way").await;
    hub.accept(&id, "one_way").await;
    assert_eq!(a.state(&id).await, "pending_out", "the requester has not heard of the decision");

    // no reconcile job: the first searches must already work, and no breaker may open
    // different texts, so that the cache answers none of them
    for q in ["needle", "needl", "eedle", "eedl"] {
        let body = ok(&hub, &format!("q={q}")).await;
        assert_eq!((slugs(&body), &body["partial"]), (vec!["hello".to_string()], &json!([])), "{q}");
    }
    assert_eq!(a.state(&id).await, "active");
    assert_eq!(a.effective(&id).await, Some((true, false)));
    a.teardown().await;
    hub.teardown().await;
}

/// Signed requests of `from` that `to` accepted in this minute. Each call adds one to the counter.
async fn received(to: &Node, from: &Node) -> u64 {
    let key = format!("fed:peer:{}", from.fqdn);
    to.env.state.services.cache.incr_window(&key, Duration::from_secs(60)).await.unwrap().count
}

#[tokio::test]
async fn a_request_that_is_not_accepted_stays_pending_and_is_checked_once() {
    let dns = Dns::start().await;
    let (a, b) = (platform(&dns).await, platform(&dns).await);
    let id = a.request(&b, "one_way").await;
    let before = received(&b, &a).await;
    for _ in 0..5 {
        refused(&b, &a, 403, "link_inactive").await;
    }
    assert_eq!(received(&b, &a).await - before - 1, 1, "ten refused searches cause one status request");
    assert_eq!((a.state(&id).await, b.state(&id).await), ("pending_out".into(), "pending_in".into()));

    // a request without a delivery confirmation is not cancelled because the peer does not know it
    let c = platform(&dns).await;
    let unconfirmed = a.request(&c, "one_way").await;
    a.sql(&format!("UPDATE federation_links SET delivered = false WHERE id = '{unconfirmed}'")).await;
    c.sql("DELETE FROM federation_links").await;
    let before = received(&c, &a).await;
    refused(&c, &a, 403, "link_inactive").await;
    assert_eq!(received(&c, &a).await - before - 1, 1);
    assert_eq!(a.state(&unconfirmed).await, "pending_out");
    for node in [a, b, c] {
        node.teardown().await;
    }
}

#[tokio::test]
async fn link_inactive_opens_no_breaker_revokes_nothing_and_is_checked_once() {
    let dns = Dns::start().await;
    let (a, hub) = (platform(&dns).await, platform(&dns).await);
    let id = linked(&a, &hub, "one_way").await;
    // the origin refuses the search (it takes the hub for a solo), but still reports the link as active
    a.sql("UPDATE federation_peers SET kind = 'solo'").await;
    let before = received(&a, &hub).await;
    for n in 0..5 {
        let body = ok(&hub, &format!("q=q{n}")).await;
        assert_eq!(body["partial"], json!([a.fqdn]), "{n}");
    }
    // five searches (a breaker would stop after three) and one status request, which runs in the background
    let mut seen = 0;
    let mut reads = 0;
    until(async || {
        reads += 1;
        seen = received(&a, &hub).await - before - reads;
        seen >= 6
    })
    .await;
    assert_eq!(seen, 6);
    assert_eq!(hub.state(&id).await, "active");
    a.teardown().await;
    hub.teardown().await;
}

#[tokio::test]
async fn a_lost_revocation_notice_is_learned_from_a_refused_search() {
    let dns = Dns::start().await;
    let (a, hub) = (platform(&dns).await, platform(&dns).await);
    let id = linked(&a, &hub, "one_way").await;
    a.sql("UPDATE federation_links SET state = 'revoked', share_out = false, share_in = false, notice_due = false")
        .await;
    assert_eq!(ok(&hub, "q=first").await["partial"], json!([a.fqdn]));
    until(async || hub.state(&id).await == "revoked").await;
    let before = received(&a, &hub).await;
    let body = ok(&hub, "q=second").await;
    assert_eq!((&body["items"], &body["partial"]), (&json!([]), &json!([])));
    assert_eq!(received(&a, &hub).await - before - 1, 0, "the origin is not queried any more");
    a.teardown().await;
    hub.teardown().await;
}

/// Waits for the result of a background task, with a bound.
async fn until(mut done: impl AsyncFnMut() -> bool) {
    let wait = async {
        while !done().await {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait).await.expect("condition not reached");
}
