//! Frammenti spenti in modalità solo: ogni rotta del modulo risponde 404 prima di toccare il DB.
//! La modalità platform resta invariata (la rotta di lista personale risponde con l'elenco).

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn solo_refuses_every_fragment_route() {
    let env = setup(&["fragments"], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let anna = env.user("anna", "utente").await;
    let post = Uuid::new_v4();
    let fragment = Uuid::new_v4();

    assert_eq!(env.get("/users/me/fragments", Some(anna)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get(&format!("/posts/{post}/fragments"), Some(anna)).await.0, StatusCode::NOT_FOUND);
    let create = env.post(&format!("/posts/{post}/fragments"), Some(anna), json!({"text": "testo"})).await;
    assert_eq!(create.0, StatusCode::NOT_FOUND);
    let update = env.patch(&format!("/fragments/{fragment}"), Some(anna), json!({"is_public": true})).await;
    assert_eq!(update.0, StatusCode::NOT_FOUND);
    assert_eq!(env.delete(&format!("/fragments/{fragment}"), Some(anna)).await, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn platform_keeps_fragment_routes() {
    let env = setup(&["fragments"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let (s, b) = env.get("/users/me/fragments", Some(anna)).await;
    assert_eq!((s, b), (StatusCode::OK, json!([])));
    env.teardown().await;
}
