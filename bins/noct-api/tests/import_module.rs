//! Module `import`: preview, start, worker run (images, tags, category, status, resume), errors and
//! personal data. The job is run directly with `noct_import::run::run`, as the worker would.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use uuid::Uuid;

/// PNG served by the fake origin site.
fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(40, 30).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// Origin site: `/img/*.png` images, `/go` redirect to `/img/a.png`, anything else 404. Counts requests.
async fn origin() -> (String, Arc<AtomicUsize>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = hits.clone();
    let image = png();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { return };
            let (counter, image) = (counter.clone(), image.clone());
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                counter.fetch_add(1, Ordering::SeqCst);
                let head = if path.starts_with("/img/") {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        image.len()
                    )
                } else if path == "/go" {
                    "HTTP/1.1 302 Found\r\nLocation: /img/a.png\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .into()
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into()
                };
                let _ = sock.write_all(head.as_bytes()).await;
                if path.starts_with("/img/") {
                    let _ = sock.write_all(&image).await;
                }
                let _ = sock.shutdown().await;
            });
        }
    });
    (base, hits)
}

fn wxr(base: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:excerpt="http://wordpress.org/export/1.2/excerpt/" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:wp="http://wordpress.org/export/1.2/">
<channel><title>Vecchio blog</title><language>it-IT</language>
  <item>
    <title>Primo post</title>
    <content:encoded><![CDATA[Ciao <strong>mondo</strong>

<img src="{base}/img/a.png" alt="A"> e ancora <img src="{base}/go" alt="R"> e <img src="{base}/missing.png" alt="M">]]></content:encoded>
    <excerpt:encoded><![CDATA[Riassunto]]></excerpt:encoded>
    <wp:post_id>10</wp:post_id><wp:post_date_gmt>2023-11-14 22:13:20</wp:post_date_gmt>
    <wp:post_name>primo-post</wp:post_name><wp:status>publish</wp:status><wp:post_type>post</wp:post_type>
    <category domain="category" nicename="viaggi"><![CDATA[Viaggi]]></category>
    <category domain="post_tag" nicename="mare"><![CDATA[mare]]></category>
    <wp:postmeta><wp:meta_key>_thumbnail_id</wp:meta_key><wp:meta_value>11</wp:meta_value></wp:postmeta>
  </item>
  <item>
    <title>Una bozza</title><content:encoded><![CDATA[<p>testo</p>]]></content:encoded>
    <wp:post_id>12</wp:post_id><wp:status>draft</wp:status><wp:post_type>post</wp:post_type>
    <category domain="category" nicename="viaggi"><![CDATA[Viaggi]]></category>
  </item>
  <item><title>cover</title><wp:post_id>11</wp:post_id><wp:post_type>attachment</wp:post_type>
    <wp:attachment_url>{base}/img/cover.png</wp:attachment_url></item>
</channel></rss>"#
    )
}

/// Multipart request with `file` and the given text fields.
async fn upload(env: &Env, path: &str, who: Uuid, file: &[u8], fields: &[(&str, &str)]) -> (StatusCode, Value) {
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(
            format!("--XB\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes(),
        );
    }
    body.extend_from_slice(b"--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"export.xml\"\r\n\r\n");
    body.extend_from_slice(file);
    body.extend_from_slice(b"\r\n--XB--\r\n");
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1{path}"))
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=XB")
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .body(Body::from(body))
        .unwrap();
    let (s, _, j) = env.send(req).await;
    (s, j)
}

async fn run(env: &Env, id: &Value) -> Value {
    let id: Uuid = id.as_str().unwrap().parse().unwrap();
    noct_import::run::run(&env.state, id).await.unwrap();
    let (s, job) = env.get(&format!("/blogs/diario/imports/{id}"), Some(owner(env).await)).await;
    assert_eq!(s, StatusCode::OK, "{job}");
    job
}

async fn owner(env: &Env) -> Uuid {
    sqlx::query_scalar("SELECT id FROM users WHERE username = 'anna'").fetch_one(&env.pool).await.unwrap()
}

#[derive(sqlx::FromRow, Debug)]
struct PostRow {
    slug: String,
    status: String,
    published_at: Option<noct_core::Timestamp>,
    content: String,
    cover_image_url: Option<String>,
    manual_tags: Vec<String>,
    subtitle: Option<String>,
}

async fn posts(env: &Env) -> Vec<PostRow> {
    sqlx::query_as(
        "SELECT slug, status::text AS status, published_at, content, cover_image_url, manual_tags, subtitle FROM posts ORDER BY created_at, slug",
    )
    .fetch_all(&env.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn wordpress_export_is_imported_with_images_terms_and_status() {
    let env = setup(&["import", "taxonomy", "newsletter"], &[("NOCT_IMPORT_ALLOW_PRIVATE", "true")]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bruno, "co_autore").await;
    let (base, hits) = origin().await;
    let file = wxr(&base);
    let path = "/blogs/diario/imports";

    // owner only, also for a co-author; preview saves nothing
    let fields = [("format", "wordpress")];
    assert_eq!(
        upload(&env, &format!("{path}/preview"), bruno, file.as_bytes(), &fields).await.0,
        StatusCode::FORBIDDEN
    );
    let (s, preview) = upload(&env, &format!("{path}/preview"), anna, file.as_bytes(), &fields).await;
    assert_eq!(s, StatusCode::OK, "{preview}");
    assert_eq!(preview["total"], 2);
    assert_eq!(preview["items"][0]["title"], "Primo post");
    assert_eq!(preview["items"][0]["category"], "Viaggi");
    assert_eq!(hits.load(Ordering::SeqCst), 0, "the preview downloads nothing");
    assert!(posts(&env).await.is_empty());

    let (s, job) = upload(&env, path, anna, file.as_bytes(), &fields).await;
    assert_eq!(s, StatusCode::ACCEPTED, "{job}");
    assert_eq!((job["status"].as_str(), job["items_total"].as_i64()), (Some("queued"), Some(2)));
    // one active import per Space
    let (s, again) = upload(&env, path, anna, file.as_bytes(), &fields).await;
    assert_eq!((s, again["code"].as_str()), (StatusCode::CONFLICT, Some("import_running")));

    let done = run(&env, &job["id"]).await;
    assert_eq!(done["status"], "done", "{done}");
    assert_eq!(
        (done["created_count"].as_i64(), done["skipped_count"].as_i64(), done["failed_count"].as_i64()),
        (Some(2), Some(0), Some(0))
    );
    // a.png (also reached through the redirect) and cover.png; missing.png fails and keeps its URL
    assert_eq!((done["media_imported"].as_i64(), done["media_failed"].as_i64()), (Some(2), Some(1)), "{done}");

    let list = posts(&env).await;
    let first = list.iter().find(|p| p.slug == "primo-post").unwrap();
    assert_eq!(first.status, "published");
    assert_eq!(first.published_at, noct_core::Timestamp::from_unix(1_700_000_000));
    assert_eq!(first.manual_tags, vec!["mare"]);
    assert_eq!(first.subtitle.as_deref(), Some("Riassunto"));
    assert!(first.content.contains("**mondo**"), "{}", first.content);
    assert!(!first.content.contains(&format!("{base}/img/a.png")), "{}", first.content);
    assert!(!first.content.contains(&format!("{base}/go")), "{}", first.content);
    assert!(first.content.contains(&format!("{base}/missing.png")), "{}", first.content);
    let cover = first.cover_image_url.as_deref().unwrap();
    assert!(!cover.contains(&base), "{cover}");
    let draft = list.iter().find(|p| p.slug == "una-bozza").unwrap();
    assert_eq!((draft.status.as_str(), draft.published_at), ("draft", None));
    // category created once and assigned to both
    let categories: Vec<(String, i64)> = sqlx::query_as(
        "SELECT c.name::text, count(pc.post_id) FROM categories c LEFT JOIN post_categories pc ON pc.category_id = c.id GROUP BY c.name",
    )
    .fetch_all(&env.pool)
    .await
    .unwrap();
    assert_eq!(categories, vec![("Viaggi".to_string(), 2)]);
    // images in the library of the Space
    let media: i64 = sqlx::query_scalar("SELECT count(*) FROM media_files WHERE blog_id = $1")
        .bind(blog)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(media, 2);
    // the newsletter does not announce imported posts
    let campaigns: i64 =
        sqlx::query_scalar("SELECT count(*) FROM newsletter_campaigns").fetch_one(&env.pool).await.unwrap();
    assert_eq!(campaigns, 0);
    let imported_events: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM noct_outbox WHERE subject = 'posts.post.published' AND payload #>> '{data,imported}' = 'true'",
    )
    .fetch_one(&env.pool)
    .await
    .unwrap();
    assert_eq!(imported_events, 1);
    // source file removed, audit written
    let key: Option<String> =
        sqlx::query_scalar("SELECT source_key FROM import_jobs").fetch_one(&env.pool).await.unwrap();
    assert_eq!(key, None);
    let actions: Vec<String> =
        sqlx::query_scalar("SELECT action FROM audit_log WHERE action LIKE 'import.%' ORDER BY occurred_at")
            .fetch_all(&env.pool)
            .await
            .unwrap();
    assert_eq!(actions, vec!["import.started", "import.completed"]);
    // running it again changes nothing
    let id: Uuid = job["id"].as_str().unwrap().parse().unwrap();
    noct_import::run::run(&env.state, id).await.unwrap();
    assert_eq!(posts(&env).await.len(), 2);

    // second import of the same file: skipped by slug, or renamed; the images are not downloaded again... per job
    let (_, skip) = upload(
        &env,
        path,
        anna,
        file.as_bytes(),
        &[("format", "wordpress"), ("options", r#"{"import_media": false}"#)],
    )
    .await;
    let skip = run(&env, &skip["id"]).await;
    assert_eq!((skip["created_count"].as_i64(), skip["skipped_count"].as_i64()), (Some(0), Some(2)), "{skip}");
    let (_, renamed) = upload(
        &env,
        path,
        anna,
        file.as_bytes(),
        &[
            ("format", "wordpress"),
            ("options", r#"{"on_conflict": "rename", "status": "draft", "import_media": false}"#),
        ],
    )
    .await;
    let renamed = run(&env, &renamed["id"]).await;
    assert_eq!(renamed["created_count"], 2, "{renamed}");
    let copy = posts(&env).await.into_iter().find(|p| p.slug == "primo-post-2").unwrap();
    assert_eq!(copy.status, "draft");
    assert!(copy.content.contains(&format!("{base}/img/a.png")), "import_media off keeps the URLs");

    let (s, list) = env.get(path, Some(anna)).await;
    assert_eq!((s, list.as_array().unwrap().len()), (StatusCode::OK, 3));
    assert_eq!(env.get(path, Some(bruno)).await.0, StatusCode::FORBIDDEN);
    assert_eq!(env.get(&format!("{path}/{}", Uuid::new_v4()), Some(anna)).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn csv_with_a_mapping_resumes_and_reports_item_errors() {
    let env = setup(&["import"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let path = "/blogs/diario/imports";
    let csv = "titolo;testo;stato;quando;etichette\nUno;**primo**;1;2023-11-14;a, b\nDue;secondo;0;;\n;senza titolo;1;;\nTre;terzo #hash;1;;x,y,z,w,v,u\nCestinato;via;-2;;\n";
    let mapping =
        r#"{"title": "titolo", "content": "testo", "status": "stato", "published_at": "quando", "tags": "etichette"}"#;
    let options = r#"{"content_format": "markdown"}"#;
    let fields = [("format", "csv"), ("mapping", mapping), ("options", options)];

    // validation of the request
    for (bad, code) in [
        (vec![("format", "doc")], StatusCode::BAD_REQUEST),
        (vec![("format", "csv")], StatusCode::BAD_REQUEST),
        (vec![("format", "csv"), ("mapping", r#"{"title": "titolo"}"#)], StatusCode::BAD_REQUEST),
        (
            vec![("format", "csv"), ("mapping", r#"{"title": "t", "content": "c", "autore": "a"}"#)],
            StatusCode::BAD_REQUEST,
        ),
        (vec![("format", "csv"), ("mapping", mapping), ("options", r#"{"status": "boh"}"#)], StatusCode::BAD_REQUEST),
        (vec![("format", "json"), ("mapping", mapping)], StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(upload(&env, path, anna, csv.as_bytes(), &bad).await.0, code, "{bad:?}");
    }
    assert_eq!(upload(&env, path, anna, b"titolo;testo\n", &fields).await.0, StatusCode::BAD_REQUEST, "no items");

    // without a mapping the preview lists only the fields of the file (the base of the mapping)
    let (s, bare) = upload(&env, &format!("{path}/preview"), anna, csv.as_bytes(), &[("format", "csv")]).await;
    assert_eq!(s, StatusCode::OK, "{bare}");
    assert_eq!(bare["fields"], json!(["titolo", "testo", "stato", "quando", "etichette"]));
    assert_eq!((bare["mapping"].is_null(), bare["items"].as_array().map(Vec::len)), (true, Some(0)));
    assert_eq!(bare["warnings"].as_array().map(Vec::len), Some(1));

    let (s, preview) = upload(&env, &format!("{path}/preview"), anna, csv.as_bytes(), &fields).await;
    assert_eq!(s, StatusCode::OK, "{preview}");
    assert_eq!(preview["fields"], json!(["titolo", "testo", "stato", "quando", "etichette"]));
    assert_eq!(preview["total"], 4, "the trashed row is not counted");

    let (s, job) = upload(&env, path, anna, csv.as_bytes(), &fields).await;
    assert_eq!(s, StatusCode::ACCEPTED, "{job}");
    // an interrupted run had already saved the first item: the job resumes from the second
    sqlx::query("UPDATE import_jobs SET processed = 1, created_count = 1").execute(&env.pool).await.unwrap();
    let done = run(&env, &job["id"]).await;
    assert_eq!(
        (done["created_count"].as_i64(), done["failed_count"].as_i64(), done["processed"].as_i64()),
        (Some(3), Some(1), Some(4)),
        "{done}"
    );
    assert_eq!(done["errors"][0]["index"], 2);
    let list = posts(&env).await;
    let slugs: Vec<&str> = list.iter().map(|p| p.slug.as_str()).collect();
    assert_eq!(slugs, vec!["due", "tre"], "the first item was not imported again");
    let tre = list.iter().find(|p| p.slug == "tre").unwrap();
    // five tags at most, the hashtag of the text included
    assert_eq!(tre.manual_tags, vec!["x", "y", "z", "w"]);
    env.teardown().await;
}

#[tokio::test]
async fn a_missing_source_fails_the_job_and_personal_data_covers_imports() {
    let env = setup(&["import"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let json = r#"[{"t": "Uno", "c": "<p>x</p>"}]"#;
    let fields = [("format", "json"), ("mapping", r#"{"title": "t", "content": "c"}"#)];
    let (s, job) = upload(&env, "/blogs/diario/imports", anna, json.as_bytes(), &fields).await;
    assert_eq!(s, StatusCode::ACCEPTED, "{job}");
    let key: String = sqlx::query_scalar("SELECT source_key FROM import_jobs").fetch_one(&env.pool).await.unwrap();
    env.state.services.storage.delete(&env.state.config.storage.bucket_audit, &key).await.unwrap();
    let failed = run(&env, &job["id"]).await;
    assert_eq!(failed["status"], "failed");
    assert!(failed["error"].as_str().unwrap().contains("non è più disponibile"), "{failed}");

    let provider = noct_import::personal_data::all().remove(0);
    let exported = provider.export(&env.state, anna).await.unwrap();
    assert_eq!(exported["imports"][0]["format"], "json");
    let mut conn = env.pool.acquire().await.unwrap();
    provider.erase(&mut conn, &env.state, anna).await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM import_jobs").fetch_one(&env.pool).await.unwrap();
    assert_eq!(left, 0);
    env.teardown().await;
}
