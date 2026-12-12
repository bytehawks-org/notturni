//! Module `custom_fields`: definitions per Space (owner only), values in post create/update/translation,
//! public fields only in the post response, all fields for the members, removal with the field.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn the_owner_defines_fields_and_the_writers_fill_them() {
    let env = setup(&["custom_fields"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let carla = env.user("carla", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bruno, "co_autore").await;
    env.blog("altro", carla, "public").await;

    // definitions: owner only, validated
    let field = |key: &str, ty: &str| json!({"key": key, "label": key.to_uppercase(), "field_type": ty});
    assert_eq!(
        env.post("/blogs/diario/custom-fields", Some(bruno), field("luogo", "text")).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        env.post("/blogs/diario/custom-fields", Some(anna), field("Luogo", "text")).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        env.post("/blogs/diario/custom-fields", Some(anna), field("luogo", "color")).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        env.post("/blogs/diario/custom-fields", Some(anna), field("umore", "select")).await.0,
        StatusCode::BAD_REQUEST
    );
    let (s, luogo) = env.post("/blogs/diario/custom-fields", Some(anna), field("luogo", "text")).await;
    assert_eq!(
        (s, luogo["position"].as_i64(), luogo["public"].as_bool()),
        (StatusCode::CREATED, Some(0), Some(true)),
        "{luogo}"
    );
    assert_eq!(
        env.post("/blogs/diario/custom-fields", Some(anna), field("luogo", "url")).await.0,
        StatusCode::CONFLICT
    );
    let mut umore = field("umore", "select");
    umore["options"] = json!(["felice", "triste"]);
    let (s, umore) = env.post("/blogs/diario/custom-fields", Some(anna), umore).await;
    assert_eq!((s, umore["position"].as_i64()), (StatusCode::CREATED, Some(1)), "{umore}");
    let mut voto = field("voto", "number");
    voto["public"] = json!(false);
    let (_, voto) = env.post("/blogs/diario/custom-fields", Some(anna), voto).await;
    env.post("/blogs/diario/custom-fields", Some(anna), field("giorno", "date")).await;
    env.post("/blogs/diario/custom-fields", Some(anna), field("finito", "boolean")).await;

    let (s, list) = env.get("/blogs/diario/custom-fields", Some(bruno)).await;
    assert_eq!((s, list.as_array().map(Vec::len)), (StatusCode::OK, Some(5)));
    assert_eq!(env.get("/blogs/diario/custom-fields", Some(carla)).await.0, StatusCode::FORBIDDEN);
    // a Space has its own keys
    assert_eq!(
        env.post("/blogs/altro/custom-fields", Some(carla), field("luogo", "text")).await.0,
        StatusCode::CREATED
    );

    // values in the post: validated per type, unknown keys refused
    let bad = json!({"slug": "x", "title": "X", "content": "c", "custom_fields": {"voto": "molto"}});
    let (s, b) = env.post("/blogs/diario/posts", Some(bruno), bad).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    let bad = json!({"slug": "x", "title": "X", "content": "c", "custom_fields": {"colore": "blu"}});
    assert_eq!(env.post("/blogs/diario/posts", Some(bruno), bad).await.0, StatusCode::BAD_REQUEST);
    let bad = json!({"slug": "x", "title": "X", "content": "c", "custom_fields": {"umore": "arrabbiato"}});
    assert_eq!(env.post("/blogs/diario/posts", Some(bruno), bad).await.0, StatusCode::BAD_REQUEST);
    let body = json!({"slug": "primo", "title": "Primo", "content": "c", "custom_fields":
        {"luogo": " Roma ", "umore": "felice", "voto": "8.0", "giorno": "2026-12-01", "finito": true}});
    let (s, p) = env.post("/blogs/diario/posts", Some(bruno), body).await;
    assert_eq!(s, StatusCode::CREATED, "{p}");
    // the response has the public fields only, in order
    let keys: Vec<&str> = p["custom_fields"].as_array().unwrap().iter().map(|f| f["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["luogo", "umore", "giorno", "finito"]);
    assert_eq!(p["custom_fields"][0], json!({"key": "luogo", "label": "LUOGO", "field_type": "text", "value": "Roma"}));
    assert_eq!(p["custom_fields"][3]["value"], true);

    // members read all the values, typed
    let path = format!("/posts/{}/custom-fields", id(&p));
    let (s, all) = env.get(&path, Some(bruno)).await;
    assert_eq!(s, StatusCode::OK, "{all}");
    assert_eq!(
        all["values"],
        json!({"luogo": "Roma", "umore": "felice", "voto": 8, "giorno": "2026-12-01", "finito": true})
    );
    assert_eq!(all["fields"].as_array().map(Vec::len), Some(5));
    assert_eq!(env.get(&path, Some(carla)).await.0, StatusCode::FORBIDDEN);

    // PATCH: absent key = unchanged, null or "" = cleared, null object = all cleared
    let post = format!("/posts/{}", id(&p));
    let (s, u) = env.patch(&post, Some(bruno), json!({"custom_fields": {"luogo": "Milano", "umore": ""}})).await;
    assert_eq!(s, StatusCode::OK, "{u}");
    let (_, all) = env.get(&path, Some(anna)).await;
    assert_eq!(all["values"], json!({"luogo": "Milano", "voto": 8, "giorno": "2026-12-01", "finito": true}));
    env.patch(&post, Some(bruno), json!({"title": "Nuovo"})).await;
    assert_eq!(env.get(&path, Some(anna)).await.1["values"]["luogo"], "Milano");

    // the translation inherits the values, and applies its own
    let tr =
        json!({"slug": "first", "locale": "en", "title": "First", "content": "c", "custom_fields": {"luogo": "Rome"}});
    let (s, t) = env.post(&format!("/posts/{}/translations", id(&p)), Some(anna), tr).await;
    assert_eq!(s, StatusCode::CREATED, "{t}");
    let (_, tv) = env.get(&format!("/posts/{}/custom-fields", id(&t)), Some(anna)).await;
    assert_eq!(tv["values"], json!({"luogo": "Rome", "voto": 8, "giorno": "2026-12-01", "finito": true}));

    // a field turned private leaves the public response; new choices drop the old values
    let (s, u) =
        env.patch(&format!("/blogs/diario/custom-fields/{}", id(&luogo)), Some(anna), json!({"public": false})).await;
    assert_eq!((s, u["public"].as_bool()), (StatusCode::OK, Some(false)), "{u}");
    env.patch(&post, Some(bruno), json!({"custom_fields": {"umore": "triste"}})).await;
    let opts = json!({"options": ["felice", "sereno"]});
    let (s, _) = env.patch(&format!("/blogs/diario/custom-fields/{}", id(&umore)), Some(anna), opts).await;
    assert_eq!(s, StatusCode::OK);
    let (_, all) = env.get(&path, Some(anna)).await;
    assert!(all["values"].get("umore").is_none(), "{all}");
    let (_, again) = env.get(&post, Some(anna)).await;
    let keys: Vec<&str> =
        again["custom_fields"].as_array().unwrap().iter().map(|f| f["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["giorno", "finito"]);
    // options only for a select field; the key does not change
    let (s, _) =
        env.patch(&format!("/blogs/diario/custom-fields/{}", id(&voto)), Some(anna), json!({"options": ["a"]})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // deleting a field removes its values; owner only, audited
    let fpath = format!("/blogs/diario/custom-fields/{}", id(&voto));
    assert_eq!(env.delete(&fpath, Some(bruno)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete(&fpath, Some(anna)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.delete(&fpath, Some(anna)).await, StatusCode::NOT_FOUND);
    let (_, all) = env.get(&path, Some(anna)).await;
    assert!(all["values"].get("voto").is_none(), "{all}");
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_log WHERE action LIKE 'custom_field.%' ORDER BY occurred_at, action",
    )
    .fetch_all(&env.pool)
    .await
    .unwrap();
    assert_eq!(actions.iter().filter(|a| *a == "custom_field.created").count(), 6);
    assert!(actions.contains(&"custom_field.deleted".to_string()));

    // `custom_fields: null` clears every value
    env.patch(&post, Some(bruno), json!({"custom_fields": null})).await;
    assert_eq!(env.get(&path, Some(anna)).await.1["values"], json!({}));
    env.teardown().await;
}

#[tokio::test]
async fn a_space_has_at_most_thirty_fields() {
    let env = setup(&["custom_fields"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    for i in 0..30 {
        let body = json!({"key": format!("f{i}"), "label": "F", "field_type": "text"});
        assert_eq!(env.post("/blogs/diario/custom-fields", Some(anna), body).await.0, StatusCode::CREATED);
    }
    let body = json!({"key": "f30", "label": "F", "field_type": "text"});
    assert_eq!(env.post("/blogs/diario/custom-fields", Some(anna), body).await.0, StatusCode::BAD_REQUEST);
    env.teardown().await;
}
