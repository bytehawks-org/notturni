//! Library metadata in the public payloads: only for the images that visible content shows.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

async fn media(env: &Env, blog: Uuid, key: Option<&str>, url: &str, title: &str) {
    sqlx::query(
        "INSERT INTO media_files (blog_id, object_key, url, title, caption, alt_text)
         VALUES ($1, $2, $3, $4, $4 || ' caption', $4 || ' alt')",
    )
    .bind(blog)
    .bind(key)
    .bind(url)
    .bind(title)
    .execute(&env.pool)
    .await
    .unwrap();
}

fn keys(v: &Value) -> Vec<&str> {
    let mut k: Vec<&str> = v["image_metadata"].as_object().expect("metadata map").keys().map(String::as_str).collect();
    k.sort_unstable();
    k
}

#[tokio::test]
async fn only_referenced_images_of_visible_content_carry_metadata() {
    let env = setup(&["pages"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    let other = env.blog("altro", anna, "public").await;

    let cover = "https://example.com/cover.jpg";
    let shown = "https://example.com/shown.jpg";
    let original = "https://cdn.example.com/u/media/abc-800x600.png";
    let variant = "https://cdn.example.com/u/media/abc-800x600-400.webp";
    media(&env, blog, None, cover, "Cover").await;
    media(&env, blog, None, shown, "Shown").await;
    media(&env, blog, Some("u/media/abc-800x600.png"), original, "Variant").await;
    media(&env, blog, None, "https://example.com/shown.jp", "Prefix").await;
    media(&env, blog, None, "https://example.com/code.jpg", "Code").await;
    media(&env, blog, None, "https://example.com/draft.jpg", "Draft").await;
    media(&env, other, None, "https://example.com/foreign.jpg", "Foreign").await;

    let content = format!(
        "![]({shown})\n\n```gallery\n![v]({variant})\n```\n\n`![c](https://example.com/code.jpg)`\n\n![f](https://example.com/foreign.jpg)"
    );
    let (s, post) = env
        .post(
            "/blogs/diario/posts",
            Some(anna),
            json!({"slug": "p", "title": "P", "content": content, "cover_image_url": cover}),
        )
        .await;
    assert_eq!(s, StatusCode::CREATED, "{post}");
    let id = post["id"].as_str().unwrap();

    // a draft is not visible: no payload, so no metadata
    for path in ["/blogs/diario/posts/p".to_string(), format!("/posts/{id}")] {
        let (s, body) = env.get(&path, None).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{body}");
        assert!(body.get("image_metadata").is_none());
    }

    sqlx::query("UPDATE posts SET status = 'published', published_at = now()").execute(&env.pool).await.unwrap();
    let (s, body) = env.get("/blogs/diario/posts/p", None).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    assert_eq!(keys(&body), [variant, cover, shown]);
    assert_eq!(
        body["image_metadata"][shown],
        json!({"title": "Shown", "caption": "Shown caption", "alt_text": "Shown alt"}),
        "no uploader or other private column"
    );
    assert_eq!(body["image_metadata"][variant]["title"], "Variant");

    // media bibliography: library title and caption; the content alt wins
    let (s, list) = env.get("/blogs/diario/media-bibliography", None).await;
    assert_eq!(s, StatusCode::OK, "{list}");
    let entry = |url: &str| list.as_array().unwrap().iter().find(|e| e["url"] == url).unwrap().clone();
    assert_eq!((entry(shown)["title"].clone(), entry(shown)["alt_text"].clone()), (json!("Shown"), json!("Shown alt")));
    assert_eq!(entry(variant)["alt_text"], "v");
    assert_eq!(entry(variant)["caption"], "Variant caption");
    let foreign = entry("https://example.com/foreign.jpg");
    assert_eq!((foreign["title"].clone(), foreign["caption"].clone()), (json!(""), Value::Null));

    // static pages: published ones only
    sqlx::query("INSERT INTO blog_pages_settings (blog_id, static_pages_enabled) VALUES ($1, true) ON CONFLICT (blog_id) DO UPDATE SET static_pages_enabled = true")
        .bind(blog)
        .execute(&env.pool)
        .await
        .unwrap();
    let (s, page) = env
        .post(
            "/blogs/diario/pages",
            Some(anna),
            json!({"slug": "chi", "locale": "it", "title": "Chi", "content": format!("![]({shown})")}),
        )
        .await;
    assert_eq!(s, StatusCode::CREATED, "{page}");
    assert_eq!(env.get("/blogs/diario/pages/chi?locale=it", None).await.0, StatusCode::NOT_FOUND);
    sqlx::query("UPDATE blog_pages SET is_published = true").execute(&env.pool).await.unwrap();
    let (s, page) = env.get("/blogs/diario/pages/chi?locale=it", None).await;
    assert_eq!(s, StatusCode::OK, "{page}");
    assert_eq!(keys(&page), [shown]);
    env.teardown().await;
}
