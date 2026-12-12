//! Module `custom_domains`, Space domains: claim (owner only), TXT verification, `custom_domain` on
//! the Space, the public list read by the frontend proxy, the CORS allowlist and the canonical
//! links of the newsletter helper.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use serde_json::{Value, json};

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tokio::net::UdpSocket;

/// Minimal DNS server (UDP): answers TXT queries with the records set and `NXDOMAIN` for the rest.
pub struct FakeDns {
    pub addr: SocketAddr,
    pub records: Arc<Mutex<Vec<(String, String)>>>,
}

impl FakeDns {
    pub async fn start() -> FakeDns {
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = socket.local_addr().unwrap();
        let records: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let shared = records.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 512];
            loop {
                let Ok((n, from)) = socket.recv_from(&mut buf).await else { return };
                let query = &buf[..n];
                // requested name: sequence of labels after the 12 bytes of the header
                let (mut name, mut i) = (Vec::new(), 12);
                while i < n && query[i] != 0 {
                    let len = query[i] as usize;
                    name.push(String::from_utf8_lossy(&query[i + 1..i + 1 + len]).to_lowercase());
                    i += len + 1;
                }
                let name = name.join(".");
                let question_end = i + 1 + 4;
                let txt = shared.lock().unwrap().iter().find(|(n2, _)| *n2 == name).map(|(_, v)| v.clone());
                let mut reply = Vec::new();
                reply.extend_from_slice(&query[..2]); // id
                // QR=1, RD, RA; RCODE 0 if the record exists, 3 (NXDOMAIN) otherwise
                reply.extend_from_slice(&[0x81, if txt.is_some() { 0x80 } else { 0x83 }]);
                reply.extend_from_slice(&[0, 1, 0, if txt.is_some() { 1 } else { 0 }, 0, 0, 0, 0]);
                reply.extend_from_slice(&query[12..question_end.min(n)]);
                if let Some(txt) = txt {
                    reply.extend_from_slice(&[0xC0, 0x0C, 0, 16, 0, 1, 0, 0, 0, 30]); // puntatore al nome, TXT, IN, TTL
                    reply.extend_from_slice(&((txt.len() + 1) as u16).to_be_bytes());
                    reply.push(txt.len() as u8);
                    reply.extend_from_slice(txt.as_bytes());
                }
                let _ = socket.send_to(&reply, from).await;
            }
        });
        FakeDns { addr, records }
    }

    /// Sets (or replaces) the TXT record of a name.
    pub fn publish(&self, name: &str, value: &str) {
        let mut records = self.records.lock().unwrap();
        records.retain(|(n, _)| n != name);
        records.push((name.to_string(), value.to_string()));
    }
}

/// Refreshes a new session of `anna` on `host`: the refresh cookie it sets.
async fn session_cookie_refresh(env: &Env, host: &str) -> String {
    let anna = sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM users WHERE username = 'anna'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    let mut conn = env.pool.acquire().await.unwrap();
    let s = noct_auth::AuthSettings::from_state(&env.state).unwrap();
    let session = noct_auth::session::issue_session(&mut conn, &env.state, &s, anna).await.unwrap();
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/refresh")
        .header(header::HOST, host)
        .header(header::COOKIE, format!("noct_refresh_token={}; noct_csrf_token=c", session.refresh))
        .header("x-csrf-token", "c")
        .body(Body::empty())
        .unwrap();
    let (s, h, body) = env.send(req).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    set_cookie_header(&h, "noct_refresh_token").unwrap()
}

fn detail(v: &Value) -> String {
    v["detail"].as_str().unwrap_or_default().to_string()
}

/// `Access-Control-Allow-Origin` of a GET from `origin`.
async fn cors(env: &Env, origin: &str) -> Option<String> {
    let req = Request::builder()
        .method(Method::GET)
        .uri("/api/v1/blogs/diario")
        .header(header::ORIGIN, origin)
        .body(Body::empty())
        .unwrap();
    let (_, headers, _) = env.send(req).await;
    headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).map(|v| v.to_str().unwrap().to_string())
}

#[tokio::test]
async fn space_domains_are_claimed_verified_and_served() {
    // One test only: the CORS allowlist is global to the process, parallel tests would race on it.
    // Not available in solo mode or with the module off
    let env = setup(&["custom_domains"], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let (s, e) = env.put("/blogs/diario/domain", Some(anna), json!({"domain": "diario.example.com"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert_eq!(env.get("/domains", None).await.1, json!([]));
    env.teardown().await;

    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    assert_eq!(env.get("/domains", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        env.put("/blogs/diario/domain", Some(anna), json!({"domain": "diario.example.com"})).await.0,
        StatusCode::NOT_FOUND
    );
    assert!(env.get("/blogs/diario", None).await.1.get("custom_domain").is_none());
    env.teardown().await;

    let dns = FakeDns::start().await;
    let server = dns.addr.to_string();
    let env = setup(
        &["custom_domains"],
        &[
            ("NOCT_DNS_SERVER", server.as_str()),
            ("NOCT_CUSTOM_DOMAINS_APEX_IPV4", "192.168.10.1, 192.168.10.2, 2001:db8::1, bogus"),
            ("NOCT_CUSTOM_DOMAINS_APEX_IPV6", "2001:db8::1"),
            ("NOCT_SESSION_COOKIE_DOMAIN", "notturni.eu"),
        ],
    )
    .await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let diario = env.blog("diario", anna, "public").await;
    env.member(diario, bruno, "co_autore").await;
    env.blog("taccuino", bruno, "public").await;

    // owner only
    let body = json!({"domain": "Diario.Example.com"});
    assert_eq!(env.put("/blogs/diario/domain", None, body.clone()).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(env.put("/blogs/diario/domain", Some(bruno), body.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(env.get("/blogs/diario/domain", Some(anna)).await.0, StatusCode::NOT_FOUND);
    let (s, e) = env.put("/blogs/diario/domain", Some(anna), json!({"domain": "diario.notturni.eu"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");

    let (s, d) = env.put("/blogs/diario/domain", Some(anna), body.clone()).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(
        (d["domain"].as_str(), d["status"].as_str(), d["active"].as_bool()),
        (Some("diario.example.com"), Some("pending"), Some(false))
    );
    assert_eq!(d["txt_record_name"], "_notturni-challenge.diario.example.com");
    assert_eq!(d["cname_target"], "diario.notturni.eu");
    assert_eq!(d["apex"], false);
    let value = d["txt_record_value"].as_str().unwrap().to_string();
    // the same domain again keeps the token
    assert_eq!(env.put("/blogs/diario/domain", Some(anna), body.clone()).await.1["txt_record_value"], value.as_str());

    // a pending claim does not block another Space; the later claim takes it over
    let (s, other) = env.put("/blogs/taccuino/domain", Some(bruno), body.clone()).await;
    assert_eq!(s, StatusCode::OK, "{other}");
    assert_eq!(env.get("/blogs/diario/domain", Some(anna)).await.0, StatusCode::NOT_FOUND, "rilevato da taccuino");
    assert_eq!(env.delete("/blogs/taccuino/domain", Some(bruno)).await, StatusCode::NO_CONTENT);
    let (_, d) = env.put("/blogs/diario/domain", Some(anna), body.clone()).await;
    let value = d["txt_record_value"].as_str().unwrap().to_string();

    // DNS without the record: failed
    let (s, e) = env.post("/blogs/diario/domain/verify", Some(anna), json!({})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert!(detail(&e).contains("TXT"), "{e}");
    assert_eq!(env.get("/blogs/diario/domain", Some(anna)).await.1["status"], "failed");
    assert_eq!(env.get("/blogs/diario", None).await.1["custom_domain"], Value::Null);
    assert_eq!(env.get("/domains", None).await.1, json!([]));
    assert_eq!(cors(&env, "https://diario.example.com").await, None);

    dns.publish("_notturni-challenge.diario.example.com", &value);
    let (s, d) = env.post("/blogs/diario/domain/verify", Some(anna), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!((d["status"].as_str(), d["active"].as_bool()), (Some("verified"), Some(true)));
    assert!(d["verified_at"].is_string(), "{d}");
    assert_eq!(env.get("/blogs/diario", None).await.1["custom_domain"], "diario.example.com");
    assert_eq!(env.get("/blogs/taccuino", None).await.1["custom_domain"], Value::Null);
    assert_eq!(env.get("/domains", None).await.1, json!([{"domain": "diario.example.com", "slug": "diario"}]));
    assert_eq!(cors(&env, "https://diario.example.com").await.as_deref(), Some("https://diario.example.com"));
    assert_eq!(cors(&env, "http://diario.example.com").await, None, "https only");
    let audited: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'blog.domain_verified'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(audited, 1);

    // sign-in on the domain: one-time code from the platform session, redeemed on the domain itself
    let (s, e) = env.post("/auth/domain-handoff", Some(anna), json!({"domain": "taccuino.example.com"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "inactive domain: {e}");
    assert_eq!(
        env.post("/auth/domain-handoff", None, json!({"domain": "diario.example.com"})).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (s, h) = env.post("/auth/domain-handoff", Some(bruno), json!({"domain": "Diario.Example.com"})).await;
    assert_eq!(s, StatusCode::OK, "{h}");
    assert_eq!(h["expires_in"], 60);
    let code = h["code"].as_str().unwrap().to_string();
    let redeem = |host: &str, origin: &str, code: &str| {
        Request::builder()
            .method(Method::POST)
            .uri("/api/v1/auth/domain-handoff/redeem")
            .header(header::HOST, host)
            .header(header::ORIGIN, origin)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({"code": code}).to_string()))
            .unwrap()
    };
    // another origin, or another domain, cannot use the code
    let (s, _, _) = env.send(redeem("diario.example.com", "https://evil.example.net", &code)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, headers, session) = env.send(redeem("diario.example.com:443", "https://diario.example.com", &code)).await;
    assert_eq!(s, StatusCode::OK, "{session}");
    assert!(session["access_token"].is_string(), "{session}");
    let cookie = set_cookie_header(&headers, "noct_refresh_token").unwrap();
    assert!(!cookie.to_lowercase().contains("domain="), "host-only on the Space domain: {cookie}");
    // single use
    let (s, _, _) = env.send(redeem("diario.example.com", "https://diario.example.com", &code)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, h) = env.post("/auth/domain-handoff", Some(bruno), json!({"domain": "diario.example.com"})).await;
    let (s, _, _) = env.send(redeem("notturni.eu", "https://notturni.eu", h["code"].as_str().unwrap())).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "only on the domain of the code");
    let handoffs: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'auth.domain_handoff'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(handoffs, 1);
    // the refresh on the domain keeps the cookies host-only
    let refresh = session_cookie_refresh(&env, "diario.example.com").await;
    assert!(!refresh.to_lowercase().contains("domain="), "{refresh}");
    let refresh = session_cookie_refresh(&env, "notturni.eu").await;
    assert!(refresh.to_lowercase().contains("domain=notturni.eu"), "{refresh}");

    // the newsletter links use the Space domain, without the slug
    let state = env.state.clone();
    assert_eq!(
        noct_core::permalink::absolute_url(&state, "diario", "/diario/primo").await,
        "https://diario.example.com/primo"
    );
    assert_eq!(
        noct_core::permalink::absolute_url(&state, "taccuino", "/taccuino/primo").await,
        format!("https://{}/taccuino/primo", state.config.instance_fqdn)
    );

    // a verified domain blocks other Spaces
    let (s, e) = env.put("/blogs/taccuino/domain", Some(bruno), body.clone()).await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");

    // a Space that is no longer public does not serve the domain (the claim stays)
    sqlx::query("UPDATE blogs SET visibility = 'members' WHERE id = $1").bind(diario).execute(&env.pool).await.unwrap();
    assert_eq!(env.get("/domains", None).await.1, json!([]));
    assert_eq!(env.get("/blogs/diario/domain", Some(anna)).await.1["active"], false);
    sqlx::query("UPDATE blogs SET visibility = 'public' WHERE id = $1").bind(diario).execute(&env.pool).await.unwrap();

    // platform staff see every domain, with the Space and its owner
    let admin = env.user("vera", "amministratore").await;
    let (s, e) = env.put("/blogs/taccuino/domain", Some(bruno), json!({"domain": "taccuino.co.uk"})).await;
    assert_eq!(s, StatusCode::OK, "{e}");
    assert_eq!(e["apex"], true, "{e}");
    assert_eq!(e["a_records"], json!(["192.168.10.1", "192.168.10.2"]));
    assert_eq!(e["aaaa_records"], json!(["2001:db8::1"]));
    assert_eq!(env.get("/admin/blog-domains", Some(anna)).await.0, StatusCode::FORBIDDEN);
    let (s, list) = env.get("/admin/blog-domains", Some(admin)).await;
    assert_eq!(s, StatusCode::OK, "{list}");
    let rows = list.as_array().unwrap();
    assert_eq!(rows.len(), 2, "{list}");
    let row = rows.iter().find(|r| r["domain"] == "diario.example.com").unwrap();
    assert_eq!(
        (row["blog_slug"].as_str(), row["owner_username"].as_str(), row["status"].as_str(), row["active"].as_bool()),
        (Some("diario"), Some("anna"), Some("verified"), Some(true))
    );
    let (_, found) = env.get("/admin/blog-domains?q=TACCUINO", Some(admin)).await;
    assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
    let pending = found[0]["id"].as_str().unwrap().to_string();
    assert_eq!(env.delete(&format!("/admin/blog-domains/{pending}"), Some(anna)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete(&format!("/admin/blog-domains/{pending}"), Some(admin)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.delete(&format!("/admin/blog-domains/{pending}"), Some(admin)).await, StatusCode::NOT_FOUND);
    assert_eq!(env.get("/blogs/taccuino/domain", Some(bruno)).await.0, StatusCode::NOT_FOUND);
    let id = row["id"].as_str().unwrap().to_string();
    assert_eq!(env.delete(&format!("/admin/blog-domains/{id}"), Some(admin)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.get("/domains", None).await.1, json!([]));
    assert_eq!(cors(&env, "https://diario.example.com").await, None);
    let audited: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'blog.domain_removed_by_admin'")
            .fetch_one(&env.pool)
            .await
            .unwrap();
    assert_eq!(audited, 2);
    let (_, d) = env.put("/blogs/diario/domain", Some(anna), body.clone()).await;
    dns.publish("_notturni-challenge.diario.example.com", d["txt_record_value"].as_str().unwrap());
    assert_eq!(env.post("/blogs/diario/domain/verify", Some(anna), json!({})).await.0, StatusCode::OK);

    // removal
    assert_eq!(env.delete("/blogs/diario/domain", Some(bruno)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete("/blogs/diario/domain", Some(anna)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.get("/domains", None).await.1, json!([]));
    assert_eq!(env.get("/blogs/diario", None).await.1["custom_domain"], Value::Null);
    assert_eq!(cors(&env, "https://diario.example.com").await, None);
    env.teardown().await;
}
