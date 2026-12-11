//! Module `export`: start, worker run (posts, terms, images in the archive), download, expiry and
//! personal data; round trip of each format through the `import` module. The job is run directly with
//! `noct_export::run::run`, as the worker would.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::io::Read;
use tower::ServiceExt;
use uuid::Uuid;

fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(40, 30).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

async fn upload_png(env: &Env, who: Uuid) -> Value {
    let mut body = b"--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"foto.png\"\r\n".to_vec();
    body.extend_from_slice(b"Content-Type: image/png\r\n\r\n");
    body.extend_from_slice(&png());
    body.extend_from_slice(b"\r\n--XB--\r\n");
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/blogs/diario/media")
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=XB")
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .body(Body::from(body))
        .unwrap();
    let (s, _, j) = env.send(req).await;
    assert_eq!(s, StatusCode::CREATED, "{j}");
    j
}

async fn download(env: &Env, path: &str, who: Uuid) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let req = Request::builder()
        .uri(format!("/api/v1{path}"))
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .body(Body::empty())
        .unwrap();
    let res = env.app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    (status, headers, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

fn entry(zip: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>, name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    zip.by_name(name).unwrap_or_else(|_| panic!("{name} assente")).read_to_end(&mut out).unwrap();
    out
}

/// Starts an export, runs it and returns the finished job.
async fn export(env: &Env, who: Uuid, body: Value) -> Value {
    let (s, job) = env.post("/blogs/diario/exports", Some(who), body).await;
    assert_eq!(s, StatusCode::ACCEPTED, "{job}");
    let id: Uuid = job["id"].as_str().unwrap().parse().unwrap();
    noct_export::run::run(&env.state, id).await.unwrap();
    let (s, done) = env.get(&format!("/blogs/diario/exports/{id}"), Some(who)).await;
    assert_eq!(s, StatusCode::OK, "{done}");
    done
}

/// Imports a file into the Space `copia` and returns its posts: (slug, status, locale, tags, title).
async fn reimport(
    env: &Env,
    who: Uuid,
    format: &str,
    file: &[u8],
) -> Vec<(String, String, String, Vec<String>, String)> {
    sqlx::query("DELETE FROM posts WHERE blog_id = (SELECT id FROM blogs WHERE slug = 'copia')")
        .execute(&env.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM import_jobs").execute(&env.pool).await.unwrap();
    let mut body = Vec::new();
    for (name, value) in [("format", format), ("options", r#"{"import_media": false}"#)] {
        body.extend_from_slice(
            format!("--XB\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes(),
        );
    }
    body.extend_from_slice(b"--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f\"\r\n\r\n");
    body.extend_from_slice(file);
    body.extend_from_slice(b"\r\n--XB--\r\n");
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/blogs/copia/imports")
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=XB")
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .body(Body::from(body))
        .unwrap();
    let (s, _, job) = env.send(req).await;
    assert_eq!(s, StatusCode::ACCEPTED, "{format}: {job}");
    noct_import::run::run(&env.state, job["id"].as_str().unwrap().parse().unwrap()).await.unwrap();
    let failed: i32 = sqlx::query_scalar("SELECT failed_count FROM import_jobs").fetch_one(&env.pool).await.unwrap();
    assert_eq!(failed, 0, "{format}");
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT p.slug, p.status::text, p.locale, p.title FROM posts p JOIN blogs b ON b.id = p.blog_id
         WHERE b.slug = 'copia' ORDER BY p.slug",
    )
    .fetch_all(&env.pool)
    .await
    .unwrap();
    let mut out = Vec::new();
    for (slug, status, locale, title) in rows {
        let tags: Vec<String> = sqlx::query_scalar(
            "SELECT t.name FROM post_tags pt JOIN tags t ON t.id = pt.tag_id JOIN posts p ON p.id = pt.post_id
             JOIN blogs b ON b.id = p.blog_id WHERE b.slug = 'copia' AND p.slug = $1 ORDER BY t.name",
        )
        .bind(&slug)
        .fetch_all(&env.pool)
        .await
        .unwrap();
        out.push((slug, status, locale, tags, title));
    }
    out
}

#[tokio::test]
async fn an_export_is_a_zip_with_the_file_of_the_format_and_the_images() {
    let env = setup(&["export", "import", "taxonomy", "custom_fields"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bruno, "co_autore").await;
    env.blog("copia", anna, "public").await;
    // custom fields: `pagine` exists only in the source Space, so it is not imported
    for (space, key, ty) in [
        ("diario", "isbn", "text"),
        ("diario", "finito", "boolean"),
        ("diario", "pagine", "number"),
        ("copia", "isbn", "text"),
        ("copia", "finito", "boolean"),
    ] {
        let (s, f) = env
            .post(
                &format!("/blogs/{space}/custom-fields"),
                Some(anna),
                json!({"key": key, "label": key, "field_type": ty}),
            )
            .await;
        assert_eq!(s, StatusCode::CREATED, "{f}");
    }
    let image = upload_png(&env, anna).await;
    let url = image["url"].as_str().unwrap().to_string();
    let (_, cat) = env.post("/blogs/diario/categories", Some(anna), json!({"name": "Viaggi", "slug": "viaggi"})).await;
    let body = json!({"slug": "primo", "title": "Primo & <ultimo>", "subtitle": "Sotto", "content": format!("Ciao #mare\n\n![foto]({url})"),
                      "cover_image_url": url, "category_id": cat["id"], "tags": ["sole"],
                      "custom_fields": {"isbn": "978-88-04", "finito": true, "pagine": 320}});
    let (s, first) = env.post("/blogs/diario/posts", Some(anna), body).await;
    assert_eq!(s, StatusCode::CREATED, "{first}");
    let (s, b) = env.post(&format!("/posts/{}/publish", first["id"].as_str().unwrap()), Some(anna), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, b) = env
        .post("/blogs/diario/posts", Some(anna), json!({"slug": "bozza", "title": "Bozza", "content": "testo"}))
        .await;
    assert_eq!(s, StatusCode::CREATED, "{b}");

    // owner only, validation, one at a time
    assert_eq!(env.post("/blogs/diario/exports", Some(bruno), json!({"format": "csv"})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        env.post("/blogs/diario/exports", Some(anna), json!({"format": "doc"})).await.0,
        StatusCode::BAD_REQUEST
    );
    let bad = json!({"format": "csv", "content_format": "rtf"});
    assert_eq!(env.post("/blogs/diario/exports", Some(anna), bad).await.0, StatusCode::BAD_REQUEST);
    let (s, queued) = env.post("/blogs/diario/exports", Some(anna), json!({"format": "csv"})).await;
    assert_eq!(s, StatusCode::ACCEPTED, "{queued}");
    assert_eq!((queued["status"].as_str(), queued["downloadable"].as_bool()), (Some("queued"), Some(false)));
    let (s, again) = env.post("/blogs/diario/exports", Some(anna), json!({"format": "json"})).await;
    assert_eq!((s, again["code"].as_str()), (StatusCode::CONFLICT, Some("export_running")));
    let id = queued["id"].as_str().unwrap();
    let (s, _, _) = download(&env, &format!("/blogs/diario/exports/{id}/download"), anna).await;
    assert_eq!(s, StatusCode::CONFLICT, "not ready yet");
    noct_export::run::run(&env.state, id.parse().unwrap()).await.unwrap();

    // the WordPress archive: the file of the format, the image and its index
    let done = export(&env, anna, json!({"format": "wordpress"})).await;
    assert_eq!(done["status"], "done", "{done}");
    assert_eq!(
        (done["items_count"].as_i64(), done["media_count"].as_i64(), done["media_skipped"].as_i64()),
        (Some(2), Some(1), Some(0))
    );
    assert_eq!(done["downloadable"], true);
    let path = format!("/blogs/diario/exports/{}/download", done["id"].as_str().unwrap());
    assert_eq!(download(&env, &path, bruno).await.0, StatusCode::FORBIDDEN);
    let (s, headers, bytes) = download(&env, &path, anna).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "application/zip");
    assert!(
        headers[header::CONTENT_DISPOSITION].to_str().unwrap().starts_with("attachment; filename=\"diario-wordpress-")
    );
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let wxr = String::from_utf8(entry(&mut zip, "wordpress.xml")).unwrap();
    assert!(wxr.contains("<title>Primo &amp; &lt;ultimo&gt;</title>"), "{wxr}");
    assert!(wxr.contains("<wp:status>publish</wp:status>") && wxr.contains("<wp:status>draft</wp:status>"));
    assert!(wxr.contains("<category domain=\"category\" nicename=\"viaggi\"><![CDATA[Viaggi]]></category>"));
    assert!(wxr.contains("<![CDATA[mare]]>") && wxr.contains("<![CDATA[sole]]>"));
    assert!(wxr.contains("<wp:meta_key>_thumbnail_id</wp:meta_key>"));
    let index = String::from_utf8(entry(&mut zip, "media/index.csv")).unwrap();
    let file = index.lines().nth(1).unwrap().split(',').nth(1).unwrap().to_string();
    assert!(file.starts_with("media/"), "{index}");
    let stored = entry(&mut zip, &file);
    assert!(stored.len() > 8, "the image file is in the archive");

    // round trip of every format through the import module
    let expected = |format: &str| {
        let mut list = vec![
            ("bozza".to_string(), "draft".to_string(), "it".to_string(), vec![], "Bozza".to_string()),
            (
                "primo".to_string(),
                "published".to_string(),
                "it".to_string(),
                vec!["mare".to_string(), "sole".to_string()],
                "Primo & <ultimo>".to_string(),
            ),
        ];
        // Ghost has no categories: the category comes back as a tag
        if format == "ghost" {
            list[1].3 = vec!["mare".into(), "sole".into(), "viaggi".into()];
            list[1].3.sort();
        }
        list
    };
    for format in ["wordpress", "ghost", "drupal", "joomla", "csv", "json", "xml"] {
        let done = export(&env, anna, json!({"format": format, "include_media": false})).await;
        assert_eq!(
            (done["status"].as_str(), done["media_count"].as_i64()),
            (Some("done"), Some(0)),
            "{format}: {done}"
        );
        let path = format!("/blogs/diario/exports/{}/download", done["id"].as_str().unwrap());
        let (_, _, bytes) = download(&env, &path, anna).await;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let name = zip.file_names().filter_map(Result::ok).find(|n| !n.starts_with("media/")).unwrap().to_string();
        let file = entry(&mut zip, &name);
        let mut got = reimport(&env, anna, format, &file).await;
        for row in &mut got {
            row.3.sort();
        }
        assert_eq!(got, expected(format), "{format}");
        let custom: Vec<(String, String)> = sqlx::query_as(
            "SELECT f.key, v.value FROM post_custom_values v JOIN space_custom_fields f ON f.id = v.field_id
             JOIN blogs b ON b.id = f.blog_id WHERE b.slug = 'copia' ORDER BY f.key",
        )
        .fetch_all(&env.pool)
        .await
        .unwrap();
        // Ghost has no custom fields
        let want: Vec<(String, String)> = if format == "ghost" {
            vec![]
        } else {
            vec![("finito".into(), "true".into()), ("isbn".into(), "978-88-04".into())]
        };
        assert_eq!(custom, want, "{format}");
    }

    // only published texts, Markdown text in the generic formats
    let done =
        export(&env, anna, json!({"format": "json", "include_drafts": false, "content_format": "markdown"})).await;
    assert_eq!(done["items_count"], 1);
    let path = format!("/blogs/diario/exports/{}/download", done["id"].as_str().unwrap());
    let (_, _, bytes) = download(&env, &path, anna).await;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let posts: Value = serde_json::from_slice(&entry(&mut zip, "posts.json")).unwrap();
    assert!(posts[0]["content"].as_str().unwrap().starts_with("Ciao #mare"), "{posts}");
    assert_eq!(posts[0]["category"], "Viaggi");

    let (s, list) = env.get("/blogs/diario/exports", Some(anna)).await;
    assert_eq!((s, list.as_array().map(Vec::len)), (StatusCode::OK, Some(10)));
    let actions: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'export.completed'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(actions, 10);
}

#[tokio::test]
async fn expired_archives_are_purged_and_personal_data_covers_exports() {
    let env = setup(&["export"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let (s, b) =
        env.post("/blogs/diario/posts", Some(anna), json!({"slug": "uno", "title": "Uno", "content": "testo"})).await;
    assert_eq!(s, StatusCode::CREATED, "{b}");
    let done = export(&env, anna, json!({"format": "csv"})).await;
    let id: Uuid = done["id"].as_str().unwrap().parse().unwrap();
    let key: String = sqlx::query_scalar("SELECT file_key FROM export_jobs WHERE id = $1")
        .bind(id)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    let bucket = env.state.config.storage.bucket_audit.clone();
    assert!(env.state.services.storage.get(&bucket, &key).await.unwrap().is_some());

    // personal data: the export is listed
    let provider = noct_export::personal_data::all().remove(0);
    let data = provider.export(&env.state, anna).await.unwrap();
    assert_eq!(data["exports"][0]["format"], "csv");

    // past its expiry the archive is deleted and the row stays as history
    sqlx::query("UPDATE export_jobs SET expires_at = now() - interval '1 minute'").execute(&env.pool).await.unwrap();
    let (_, job) = env.get(&format!("/blogs/diario/exports/{id}"), Some(anna)).await;
    assert_eq!(job["downloadable"], false);
    noct_export::run::purge(&env.state).await.unwrap();
    assert!(env.state.services.storage.get(&bucket, &key).await.unwrap().is_none());
    let (_, job) = env.get(&format!("/blogs/diario/exports/{id}"), Some(anna)).await;
    assert_eq!(job["status"], "expired");

    // erasure: the rows go, with the archives still stored
    let again = export(&env, anna, json!({"format": "xml"})).await;
    let key: String = sqlx::query_scalar("SELECT file_key FROM export_jobs WHERE id = $1")
        .bind(again["id"].as_str().unwrap().parse::<Uuid>().unwrap())
        .fetch_one(&env.pool)
        .await
        .unwrap();
    let mut conn = env.pool.acquire().await.unwrap();
    let objects = provider.erase(&mut conn, &env.state, anna).await.unwrap();
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0].key, key);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM export_jobs").fetch_one(&env.pool).await.unwrap();
    assert_eq!(left, 0);
}
