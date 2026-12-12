//! Module `layouts`: block layouts of the Space pages (owner) and of the platform pages
//! (administrators), validation, visibility, snippet expansion in the text blocks, reset, the
//! live preview and the newsletter frame.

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

#[tokio::test]
async fn pages_other_than_home_need_their_content_block() {
    let env = setup(&["layouts"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let admin = env.user("ada", "amministratore").await;
    env.blog("diario", anna, "public").await;
    let content = json!({"layout": {"main": [{"id": "intro", "type": "text", "markdown": "Ciao"}, {"id": "c", "type": "content"}],
                                    "aside": [{"id": "s", "type": "start"}]}});
    for page in ["blogs", "users", "tag", "category"] {
        let (s, l) = env.put(&format!("/admin/layouts/{page}"), Some(admin), content.clone()).await;
        assert_eq!(s, StatusCode::OK, "{page}: {l}");
        assert_eq!(env.get(&format!("/layouts/{page}"), None).await.1["layout"], l["layout"]);
    }
    // no `content`: refused
    let (s, e) = env
        .put("/admin/layouts/blogs", Some(admin), json!({"layout": {"main": [{"id": "d", "type": "divider"}]}}))
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    // Space pages: home, category, newsletter; no platform pages
    assert_eq!(env.get("/blogs/diario/layouts/blogs", None).await.0, StatusCode::NOT_FOUND);
    let (s, l) = env
        .put(
            "/blogs/diario/layouts/category",
            Some(anna),
            json!({"layout": {"main": [{"id": "i", "type": "identity"}, {"id": "c", "type": "content"}]}}),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{l}");
    // wiki and docs Spaces: the index block
    let (s, l) = env
        .put(
            "/blogs/diario/layouts/home",
            Some(anna),
            json!({"layout": {"main": [{"id": "x", "type": "index", "title": "Indice"}]}}),
        )
        .await;
    assert_eq!((s, &l["layout"]["main"][0]["title"]), (StatusCode::OK, &json!("Indice")), "{l}");
}

#[tokio::test]
async fn a_draft_is_previewed_through_a_short_lived_token() {
    let env = setup(&["layouts", "snippets"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let admin = env.user("ada", "amministratore").await;
    let blog = env.blog("diario", anna, "public").await;
    let draft = json!({"layout": {"main": [{"id": "t", "type": "text", "title": "Benvenuti", "markdown": "Ciao [[noct:divider]]"}]}});

    assert_eq!(
        env.post("/blogs/diario/layouts/home/preview", Some(bruno), draft.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    let (s, p) = env.post("/blogs/diario/layouts/home/preview", Some(anna), draft.clone()).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!((p["expires_in"].as_i64(), &p["html"]), (Some(600), &Value::Null));
    let token = p["token"].as_str().unwrap();
    assert_eq!(token.len(), 64);
    // nothing saved
    assert_eq!(env.get("/blogs/diario/layouts/home", None).await.1["layout"], Value::Null);
    let (s, d) = env.get(&format!("/layouts/previews/{token}"), None).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!((d["page"].as_str(), d["blog"].as_str()), (Some("home"), Some("diario")));
    assert_eq!(d["layout"]["main"][0]["title"], json!("Benvenuti"));
    assert_eq!(d["snippets"][0]["tag"], json!("[[noct:divider]]"), "{d}");
    assert_eq!(env.get("/layouts/previews/0123", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get(&format!("/layouts/previews/{}", "a".repeat(64)), None).await.0, StatusCode::NOT_FOUND);
    // an invalid draft is refused as on save
    let (s, _) = env
        .post(
            "/blogs/diario/layouts/home/preview",
            Some(anna),
            json!({"layout": {"main": [{"id": "f", "type": "feed"}]}}),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // newsletter: the email itself, around a sample body, with the latest posts
    sqlx::query(
        "INSERT INTO posts (blog_id, author_id, author_display_name, translation_group_id, title, slug, content, status, published_at)
         VALUES ($1, $2, 'Anna', gen_random_uuid(), 'Primo <post>', 'primo', 'Testo del primo post', 'published', now())",
    )
    .bind(blog)
    .bind(anna)
    .execute(&env.pool)
    .await
    .unwrap();
    let frame = json!({"layout": {"main": [
        {"id": "t", "type": "text", "markdown": "Ciao **lettori**"},
        {"id": "c", "type": "content"},
        {"id": "p", "type": "posts", "title": "Ultimi articoli", "limit": 3},
        {"id": "b", "type": "button", "label": "Visita", "url": "/diario"}
    ]}});
    let (s, p) = env.post("/blogs/diario/layouts/newsletter/preview", Some(anna), frame).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    let html = p["html"].as_str().unwrap();
    let text = p["text"].as_str().unwrap();
    assert!(html.contains("<strong>lettori</strong>") && html.contains("Titolo della campagna"), "{html}");
    assert!(html.contains("Primo &lt;post&gt;") && html.contains("https://notturni.eu/diario/primo"), "{html}");
    assert!(html.contains("href=\"https://notturni.eu/diario\""), "{html}");
    assert!(
        text.starts_with("Ciao **lettori**")
            && text.contains("- Primo <post>")
            && text.contains("Visita: https://notturni.eu/diario"),
        "{text}"
    );
    // the newsletter takes only email blocks
    let (s, _) = env
        .post(
            "/blogs/diario/layouts/newsletter/preview",
            Some(anna),
            json!({"layout": {"main": [{"id": "c", "type": "content"}, {"id": "a", "type": "about"}]}}),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // platform drafts: administrators only
    let platform = json!({"layout": {"main": [{"id": "c", "type": "content"}]}});
    assert_eq!(env.post("/admin/layouts/users/preview", Some(anna), platform.clone()).await.0, StatusCode::FORBIDDEN);
    let (s, p) = env.post("/admin/layouts/users/preview", Some(admin), platform).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    let (_, d) = env.get(&format!("/layouts/previews/{}", p["token"].as_str().unwrap()), None).await;
    assert_eq!((d["page"].as_str(), &d["blog"]), (Some("users"), &Value::Null));
}

#[tokio::test]
async fn campaigns_are_sent_inside_the_newsletter_frame() {
    let env = setup(&["layouts", "newsletter"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    let _background = env.registry.start_background(&env.enabled, &env.state).await.unwrap();
    sqlx::query(
        "INSERT INTO newsletter_subscribers (list_key, blog_id, email, status, confirmed_at)
         VALUES ($1, $2, 'lettore@example.com', 'confirmed', now())",
    )
    .bind(format!("blog:{blog}"))
    .bind(blog)
    .execute(&env.pool)
    .await
    .unwrap();
    let (s, l) = env
        .put(
            "/blogs/diario/layouts/newsletter",
            Some(anna),
            json!({"layout": {"main": [
                {"id": "t", "type": "text", "markdown": "Dal **diario**"},
                {"id": "c", "type": "content"},
                {"id": "d", "type": "divider"}
            ]}}),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{l}");
    let (s, c) = env
        .post(
            "/blogs/diario/newsletter/campaigns",
            Some(anna),
            json!({"subject": "Novità", "body_markdown": "Corpo *della* campagna"}),
        )
        .await;
    assert_eq!(s, StatusCode::CREATED, "{c}");
    for _ in 0..200 {
        if !env.mailer.sent().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let sent = env.mailer.sent();
    assert_eq!(sent.len(), 1, "{sent:#?}");
    let html = sent[0].html.as_deref().unwrap();
    let frame = html.find("<strong>diario</strong>").expect("frame text");
    let body = html.find("<em>della</em>").expect("campaign body");
    assert!(frame < body && html.contains("border-top:1px solid #ddd") && html.contains("unsubscribe"), "{html}");
    assert!(sent[0].text.starts_with("Dal **diario**\n\nCorpo *della* campagna\n\n---"), "{}", sent[0].text);
    assert!(sent[0].text.contains("disiscriviti"), "{}", sent[0].text);
}
