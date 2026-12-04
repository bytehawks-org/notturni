//! Anonymous reads of `members` content answer `401 access_required` instead of `404`.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

struct World {
    env: Env,
    anna: Uuid,
    lia: Uuid,
    post_id: String,
}

fn expect_gate(res: (StatusCode, Value), what: &str) {
    assert_eq!(res.0, StatusCode::UNAUTHORIZED, "{what}: {}", res.1);
    assert_eq!(res.1["code"], "access_required", "{what}");
    assert_eq!(res.1["requires"], "login", "{what}");
}

async fn publish(env: &Env, owner: Uuid, blog: &str, slug: &str) -> String {
    let (s, p) = env
        .post(&format!("/blogs/{blog}/posts"), Some(owner), json!({"slug": slug, "title": "T", "content": "Corpo."}))
        .await;
    assert_eq!(s, StatusCode::CREATED, "{p}");
    let id = p["id"].as_str().unwrap().to_string();
    let (s, p) = env.post(&format!("/posts/{id}/publish"), Some(owner), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    id
}

async fn world() -> World {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let lia = env.user("lia", "utente").await;
    for (slug, vis) in [("soci", "members"), ("riservato", "private"), ("aperto", "public")] {
        env.blog(slug, anna, vis).await;
    }
    let post_id = publish(&env, anna, "soci", "uno").await;
    publish(&env, anna, "riservato", "uno").await;
    publish(&env, anna, "aperto", "uno").await;
    World { env, anna, lia, post_id }
}

#[tokio::test]
async fn anonymous_on_a_members_blog_gets_access_required() {
    let w = world().await;
    let e = &w.env;
    expect_gate(e.get("/blogs/soci", None).await, "blog home");
    expect_gate(e.get("/blogs/soci/posts", None).await, "post list");
    expect_gate(e.get("/blogs/soci/posts/uno", None).await, "permalink");
    expect_gate(e.get(&format!("/posts/{}", w.post_id), None).await, "post by id");
    w.env.teardown().await;
}

#[tokio::test]
async fn logged_in_callers_keep_reading_members_content() {
    let w = world().await;
    let e = &w.env;
    for who in [w.lia, w.anna] {
        assert_eq!(e.get("/blogs/soci", Some(who)).await.0, StatusCode::OK);
        assert_eq!(e.get("/blogs/soci/posts", Some(who)).await.0, StatusCode::OK);
        assert_eq!(e.get("/blogs/soci/posts/uno", Some(who)).await.0, StatusCode::OK);
        assert_eq!(e.get(&format!("/posts/{}", w.post_id), Some(who)).await.0, StatusCode::OK);
    }
    assert_eq!(e.get("/blogs/aperto/posts/uno", None).await.0, StatusCode::OK);
    w.env.teardown().await;
}

#[tokio::test]
async fn the_gate_needs_existing_content() {
    let w = world().await;
    let e = &w.env;
    assert_eq!(e.get("/blogs/soci/posts/non-esiste", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(e.get(&format!("/posts/{}", Uuid::new_v4()), None).await.0, StatusCode::NOT_FOUND);
    // a draft is not revealed
    let (s, d) =
        e.post("/blogs/soci/posts", Some(w.anna), json!({"slug": "bozza", "title": "B", "content": "x"})).await;
    assert_eq!(s, StatusCode::CREATED, "{d}");
    assert_eq!(e.get("/blogs/soci/posts/bozza", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(e.get(&format!("/posts/{}", d["id"].as_str().unwrap()), None).await.0, StatusCode::NOT_FOUND);
    // other scoped routes stay 404
    assert_eq!(e.get("/blogs/soci/search?q=T", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(e.get("/blogs/soci/media-bibliography", None).await.0, StatusCode::NOT_FOUND);
    w.env.teardown().await;
}

#[tokio::test]
async fn private_unknown_suspended_paused_and_deleting_stay_404() {
    let w = world().await;
    let e = &w.env;
    let post_private: String = sqlx::query_scalar(
        "SELECT p.id::text FROM posts p JOIN blogs b ON b.id = p.blog_id WHERE b.slug = 'riservato'",
    )
    .fetch_one(&e.pool)
    .await
    .unwrap();
    for (what, path) in [
        ("private home", "/blogs/riservato".to_string()),
        ("private list", "/blogs/riservato/posts".into()),
        ("private permalink", "/blogs/riservato/posts/uno".into()),
        ("private by id", format!("/posts/{post_private}")),
        ("unknown home", "/blogs/boh".into()),
        ("unknown list", "/blogs/boh/posts".into()),
        ("unknown permalink", "/blogs/boh/posts/uno".into()),
    ] {
        assert_eq!(e.get(&path, None).await.0, StatusCode::NOT_FOUND, "{what}");
    }
    for (what, set) in
        [("suspended", "is_suspended = TRUE"), ("paused", "is_paused = TRUE"), ("deleting", "deleted_at = now()")]
    {
        sqlx::query(&format!("UPDATE blogs SET {set} WHERE slug = 'soci'")).execute(&e.pool).await.unwrap();
        for path in [
            "/blogs/soci".to_string(),
            "/blogs/soci/posts".into(),
            "/blogs/soci/posts/uno".into(),
            format!("/posts/{}", w.post_id),
        ] {
            assert_eq!(e.get(&path, None).await.0, StatusCode::NOT_FOUND, "{what} {path}");
        }
        sqlx::query("UPDATE blogs SET is_suspended = FALSE, is_paused = FALSE, deleted_at = NULL WHERE slug = 'soci'")
            .execute(&e.pool)
            .await
            .unwrap();
    }
    w.env.teardown().await;
}
