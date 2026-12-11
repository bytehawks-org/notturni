//! Module `layouts`: block layouts of the Space home (owner) and of the platform home
//! (administrators), validation, visibility, snippet expansion in the text blocks, reset.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

async fn audited(env: &Env, action: &str) -> Vec<Value> {
    sqlx::query_scalar("SELECT payload FROM audit_log WHERE action = $1 ORDER BY occurred_at")
        .bind(action)
        .fetch_all(&env.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn space_layouts_are_saved_validated_and_reset() {
    let env = setup(&["layouts", "snippets"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bruno, "co_autore").await;
    env.blog("segreto", anna, "private").await;

    // nothing saved: the default home
    let (s, l) = env.get("/blogs/diario/layouts/home", None).await;
    assert_eq!((s, &l["layout"], &l["snippets"]), (StatusCode::OK, &Value::Null, &json!([])), "{l}");
    assert_eq!(env.get("/blogs/diario/layouts/about", None).await.0, StatusCode::NOT_FOUND);

    let layout = json!({
        "main": [
            {"id": "hero", "type": "identity"},
            {"id": "intro", "type": "text", "markdown": "Benvenuti [[noct:divider]]"},
            {"id": "cols", "type": "columns", "columns": [
                [{"id": "ultimi", "type": "posts", "view": "masonry", "limit": 6}],
                [{"id": "foto", "type": "image", "url": "https://example.com/a.jpg", "alt": "Una foto"}]
            ]}
        ],
        "aside": [{"id": "nl", "type": "newsletter"}, {"id": "arch", "type": "archive"}]
    });
    // owner only
    assert_eq!(
        env.put("/blogs/diario/layouts/home", None, json!({"layout": layout})).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        env.put("/blogs/diario/layouts/home", Some(bruno), json!({"layout": layout})).await.0,
        StatusCode::FORBIDDEN
    );
    // validated
    let mut bad = layout.clone();
    bad["main"][0]["type"] = json!("feed");
    let (s, e) = env.put("/blogs/diario/layouts/home", Some(anna), json!({"layout": bad})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    let mut bad = layout.clone();
    bad["main"][2]["columns"][1][0]["url"] = json!("javascript:alert(1)");
    assert_eq!(
        env.put("/blogs/diario/layouts/home", Some(anna), json!({"layout": bad})).await.0,
        StatusCode::BAD_REQUEST
    );

    let (s, saved) = env.put("/blogs/diario/layouts/home", Some(anna), json!({"layout": layout})).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    // normalized: defaults filled in
    assert_eq!(saved["layout"]["main"][0]["cover"], json!(true));
    assert_eq!(saved["layout"]["main"][2]["columns"][0][0]["filterable"], json!(false));
    assert!(saved["updated_at"].is_string());
    // public read, with the snippets of the text blocks
    let (s, l) = env.get("/blogs/diario/layouts/home", None).await;
    assert_eq!((s, &l["layout"]), (StatusCode::OK, &saved["layout"]));
    assert_eq!(l["snippets"][0]["tag"], json!("[[noct:divider]]"), "{l}");
    assert!(l["snippets"][0]["html"].as_str().unwrap().contains("<hr"), "{l}");
    assert_eq!(audited(&env, "layout.updated").await, vec![json!({"page": "home", "blocks": 5})]);

    // a second save replaces the first
    let (s, _) = env
        .put("/blogs/diario/layouts/home", Some(anna), json!({"layout": {"main": [{"id": "a", "type": "divider"}]}}))
        .await;
    assert_eq!(s, StatusCode::OK);
    let (_, l) = env.get("/blogs/diario/layouts/home", None).await;
    assert_eq!(l["layout"]["main"].as_array().unwrap().len(), 1);

    // a private Space hides its layout as it hides itself
    let (s, _) = env
        .put("/blogs/segreto/layouts/home", Some(anna), json!({"layout": {"main": [{"id": "a", "type": "divider"}]}}))
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(env.get("/blogs/segreto/layouts/home", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get("/blogs/segreto/layouts/home", Some(anna)).await.0, StatusCode::OK);

    // reset
    assert_eq!(env.delete("/blogs/diario/layouts/home", Some(bruno)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete("/blogs/diario/layouts/home", Some(anna)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.get("/blogs/diario/layouts/home", None).await.1["layout"], Value::Null);
    assert_eq!(audited(&env, "layout.reset").await.len(), 1);
}

#[tokio::test]
async fn platform_layouts_are_for_administrators() {
    let env = setup(&["layouts"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let admin = env.user("ada", "amministratore").await;
    let layout = json!({
        "main": [{"id": "m", "type": "manifesto"}, {"id": "t", "type": "trending", "limit": 5}, {"id": "f", "type": "feed"},
                 {"id": "x", "type": "text", "markdown": "[[noct:divider]]"}],
        "aside": [{"id": "b", "type": "blogs"}, {"id": "s", "type": "start"}, {"id": "n", "type": "newsletter"}]
    });
    assert_eq!(env.put("/admin/layouts/home", Some(anna), json!({"layout": layout})).await.0, StatusCode::FORBIDDEN);
    // Space-only blocks are refused
    let (s, _) = env
        .put("/admin/layouts/home", Some(admin), json!({"layout": {"main": [{"id": "a", "type": "identity"}]}}))
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, saved) = env.put("/admin/layouts/home", Some(admin), json!({"layout": layout})).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    assert_eq!(saved["layout"]["main"][2]["limit"], json!(20));
    // `snippets` module off: no expansion
    let (s, l) = env.get("/layouts/home", None).await;
    assert_eq!((s, &l["layout"], &l["snippets"]), (StatusCode::OK, &saved["layout"], &json!([])));
    assert_eq!(env.delete("/admin/layouts/home", Some(anna)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete("/admin/layouts/home", Some(admin)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.get("/layouts/home", None).await.1["layout"], Value::Null);
}

#[tokio::test]
async fn the_routes_do_not_exist_when_the_module_is_off() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    assert_eq!(env.get("/blogs/diario/layouts/home", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get("/layouts/home", None).await.0, StatusCode::NOT_FOUND);
}
