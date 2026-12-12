//! Posts with a reading password: hash never exposed, locked reads (single post, lists, global feed and
//! search), unlock with a short-lived token, bypass for the members of the Space, change and removal of
//! the password, translations, bibliographies.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use serde_json::{Value, json};

const UNLOCK: &str = "x-noct-post-unlock";

/// GET with the unlock token in its header.
async fn get_with_token(env: &Env, path: &str, token: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/v1{path}"))
        .header(UNLOCK, token)
        .body(Body::empty())
        .unwrap();
    let (s, _, j) = env.send(req).await;
    (s, j)
}

async fn unlock(env: &Env, id: &str, password: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1/posts/{id}/unlock"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"password": password}).to_string()))
        .unwrap();
    let (s, _, j) = env.send(req).await;
    (s, j)
}

fn find<'a>(list: &'a Value, slug: &str) -> &'a Value {
    list.as_array().unwrap().iter().find(|p| p["slug"] == slug).unwrap_or_else(|| panic!("{slug} assente: {list}"))
}

#[tokio::test]
async fn a_protected_post_is_locked_until_unlocked() {
    let env = setup(&["discovery"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let carla = env.user("carla", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bruno, "mediatore").await;

    // validation
    let short = json!({"slug": "x", "title": "X", "content": "c", "password": "abc"});
    assert_eq!(env.post("/blogs/diario/posts", Some(anna), short).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let body = json!({"slug": "segreto", "title": "Segreto", "subtitle": "Sotto", "tags": ["viaggi"],
                      "content": "Testo riservato #nascosto ![x](https://example.com/i.png)", "password": "apriti sesamo"});
    let (s, post) = env.post("/blogs/diario/posts", Some(anna), body).await;
    assert_eq!(s, StatusCode::CREATED, "{post}");
    assert_eq!((post["password_protected"].as_bool(), post["locked"].as_bool()), (Some(true), Some(false)));
    assert!(post.get("password_hash").is_none() && post.get("password").is_none(), "{post}");
    let id = post["id"].as_str().unwrap().to_string();
    env.post(&format!("/posts/{id}/publish"), Some(anna), json!({})).await;
    let (_, open) = env
        .post(
            "/blogs/diario/posts",
            Some(anna),
            json!({"slug": "aperto", "title": "Aperto", "content": "Testo libero"}),
        )
        .await;
    env.post(&format!("/posts/{}/publish", open["id"].as_str().unwrap()), Some(anna), json!({})).await;

    // locked for anonymous readers and for users who are not members
    for who in [None, Some(carla)] {
        let (s, p) = env.get("/blogs/diario/posts/segreto", who).await;
        assert_eq!(s, StatusCode::OK, "{p}");
        assert_eq!((p["locked"].as_bool(), p["content"].as_str()), (Some(true), Some("")), "{p}");
        assert_eq!((p["title"].as_str(), p["subtitle"].clone()), (Some("Segreto"), Value::Null));
        assert_eq!(p["tags"], json!(["viaggi"]), "no hashtag of the text");
        assert_eq!(p["image_metadata"], json!({}), "{p}");
        assert_eq!(env.get(&format!("/posts/{id}"), who).await.1["locked"], true);
        let (_, list) = env.get("/blogs/diario/posts", who).await;
        assert_eq!(find(&list, "segreto")["content"], "");
        assert_eq!(find(&list, "aperto")["locked"], false);
    }
    let (_, feed) = env.get("/feed/posts", None).await;
    assert_eq!(find(&feed, "segreto")["content"], "");
    // the search does not look in the text of a protected post, only in its title
    assert_eq!(env.get("/blogs/diario/search?q=riservato", None).await.1, json!([]));
    assert_eq!(env.get("/search/posts?q=riservato", None).await.1.as_array().map(Vec::len), Some(0));
    assert_eq!(env.get("/blogs/diario/search?q=Segreto", None).await.1[0]["locked"], true);
    // the media of a protected post are not in the bibliography
    let (_, media) = env.get("/blogs/diario/media-bibliography", None).await;
    assert_eq!(media, json!([]), "{media}");

    // owner and members (any role) read it whole
    for who in [anna, bruno] {
        let (_, p) = env.get("/blogs/diario/posts/segreto", Some(who)).await;
        assert_eq!((p["locked"].as_bool(), p["subtitle"].as_str()), (Some(false), Some("Sotto")), "{p}");
        assert!(p["content"].as_str().unwrap().starts_with("Testo riservato"));
        assert_eq!(find(&env.get("/blogs/diario/posts", Some(who)).await.1, "segreto")["locked"], false);
    }

    // unlock: wrong password, not protected, right password
    let (s, e) = unlock(&env, &id, "sbagliata").await;
    assert_eq!((s, e["code"].as_str()), (StatusCode::FORBIDDEN, Some("password_wrong")));
    let (s, e) = unlock(&env, open["id"].as_str().unwrap(), "qualsiasi").await;
    assert_eq!((s, e["code"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("not_protected")));
    let (s, t) = unlock(&env, &id, "apriti sesamo").await;
    assert_eq!(s, StatusCode::OK, "{t}");
    assert_eq!(t["header"], UNLOCK);
    let token = t["token"].as_str().unwrap().to_string();
    let (s, p) = get_with_token(&env, "/blogs/diario/posts/segreto", &token).await;
    assert_eq!((s, p["locked"].as_bool()), (StatusCode::OK, Some(false)), "{p}");
    assert_eq!(get_with_token(&env, &format!("/posts/{id}"), &token).await.1["locked"], false);
    // a token does not open another post, nor a forged one
    assert_eq!(get_with_token(&env, "/blogs/diario/posts/segreto", "x.1.00").await.1["locked"], true);

    // a translation keeps the password
    let tr = json!({"slug": "secret", "locale": "en", "title": "Secret", "content": "Hidden text"});
    let (s, en) = env.post(&format!("/posts/{id}/translations"), Some(anna), tr).await;
    assert_eq!((s, en["password_protected"].as_bool()), (StatusCode::CREATED, Some(true)), "{en}");

    // a new password invalidates the tokens; `null` removes it
    let (s, p) = env.patch(&format!("/posts/{id}"), Some(anna), json!({"password": "nuova password"})).await;
    assert_eq!((s, p["password_protected"].as_bool()), (StatusCode::OK, Some(true)), "{p}");
    assert_eq!(get_with_token(&env, "/blogs/diario/posts/segreto", &token).await.1["locked"], true);
    assert_eq!(unlock(&env, &id, "apriti sesamo").await.0, StatusCode::FORBIDDEN);
    assert_eq!(unlock(&env, &id, "nuova password").await.0, StatusCode::OK);
    assert_eq!(
        env.patch(&format!("/posts/{id}"), Some(anna), json!({"password": 3})).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (_, p) = env.patch(&format!("/posts/{id}"), Some(anna), json!({"title": "Segreto 2"})).await;
    assert_eq!(p["password_protected"], true, "absent = unchanged");
    let (_, p) = env.patch(&format!("/posts/{id}"), Some(anna), json!({"password": null})).await;
    assert_eq!(p["password_protected"], false);
    let (_, p) = env.get("/blogs/diario/posts/segreto", None).await;
    assert!(p["content"].as_str().unwrap().starts_with("Testo riservato"), "{p}");
}
