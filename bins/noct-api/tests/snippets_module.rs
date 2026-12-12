//! Module `snippets`: Space snippets (owner), platform snippets (administrators), base snippets,
//! expansion in the post and page responses, preview with a draft, sandbox and limits.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

async fn published(env: &Env, who: Uuid, slug: &str, content: &str, tags: &[&str]) -> Value {
    published_in(env, "diario", who, slug, content, tags).await
}

async fn published_in(env: &Env, space: &str, who: Uuid, slug: &str, content: &str, tags: &[&str]) -> Value {
    let body = json!({"slug": slug, "title": format!("Titolo {slug}"), "content": content, "tags": tags});
    let (s, p) = env.post(&format!("/blogs/{space}/posts"), Some(who), body).await;
    assert_eq!(s, StatusCode::CREATED, "{p}");
    let id = p["id"].as_str().unwrap().to_string();
    let (s, p) = env.post(&format!("/posts/{id}/publish"), Some(who), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    p
}

fn result<'a>(list: &'a Value, tag: &str) -> &'a Value {
    list.as_array().unwrap().iter().find(|r| r["tag"] == tag).unwrap_or_else(|| panic!("{tag} assente: {list}"))
}

#[tokio::test]
async fn snippets_are_managed_and_expanded() {
    let env = setup(&["snippets", "pages", "custom_fields"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let carla = env.user("carla", "utente").await;
    let admin = env.user("ada", "amministratore").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bruno, "co_autore").await;
    env.blog("altro", carla, "public").await;

    // Space snippets: owner only, validated
    let def = json!({"name": "firma", "description": "Firma", "params": [{"name": "nome", "default": "Anna"}],
                     "template_html": "<p class=\"firma\" onclick=\"x()\">Ciao da {{ params.nome }}<script>alert(1)</script></p>",
                     "template_text": "Ciao da {{ params.nome }}"});
    assert_eq!(env.post("/blogs/diario/snippets", Some(bruno), def.clone()).await.0, StatusCode::FORBIDDEN);
    let mut reserved = def.clone();
    reserved["name"] = json!("latest_posts");
    assert_eq!(env.post("/blogs/diario/snippets", Some(anna), reserved).await.0, StatusCode::CONFLICT);
    let mut syntax = def.clone();
    syntax["template_html"] = json!("{% for %}");
    assert_eq!(env.post("/blogs/diario/snippets", Some(anna), syntax).await.0, StatusCode::BAD_REQUEST);
    let mut params = def.clone();
    params["params"] = json!([{"name": "Nome"}]);
    assert_eq!(env.post("/blogs/diario/snippets", Some(anna), params).await.0, StatusCode::BAD_REQUEST);
    let (s, firma) = env.post("/blogs/diario/snippets", Some(anna), def.clone()).await;
    assert_eq!((s, firma["scope"].as_str()), (StatusCode::CREATED, Some("space")), "{firma}");
    assert_eq!(env.post("/blogs/diario/snippets", Some(anna), def.clone()).await.0, StatusCode::CONFLICT);

    // platform snippets: administrators only
    let plat = json!({"name": "saluto", "template_html": "<em>Benvenuti in {{ space.name }}</em>"});
    assert_eq!(env.post("/admin/snippets", Some(anna), plat.clone()).await.0, StatusCode::FORBIDDEN);
    let (s, saluto) = env.post("/admin/snippets", Some(admin), plat).await;
    assert_eq!((s, saluto["scope"].as_str()), (StatusCode::CREATED, Some("platform")), "{saluto}");
    // a Space snippet with the same name wins in that Space
    let (s, _) = env
        .post("/blogs/altro/snippets", Some(carla), json!({"name": "saluto", "template_html": "Ciao da Carla"}))
        .await;
    assert_eq!(s, StatusCode::CREATED);

    // catalog: members read it, strangers do not
    let (s, cat) = env.get("/blogs/diario/snippets", Some(bruno)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(cat["base"].as_array().unwrap().iter().any(|d| d["name"] == "latest_posts"), "{cat}");
    assert_eq!(
        (cat["space"][0]["name"].as_str(), cat["platform"][0]["name"].as_str()),
        (Some("firma"), Some("saluto"))
    );
    assert_eq!(env.get("/blogs/diario/snippets", Some(carla)).await.0, StatusCode::FORBIDDEN);

    // data for the base snippets
    published(&env, anna, "primo", "Uno ![foto](https://example.com/a.jpg) [sito](https://example.com/x)", &["libri"])
        .await;
    published(&env, anna, "secondo", "Due", &[]).await;
    let (_, f) = env
        .post("/blogs/diario/custom-fields", Some(anna), json!({"key": "isbn", "label": "ISBN", "field_type": "text"}))
        .await;
    assert!(f["id"].is_string(), "{f}");

    // expansion in the post response
    let content = "Intro [[noct:firma]] e \\[\\[noct:firma:nome=Bruno\\]\\]\n\n[[noct:latest_posts:tag=libri]]\n\n\
                   [[noct:saluto]] [[noct:field:isbn]] [[noct:latest_media]] [[noct:latest_links]] \
                   [[noct:nessuno]] [[noct:firma:x=1]] `[[noct:firma]]`";
    let body = json!({"slug": "terzo", "title": "Terzo", "content": content, "custom_fields": {"isbn": "978-88"}});
    let (s, post) = env.post("/blogs/diario/posts", Some(anna), body).await;
    assert_eq!(s, StatusCode::CREATED, "{post}");
    let list = &post["snippets"];
    assert_eq!(list.as_array().unwrap().len(), 9, "{list}");
    let firma = result(list, "[[noct:firma]]");
    assert_eq!(firma["html"], "<p class=\"firma\">Ciao da Anna</p>", "{firma}");
    assert_eq!((firma["text"].as_str(), firma["error"].is_null()), (Some("Ciao da Anna"), true));
    assert_eq!(result(list, "[[noct:firma:nome=Bruno]]")["text"], "Ciao da Bruno");
    let latest = result(list, "[[noct:latest_posts:tag=libri]]");
    assert!(latest["html"].as_str().unwrap().contains("/diario/primo"), "{latest}");
    assert!(!latest["html"].as_str().unwrap().contains("secondo"), "{latest}");
    assert!(latest["text"].as_str().unwrap().starts_with("- Titolo primo"), "{latest}");
    assert_eq!(result(list, "[[noct:saluto]]")["html"], "<em>Benvenuti in diario</em>");
    assert!(result(list, "[[noct:field:isbn]]")["html"].as_str().unwrap().contains("978-88"), "{list}");
    assert!(result(list, "[[noct:latest_media]]")["html"].as_str().unwrap().contains("https://example.com/a.jpg"));
    assert!(result(list, "[[noct:latest_links]]")["html"].as_str().unwrap().contains("https://example.com/x"));
    assert_eq!(result(list, "[[noct:nessuno]]")["error"], "unknown");
    assert_eq!(result(list, "[[noct:firma:x=1]]")["error"], "args_invalid");

    // the reader gets the same field; a post without tags has an empty list
    let (_, read) = env.get("/blogs/diario/posts/primo", None).await;
    assert_eq!(read["snippets"], json!([]));

    // the Space snippet of another Space is not visible here, and vice versa
    published_in(&env, "altro", carla, "x", "x", &[]).await;
    let (_, prev) = env
        .post("/blogs/altro/snippets/preview", Some(carla), json!({"content": "[[noct:saluto]] [[noct:firma]]"}))
        .await;
    assert_eq!(result(&prev["snippets"], "[[noct:saluto]]")["html"], "Ciao da Carla");
    assert_eq!(result(&prev["snippets"], "[[noct:firma]]")["error"], "unknown");

    // preview with a draft (members), never in place of a base snippet
    let draft = json!({"content": "[[noct:firma:nome=Zoe]]",
                       "draft": {"name": "firma", "params": [{"name": "nome"}], "template_html": "<b>{{ params.nome }}</b>"}});
    let (s, prev) = env.post("/blogs/diario/snippets/preview", Some(bruno), draft).await;
    assert_eq!(s, StatusCode::OK, "{prev}");
    assert_eq!(prev["snippets"][0]["html"], "<b>Zoe</b>");
    assert_eq!(prev["snippets"][0]["text"], "Zoe");
    let base_draft = json!({"content": "x", "draft": {"name": "button", "template_html": "x"}});
    assert_eq!(env.post("/blogs/diario/snippets/preview", Some(bruno), base_draft).await.0, StatusCode::CONFLICT);
    assert_eq!(
        env.post("/blogs/diario/snippets/preview", Some(carla), json!({"content": "x"})).await.0,
        StatusCode::FORBIDDEN
    );

    // sandbox: no include/import (rejected at save), endless loops stop, a failing snippet does not stop the others
    let (s, b) = env
        .post(
            "/blogs/diario/snippets",
            Some(anna),
            json!({"name": "file", "template_html": "{% include '/etc/passwd' %}"}),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    let endless = "{% for i in range(100000) %}{% for j in range(100000) %}x{% endfor %}{% endfor %}";
    let (s, b) =
        env.post("/blogs/diario/snippets", Some(anna), json!({"name": "loop", "template_html": endless})).await;
    assert_eq!(s, StatusCode::CREATED, "{b}");
    let content =
        "[[noct:loop]] [[noct:button:url=https://example.com,label=Vai]] [[noct:button:url=javascript:alert(1)]]";
    let (_, prev) = env.post("/blogs/diario/snippets/preview", Some(anna), json!({"content": content})).await;
    assert_eq!(result(&prev["snippets"], "[[noct:loop]]")["error"], "render_failed", "{prev}");
    let button = result(&prev["snippets"], "[[noct:button:url=https://example.com,label=Vai]]");
    assert!(button["html"].as_str().unwrap().contains("href=\"https://example.com\""), "{button}");
    assert_eq!(button["text"], "Vai: https://example.com");
    let js = result(&prev["snippets"], "[[noct:button:url=javascript:alert(1)]]");
    assert!(!js["html"].as_str().unwrap().contains("javascript"), "{js}");

    // too many tags in one document
    let many: String = (0..25).map(|i| format!("[[noct:firma:nome=n{i}]] ")).collect();
    let (_, prev) = env.post("/blogs/diario/snippets/preview", Some(anna), json!({"content": many})).await;
    let errors: Vec<&Value> =
        prev["snippets"].as_array().unwrap().iter().filter(|r| r["error"] == "too_many").collect();
    assert_eq!(errors.len(), 5, "{prev}");

    // update and delete: the cache follows the change
    let id = firma_id(&env, anna).await;
    let (s, up) =
        env.patch(&format!("/blogs/diario/snippets/{id}"), Some(anna), json!({"template_html": "Nuova firma"})).await;
    assert_eq!((s, up["template_html"].as_str()), (StatusCode::OK, Some("Nuova firma")), "{up}");
    assert_eq!(up["params"][0]["name"], "nome", "parametri invariati: {up}");
    let terzo = post["id"].as_str().unwrap();
    let (_, again) = env.get(&format!("/posts/{terzo}"), Some(anna)).await;
    assert_eq!(result(&again["snippets"], "[[noct:firma]]")["html"], "Nuova firma");
    assert_eq!(env.delete(&format!("/blogs/diario/snippets/{id}"), Some(bruno)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete(&format!("/blogs/diario/snippets/{id}"), Some(anna)).await, StatusCode::NO_CONTENT);
    let (_, again) = env.get(&format!("/posts/{terzo}"), Some(anna)).await;
    assert_eq!(result(&again["snippets"], "[[noct:firma]]")["error"], "unknown");

    // pages: blog and platform
    env.patch("/blogs/diario", Some(anna), json!({"static_pages_enabled": true})).await;
    let page =
        json!({"slug": "chi", "locale": "it", "title": "Chi", "content": "[[noct:saluto]]", "is_published": true});
    let (s, p) = env.post("/blogs/diario/pages", Some(anna), page).await;
    assert_eq!(s, StatusCode::CREATED, "{p}");
    let (_, p) = env.get("/blogs/diario/pages/chi?locale=it", None).await;
    assert_eq!(p["snippets"][0]["html"], "<em>Benvenuti in diario</em>", "{p}");

    // platform snippets: list, update, delete
    let (_, cat) = env.get("/admin/snippets", Some(admin)).await;
    assert!(cat["space"].is_null() && cat["platform"].as_array().unwrap().len() == 1, "{cat}");
    let sid = saluto["id"].as_str().unwrap();
    assert_eq!(env.delete(&format!("/admin/snippets/{sid}"), Some(anna)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete(&format!("/admin/snippets/{sid}"), Some(admin)).await, StatusCode::NO_CONTENT);
    env.teardown().await;
}

async fn firma_id(env: &Env, anna: Uuid) -> String {
    let (_, cat) = env.get("/blogs/diario/snippets", Some(anna)).await;
    cat["space"].as_array().unwrap().iter().find(|d| d["name"] == "firma").unwrap()["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn protected_and_draft_posts_stay_out_of_the_data() {
    let env = setup(&["snippets"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    published(&env, anna, "pubblico", "x", &[]).await;
    let body = json!({"slug": "segreto", "title": "Segreto", "content": "x", "password": "apriti sesamo"});
    let (_, p) = env.post("/blogs/diario/posts", Some(anna), body).await;
    env.post(&format!("/posts/{}/publish", p["id"].as_str().unwrap()), Some(anna), json!({})).await;
    env.post("/blogs/diario/posts", Some(anna), json!({"slug": "bozza", "title": "Bozza", "content": "x"})).await;
    let (_, prev) = env
        .post("/blogs/diario/snippets/preview", Some(anna), json!({"content": "[[noct:latest_posts:limit=10]]"}))
        .await;
    let html = prev["snippets"][0]["html"].as_str().unwrap();
    assert!(html.contains("pubblico") && !html.contains("segreto") && !html.contains("bozza"), "{html}");

    // a locked post carries no snippets
    let locked =
        json!({"slug": "chiuso", "title": "Chiuso", "content": "[[noct:latest_posts]]", "password": "apriti sesamo"});
    let (_, p) = env.post("/blogs/diario/posts", Some(anna), locked).await;
    let id = p["id"].as_str().unwrap();
    env.post(&format!("/posts/{id}/publish"), Some(anna), json!({})).await;
    let (_, read) = env.get("/blogs/diario/posts/chiuso", None).await;
    assert!(read.get("snippets").is_none(), "{read}");
    env.teardown().await;
}

#[tokio::test]
async fn newsletter_campaigns_expand_the_tags_in_both_parts() {
    use std::time::Duration;
    let env = setup(&["snippets", "newsletter"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    published(&env, anna, "primo", "Uno", &[]).await;
    let background = env.registry.start_background(&env.enabled, &env.state).await.unwrap();
    let wait = |count: usize| {
        let env = &env;
        async move {
            // 15 s: the worker jobs are slower on a busy machine
            for _ in 0..600 {
                if env.mailer.sent().len() >= count {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            let sent = env.mailer.sent();
            assert_eq!(sent.len(), count, "{sent:#?}");
            sent
        }
    };
    // subscription with double opt-in
    let req = axum::http::Request::builder()
        .method(axum::http::Method::POST)
        .uri("/api/v1/newsletter/subscribe")
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(json!({"email": "uno@example.com", "blog_slug": "diario"}).to_string()))
        .unwrap();
    assert_eq!(env.send(req).await.0, StatusCode::ACCEPTED);
    let mails = wait(1).await;
    let text = &mails[0].text;
    let start = text.find("token=").unwrap() + "token=".len();
    let token: String = text[start..].split_whitespace().next().unwrap().trim_end_matches('.').to_string();
    assert_eq!(env.get(&format!("/newsletter/confirm?token={token}"), None).await.0, StatusCode::OK);

    let body =
        "Ciao\n\n[[noct:button:url=https://example.com,label=Vai]]\n\nUltimi: [[noct:latest_posts]] e [[noct:nessuno]]";
    let (s, c) = env
        .post("/blogs/diario/newsletter/campaigns", Some(anna), json!({"subject": "Novità", "body_markdown": body}))
        .await;
    assert_eq!(s, StatusCode::CREATED, "{c}");
    let mails = wait(2).await;
    let mail = &mails[1];
    let html = mail.html.as_ref().unwrap();
    assert!(html.contains("noct-button") && html.contains("href=\"https://example.com\""), "{html}");
    assert!(html.contains("/diario/primo") && !html.contains("NOCTSNIPPET") && !html.contains("[[noct"), "{html}");
    assert!(!html.contains("<p><table"), "il tag da solo sostituisce il paragrafo: {html}");
    assert!(mail.text.contains("Vai: https://example.com") && mail.text.contains("- Titolo primo"), "{}", mail.text);
    assert!(!mail.text.contains("[[noct") && !mail.text.contains("NOCTSNIPPET"), "{}", mail.text);
    background.stop().await;
    env.teardown().await;
}
