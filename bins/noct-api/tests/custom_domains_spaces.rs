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

    pub fn publish(&self, name: &str, value: &str) {
        self.records.lock().unwrap().push((name.to_string(), value.to_string()));
    }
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
    let env = setup(&["custom_domains"], &[("NOCT_DNS_SERVER", server.as_str())]).await;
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

    // removal
    assert_eq!(env.delete("/blogs/diario/domain", Some(bruno)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete("/blogs/diario/domain", Some(anna)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.get("/domains", None).await.1, json!([]));
    assert_eq!(env.get("/blogs/diario", None).await.1["custom_domain"], Value::Null);
    assert_eq!(cors(&env, "https://diario.example.com").await, None);
    env.teardown().await;
}
