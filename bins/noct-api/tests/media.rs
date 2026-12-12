//! Blog images: upload (also with disguised content), library, cover, favicon,
//! quota and fail-open moderation. Local storage on a temporary directory.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use uuid::Uuid;

const PNG_HEAD: &[u8] = b"\x89PNG\r\n\x1a\n";

fn png(extra: usize) -> Vec<u8> {
    let mut v = PNG_HEAD.to_vec();
    v.extend(std::iter::repeat_n(7u8, extra));
    v
}

fn multipart(field: &str, filename: &str, content_type: &str, data: &[u8]) -> (String, Vec<u8>) {
    let mut body = format!(
        "--XBOUNDARYX\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(b"\r\n--XBOUNDARYX--\r\n");
    ("multipart/form-data; boundary=XBOUNDARYX".to_string(), body)
}

async fn upload(env: &Env, path: &str, who: Option<Uuid>, ct: &str, data: &[u8]) -> (StatusCode, Value) {
    let (content_type, body) = multipart("file", "foto", ct, data);
    let mut req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1{path}"))
        .header(header::CONTENT_TYPE, content_type);
    if let Some(u) = who {
        req = req.header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(u)));
    }
    let (s, _, j) = env.send(req.body(Body::from(body)).unwrap()).await;
    (s, j)
}

/// File on disk, starting from the public URL.
fn on_disk(env: &Env, url: &str) -> std::path::PathBuf {
    env.storage_dir.join(url.strip_prefix("http://localhost:8000/storage/").expect("URL del backend locale"))
}

struct World {
    env: Env,
    anna: Uuid,
    bruno: Uuid,
    carla: Uuid,
    blog: Uuid,
}

async fn world() -> World {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let carla = env.user("carla", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bruno, "co_autore").await;
    env.member(blog, carla, "mediatore").await;
    World { env, anna, bruno, carla, blog }
}

#[tokio::test]
async fn media_upload_validates_what_is_really_inside() {
    let w = world().await;
    let env = &w.env;
    let ok = png(100);
    assert_eq!(upload(env, "/blogs/diario/media", None, "image/png", &ok).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(upload(env, "/blogs/diario/media", Some(w.carla), "image/png", &ok).await.0, StatusCode::FORBIDDEN);
    assert_eq!(upload(env, "/blogs/inesistente/media", Some(w.anna), "image/png", &ok).await.0, StatusCode::NOT_FOUND);

    // declared type not allowed, content that is not an image, declared type different from the real one
    for (ct, data) in [
        ("image/svg+xml", b"<svg onload=alert(1)/>".to_vec()),
        ("image/png", b"<html><script>alert(1)</script></html>".to_vec()),
        ("image/jpeg", ok.clone()),
        ("text/plain", ok.clone()),
    ] {
        let (s, b) = upload(env, "/blogs/diario/media", Some(w.anna), ct, &data).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{ct}: {b}");
        assert!(detail(&b).contains("Formato immagine non supportato"), "{b}");
    }
    let (s, b) = upload(env, "/blogs/diario/media", Some(w.anna), "image/png", &png(25 * 1024 * 1024)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    assert!(detail(&b).contains("25 MiB"), "{b}");

    // multipart without the `file` field, or a body that is not multipart
    let (ct, body) = multipart("altro", "x", "image/png", &ok);
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/blogs/diario/media")
        .header(header::CONTENT_TYPE, ct)
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(w.anna)))
        .body(Body::from(body))
        .unwrap();
    assert_eq!(env.send(req).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(env.post("/blogs/diario/media", Some(w.anna), json!({})).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    let (s, m) = upload(env, "/blogs/diario/media", Some(w.bruno), "image/png", &ok).await;
    assert_eq!(s, StatusCode::CREATED, "{m}");
    assert_eq!(m["is_sensitive"], false, "moderazione non configurata: fail open");
    let url = m["url"].as_str().unwrap();
    assert!(
        url.contains(&format!("/notturni-content/notturni/userdata/{}/{}/media/", w.anna, w.blog)),
        "{url}: il prefisso usa il proprietario"
    );
    assert!(url.ends_with(".png"));
    assert_eq!(std::fs::read(on_disk(env, url)).unwrap(), ok);
    let (size, uploader): (i64, Uuid) = sqlx::query_as("SELECT size_bytes, uploader_id FROM media_files WHERE id = $1")
        .bind(Uuid::parse_str(m["media_id"].as_str().unwrap()).unwrap())
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!((size as usize, uploader), (ok.len(), w.bruno));

    // file served by the local storage: nosniff and short cache; the audit bucket is not served
    let path = url.strip_prefix("http://localhost:8000").expect("URL del backend locale");
    let req = Request::builder().method(Method::GET).uri(path).body(Body::empty()).unwrap();
    let (s, h, _) = env.send(req).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h.get("content-type").and_then(|v| v.to_str().ok()), Some("image/png"));
    assert_eq!(h.get("x-content-type-options").and_then(|v| v.to_str().ok()), Some("nosniff"));
    assert_eq!(
        h.get("cache-control").and_then(|v| v.to_str().ok()),
        Some("public, max-age=31536000, immutable"),
        "oggetti con chiave UUID mai sovrascritta: cache lunga e immutabile"
    );
    // a missing object must not stay in cache for a year
    let missing = format!("/storage/{}/non-esiste.png", path.split('/').nth(2).unwrap_or_default());
    let req = Request::builder().method(Method::GET).uri(missing).body(Body::empty()).unwrap();
    let (s, h, _) = env.send(req).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert!(
        h.get("cache-control").and_then(|v| v.to_str().ok()).is_none_or(|v| !v.contains("immutable")),
        "404 senza immutable"
    );
    let req = Request::builder().method(Method::GET).uri("/api/v1/health").body(Body::empty()).unwrap();
    assert!(env.send(req).await.1.get("x-content-type-options").is_none(), "nosniff solo su /storage/");
    w.env.teardown().await;
}

#[tokio::test]
async fn library_lists_updates_and_protects_used_images() {
    let w = world().await;
    let env = &w.env;
    let (_, up1) = upload(env, "/blogs/diario/media", Some(w.anna), "image/png", &png(10)).await;
    let (_, up2) = upload(env, "/blogs/diario/media", Some(w.bruno), "image/png", &png(20)).await;
    let (url1, url2) = (up1["url"].as_str().unwrap().to_string(), up2["url"].as_str().unwrap().to_string());
    let (id1, id2) = (up1["media_id"].as_str().unwrap().to_string(), up2["media_id"].as_str().unwrap().to_string());

    // list: owner and collaborators (also the mediator); the others no
    let stranger = env.user("estraneo", "utente").await;
    assert_eq!(env.get("/blogs/diario/media", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(env.get("/blogs/diario/media", Some(stranger)).await.0, StatusCode::FORBIDDEN);
    let (s, lib) = env.get("/blogs/diario/media", Some(w.carla)).await;
    assert_eq!(s, StatusCode::OK, "{lib}");
    assert_eq!(lib["items"].as_array().unwrap().len(), 2);
    assert_eq!(lib["total_bytes"], (PNG_HEAD.len() * 2 + 30) as i64);
    let item2 = lib["items"].as_array().unwrap().iter().find(|i| i["id"] == id2.as_str()).unwrap();
    assert_eq!(item2["uploader_username"], "bruno");
    assert_eq!(item2["used_in"], json!([]));
    assert_eq!(item2["used_as_blog_cover"], false);

    // alt, caption, notice: bruno writes, carla (mediator) does not
    let path = format!("/blogs/diario/media/{id1}");
    assert_eq!(env.patch(&path, Some(w.carla), json!({"alt_text": "x"})).await.0, StatusCode::FORBIDDEN);
    let (s, m) = env
        .patch(
            &path,
            Some(w.bruno),
            json!({"alt_text": "  Un gatto  ", "caption": "Didascalia", "categories": ["nudity", "nudity"]}),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{m}");
    assert_eq!((m["alt_text"].as_str(), m["caption"].as_str()), (Some("Un gatto"), Some("Didascalia")));
    assert_eq!(m["categories"], json!(["nudity"]));
    let (_, m) = env.patch(&path, Some(w.bruno), json!({"caption": "  "})).await;
    assert_eq!(m["caption"], Value::Null, "vuota = nessuna didascalia");
    assert_eq!(env.patch(&path, Some(w.bruno), json!({"categories": ["boh"]})).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        env.patch(&format!("/blogs/diario/media/{}", Uuid::new_v4()), Some(w.bruno), json!({})).await.0,
        StatusCode::NOT_FOUND
    );

    // an image cited in the text or used as the cover of a post is not deleted
    let (s, post) = env
        .post(
            "/blogs/diario/posts",
            Some(w.anna),
            json!({"slug": "p", "title": "P", "content": format!("![x]({url1})"), "cover_image_url": url2}),
        )
        .await;
    assert_eq!(s, StatusCode::CREATED, "{post}");
    let (_, lib) = env.get("/blogs/diario/media", Some(w.anna)).await;
    for item in lib["items"].as_array().unwrap() {
        assert_eq!(item["used_in"][0]["post_slug"], "p", "{item}");
        assert_eq!(item["used_in"][0]["permalink"], "/diario/p");
    }
    for id in [&id1, &id2] {
        let (s, b) =
            env.call(Method::DELETE, &format!("/blogs/diario/media/{id}"), Some(w.anna), None).await.into_pair();
        assert_eq!(s, StatusCode::CONFLICT, "{b}");
        assert!(detail(&b).contains("ancora usata"));
    }
    // frees the first: the text no longer cites it; the second stays as the cover of the post
    env.patch(
        &format!("/posts/{}", post["id"].as_str().unwrap()),
        Some(w.anna),
        json!({"content": "niente immagini", "cover_image_url": ""}),
    )
    .await;
    assert_eq!(env.delete(&format!("/blogs/diario/media/{id1}"), Some(w.anna)).await, StatusCode::NO_CONTENT);
    assert!(!on_disk(env, &url1).exists(), "l'oggetto su storage è stato cancellato");
    assert_eq!(env.delete(&format!("/blogs/diario/media/{id1}"), Some(w.anna)).await, StatusCode::NOT_FOUND);
    assert_eq!(env.delete(&format!("/blogs/diario/media/{id2}"), Some(w.carla)).await, StatusCode::FORBIDDEN);
    w.env.teardown().await;
}

#[tokio::test]
async fn first_used_at_is_the_earliest_published_post_date() {
    let w = world().await;
    let env = &w.env;
    let (id_unused, _) = uploaded(env, "diario", w.anna).await;
    let (id_draft, url_draft) = uploaded(env, "diario", w.anna).await;
    let (id_pub, url_pub) = uploaded(env, "diario", w.anna).await;
    for (slug, url, status, at) in [
        ("d", &url_draft, "draft", None),
        ("p1", &url_pub, "published", Some("2026-03-05T10:00:00Z")),
        ("p2", &url_pub, "published", Some("2026-02-01T10:00:00Z")),
    ] {
        let (s, post) = env
            .post(
                "/blogs/diario/posts",
                Some(w.anna),
                json!({"slug": slug, "title": slug, "content": format!("![x]({url})")}),
            )
            .await;
        assert_eq!(s, StatusCode::CREATED, "{post}");
        sqlx::query("UPDATE posts SET status = $2::post_status, published_at = $3::timestamptz WHERE id = $1")
            .bind(Uuid::parse_str(post["id"].as_str().unwrap()).unwrap())
            .bind(status)
            .bind(at)
            .execute(&env.pool)
            .await
            .unwrap();
    }
    let (_, lib) = env.get("/blogs/diario/media", Some(w.anna)).await;
    let first =
        |id: &str| lib["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap()["first_used_at"].clone();
    assert_eq!(first(&id_unused), Value::Null);
    assert_eq!(first(&id_draft), Value::Null);
    let got = first(&id_pub);
    assert!(got.as_str().unwrap().starts_with("2026-02-01T10:00:00"), "{got}");
    let (s, mine) = env.get("/users/me/media", Some(w.anna)).await;
    assert_eq!(s, StatusCode::OK, "{mine}");
    let pubd = mine.as_array().unwrap().iter().find(|i| i["id"] == id_pub.as_str()).unwrap();
    assert!(pubd["first_used_at"].as_str().unwrap().starts_with("2026-02-01"), "{pubd}");
    w.env.teardown().await;
}

#[tokio::test]
async fn sync_imports_images_cited_in_posts() {
    let w = world().await;
    let env = &w.env;
    for (slug, md) in [
        ("a", "![uno](https://i.org/1.png) ![due](https://i.org/2.png \"sensitive:nudity\")"),
        ("b", "![uno bis](https://i.org/1.png \"sensitive\")"),
    ] {
        env.post("/blogs/diario/posts", Some(w.anna), json!({"slug": slug, "title": slug, "content": md})).await;
    }
    assert_eq!(env.post("/blogs/diario/media/sync", Some(w.carla), json!({})).await.0, StatusCode::FORBIDDEN);
    let (s, lib) = env.post("/blogs/diario/media/sync", Some(w.anna), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{lib}");
    let items = lib["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let one = items.iter().find(|i| i["url"] == "https://i.org/1.png").unwrap();
    assert_eq!(one["is_sensitive"], true, "una citazione sensibile basta");
    assert_eq!((one["size_bytes"].as_i64(), one["uploader_username"].clone()), (Some(0), Value::Null));
    assert_eq!(one["used_in"].as_array().unwrap().len(), 2);
    // idempotent
    let (_, again) = env.post("/blogs/diario/media/sync", Some(w.anna), json!({})).await;
    assert_eq!(again["items"].as_array().unwrap().len(), 2);
    w.env.teardown().await;
}

#[tokio::test]
async fn cover_and_favicon_are_owner_only_and_replace_cleanly() {
    let w = world().await;
    let env = &w.env;
    let p = png(30);

    assert_eq!(upload(env, "/blogs/diario/cover-image", Some(w.bruno), "image/png", &p).await.0, StatusCode::FORBIDDEN);
    assert_eq!(upload(env, "/blogs/diario/cover-image", None, "image/png", &p).await.0, StatusCode::UNAUTHORIZED);
    let (s, b) = env.patch("/blogs/diario/cover-image", Some(w.anna), json!({"categories": []})).await;
    assert_eq!((s, detail(&b)), (StatusCode::BAD_REQUEST, "Il blog non ha una cover da annotare."));

    let (s, blog) = upload(env, "/blogs/diario/cover-image", Some(w.anna), "image/png", &p).await;
    assert_eq!(s, StatusCode::CREATED, "{blog}");
    let cover = blog["cover_image_url"].as_str().unwrap().to_string();
    assert_eq!(
        (blog["cover_image_is_sensitive"].as_bool(), blog["owner_id"].clone()),
        (Some(false), json!(w.anna.to_string()))
    );
    assert!(on_disk(env, &cover).exists());
    let (_, lib) = env.get("/blogs/diario/media", Some(w.anna)).await;
    assert_eq!(lib["items"][0]["used_as_blog_cover"], true, "la copertina entra nella libreria");

    let (s, blog) = env
        .patch("/blogs/diario/cover-image", Some(w.anna), json!({"categories": ["explicit"], "alt_text": "Mare"}))
        .await;
    assert_eq!(s, StatusCode::OK, "{blog}");
    assert_eq!(
        (
            blog["cover_image_is_sensitive"].clone(),
            blog["cover_image_categories"].clone(),
            blog["cover_image_alt_text"].clone()
        ),
        (json!(true), json!(["explicit"]), json!("Mare"))
    );
    let (_, blog) = env.patch("/blogs/diario/cover-image", Some(w.anna), json!({"categories": []})).await;
    assert_eq!(
        (blog["cover_image_is_sensitive"].clone(), blog["cover_image_alt_text"].clone()),
        (json!(false), json!("Mare")),
        "alt assente: invariato"
    );
    let (_, blog) =
        env.patch("/blogs/diario/cover-image", Some(w.anna), json!({"categories": [], "alt_text": null})).await;
    assert_eq!(blog["cover_image_alt_text"], "");
    assert_eq!(
        env.patch("/blogs/diario/cover-image", Some(w.anna), json!({"categories": ["boh"]})).await.0,
        StatusCode::BAD_REQUEST
    );

    // the image that is the cover is not deleted from the library
    let media_id = lib["items"][0]["id"].as_str().unwrap();
    assert_eq!(env.delete(&format!("/blogs/diario/media/{media_id}"), Some(w.anna)).await, StatusCode::CONFLICT);
    let (s, blog) = env.call(Method::DELETE, "/blogs/diario/cover-image", Some(w.anna), None).await.into_pair();
    assert_eq!((s, blog["cover_image_url"].clone()), (StatusCode::OK, Value::Null));
    assert!(on_disk(env, &cover).exists(), "l'oggetto della copertina resta");
    assert_eq!(env.delete(&format!("/blogs/diario/media/{media_id}"), Some(w.anna)).await, StatusCode::NO_CONTENT);

    // favicon
    assert_eq!(upload(env, "/blogs/diario/favicon", Some(w.bruno), "image/png", &p).await.0, StatusCode::FORBIDDEN);
    let gif = b"GIF89a....".to_vec();
    assert_eq!(
        upload(env, "/blogs/diario/favicon", Some(w.anna), "image/gif", &gif).await.0,
        StatusCode::BAD_REQUEST,
        "niente GIF"
    );
    let (s, b) = upload(env, "/blogs/diario/favicon", Some(w.anna), "image/png", &png(600 * 1024)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    assert!(detail(&b).contains("512 KiB"));
    let (s, blog) = upload(env, "/blogs/diario/favicon", Some(w.anna), "image/png", &p).await;
    assert_eq!(s, StatusCode::CREATED, "{blog}");
    let first = blog["favicon_url"].as_str().unwrap().to_string();
    assert!(first.contains(&format!("/avatars/favicons/{}/", w.blog)), "{first}");
    assert!(on_disk(env, &first).exists());
    let (_, blog) = upload(env, "/blogs/diario/favicon", Some(w.anna), "image/png", &png(40)).await;
    let second = blog["favicon_url"].as_str().unwrap().to_string();
    assert_ne!(first, second);
    assert!(!on_disk(env, &first).exists(), "la favicon precedente è stata cancellata");
    assert!(on_disk(env, &second).exists());
    assert_eq!(env.get("/blogs/diario", None).await.1["favicon_url"], second.as_str());
    let (_, blog) = env.call(Method::DELETE, "/blogs/diario/favicon", Some(w.anna), None).await.into_pair();
    assert_eq!(blog["favicon_url"], Value::Null);
    assert!(!on_disk(env, &second).exists());
    // idempotent
    assert_eq!(env.call(Method::DELETE, "/blogs/diario/favicon", Some(w.anna), None).await.0, StatusCode::OK);
    w.env.teardown().await;
}

#[tokio::test]
async fn cover_format_and_focus_are_stored_and_partially_updated() {
    let w = world().await;
    let env = &w.env;
    let path = "/blogs/diario/cover-image";

    let (s, blog) = upload(env, path, Some(w.anna), "image/png", &png(30)).await;
    assert_eq!(s, StatusCode::CREATED, "{blog}");
    assert_eq!(
        (blog["cover_image_format"].clone(), blog["cover_image_focus_y"].clone()),
        (json!("panoramic"), json!(50)),
        "valori predefiniti"
    );

    // the body without `categories` does not touch the notice and the existing categories
    let (s, blog) = env.patch(path, Some(w.anna), json!({"categories": ["explicit"], "alt_text": "Mare"})).await;
    assert_eq!(s, StatusCode::OK, "{blog}");
    let (s, blog) = env.patch(path, Some(w.anna), json!({"format": "tall", "focus_y": 20})).await;
    assert_eq!(s, StatusCode::OK, "{blog}");
    assert_eq!(
        (
            blog["cover_image_format"].clone(),
            blog["cover_image_focus_y"].clone(),
            blog["cover_image_is_sensitive"].clone(),
            blog["cover_image_categories"].clone(),
            blog["cover_image_alt_text"].clone()
        ),
        (json!("tall"), json!(20), json!(true), json!(["explicit"]), json!("Mare"))
    );
    let (_, got) = env.get("/blogs/diario", Some(w.anna)).await;
    assert_eq!((got["cover_image_format"].clone(), got["cover_image_focus_y"].clone()), (json!("tall"), json!(20)));

    // invalid values: 400 and no change
    for body in [
        json!({"format": "square"}),
        json!({"format": null}),
        json!({"format": 3}),
        json!({"focus_y": 101}),
        json!({"focus_y": -1}),
        json!({"focus_y": 10.5}),
        json!({"focus_y": null}),
    ] {
        let (s, b) = env.patch(path, Some(w.anna), body.clone()).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{body}: {b}");
    }
    let (_, got) = env.get("/blogs/diario", Some(w.anna)).await;
    assert_eq!((got["cover_image_format"].clone(), got["cover_image_focus_y"].clone()), (json!("tall"), json!(20)));

    // included limits
    let (s, blog) = env.patch(path, Some(w.anna), json!({"focus_y": 0, "format": "standard"})).await;
    assert_eq!((s, blog["cover_image_focus_y"].clone()), (StatusCode::OK, json!(0)));
    let (_, blog) = env.patch(path, Some(w.anna), json!({"focus_y": 100})).await;
    assert_eq!(
        (blog["cover_image_focus_y"].clone(), blog["cover_image_format"].clone()),
        (json!(100), json!("standard"))
    );
    env.patch(path, Some(w.anna), json!({"format": "tall", "focus_y": 20})).await;

    // a new cover resets the focal point to 50 and keeps the format
    let (s, blog) = upload(env, path, Some(w.anna), "image/png", &png(31)).await;
    assert_eq!(s, StatusCode::CREATED, "{blog}");
    assert_eq!(
        (
            blog["cover_image_format"].clone(),
            blog["cover_image_focus_y"].clone(),
            blog["cover_image_is_sensitive"].clone()
        ),
        (json!("tall"), json!(50), json!(false))
    );

    // removal resets the focal point to 50 and keeps the format
    env.patch(path, Some(w.anna), json!({"focus_y": 70})).await;
    let (s, blog) = env.call(Method::DELETE, path, Some(w.anna), None).await.into_pair();
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (blog["cover_image_url"].clone(), blog["cover_image_format"].clone(), blog["cover_image_focus_y"].clone()),
        (Value::Null, json!("tall"), json!(50))
    );
    w.env.teardown().await;
}

#[tokio::test]
async fn storage_quota_is_enforced_per_blog() {
    let w = world().await;
    let env = &w.env;
    assert_eq!(
        upload(env, "/blogs/diario/media", Some(w.anna), "image/png", &png(900 * 1024)).await.0,
        StatusCode::CREATED,
        "nessun limite di default"
    );
    sqlx::query("INSERT INTO platform_config (id, max_blog_storage_mb) VALUES (1, 1) ON CONFLICT (id) DO UPDATE SET max_blog_storage_mb = 1")
        .execute(&env.pool).await.unwrap();
    let (s, b) = upload(env, "/blogs/diario/media", Some(w.anna), "image/png", &png(200 * 1024)).await;
    assert_eq!((s, detail(&b)), (StatusCode::PAYLOAD_TOO_LARGE, "Spazio massimo per questo blog superato (1 MB)."));
    let (s, _) = upload(env, "/blogs/diario/cover-image", Some(w.anna), "image/png", &png(200 * 1024)).await;
    assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE, "vale anche per la copertina");
    assert_eq!(
        upload(env, "/blogs/diario/media", Some(w.anna), "image/png", &png(50 * 1024)).await.0,
        StatusCode::CREATED
    );
    // another blog has its own space
    env.blog("altro", w.anna, "public").await;
    assert_eq!(
        upload(env, "/blogs/altro/media", Some(w.anna), "image/png", &png(900 * 1024)).await.0,
        StatusCode::CREATED
    );
    w.env.teardown().await;
}

/// Fake moderation service: always answers `is_sensitive: true`.
async fn fake_moderation() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { return };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 64 * 1024];
                let mut total = 0;
                // reads up to the end of the multipart (the last boundary ends with "--\r\n")
                loop {
                    let n = sock.read(&mut buf[total..]).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    total += n;
                    if buf[..total].ends_with(b"--\r\n") {
                        break;
                    }
                }
                let body = r#"{"is_sensitive": true}"#;
                let _ = sock
                    .write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes())
                    .await;
            });
        }
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn moderation_flags_uploads_and_never_blocks_them() {
    let url = fake_moderation().await;
    let configure = move |cfg: &mut noct_core::Config| cfg.moderation_service_url = Some(url.clone());
    let env = setup_with(&["image_moderation"], &[], Some(&configure)).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let (s, m) = upload(&env, "/blogs/diario/media", Some(anna), "image/png", &png(50)).await;
    assert_eq!((s, m["is_sensitive"].as_bool()), (StatusCode::CREATED, Some(true)), "{m}");
    let (_, blog) = upload(&env, "/blogs/diario/cover-image", Some(anna), "image/png", &png(50)).await;
    assert_eq!(blog["cover_image_is_sensitive"], true);
    env.teardown().await;

    // the disabled module is the switch: even with the service configured, nothing is classified
    let url = fake_moderation().await;
    let env = setup_with(&[], &[], Some(&move |cfg| cfg.moderation_service_url = Some(url.clone()))).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let (s, m) = upload(&env, "/blogs/diario/media", Some(anna), "image/png", &png(50)).await;
    assert_eq!((s, m["is_sensitive"].as_bool()), (StatusCode::CREATED, Some(false)), "{m}");
    env.teardown().await;

    // unreachable service: the upload succeeds anyway, not sensitive
    let env = setup_with(
        &["image_moderation"],
        &[],
        Some(&|cfg| cfg.moderation_service_url = Some("http://127.0.0.1:1".into())),
    )
    .await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let (s, m) = upload(&env, "/blogs/diario/media", Some(anna), "image/png", &png(50)).await;
    assert_eq!((s, m["is_sensitive"].as_bool()), (StatusCode::CREATED, Some(false)), "{m}");
    env.teardown().await;
}

// ---- references, title, bulk delete ------------------------------------------------------------------------

const REFERENCE_MODULES: &[&str] =
    &["pages", "wiki", "publications", "notes", "newsletter", "branding", "legal", "comments", "sandbox"];

async fn uploaded(env: &Env, blog: &str, who: Uuid) -> (String, String) {
    let (s, m) = upload(env, &format!("/blogs/{blog}/media"), Some(who), "image/png", &png(10)).await;
    assert_eq!(s, StatusCode::CREATED, "{m}");
    (m["media_id"].as_str().unwrap().to_string(), m["url"].as_str().unwrap().to_string())
}

async fn exec(env: &Env, sql: &str) {
    sqlx::raw_sql(sql).execute(&env.pool).await.unwrap_or_else(|e| panic!("{sql}: {e}"));
}

#[tokio::test]
async fn every_kind_of_reference_blocks_deletion() {
    let env = setup(REFERENCE_MODULES, &[]).await;
    let anna = env.user("anna", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    let other = env.blog("altro", anna, "public").await;
    let (id, url) = uploaded(&env, "diario", anna).await;
    let path = format!("/blogs/diario/media/{id}");
    // a post of another blog holds the references that need a post
    let post: Uuid = sqlx::query_scalar(
        "INSERT INTO posts (blog_id, author_id, author_display_name, translation_group_id, title, slug, content)
         VALUES ($1, $2, 'anna', gen_random_uuid(), 'Host', 'host', '') RETURNING id",
    )
    .bind(other)
    .bind(anna)
    .fetch_one(&env.pool)
    .await
    .unwrap();
    // the object key matches a relative URL too
    let relative = url.strip_prefix("http://localhost:8000").unwrap().to_string();
    let md = format!("![x]({url})");
    let cases: Vec<(&str, String, String)> = vec![
        ("post", format!("UPDATE posts SET content = '![x]({relative})'"), "UPDATE posts SET content = ''".into()),
        (
            "post_cover",
            format!("UPDATE posts SET cover_image_url = '{url}'"),
            "UPDATE posts SET cover_image_url = NULL".into(),
        ),
        (
            "revision",
            format!("INSERT INTO post_revisions (post_id, revision, title, content) VALUES ('{post}', 1, 't', '{md}')"),
            "DELETE FROM post_revisions".into(),
        ),
        (
            "blog_cover",
            format!("UPDATE blogs SET cover_image_url = '{url}' WHERE id = '{other}'"),
            "UPDATE blogs SET cover_image_url = NULL".into(),
        ),
        (
            "blog",
            format!("UPDATE blogs SET description = '{relative}' WHERE id = '{other}'"),
            "UPDATE blogs SET description = NULL".into(),
        ),
        (
            "blog_config",
            format!("INSERT INTO blog_configs (blog_id, config) VALUES ('{blog}', '{{\"bg\": \"{url}\"}}')"),
            "DELETE FROM blog_configs".into(),
        ),
        (
            "page",
            format!(
                "INSERT INTO blog_pages (blog_id, slug, locale, title, content) VALUES ('{blog}', 'a', 'it', 't', '{md}')"
            ),
            "DELETE FROM blog_pages".into(),
        ),
        (
            "page",
            format!("INSERT INTO platform_pages (slug, locale, title, content) VALUES ('a', 'it', 't', '{md}')"),
            "DELETE FROM platform_pages".into(),
        ),
        (
            "publication",
            format!("INSERT INTO publications (blog_id, name, title, description) VALUES ('{blog}', 'a', 't', '{md}')"),
            "DELETE FROM publications".into(),
        ),
        (
            "note",
            format!("INSERT INTO blog_notes (blog_id, content, normalized) VALUES ('{blog}', '{md}', 'x')"),
            "DELETE FROM blog_notes".into(),
        ),
        (
            "note",
            format!("INSERT INTO post_notes (post_id, idx, content, url) VALUES ('{post}', 1, 'n', '{url}')"),
            "DELETE FROM post_notes".into(),
        ),
        (
            "comment",
            format!("INSERT INTO comments (post_id, author_display_name, content) VALUES ('{post}', 'x', '{md}')"),
            "DELETE FROM comments".into(),
        ),
        (
            "sandbox",
            format!("INSERT INTO sandbox_notes (blog_id, title, body) VALUES ('{blog}', 't', '{md}')"),
            "DELETE FROM sandbox_notes".into(),
        ),
        (
            "newsletter",
            format!(
                "INSERT INTO newsletter_campaigns (blog_id, kind, subject, body_markdown) VALUES ('{blog}', 'manual', 's', '{md}')"
            ),
            "DELETE FROM newsletter_campaigns".into(),
        ),
        (
            "newsletter",
            format!("INSERT INTO newsletter_blog_settings (blog_id, banner_url) VALUES ('{blog}', '{url}')"),
            "DELETE FROM newsletter_blog_settings".into(),
        ),
        (
            "newsletter",
            format!("INSERT INTO newsletter_platform_settings (id, banner_url) VALUES (1, '{url}')"),
            "DELETE FROM newsletter_platform_settings".into(),
        ),
        (
            "branding",
            format!(
                "INSERT INTO site_branding (id, extra_meta) VALUES (1, '[{{\"name\": \"i\", \"content\": \"{url}\"}}]')"
            ),
            "DELETE FROM site_branding".into(),
        ),
        (
            "legal",
            format!("INSERT INTO legal_documents (doc, locale, title, content) VALUES ('privacy', 'zz', 't', '{md}')"),
            "DELETE FROM legal_documents WHERE locale = 'zz'".into(),
        ),
        (
            "site_text",
            format!(
                "INSERT INTO platform_config (id, footer_column1_markdown) VALUES (1, '{md}') ON CONFLICT (id) DO UPDATE SET footer_column1_markdown = EXCLUDED.footer_column1_markdown"
            ),
            "UPDATE platform_config SET footer_column1_markdown = ''".into(),
        ),
        (
            "site_text",
            format!("INSERT INTO site_texts (locale, key, value) VALUES ('it', 'k', '{md}')"),
            "DELETE FROM site_texts".into(),
        ),
        (
            "avatar",
            format!("UPDATE users SET avatar_object_key = '{}'", relative.rsplit_once("/notturni-content/").unwrap().1),
            "UPDATE users SET avatar_object_key = NULL".into(),
        ),
        ("profile", format!("UPDATE users SET bio = '{md}'"), "UPDATE users SET bio = NULL".into()),
        (
            "profile",
            format!("INSERT INTO social_links (user_id, label, url) VALUES ('{anna}', 'l', '{url}')"),
            "DELETE FROM social_links".into(),
        ),
    ];
    for (kind, add, remove) in &cases {
        exec(&env, add).await;
        let (s, b) = env.call(Method::DELETE, &path, Some(anna), None).await.into_pair();
        assert_eq!(s, StatusCode::CONFLICT, "{kind}: {add}: {b}");
        for list in ["/blogs/diario/media", "/users/me/media"] {
            let (_, lib) = env.get(list, Some(anna)).await;
            let items = if lib.is_array() { &lib } else { &lib["items"] };
            let used = items[0]["used_in"].as_array().unwrap();
            assert!(used.iter().any(|u| u["kind"] == *kind), "{kind} in {list}: {lib}");
        }
        exec(&env, remove).await;
    }
    assert_eq!(env.delete(&path, Some(anna)).await, StatusCode::NO_CONTENT);
    let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'media.deleted'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(audits, 1);
    env.teardown().await;
}

#[tokio::test]
async fn a_variant_url_counts_and_deletion_removes_the_variants() {
    let w = world().await;
    let env = &w.env;
    let bucket = &env.state.config.storage.bucket_content;
    let key = "site/media/abc-800x400.png";
    let variant = "site/media/abc-800x400-600.webp";
    for k in [key, variant] {
        env.state.services.storage.put(bucket, k, png(1).into(), "image/png").await.unwrap();
    }
    let url = env.state.services.storage.public_url(bucket, key);
    let variant_url = env.state.services.storage.public_url(bucket, variant);
    let id: Uuid =
        sqlx::query_scalar("INSERT INTO media_files (blog_id, object_key, url) VALUES ($1, $2, $3) RETURNING id")
            .bind(w.blog)
            .bind(key)
            .bind(&url)
            .fetch_one(&env.pool)
            .await
            .unwrap();
    let path = format!("/blogs/diario/media/{id}");
    exec(env, &format!("UPDATE blogs SET description = '{variant_url}'")).await;
    assert_eq!(env.delete(&path, Some(w.anna)).await, StatusCode::CONFLICT);
    exec(env, "UPDATE blogs SET description = NULL").await;
    assert_eq!(env.delete(&path, Some(w.anna)).await, StatusCode::NO_CONTENT);
    assert!(!on_disk(env, &url).exists());
    assert!(!on_disk(env, &variant_url).exists());
    w.env.teardown().await;
}

#[tokio::test]
async fn references_in_foreign_blogs_block_without_disclosing_them() {
    let w = world().await;
    let env = &w.env;
    let (id, url) = uploaded(env, "diario", w.anna).await;
    let stranger = env.user("estraneo", "utente").await;
    env.blog("segreto", stranger, "private").await;
    let (s, post) = env
        .post(
            "/blogs/segreto/posts",
            Some(stranger),
            json!({"slug": "riservato", "title": "Riservato", "content": format!("![x]({url})")}),
        )
        .await;
    assert_eq!(s, StatusCode::CREATED, "{post}");
    let (_, lib) = env.get("/blogs/diario/media", Some(w.anna)).await;
    assert_eq!(
        lib["items"][0]["used_in"],
        json!([{"kind": "post", "title": null, "link": null, "post_id": null, "post_slug": null,
                "post_title": null, "permalink": null}])
    );
    assert_eq!(env.delete(&format!("/blogs/diario/media/{id}"), Some(w.anna)).await, StatusCode::CONFLICT);
    w.env.teardown().await;
}

#[tokio::test]
async fn title_is_saved_listed_and_limited() {
    let w = world().await;
    let env = &w.env;
    let (id, _) = uploaded(env, "diario", w.anna).await;
    let path = format!("/blogs/diario/media/{id}");
    let (_, lib) = env.get("/blogs/diario/media", Some(w.anna)).await;
    assert_eq!(lib["items"][0]["title"], "");
    let (s, m) = env.patch(&path, Some(w.anna), json!({"title": "  Tramonto  "})).await;
    assert_eq!((s, m["title"].as_str()), (StatusCode::OK, Some("Tramonto")), "{m}");
    let (_, m) = env.patch(&path, Some(w.anna), json!({"alt_text": "a"})).await;
    assert_eq!(m["title"], "Tramonto", "absent: unchanged");
    let (s, _) = env.patch(&path, Some(w.anna), json!({"title": "è".repeat(201)})).await;
    assert!(s.is_client_error(), "{s}");
    assert_eq!(env.patch(&path, Some(w.anna), json!({"title": "è".repeat(200)})).await.0, StatusCode::OK);
    let (_, mine) = env.get("/users/me/media", Some(w.anna)).await;
    assert_eq!(mine[0]["title"], "è".repeat(200));
    assert_eq!(mine[0]["blog_slug"], "diario");
    w.env.teardown().await;
}

#[tokio::test]
async fn bulk_delete_removes_only_unused_media_of_the_blog() {
    let w = world().await;
    let env = &w.env;
    env.blog("altro", w.anna, "public").await;
    let (free, free_url) = uploaded(env, "diario", w.anna).await;
    let (used, used_url) = uploaded(env, "diario", w.anna).await;
    let (foreign, foreign_url) = uploaded(env, "altro", w.anna).await;
    exec(env, &format!("UPDATE blogs SET description = '{used_url}' WHERE slug = 'altro'")).await;
    let path = "/blogs/diario/media/delete";
    let missing = Uuid::new_v4().to_string();
    let body = json!({"ids": [free, used, foreign, missing, free]});

    assert_eq!(env.post(path, None, body.clone()).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(env.post(path, Some(w.carla), body.clone()).await.0, StatusCode::FORBIDDEN);
    let stranger = env.user("estraneo", "utente").await;
    assert_eq!(env.post(path, Some(stranger), body.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(env.post(path, Some(w.anna), json!({"ids": []})).await.0, StatusCode::BAD_REQUEST);
    let many: Vec<String> = (0..101).map(|_| Uuid::new_v4().to_string()).collect();
    assert_eq!(env.post(path, Some(w.anna), json!({"ids": many})).await.0, StatusCode::BAD_REQUEST);
    assert!(env.post(path, Some(w.anna), json!({"ids": ["boh"]})).await.0.is_client_error());
    assert!(on_disk(env, &free_url).exists());

    let (s, out) = env.post(path, Some(w.anna), body).await;
    assert_eq!(s, StatusCode::OK, "{out}");
    assert_eq!(out["deleted"], json!([free]));
    let blocked: Vec<(&str, &str)> = out["blocked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| (b["id"].as_str().unwrap(), b["reason"].as_str().unwrap()))
        .collect();
    assert_eq!(blocked, [(used.as_str(), "in_use"), (foreign.as_str(), "not_found"), (missing.as_str(), "not_found")]);
    assert_eq!(out["blocked"][0]["used_in"][0]["kind"], "blog");
    assert!(!on_disk(env, &free_url).exists());
    assert!(on_disk(env, &used_url).exists() && on_disk(env, &foreign_url).exists());
    let (actor, payload): (Uuid, Value) =
        sqlx::query_as("SELECT actor_id, payload FROM audit_log WHERE action = 'media.deleted'")
            .fetch_one(&env.pool)
            .await
            .unwrap();
    assert_eq!(actor, w.anna);
    assert_eq!(payload["media"].as_array().unwrap().len(), 1);
    w.env.teardown().await;
}

/// A write that holds a lock on a searched table for longer than `lock_timeout` (5 s) makes the
/// delete answer `503` `media_busy`, not a server error; nothing is deleted.
#[tokio::test]
async fn bulk_delete_answers_busy_when_the_lock_times_out() {
    let w = world().await;
    let env = &w.env;
    let (free, free_url) = uploaded(env, "diario", w.anna).await;
    let mut writer = env.pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE blogs IN ROW EXCLUSIVE MODE").execute(&mut *writer).await.unwrap();
    let (s, out) = env.post("/blogs/diario/media/delete", Some(w.anna), json!({"ids": [free]})).await;
    writer.rollback().await.unwrap();
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE, "{out}");
    assert_eq!(out["code"], "media_busy");
    assert!(on_disk(env, &free_url).exists());
    w.env.teardown().await;
}

// ---- resize on upload ----------------------------------------------------------------------------------------

/// Synthetic image encoded in the requested format.
fn picture(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(width, height).write_to(&mut out, format).unwrap();
    out.into_inner()
}

fn dimensions(data: &[u8]) -> (u32, u32) {
    let reader = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().unwrap();
    reader.into_dimensions().unwrap()
}

/// Upload with a `keep_original` text field, placed before or after `file`.
async fn upload_keep(env: &Env, path: &str, who: Uuid, data: &[u8], keep: &str, first: bool) -> (StatusCode, Value) {
    let (content_type, file) = multipart("file", "foto.png", "image/png", data);
    let field = format!("--XBOUNDARYX\r\nContent-Disposition: form-data; name=\"keep_original\"\r\n\r\n{keep}\r\n");
    let closing = b"--XBOUNDARYX--\r\n";
    let body = if first {
        [field.as_bytes(), &file].concat()
    } else {
        [&file[..file.len() - closing.len()], field.as_bytes(), closing].concat()
    };
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1{path}"))
        .header(header::CONTENT_TYPE, content_type)
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .body(Body::from(body))
        .unwrap();
    let (s, _, j) = env.send(req).await;
    (s, j)
}

/// Size recorded for a media row, and size of its files on disk (main file and variants).
async fn stored_sizes(env: &Env, url: &str, widths: &[u32]) -> (i64, i64) {
    let recorded: i64 = sqlx::query_scalar("SELECT size_bytes FROM media_files WHERE url = $1")
        .bind(url)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    let main = on_disk(env, url);
    let stem = main.with_extension("");
    let variants = widths.iter().map(|w| std::path::PathBuf::from(format!("{}-{w}.webp", stem.display())));
    let on_disk = std::iter::once(main.clone()).chain(variants).map(|p| std::fs::metadata(p).unwrap().len() as i64);
    (recorded, on_disk.sum())
}

#[tokio::test]
async fn large_images_are_resized_unless_the_original_is_requested() {
    let w = world().await;
    let env = &w.env;
    let big = picture(3000, 600, image::ImageFormat::Png);

    for path in ["/blogs/diario/media", "/blogs/diario/cover-image"] {
        let (s, b) = upload(env, path, Some(w.anna), "image/png", &big).await;
        assert_eq!(s, StatusCode::CREATED, "{b}");
        let url = b["url"].as_str().or_else(|| b["cover_image_url"].as_str()).unwrap();
        assert!(url.ends_with("-2500x500.png"), "{url}");
        assert_eq!(dimensions(&std::fs::read(on_disk(env, url)).unwrap()), (2500, 500));
        // the quota counts exactly the stored bytes
        let (recorded, actual) = stored_sizes(env, url, &[2500, 1875, 1250, 625]).await;
        assert_eq!(recorded, actual);

        for first in [true, false] {
            let (s, b) = upload_keep(env, path, w.anna, &big, "true", first).await;
            assert_eq!(s, StatusCode::CREATED, "{b}");
            let url = b["url"].as_str().or_else(|| b["cover_image_url"].as_str()).unwrap();
            assert!(url.ends_with("-3000x600.png"), "{url}");
            assert_eq!(std::fs::read(on_disk(env, url)).unwrap(), big);
            let (recorded, actual) = stored_sizes(env, url, &[2560, 1920, 1280, 640]).await;
            assert_eq!(recorded, actual);
        }
        let (s, b) = upload_keep(env, path, w.anna, &big, "false", false).await;
        assert_eq!(s, StatusCode::CREATED, "{b}");
        assert!(b.to_string().contains("-2500x500.png"), "{b}");

        let (s, b) = upload_keep(env, path, w.anna, &big, "si", false).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
        assert!(detail(&b).contains("keep_original"), "{b}");
    }
    w.env.teardown().await;
}

#[tokio::test]
async fn private_metadata_is_removed_unless_the_original_is_requested() {
    let w = world().await;
    let env = &w.env;
    let clean = picture(40, 20, image::ImageFormat::Jpeg);
    // APP1 EXIF holding only a synthetic private string after the TIFF header
    let exif = b"\xFF\xE1\x00\x1aExif\0\0II*\0\x08\0\0\0GPS-SECRET";
    let dirty = [&clean[..2], exif, &clean[2..]].concat();

    for path in ["/blogs/diario/media", "/blogs/diario/cover-image"] {
        let (s, b) = upload(env, path, Some(w.anna), "image/jpeg", &dirty).await;
        assert_eq!(s, StatusCode::CREATED, "{b}");
        let url = b["url"].as_str().or_else(|| b["cover_image_url"].as_str()).unwrap();
        assert_eq!(std::fs::read(on_disk(env, url)).unwrap(), clean);
        // the quota counts the cleaned file
        let (recorded, actual) = stored_sizes(env, url, &[40]).await;
        assert_eq!(recorded, actual);

        let (content_type, body) = multipart("file", "foto.jpg", "image/jpeg", &dirty);
        let closing = b"--XBOUNDARYX--\r\n";
        let field = b"--XBOUNDARYX\r\nContent-Disposition: form-data; name=\"keep_original\"\r\n\r\ntrue\r\n";
        let body = [&body[..body.len() - closing.len()], field, closing].concat();
        let req = Request::builder()
            .method(Method::POST)
            .uri(format!("/api/v1{path}"))
            .header(header::CONTENT_TYPE, content_type)
            .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(w.anna)))
            .body(Body::from(body))
            .unwrap();
        let (s, _, b) = env.send(req).await;
        assert_eq!(s, StatusCode::CREATED, "{b}");
        let url = b["url"].as_str().or_else(|| b["cover_image_url"].as_str()).unwrap();
        assert_eq!(std::fs::read(on_disk(env, url)).unwrap(), dirty);
    }
    w.env.teardown().await;
}

#[tokio::test]
async fn upload_limits_apply_to_both_routes() {
    let w = world().await;
    let env = &w.env;
    // PNG header that declares 10000x6001, just over 60 megapixels (CRC of the patched IHDR included)
    let mut huge = picture(1, 1, image::ImageFormat::Png);
    huge[16..24].copy_from_slice(&[0, 0, 0x27, 0x10, 0, 0, 0x17, 0x71]);
    let crc = !huge[12..29].iter().fold(!0u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |c, _| (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg()))
    });
    huge[29..33].copy_from_slice(&crc.to_be_bytes());

    for path in ["/blogs/diario/media", "/blogs/diario/cover-image"] {
        let (s, b) = upload(env, path, Some(w.anna), "image/png", &huge).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
        assert!(detail(&b).contains("60 megapixel"), "{b}");

        // exactly 25 MiB passes the route body limit and the file limit
        let max = png(25 * 1024 * 1024 - PNG_HEAD.len());
        let (s, b) = upload(env, path, Some(w.anna), "image/png", &max).await;
        assert_eq!(s, StatusCode::CREATED, "{b}");
        let (s, b) = upload(env, path, Some(w.anna), "image/png", &png(25 * 1024 * 1024)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
        assert!(detail(&b).contains("25 MiB"), "{b}");
    }
    w.env.teardown().await;
}

/// Fake moderation service that hands over the head of each request it receives.
async fn recording_moderation() -> (String, tokio::sync::mpsc::UnboundedReceiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { return };
            let mut got = Vec::new();
            let mut buf = vec![0u8; 64 * 1024];
            // the closing boundary of the multipart body ends with "--\r\n"
            while !got.ends_with(b"--\r\n") {
                match sock.read(&mut buf).await {
                    Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                    _ => break,
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&got[..got.len().min(2048)]).into_owned());
            let body = r#"{"is_sensitive": true}"#;
            let reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(reply.as_bytes()).await;
        }
    });
    (format!("http://{addr}"), rx)
}

#[tokio::test]
async fn moderation_receives_a_bounded_rendition_of_a_large_file() {
    let (url, mut requests) = recording_moderation().await;
    let configure = move |cfg: &mut noct_core::Config| cfg.moderation_service_url = Some(url.clone());
    let env = setup_with(&["image_moderation"], &[], Some(&configure)).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;

    let small = picture(40, 20, image::ImageFormat::Png);
    // a decodable image padded over 4 MiB with bytes after its end
    let mut large = small.clone();
    large.resize(5 * 1024 * 1024, 0);
    for (data, name, content_type) in [(small, "foto.png", "image/png"), (large, "foto.webp", "image/webp")] {
        let (s, m) = upload_keep(&env, "/blogs/diario/media", anna, &data, "true", true).await;
        assert_eq!((s, m["is_sensitive"].as_bool()), (StatusCode::CREATED, Some(true)), "{m}");
        let request = requests.recv().await.unwrap();
        assert!(request.contains(&format!("filename=\"{name}\"")), "{request}");
        assert!(request.contains(&format!("Content-Type: {content_type}")), "{request}");
    }
    env.teardown().await;
}

async fn edit(env: &Env, blog: &str, id: &str, who: Option<Uuid>, body: Value) -> (StatusCode, Value) {
    env.post(&format!("/blogs/{blog}/media/{id}/edit"), who, body).await
}

/// Every column of a library row, to prove that an edit leaves the source alone.
async fn media_row(env: &Env, id: &str) -> Value {
    sqlx::query_scalar("SELECT to_jsonb(m) FROM media_files m WHERE id = $1")
        .bind(Uuid::parse_str(id).unwrap())
        .fetch_one(&env.pool)
        .await
        .unwrap()
}

async fn media_count(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM media_files").fetch_one(&env.pool).await.unwrap()
}

/// Uploads an image and returns its media id and URL.
async fn source_image(env: &Env, who: Uuid, content_type: &str, data: &[u8]) -> (String, String) {
    let (s, m) = upload(env, "/blogs/diario/media", Some(who), content_type, data).await;
    assert_eq!(s, StatusCode::CREATED, "{m}");
    (m["media_id"].as_str().unwrap().to_string(), m["url"].as_str().unwrap().to_string())
}

#[tokio::test]
async fn an_edit_creates_a_copy_and_leaves_the_source_unchanged() {
    use image::ImageFormat::{Jpeg, Png, WebP};
    let w = world().await;
    let env = &w.env;
    for (format, content_type, ext) in
        [(Png, "image/png", "png"), (Jpeg, "image/jpeg", "jpg"), (WebP, "image/webp", "webp")]
    {
        let original = picture(800, 400, format);
        let (id, url) = source_image(env, w.anna, content_type, &original).await;
        let (s, m) = env
            .patch(
                &format!("/blogs/diario/media/{id}"),
                Some(w.anna),
                json!({"alt_text": "Un gatto", "title": "Gatto", "caption": "In casa", "categories": ["nudity"]}),
            )
            .await;
        assert_eq!(s, StatusCode::OK, "{m}");
        sqlx::query("UPDATE media_files SET is_sensitive = true WHERE id = $1")
            .bind(Uuid::parse_str(&id).unwrap())
            .execute(&env.pool)
            .await
            .unwrap();
        let before = media_row(env, &id).await;

        let body = json!({"rotate": 90, "crop": {"x": 0, "y": 0, "width": 1, "height": 0.5}});
        let (s, copy) = edit(env, "diario", &id, Some(w.bruno), body).await;
        assert_eq!(s, StatusCode::CREATED, "{copy}");
        let copy_url = copy["url"].as_str().unwrap();
        assert_ne!(copy_url, url);
        assert!(copy_url.ends_with(&format!("-400x400.{ext}")), "{copy_url}");
        assert_eq!(copy["is_sensitive"], true, "inherited from the source");
        let data = std::fs::read(on_disk(env, copy_url)).unwrap();
        assert_eq!(image::guess_format(&data).unwrap(), format);
        assert_eq!(dimensions(&data), (400, 400));

        let row = media_row(env, copy["media_id"].as_str().unwrap()).await;
        for field in ["blog_id", "content_type", "alt_text", "title", "caption", "categories", "is_sensitive"] {
            assert_eq!(row[field], before[field], "{field}");
        }
        assert_eq!(row["uploader_id"], w.bruno.to_string());
        let (on_storage, in_db) = stored_sizes(env, copy_url, &[400]).await;
        assert_eq!(on_storage, in_db);

        assert_eq!(media_row(env, &id).await, before);
        assert_eq!(std::fs::read(on_disk(env, &url)).unwrap(), original);
    }
    // without `use_as_cover` the blog keeps no cover
    let cover: Option<String> = sqlx::query_scalar("SELECT cover_image_url FROM blogs WHERE id = $1")
        .bind(w.blog)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(cover, None);

    // a kept original over the limit is resized in the copy
    let (s, big) = upload_keep(env, "/blogs/diario/media", w.anna, &picture(3000, 300, Png), "true", true).await;
    assert_eq!(s, StatusCode::CREATED, "{big}");
    let (s, copy) =
        edit(env, "diario", big["media_id"].as_str().unwrap(), Some(w.anna), json!({"flip_vertical": true})).await;
    assert_eq!(s, StatusCode::CREATED, "{copy}");
    assert!(copy["url"].as_str().unwrap().ends_with("-2500x250.png"), "{copy}");
    w.env.teardown().await;
}

#[tokio::test]
async fn an_edit_is_authorized_and_only_the_owner_changes_the_cover() {
    let w = world().await;
    let env = &w.env;
    let (id, _) = source_image(env, w.anna, "image/png", &picture(40, 20, image::ImageFormat::Png)).await;
    let stranger = env.user("estraneo", "utente").await;
    env.blog("altro", stranger, "public").await;
    let flip = json!({"flip_horizontal": true});
    for (blog, who, expected) in [
        ("diario", None, StatusCode::UNAUTHORIZED),
        ("diario", Some(stranger), StatusCode::FORBIDDEN),
        ("diario", Some(w.carla), StatusCode::FORBIDDEN),
        // the media belongs to another blog
        ("altro", Some(stranger), StatusCode::NOT_FOUND),
    ] {
        let (s, b) = edit(env, blog, &id, who, flip.clone()).await;
        assert_eq!(s, expected, "{blog}: {b}");
    }
    let missing = Uuid::new_v4().to_string();
    assert_eq!(edit(env, "diario", &missing, Some(w.anna), flip).await.0, StatusCode::NOT_FOUND);
    let cover = json!({"flip_horizontal": true, "use_as_cover": true});
    assert_eq!(edit(env, "diario", &id, Some(w.bruno), cover.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(media_count(env).await, 1);

    sqlx::query(
        "UPDATE blogs SET cover_image_url = 'https://i.org/old.png', cover_image_alt_text = 'Alba',
                cover_image_categories = '{nudity}', cover_image_format = 'tall', cover_image_focus_y = 10
         WHERE id = $1",
    )
    .bind(w.blog)
    .execute(&env.pool)
    .await
    .unwrap();
    let (s, copy) = edit(env, "diario", &id, Some(w.anna), cover).await;
    assert_eq!(s, StatusCode::CREATED, "{copy}");
    let blog: Value = sqlx::query_scalar("SELECT to_jsonb(b) FROM blogs b WHERE id = $1")
        .bind(w.blog)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(blog["cover_image_url"], copy["url"]);
    assert_eq!(blog["cover_image_alt_text"], "Alba");
    assert_eq!(blog["cover_image_categories"], json!(["nudity"]));
    assert_eq!(blog["cover_image_is_sensitive"], true, "the kept categories keep the warning");
    assert_eq!((blog["cover_image_format"].as_str(), blog["cover_image_focus_y"].as_i64()), (Some("tall"), Some(50)));
    assert_eq!(media_count(env).await, 2, "one library row for the copy");
    w.env.teardown().await;
}

#[tokio::test]
async fn an_edit_refuses_bad_parameters_and_images_it_cannot_edit() {
    let w = world().await;
    let env = &w.env;
    let (id, url) = source_image(env, w.anna, "image/png", &picture(40, 20, image::ImageFormat::Png)).await;
    for body in [
        json!({}),
        json!({"use_as_cover": true}),
        json!({"rotate": 45}),
        json!({"rotate": "90"}),
        json!({"rotate": null}),
        json!({"flip_horizontal": "true"}),
        json!({"rotate": 90, "use_as_cover": 1}),
        json!({"crop": {"x": 0.5, "y": 0, "width": 0.6, "height": 1}}),
        json!({"crop": {"x": 0, "y": 0, "width": 0.001, "height": 1}}),
    ] {
        let (s, b) = edit(env, "diario", &id, Some(w.anna), body.clone()).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{body}: {b}");
    }

    let rotate = json!({"rotate": 180});
    // GIF and animated PNG (an `acTL` chunk right after IHDR, which ends at byte 33)
    let gif = picture(10, 10, image::ImageFormat::Gif);
    let still = picture(10, 10, image::ImageFormat::Png);
    let actl: &[u8] = b"\0\0\0\x08acTL\0\0\0\x02\0\0\0\0\xf3\x8d\x93\x70";
    let apng = [&still[..33], actl, &still[33..]].concat();
    for (content_type, data, message) in [("image/gif", gif, "GIF"), ("image/png", apng, "animate")] {
        let (other, _) = source_image(env, w.anna, content_type, &data).await;
        let (s, b) = edit(env, "diario", &other, Some(w.anna), rotate.clone()).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
        assert!(detail(&b).contains(message), "{b}");
    }
    let imported: Uuid =
        sqlx::query_scalar("INSERT INTO media_files (blog_id, url) VALUES ($1, 'https://i.org/1.png') RETURNING id")
            .bind(w.blog)
            .fetch_one(&env.pool)
            .await
            .unwrap();
    let (s, b) = edit(env, "diario", &imported.to_string(), Some(w.anna), rotate.clone()).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    assert!(detail(&b).contains("importate"), "{b}");

    let rows = media_count(env).await;
    std::fs::remove_file(on_disk(env, &url)).unwrap();
    assert_eq!(edit(env, "diario", &id, Some(w.anna), rotate).await.0, StatusCode::NOT_FOUND);
    assert_eq!(media_count(env).await, rows);
    w.env.teardown().await;
}

#[tokio::test]
async fn an_edit_counts_against_the_storage_quota() {
    let w = world().await;
    let env = &w.env;
    let (id, _) = source_image(env, w.anna, "image/png", &picture(40, 20, image::ImageFormat::Png)).await;
    exec(
        env,
        "INSERT INTO platform_config (id, max_blog_storage_mb) VALUES (1, 1) ON CONFLICT (id) DO UPDATE SET max_blog_storage_mb = 1",
    )
    .await;
    exec(env, "UPDATE media_files SET size_bytes = 1048576").await;
    let (s, b) = edit(env, "diario", &id, Some(w.anna), json!({"rotate": 90})).await;
    assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE, "{b}");
    assert_eq!(media_count(env).await, 1);
    w.env.teardown().await;
}

/// Creates a post through the API and returns its id.
async fn tagged_post(env: &Env, blog: &str, who: Uuid, slug: &str, extra: Value) -> String {
    let mut body = json!({"slug": slug, "title": slug, "content": "text"});
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let (s, p) = env.post(&format!("/blogs/{blog}/posts"), Some(who), body).await;
    assert_eq!(s, StatusCode::CREATED, "{p}");
    p["id"].as_str().unwrap().to_string()
}

/// The row of one image in a list of library images.
fn listed(items: &Value, id: &str) -> Value {
    items.as_array().unwrap().iter().find(|m| m["id"] == id).expect("listed image").clone()
}

#[tokio::test]
async fn image_tags_are_validated_replaced_cleared_and_copied_by_an_edit() {
    let w = world().await;
    let env = &w.env;
    let (id, _) = source_image(env, w.anna, "image/png", &picture(40, 20, image::ImageFormat::Png)).await;
    let path = format!("/blogs/diario/media/{id}");

    let sent = json!({"tags": ["Zeta", "#Web_Dev", "web dev", "alfa", "b", "c", "ALFA"]});
    let (s, m) = env.patch(&path, Some(w.bruno), sent).await;
    assert_eq!(s, StatusCode::OK, "{m}");
    let expected = json!(["alfa", "b", "c", "web-dev", "zeta"]);
    assert_eq!((&m["tags"], &m["inherited_tags"]), (&expected, &json!([])), "five after dedup, sorted");

    // an absent field changes nothing
    let (s, m) = env.patch(&path, Some(w.anna), json!({"title": "T"})).await;
    assert_eq!((s, &m["tags"]), (StatusCode::OK, &expected), "{m}");

    for tags in [
        json!(null),
        json!("alfa"),
        json!([1]),
        json!(["ok", null]),
        json!({"a": 1}),
        json!([""]),
        json!(["no!"]),
        json!(["a--b"]),
        json!(["a".repeat(31)]),
        json!(["1", "2", "3", "4", "5", "6"]),
    ] {
        let (s, b) = env.patch(&path, Some(w.anna), json!({"title": "changed", "tags": tags})).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{tags}: {b}");
    }
    let row = media_row(env, &id).await;
    assert_eq!((&row["tags"], &row["title"]), (&expected, &json!("T")), "a refused request writes nothing");

    let (s, copy) = edit(env, "diario", &id, Some(w.anna), json!({"rotate": 90})).await;
    assert_eq!(s, StatusCode::CREATED, "{copy}");
    assert_eq!(media_row(env, copy["media_id"].as_str().unwrap()).await["tags"], expected);

    let (s, m) = env.patch(&path, Some(w.anna), json!({"tags": ["nuovo"]})).await;
    assert_eq!((s, &m["tags"]), (StatusCode::OK, &json!(["nuovo"])), "{m}");
    let (s, m) = env.patch(&path, Some(w.anna), json!({"tags": []})).await;
    assert_eq!((s, &m["tags"]), (StatusCode::OK, &json!([])), "{m}");
    w.env.teardown().await;
}

#[tokio::test]
async fn inherited_tags_come_only_from_posts_of_the_viewers_blogs() {
    let w = world().await;
    let env = &w.env;
    let (id, url) = source_image(env, w.anna, "image/png", &picture(40, 20, image::ImageFormat::Png)).await;
    let (s, m) = env.patch(&format!("/blogs/diario/media/{id}"), Some(w.anna), json!({"tags": ["mio"]})).await;
    assert_eq!(s, StatusCode::OK, "{m}");
    // only anna belongs to this blog
    env.blog("privato", w.anna, "private").await;
    let shown = format!("![]({url}) #testo");
    tagged_post(env, "diario", w.anna, "contenuto", json!({"content": shown, "tags": ["zeta", "mio"]})).await;
    tagged_post(env, "diario", w.anna, "cover", json!({"cover_image_url": url, "tags": ["copertina", "zeta"]})).await;
    tagged_post(env, "diario", w.anna, "altro", json!({"tags": ["estraneo"]})).await;
    tagged_post(env, "privato", w.anna, "segreto", json!({"content": shown, "tags": ["segreto"]})).await;

    let all = json!(["copertina", "segreto", "testo", "zeta"]);
    let member = json!(["copertina", "testo", "zeta"]);
    for (who, expected) in [(w.anna, &all), (w.bruno, &member)] {
        let (s, library) = env.get("/blogs/diario/media", Some(who)).await;
        assert_eq!(s, StatusCode::OK, "{library}");
        let (s, mine) = env.get("/users/me/media", Some(who)).await;
        assert_eq!(s, StatusCode::OK, "{mine}");
        for item in [listed(&library["items"], &id), listed(&mine, &id)] {
            assert_eq!((&item["tags"], &item["inherited_tags"]), (&json!(["mio"]), expected), "{item}");
        }
    }
    w.env.teardown().await;
}

#[tokio::test]
async fn favicon_metadata_is_removed_unless_requested() {
    let w = world().await;
    let env = &w.env;
    let (dirty, clean) = jpeg_with_exif(&picture(32, 32, image::ImageFormat::Jpeg));
    for (keep, expected) in [(None, &clean), (Some("true"), &dirty)] {
        let (s, blog) = upload_jpeg(env, "/blogs/diario/favicon", w.anna, &dirty, keep).await;
        assert_eq!(s, StatusCode::CREATED, "{keep:?}: {blog}");
        let url = blog["favicon_url"].as_str().unwrap();
        assert_eq!(&std::fs::read(on_disk(env, url)).unwrap(), expected, "{keep:?}");
    }
    w.env.teardown().await;
}
