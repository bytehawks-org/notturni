//! Federation module: instance key creation, public instance document and admin key list.

mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use common::*;
use noct_security::fedkey::PublicKey;
use serde_json::{Value, json};
use std::sync::Arc;

const SECRETS_KEY: &str = "synthetic-federation-secrets-key-0123456789";
const INSTANCE: &str = "/federation/instance";
const KEYS: &str = "/admin/federation/keys";

/// An environment with a dedicated secrets key. The module startup already ran without it.
async fn keyed(env_vars: &[(&str, &str)]) -> Env {
    let env = setup(&["federation"], env_vars).await;
    let mut config = (*env.state.config).clone();
    config.secrets_key = Some(SECRETS_KEY.into());
    config.instance_fqdn = "node.example.com".into();
    let mut state = env.state.clone().with_env_config(config.clone());
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    Env { app, state, ..env }
}

async fn count(env: &Env, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&env.pool).await.unwrap()
}

const KEY_COUNT: &str = "SELECT count(*) FROM federation_keys";
const AUDIT_COUNT: &str = "SELECT count(*) FROM audit_log WHERE action = 'federation.key_created'";

/// The stored sealed value and the base64url private seed: neither may ever leave the server.
async fn private_material(env: &Env) -> (String, String) {
    let (kid, sealed): (String, String) =
        sqlx::query_as("SELECT kid, sealed_private_key FROM federation_keys").fetch_one(&env.pool).await.unwrap();
    let keys = env.state.config.web_settings_open_keys().unwrap();
    let seed = noct_federation::keys::open(&keys, &kid, &sealed).unwrap().seed();
    (sealed, base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, seed))
}

#[tokio::test]
async fn routes_do_not_exist_when_the_module_is_off() {
    let env = setup(&[], &[]).await;
    let root = env.user("root", "super_admin").await;
    assert_eq!(env.get(INSTANCE, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get(KEYS, Some(root)).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn without_a_secrets_key_nothing_is_created_and_the_routes_answer_409() {
    // setup also proves that the startup hook does not fail without the key
    let env = setup(&["federation"], &[]).await;
    let root = env.user("root", "super_admin").await;
    for (path, who) in [(INSTANCE, None), (KEYS, Some(root))] {
        let (status, body) = env.get(path, who).await;
        assert_eq!(status, StatusCode::CONFLICT, "{path}: {body}");
        assert!(detail(&body).contains("NOCT_SECRETS_KEY"), "{body}");
    }
    assert_eq!(count(&env, KEY_COUNT).await, 0);
    assert_eq!(count(&env, AUDIT_COUNT).await, 0);
    env.teardown().await;
}

#[tokio::test]
async fn startup_creates_one_key_and_one_audit_event() {
    let env = keyed(&[]).await;
    for _ in 0..2 {
        env.registry.run_startup(&env.enabled, &env.state).await.unwrap();
    }
    assert_eq!(count(&env, KEY_COUNT).await, 1);
    assert_eq!(count(&env, AUDIT_COUNT).await, 1);
    env.teardown().await;
}

#[tokio::test]
async fn concurrent_first_creation_yields_one_key() {
    let env = keyed(&[]).await;
    let calls = (0..8).map(|_| {
        let state = env.state.clone();
        tokio::spawn(async move { noct_federation::keys::ensure_first_key(&state).await })
    });
    let handles: Vec<_> = calls.collect();
    for handle in handles {
        handle.await.unwrap().unwrap();
    }
    assert_eq!(count(&env, KEY_COUNT).await, 1);
    assert_eq!(count(&env, AUDIT_COUNT).await, 1);
    env.teardown().await;
}

#[tokio::test]
async fn the_database_allows_one_active_key() {
    let env = keyed(&[]).await;
    let insert = "INSERT INTO federation_keys (kid, public_key, state) VALUES ($1, 'x', $2::federation_key_state)";
    for (kid, state) in [("a", "active"), ("b", "retiring"), ("c", "retiring"), ("d", "pending")] {
        sqlx::query(insert).bind(kid).bind(state).execute(&env.pool).await.unwrap();
    }
    let error = sqlx::query(insert).bind("e").bind("active").execute(&env.pool).await.unwrap_err();
    assert!(error.to_string().contains("uq_federation_keys_one_active"), "{error}");
    env.teardown().await;
}

#[tokio::test]
async fn instance_document_and_admin_list_publish_only_public_material() {
    let env = keyed(&[("NOCT_SITE_NAME", "Synthetic Node")]).await;
    let root = env.user("root", "super_admin").await;

    // the first read creates the key
    let (status, doc) = env.get(INSTANCE, None).await;
    assert_eq!(status, StatusCode::OK, "{doc}");
    assert_eq!(doc["fqdn"], "node.example.com");
    assert_eq!(doc["kind"], "platform");
    assert_eq!(doc["protocol_versions"], json!([1]));
    assert_eq!(doc["software_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(doc["accepts"], json!({ "platform_links": true, "solo_joins": false }));
    let keys = doc["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 1);
    let public = PublicKey::from_base64url(keys[0]["pub"].as_str().unwrap()).unwrap();
    assert_eq!(keys[0]["kid"], public.kid().as_str());
    assert_eq!(keys[0]["not_after"], Value::Null);

    let (status, list) = env.get(KEYS, Some(root)).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["kid"], public.kid().as_str());
    assert_eq!(list[0]["state"], "active");
    assert_eq!(list[0]["dns_name"], "_notturni-federation.node.example.com");
    assert_eq!(list[0]["txt_value"], public.to_txt_record().as_str());

    let (sealed, seed) = private_material(&env).await;
    let audit: String =
        sqlx::query_scalar("SELECT row_to_json(a)::text FROM audit_log a WHERE action = 'federation.key_created'")
            .fetch_one(&env.pool)
            .await
            .unwrap();
    for text in [doc.to_string(), list.to_string(), audit] {
        assert!(!text.contains(&sealed) && !text.contains(&seed), "{text}");
        assert!(!text.contains("private") && !text.contains("enc:v2:"), "{text}");
    }
    assert_eq!(count(&env, AUDIT_COUNT).await, 1);
    env.teardown().await;
}

#[tokio::test]
async fn the_document_lists_only_trusted_keys() {
    let env = keyed(&[]).await;
    let (_, doc) = env.get(INSTANCE, None).await;
    let active = doc["keys"][0]["kid"].clone();
    for (seed, state, not_after) in
        [(1, "retiring", "1 day"), (2, "retiring", "-1 day"), (3, "pending", "1 day"), (4, "compromised", "1 day")]
    {
        let key = noct_security::fedkey::InstanceKey::from_seed(&[seed; 32]).public_key();
        sqlx::query(
            "INSERT INTO federation_keys (kid, public_key, state, not_after)
             VALUES ($1, $2, $3::federation_key_state, now() + $4::interval)",
        )
        .bind(key.kid())
        .bind(key.to_base64url())
        .bind(state)
        .bind(not_after)
        .execute(&env.pool)
        .await
        .unwrap();
    }
    let (_, doc) = env.get(INSTANCE, None).await;
    let valid = noct_security::fedkey::InstanceKey::from_seed(&[1; 32]).public_key().kid();
    let kids: Vec<&Value> = doc["keys"].as_array().unwrap().iter().map(|k| &k["kid"]).collect();
    assert_eq!(kids, [&active, &json!(valid)]);
    assert!(doc["keys"][1]["not_after"].is_string());
    env.teardown().await;
}

#[tokio::test]
async fn a_solo_instance_declares_its_kind_and_accepts_no_links() {
    let env = keyed(&[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let (status, doc) = env.get(INSTANCE, None).await;
    assert_eq!(status, StatusCode::OK, "{doc}");
    assert_eq!(doc["kind"], "solo");
    assert_eq!(doc["accepts"], json!({ "platform_links": false, "solo_joins": false }));
    env.teardown().await;
}

#[tokio::test]
async fn only_the_super_admin_lists_the_keys() {
    let env = keyed(&[]).await;
    assert_eq!(env.get(KEYS, None).await.0, StatusCode::UNAUTHORIZED);
    for (name, role, expected) in [
        ("user", "utente", StatusCode::FORBIDDEN),
        ("admin", "amministratore", StatusCode::FORBIDDEN),
        ("root", "super_admin", StatusCode::OK),
    ] {
        let id = env.user(name, role).await;
        assert_eq!(env.get(KEYS, Some(id)).await.0, expected, "{role}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn the_instance_document_is_rate_limited_per_ip() {
    let env = keyed(&[]).await;
    let status = async || {
        let req = Request::builder().uri(format!("/api/v1{INSTANCE}")).body(Body::empty()).unwrap();
        env.send(req).await.0
    };
    for _ in 0..60 {
        assert_eq!(status().await, StatusCode::OK);
    }
    assert_eq!(status().await, StatusCode::TOO_MANY_REQUESTS);
    env.teardown().await;
}
