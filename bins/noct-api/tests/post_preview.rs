//! Preview links of posts not published yet: only who can write in the Space gets a token, the token opens the
//! post whatever its status (members-only Space and password included), and a forged token is a 404.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

#[tokio::test]
async fn a_preview_token_opens_a_draft_for_anyone_who_has_it() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let carla = env.user("carla", "utente").await;
    let dario = env.user("dario", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bruno, "co_autore").await;
    // a moderator cannot read drafts, so no preview either
    env.member(blog, dario, "mediatore").await;

    let body =
        json!({"slug": "bozza", "title": "Bozza", "content": "Testo in lavorazione", "password": "apriti sesamo"});
    let (s, post) = env.post("/blogs/diario/posts", Some(anna), body).await;
    assert_eq!(s, StatusCode::CREATED, "{post}");
    let id = post["id"].as_str().unwrap().to_string();

    // the draft is not public
    assert_eq!(env.get("/blogs/diario/posts/bozza", None).await.0, StatusCode::NOT_FOUND);

    // who cannot write in the Space gets no token (404, as for the draft itself)
    for who in [None, Some(carla), Some(dario)] {
        let (s, _) = env.post(&format!("/posts/{id}/preview"), who, json!({})).await;
        assert!(s == StatusCode::NOT_FOUND || s == StatusCode::UNAUTHORIZED, "{s}");
    }

    // the author and a member of the Space do
    for who in [anna, bruno] {
        let (s, preview) = env.post(&format!("/posts/{id}/preview"), Some(who), json!({})).await;
        assert_eq!(s, StatusCode::OK, "{preview}");
        let token = preview["token"].as_str().unwrap();
        assert!(preview["expires_at"].is_string(), "{preview}");

        // anonymous reader with the link: the whole draft, the password does not lock it
        let (s, p) = env.get(&format!("/post-previews/{token}"), None).await;
        assert_eq!(s, StatusCode::OK, "{p}");
        assert_eq!((p["id"].as_str(), p["status"].as_str()), (Some(id.as_str()), Some("draft")));
        assert_eq!((p["locked"].as_bool(), p["content"].as_str()), (Some(false), Some("Testo in lavorazione")));
        assert_eq!(p["blog_slug"], "diario");
        assert!(p.get("password_hash").is_none(), "{p}");
    }

    // a forged or unknown token is a 404, never the post
    let (_, preview) = env.post(&format!("/posts/{id}/preview"), Some(anna), json!({})).await;
    let token = preview["token"].as_str().unwrap();
    let (exp, sig) = token.split_once('.').unwrap().1.split_once('.').unwrap();
    let later = format!("{id}.{}.{sig}", exp.parse::<i64>().unwrap() + 3600);
    for bad in [later.as_str(), "x", "0.0.00"] {
        assert_eq!(env.get(&format!("/post-previews/{bad}"), None).await.0, StatusCode::NOT_FOUND, "{bad}");
    }

    // a deleted post is a 404 too
    let s = env.delete(&format!("/posts/{id}"), Some(anna)).await;
    assert!(s.is_success(), "{s}");
    assert_eq!(env.get(&format!("/post-previews/{token}"), None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_preview_works_in_a_members_only_space() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("circolo", anna, "members").await;
    let (_, post) = env
        .post("/blogs/circolo/posts", Some(anna), json!({"slug": "invito", "title": "Invito", "content": "Ci vediamo"}))
        .await;
    let id = post["id"].as_str().unwrap();
    env.post(&format!("/posts/{id}/submit-for-review"), Some(anna), json!({})).await;
    let (_, preview) = env.post(&format!("/posts/{id}/preview"), Some(anna), json!({})).await;
    let (s, p) = env.get(&format!("/post-previews/{}", preview["token"].as_str().unwrap()), None).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!((p["status"].as_str(), p["content"].as_str()), (Some("pending_review"), Some("Ci vediamo")));
}
