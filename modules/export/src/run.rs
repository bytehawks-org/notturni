//! One export in the worker: it loads the Space, writes the file of the format, adds the images of the
//! library within the size limit, and stores the ZIP archive in the private bucket.

use crate::{
    formats,
    model::{Format, Media, Options, Post, Space},
};
use noct_core::{AppState, ConfigValue, RequestMeta, Timestamp, permalink::Permalinks};
use serde_json::{Value, json};
use sqlx::FromRow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write as _;
use uuid::Uuid;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

#[derive(FromRow)]
struct Job {
    blog_id: Uuid,
    user_id: Uuid,
    format: String,
    options: Value,
    status: String,
}

#[derive(FromRow)]
struct Head {
    slug: String,
    title: String,
    description: Option<String>,
    default_locale: String,
    username: String,
    display_name: Option<String>,
}

#[derive(FromRow)]
struct PostRow {
    id: Uuid,
    title: String,
    subtitle: Option<String>,
    slug: String,
    locale: String,
    kind: String,
    status: String,
    content: String,
    cover_image_url: Option<String>,
    published_at: Option<Timestamp>,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(FromRow)]
struct MediaRow {
    url: String,
    object_key: Option<String>,
    content_type: String,
    alt_text: String,
    title: String,
    size_bytes: i64,
}

fn int_config(st: &AppState, key: &str, default: i64) -> i64 {
    match st.module_config.get("export").and_then(|c| c.get(key)) {
        Some(ConfigValue::Int(v)) => *v,
        _ => default,
    }
}

/// Storage key of the archive of an export.
pub fn archive_key(st: &AppState, id: Uuid) -> String {
    format!("{}/exports/{id}.zip", st.config.site_slug)
}

/// Absolute URL of a path of the platform (`/storage/…`, `/api/v1/media/private/…`).
fn absolute(st: &AppState, url: &str) -> String {
    if url.starts_with('/') && !url.starts_with("//") && !st.config.api_public_url.is_empty() {
        format!("{}{url}", st.config.api_public_url)
    } else {
        url.to_string()
    }
}

pub async fn run(st: &AppState, id: Uuid) -> Result<(), String> {
    let Some(job) =
        sqlx::query_as::<_, Job>("SELECT blog_id, user_id, format, options, status FROM export_jobs WHERE id = $1")
            .bind(id)
            .fetch_optional(&st.db)
            .await
            .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    if !matches!(job.status.as_str(), "queued" | "running") {
        return Ok(());
    }
    sqlx::query("UPDATE export_jobs SET status = 'running', started_at = now(), updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(&st.db)
        .await
        .map_err(|e| e.to_string())?;
    match build(st, id, &job).await {
        Ok(()) => Ok(()),
        // the error is recorded on the job; another delivery would fail the same way
        Err(e) => fail(st, id, &e).await,
    }
}

async fn build(st: &AppState, id: Uuid, job: &Job) -> Result<(), String> {
    let format = Format::parse(&job.format).ok_or("formato sconosciuto")?;
    let options = Options::from_json(&job.options);
    let db = |e: sqlx::Error| e.to_string();
    let head: Head = sqlx::query_as(
        "SELECT b.slug, b.title, b.description, b.default_locale, u.username, u.display_name
         FROM blogs b JOIN users u ON u.id = b.owner_id
         WHERE b.id = $1 AND b.owner_id = $2",
    )
    .bind(job.blog_id)
    .bind(job.user_id)
    .fetch_optional(&st.db)
    .await
    .map_err(db)?
    .ok_or("lo Spazio non appartiene più a chi ha avviato l'esportazione")?;
    let links = Permalinks::load(st).await.map_err(|e| e.detail)?;
    let mut space = Space {
        link: absolute(st, &links.space(&head.slug, "")),
        slug: head.slug.clone(),
        title: head.title.clone(),
        description: head.description.clone().unwrap_or_default(),
        locale: head.default_locale.clone(),
        author_name: head
            .display_name
            .clone()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| head.username.clone()),
        author_login: head.username.clone(),
        custom_fields: Vec::new(),
    };

    let rows: Vec<PostRow> = sqlx::query_as(
        "SELECT id, title, subtitle, slug, locale, content_kind::text AS kind, status::text AS status, content,
                cover_image_url, published_at, created_at, updated_at
         FROM posts WHERE blog_id = $1 AND ($2 OR status = 'published')
         ORDER BY COALESCE(published_at, created_at), id",
    )
    .bind(job.blog_id)
    .bind(options.include_drafts)
    .fetch_all(&st.db)
    .await
    .map_err(db)?;
    let mut tags: HashMap<Uuid, Vec<String>> = HashMap::new();
    let tag_rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT pt.post_id, t.name FROM post_tags pt JOIN tags t ON t.id = pt.tag_id
         JOIN posts p ON p.id = pt.post_id WHERE p.blog_id = $1 ORDER BY t.name",
    )
    .bind(job.blog_id)
    .fetch_all(&st.db)
    .await
    .map_err(db)?;
    for (post, name) in tag_rows {
        tags.entry(post).or_default().push(name);
    }
    // categories exist only with the `taxonomy` module
    let mut categories: HashMap<Uuid, (String, String)> = HashMap::new();
    let has_taxonomy: bool =
        sqlx::query_scalar("SELECT to_regclass('post_categories') IS NOT NULL").fetch_one(&st.db).await.map_err(db)?;
    if has_taxonomy {
        let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT pc.post_id, c.name, c.slug FROM post_categories pc JOIN categories c ON c.id = pc.category_id
             WHERE c.blog_id = $1",
        )
        .bind(job.blog_id)
        .fetch_all(&st.db)
        .await
        .map_err(db)?;
        for (post, name, slug) in rows {
            categories.insert(post, (name, slug));
        }
    }
    // custom fields exist only with the `custom_fields` module
    let mut custom: HashMap<Uuid, BTreeMap<String, String>> = HashMap::new();
    let has_custom: bool = sqlx::query_scalar("SELECT to_regclass('post_custom_values') IS NOT NULL")
        .fetch_one(&st.db)
        .await
        .map_err(db)?;
    if has_custom {
        space.custom_fields =
            sqlx::query_scalar("SELECT key FROM space_custom_fields WHERE blog_id = $1 ORDER BY position, key")
                .bind(job.blog_id)
                .fetch_all(&st.db)
                .await
                .map_err(db)?;
        let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT v.post_id, f.key, v.value FROM post_custom_values v
             JOIN space_custom_fields f ON f.id = v.field_id WHERE f.blog_id = $1",
        )
        .bind(job.blog_id)
        .fetch_all(&st.db)
        .await
        .map_err(db)?;
        for (post, key, value) in rows {
            custom.entry(post).or_default().insert(key, value);
        }
    }
    let posts: Vec<Post> = rows
        .into_iter()
        .map(|r| {
            // image URLs of the platform become absolute: the file is read elsewhere
            let mut markdown = r.content;
            for url in noct_markdown::image_urls(&markdown) {
                let abs = absolute(st, &url);
                if abs != url {
                    markdown = markdown.replace(&format!("]({url}"), &format!("]({abs}"));
                }
            }
            let html = noct_markdown::render_safe_html(&noct_markdown::expand_gallery_fences(&markdown));
            Post {
                link: absolute(st, &links.of(&head.slug, &r.slug)),
                id: r.id,
                title: r.title,
                subtitle: r.subtitle.filter(|s| !s.trim().is_empty()),
                slug: r.slug,
                locale: r.locale,
                kind: r.kind,
                published: r.status == "published",
                markdown,
                html,
                published_at: r.published_at,
                created_at: r.created_at,
                updated_at: r.updated_at,
                tags: tags.remove(&r.id).unwrap_or_default(),
                category: categories.remove(&r.id),
                custom: custom.remove(&r.id).unwrap_or_default(),
                cover: r.cover_image_url.filter(|c| !c.trim().is_empty()).map(|c| absolute(st, &c)),
            }
        })
        .collect();

    let library: Vec<MediaRow> = sqlx::query_as(
        "SELECT url, object_key, content_type, alt_text, title, size_bytes FROM media_files WHERE blog_id = $1 ORDER BY created_at, id",
    )
    .bind(job.blog_id)
    .fetch_all(&st.db)
    .await
    .map_err(db)?;
    let max_bytes = int_config(st, "max_media_bytes", 268_435_456).max(0);
    let mut total: i64 = 0;
    let mut skipped = 0i32;
    let mut names: HashSet<String> = HashSet::new();
    let mut files: Vec<(String, bytes::Bytes)> = Vec::new();
    let mut media: Vec<Media> = Vec::new();
    for m in library {
        let mut entry = Media {
            url: absolute(st, &m.url),
            title: m.title,
            alt: m.alt_text,
            content_type: m.content_type,
            file: None,
        };
        if options.include_media
            && let Some(key) = m.object_key.as_deref()
        {
            if total + m.size_bytes > max_bytes {
                skipped += 1;
            } else {
                match st.services.storage.get(&st.config.storage.bucket_content, key).await {
                    Ok(Some(obj)) => {
                        let base = key.rsplit('/').next().unwrap_or("image");
                        let mut name = format!("media/{base}");
                        let mut n = 1;
                        while !names.insert(name.clone()) {
                            n += 1;
                            name = format!("media/{n}-{base}");
                        }
                        total += i64::try_from(obj.data.len()).unwrap_or(i64::MAX);
                        entry.file = Some(name.clone());
                        files.push((name, obj.data));
                    }
                    Ok(None) | Err(_) => skipped += 1,
                }
            }
        }
        media.push(entry);
    }

    let main = formats::main_file(format, &space, &posts, &media, options.markdown)?;
    let index = media_index(&media)?;
    let items = i32::try_from(posts.len()).unwrap_or(i32::MAX);
    let media_count = i32::try_from(files.len()).unwrap_or(i32::MAX);
    let archive = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let deflate = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        // images are already compressed
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let ze = |e: zip::result::ZipError| e.to_string();
        zip.start_file(format.file_name(), deflate).map_err(ze)?;
        zip.write_all(&main).map_err(|e| e.to_string())?;
        zip.start_file("media/index.csv", deflate).map_err(ze)?;
        zip.write_all(&index).map_err(|e| e.to_string())?;
        for (name, data) in files {
            zip.start_file(name, stored).map_err(ze)?;
            zip.write_all(&data).map_err(|e| e.to_string())?;
        }
        Ok(zip.finish().map_err(ze)?.into_inner())
    })
    .await
    .map_err(|e| e.to_string())??;

    let key = archive_key(st, id);
    let size = i64::try_from(archive.len()).unwrap_or(i64::MAX);
    st.services
        .storage
        .put(&st.config.storage.bucket_audit, &key, archive.into(), "application/zip")
        .await
        .map_err(|e| e.to_string())?;
    let days = int_config(st, "retention_days", 7).clamp(1, 365);
    let mut tx = st.db.begin().await.map_err(db)?;
    sqlx::query(
        "UPDATE export_jobs SET status = 'done', file_key = $2, file_size = $3, items_count = $4, media_count = $5,
                media_skipped = $6, error = NULL, finished_at = now(), expires_at = now() + make_interval(days => $7),
                updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(&key)
    .bind(size)
    .bind(items)
    .bind(media_count)
    .bind(skipped)
    .bind(i32::try_from(days).unwrap_or(7))
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let who = noct_audit::user_actor(&mut tx, job.user_id).await.map_err(|e| e.to_string())?;
    noct_audit::record(
        &mut tx,
        noct_audit::Entry {
            action: "export.completed",
            actor: who,
            target: Some(("blog", job.blog_id)),
            blog_id: Some(job.blog_id),
            meta: &RequestMeta::default(),
            payload: json!({"export_id": id, "format": format.as_str(), "items": items, "media": media_count,
                            "media_skipped": skipped, "size": size}),
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(db)
}

/// `media/index.csv`: address of each image of the library and its file in the archive (if any).
fn media_index(media: &[Media]) -> Result<Vec<u8>, String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(["url", "file", "title", "alt_text", "content_type"]).map_err(|e| e.to_string())?;
    for m in media {
        w.write_record([m.url.as_str(), m.file.as_deref().unwrap_or_default(), &m.title, &m.alt, &m.content_type])
            .map_err(|e| e.to_string())?;
    }
    w.into_inner().map_err(|e| e.to_string())
}

async fn fail(st: &AppState, id: Uuid, error: &str) -> Result<(), String> {
    tracing::warn!(export = %id, error, "esportazione non riuscita");
    sqlx::query(
        "UPDATE export_jobs SET status = 'failed', error = $2, finished_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(error.chars().take(1000).collect::<String>())
    .execute(&st.db)
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// Deletes the archives past their expiry; the rows stay as history with status `expired`.
pub async fn purge(st: &AppState) -> Result<(), String> {
    let expired: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, file_key FROM export_jobs WHERE file_key IS NOT NULL AND expires_at < now() ORDER BY expires_at LIMIT 500",
    )
    .fetch_all(&st.db)
    .await
    .map_err(|e| e.to_string())?;
    for (id, key) in expired {
        st.services.storage.delete(&st.config.storage.bucket_audit, &key).await.map_err(|e| e.to_string())?;
        sqlx::query("UPDATE export_jobs SET status = 'expired', file_key = NULL, updated_at = now() WHERE id = $1")
            .bind(id)
            .execute(&st.db)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
