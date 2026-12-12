//! Media of non-public spaces: stored under `privdata`, never served by `/storage`, readable through
//! `/api/v1/media/private/...` with the same visibility as the space (Bearer or media cookie), and
//! moved between the areas when the visibility changes. Local storage on a temporary directory.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

fn picture(width: u32, height: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(width, height).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

async fn upload(env: &Env, blog: &str, who: Uuid, data: &[u8]) -> Value {
    let mut body =
        b"--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f.png\"\r\nContent-Type: image/png\r\n\r\n"
            .to_vec();
    body.extend_from_slice(data);
    body.extend_from_slice(b"\r\n--XB--\r\n");
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1/blogs/{blog}/media"))
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=XB")
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .body(Body::from(body))
        .unwrap();
    let (s, _, j) = env.send(req).await;
    assert_eq!(s, StatusCode::CREATED, "{j}");
    j
}

enum Auth<'a> {
    None,
    Bearer(Uuid),
    Cookie(&'a str),
}

/// GET of a URL path as the browser would ask it; returns status, headers and the body bytes.
async fn fetch(env: &Env, path: &str, auth: Auth<'_>) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let mut req = Request::builder().method(Method::GET).uri(path);
    match auth {
        Auth::None => {}
        Auth::Bearer(u) => req = req.header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(u))),
        Auth::Cookie(t) => req = req.header(header::COOKIE, format!("altro=1; noct_media_token={t}")),
    }
    let res = env.app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    (status, headers, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

fn media_token(env: &Env, user: Uuid) -> String {
    noct_core::media_access::issue_media_token(
        env.state.config.jwt_secret.as_bytes(),
        user,
        noct_core::Timestamp::now().unix(),
    )
}

fn variant(url: &str, width: u32) -> String {
    format!("{}-{width}.webp", url.rsplit_once('.').unwrap().0)
}

#[tokio::test]
async fn media_of_a_members_space_need_an_identity_and_never_leave_through_storage() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let blog = env.blog("circolo", anna, "members").await;
    let data = picture(1600, 900);
    let m = upload(&env, "circolo", anna, &data).await;
    let url = m["url"].as_str().unwrap().to_string();
    let prefix = format!("/api/v1/media/private/notturni/privdata/{anna}/{blog}/media/");
    assert!(url.starts_with(&prefix) && url.ends_with("-1600x900.png"), "{url}");
    let key = url.strip_prefix("/api/v1/media/private/").unwrap();
    let stored: String = sqlx::query_scalar("SELECT object_key FROM media_files").fetch_one(&env.pool).await.unwrap();
    assert_eq!(stored, key, "l'URL termina con la chiave dell'oggetto");
    assert!(env.storage_dir.join("notturni-content").join(key).exists());

    // regression: an anonymous visitor reads neither the API route nor the storage path
    assert_eq!(fetch(&env, &url, Auth::None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(fetch(&env, &variant(&url, 800), Auth::None).await.0, StatusCode::UNAUTHORIZED);
    for path in [
        format!("/storage/notturni-content/{key}"),
        format!(
            "/storage/notturni-content/notturni/userdata/{anna}/{blog}/media/../../../privdata/{anna}/{blog}/media/x.png"
        ),
    ] {
        assert_eq!(fetch(&env, &path, Auth::None).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(fetch(&env, "/storage/notturni-content/x", Auth::Cookie("garbage")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(fetch(&env, &url, Auth::Cookie("garbage")).await.0, StatusCode::UNAUTHORIZED);

    // members space: any signed-in user, by Bearer or by the media cookie
    let (s, h, body) = fetch(&env, &url, Auth::Bearer(bruno)).await;
    assert_eq!((s, body == data), (StatusCode::OK, true));
    assert_eq!(h[header::CONTENT_TYPE], "image/png");
    assert_eq!(h[header::CACHE_CONTROL], "private, max-age=300");
    let (s, h, _) = fetch(&env, &variant(&url, 800), Auth::Cookie(&media_token(&env, bruno))).await;
    assert_eq!((s, h[header::CONTENT_TYPE].to_str().unwrap()), (StatusCode::OK, "image/webp"));

    // names outside the pattern and files that do not exist
    for bad in [format!("{prefix}x.png"), format!("{prefix}{}.png", Uuid::new_v4()), url.replace(".png", ".md")] {
        assert_eq!(fetch(&env, &bad, Auth::Bearer(bruno)).await.0, StatusCode::NOT_FOUND, "{bad}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn a_private_space_opens_its_media_to_members_only() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let carla = env.user("carla", "utente").await;
    let blog = env.blog("diario", anna, "private").await;
    env.member(blog, bruno, "revisore").await;
    let url = upload(&env, "diario", anna, &picture(64, 64)).await["url"].as_str().unwrap().to_string();

    assert_eq!(fetch(&env, &url, Auth::Bearer(anna)).await.0, StatusCode::OK);
    assert_eq!(fetch(&env, &url, Auth::Bearer(bruno)).await.0, StatusCode::OK);
    assert_eq!(fetch(&env, &url, Auth::Bearer(carla)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(fetch(&env, &url, Auth::Cookie(&media_token(&env, carla))).await.0, StatusCode::NOT_FOUND);

    // the cookie stops working when the credentials change after its issue, or the account is closed
    let cookie = media_token(&env, bruno);
    assert_eq!(fetch(&env, &url, Auth::Cookie(&cookie)).await.0, StatusCode::OK);
    sqlx::query("UPDATE users SET credentials_changed_at = now() + interval '2 seconds' WHERE id = $1")
        .bind(bruno)
        .execute(&env.pool)
        .await
        .unwrap();
    assert_eq!(fetch(&env, &url, Auth::Cookie(&cookie)).await.0, StatusCode::UNAUTHORIZED);
    let cookie = media_token(&env, anna);
    sqlx::query("UPDATE users SET is_active = false WHERE id = $1").bind(anna).execute(&env.pool).await.unwrap();
    assert_eq!(fetch(&env, &url, Auth::Cookie(&cookie)).await.0, StatusCode::UNAUTHORIZED);
    env.teardown().await;
}

#[tokio::test]
async fn a_visibility_change_moves_the_media_and_rewrites_the_contents() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    let data = picture(1600, 900);
    let public = upload(&env, "diario", anna, &data).await["url"].as_str().unwrap().to_string();
    assert!(public.starts_with("http://localhost:8000/storage/notturni-content/notturni/userdata/"), "{public}");
    let content = format!("![a]({public})\n\n<img srcset=\"{}\">", variant(&public, 800));
    let (s, post) =
        env.post("/blogs/diario/posts", Some(anna), json!({"slug": "uno", "title": "Uno", "content": content})).await;
    assert_eq!(s, StatusCode::CREATED, "{post}");
    let public_path = public.strip_prefix("http://localhost:8000").unwrap().to_string();
    assert_eq!(fetch(&env, &public_path, Auth::None).await.0, StatusCode::OK, "media pubblico servito da /storage");

    // public -> members: the PATCH enqueues the move, the job runs it
    let (s, b) = env.patch("/blogs/diario", Some(anna), json!({"visibility": "members"})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let queued: i64 = sqlx::query_scalar("SELECT count(*) FROM noct_outbox WHERE subject = 'media.relocate'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(queued, 1);
    assert_eq!(noct_media::private::relocate(&env.state, Some(blog)).await.unwrap(), 1);
    assert_eq!(noct_media::private::relocate(&env.state, None).await.unwrap(), 0, "idempotente");

    let url: String = sqlx::query_scalar("SELECT url FROM media_files").fetch_one(&env.pool).await.unwrap();
    assert!(url.starts_with(&format!("/api/v1/media/private/notturni/privdata/{anna}/{blog}/media/")), "{url}");
    let body: String = sqlx::query_scalar("SELECT content FROM posts").fetch_one(&env.pool).await.unwrap();
    assert_eq!(body, format!("![a]({url})\n\n<img srcset=\"{}\">", variant(&url, 800)));
    assert_eq!(fetch(&env, &public_path, Auth::None).await.0, StatusCode::NOT_FOUND, "l'oggetto pubblico è rimosso");
    assert_eq!(fetch(&env, &url, Auth::None).await.0, StatusCode::UNAUTHORIZED);
    let (s, _, bytes) = fetch(&env, &url, Auth::Bearer(anna)).await;
    assert_eq!((s, bytes == data), (StatusCode::OK, true));
    assert_eq!(fetch(&env, &variant(&url, 800), Auth::Bearer(anna)).await.0, StatusCode::OK);

    // and back: members -> public (the hourly run finds the space without a payload)
    let (s, _) = env.patch("/blogs/diario", Some(anna), json!({"visibility": "public"})).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(noct_media::private::relocate(&env.state, None).await.unwrap(), 1);
    let back: String = sqlx::query_scalar("SELECT url FROM media_files").fetch_one(&env.pool).await.unwrap();
    assert_eq!(back, public);
    assert_eq!(fetch(&env, &public_path, Auth::None).await.0, StatusCode::OK);
    assert_eq!(fetch(&env, &url, Auth::Bearer(anna)).await.0, StatusCode::NOT_FOUND);
    // a change that keeps the area enqueues nothing
    let (s, _) = env.patch("/blogs/diario", Some(anna), json!({"visibility": "public"})).await;
    assert_eq!(s, StatusCode::OK);
    let queued: i64 = sqlx::query_scalar("SELECT count(*) FROM noct_outbox WHERE subject = 'media.relocate'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(queued, 2);
    env.teardown().await;
}
