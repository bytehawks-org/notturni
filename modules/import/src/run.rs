//! One import in the worker. Each item is saved in its own transaction together with the job
//! counters, so a job delivered again resumes after the last saved item, and two deliveries running
//! at the same time never import the same item twice.

use crate::{
    convert,
    model::{Entry, Format, Item, MAX_ERRORS, Mapping, Options},
    parse,
};
use axum::http::{Method, StatusCode, header};
use noct_core::{Actor, ApiError, AppState, BlogRef, RequestMeta, revalidate};
use noct_http::outbound::{OutboundClient, OutboundRequest};
use noct_posts::handlers::{ImportOutcome, ImportedPost, SlugConflict, import_post, slug_from_title};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection};
use std::{collections::HashMap, time::Duration};
use uuid::Uuid;

/// Stores the custom field values of an imported post: only the keys of the fields of the Space, with a
/// value valid for the type of the field (first one wins); the others are dropped.
async fn custom_values(
    conn: &mut PgConnection,
    blog_id: Uuid,
    post_id: Uuid,
    values: &[(String, String)],
) -> Result<(), sqlx::Error> {
    use noct_custom_fields::model::{FieldType, Normalized, normalize};
    let fields: Vec<(Uuid, String, String, Vec<String>)> =
        sqlx::query_as("SELECT id, key, field_type, options FROM space_custom_fields WHERE blog_id = $1")
            .bind(blog_id)
            .fetch_all(&mut *conn)
            .await?;
    let mut done: Vec<Uuid> = Vec::new();
    for (key, raw) in values {
        let Some((field_id, _, ty, options)) = fields.iter().find(|(_, k, _, _)| k == key) else { continue };
        let Some(ty) = FieldType::parse(ty) else { continue };
        if done.contains(field_id) {
            continue;
        }
        // the sources write booleans as text
        let input = match (ty, raw.trim().to_ascii_lowercase().as_str()) {
            (FieldType::Boolean, "true" | "1" | "yes" | "on") => Value::Bool(true),
            (FieldType::Boolean, "false" | "0" | "no" | "off") => Value::Bool(false),
            (FieldType::Boolean, "") => Value::Null,
            _ => Value::String(raw.clone()),
        };
        match normalize(ty, options, &input) {
            Ok(Normalized::Store(value)) => {
                sqlx::query(
                    "INSERT INTO post_custom_values (post_id, field_id, value) VALUES ($1, $2, $3)
                     ON CONFLICT (post_id, field_id) DO UPDATE SET value = EXCLUDED.value",
                )
                .bind(post_id)
                .bind(field_id)
                .bind(&value)
                .execute(&mut *conn)
                .await?;
                done.push(*field_id);
            }
            Ok(Normalized::Clear) => {}
            Err(_) => tracing::info!(key = %key, "valore di campo personalizzato non valido, non importato"),
        }
    }
    Ok(())
}

/// Largest image downloaded (same limit as an upload).
const MAX_IMAGE_BYTES: usize = 25 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;

#[derive(FromRow)]
struct JobRow {
    blog_id: Uuid,
    user_id: Uuid,
    format: String,
    mapping: Value,
    options: Value,
    source_key: Option<String>,
    status: String,
    processed: i32,
    media_imported: i32,
    media_map: Value,
}

/// Runs (or resumes) the import `id`. `Err` only for transient failures: the job is delivered again.
pub async fn run(st: &AppState, id: Uuid) -> Result<(), String> {
    let job: Option<JobRow> = sqlx::query_as(
        "SELECT blog_id, user_id, format, mapping, options, source_key, status, processed, media_imported, media_map
         FROM import_jobs WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await
    .map_err(|e| e.to_string())?;
    // deleted with its Space, or already finished
    let Some(job) = job else { return Ok(()) };
    if job.status == "done" || job.status == "failed" {
        return Ok(());
    }
    sqlx::query("UPDATE import_jobs SET status = 'running', started_at = COALESCE(started_at, now()), updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(&st.db)
        .await
        .map_err(|e| e.to_string())?;
    let Some(blog) = noct_core::load_blog_by_id(st, job.blog_id).await.map_err(|e| e.detail)? else { return Ok(()) };
    if blog.owner_id != job.user_id {
        return fail(st, id, &noct_core::tr!("import.owner_only")).await;
    }
    let Some(key) = job.source_key.clone() else {
        return fail(st, id, &noct_core::tr!("import.source_missing")).await;
    };
    let bucket = st.config.storage.bucket_audit.clone();
    let Some(object) = st.services.storage.get(&bucket, &key).await.map_err(|e| e.to_string())? else {
        return fail(st, id, &noct_core::tr!("import.source_missing")).await;
    };
    let format = Format::parse(&job.format).ok_or("formato sconosciuto")?;
    let options = Options::from_json(&job.options).unwrap_or_default();
    let mapping = if format.is_mapped() { Mapping::from_json(&job.mapping).ok() } else { None };
    let parsed = {
        let options = options.clone();
        let data = object.data.clone();
        tokio::task::spawn_blocking(move || parse::read(&data, format, mapping.as_ref(), &options))
            .await
            .map_err(|e| e.to_string())?
    };
    let parsed = match parsed {
        Ok(p) => p,
        Err(detail) => {
            let msg = noct_core::tr!("import.parse_failed", format = format.as_str(), detail = detail);
            return fail(st, id, &msg).await;
        }
    };
    let platform_role: String = sqlx::query_scalar("SELECT platform_role::text FROM users WHERE id = $1")
        .bind(job.user_id)
        .fetch_one(&st.db)
        .await
        .map_err(|e| e.to_string())?;
    let actor = Actor { user_id: job.user_id, platform_role, is_reader: false };
    let mut media = Media {
        map: serde_json::from_value(job.media_map).unwrap_or_default(),
        imported: job.media_imported,
        max: max_media(st),
        client: OutboundClient::new(st.module_flag("import", "allow_private_hosts").unwrap_or(false)),
    };
    let mut categories: HashMap<String, Uuid> = HashMap::new();
    let start = usize::try_from(job.processed).unwrap_or(0);
    for (index, entry) in parsed.entries.into_iter().enumerate().skip(start) {
        let outcome: Result<(), (String, String)> = match entry {
            Entry::Invalid { title, error } => Err((title, error)),
            Entry::Item(item) => {
                let title = item.title.clone();
                match import_one(st, &blog, &actor, &options, &mut media, &mut categories, id, index, *item).await {
                    Ok(Step::Done) => continue,
                    Ok(Step::Stop) => return Ok(()),
                    Err(error) => Err((title, error)),
                }
            }
        };
        if let Err((title, error)) = outcome
            && !record_failure(st, id, index, &title, &error).await.map_err(|e| e.to_string())?
        {
            return Ok(());
        }
    }
    finish(st, id, &blog, &key, job.user_id).await
}

fn max_media(st: &AppState) -> i32 {
    match st.module_config.get("import").and_then(|m| m.get("max_media")) {
        Some(noct_core::ConfigValue::Int(n)) => (*n).clamp(0, 100_000) as i32,
        _ => 500,
    }
}

enum Step {
    Done,
    /// Another delivery already moved past this item.
    Stop,
}

struct Media {
    map: HashMap<String, String>,
    imported: i32,
    max: i32,
    client: OutboundClient,
}

/// Locks the job row and checks that nobody saved `index` yet.
async fn claim(conn: &mut PgConnection, id: Uuid, index: usize) -> Result<bool, sqlx::Error> {
    let processed: Option<i32> = sqlx::query_scalar("SELECT processed FROM import_jobs WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    Ok(processed.and_then(|p| usize::try_from(p).ok()) == Some(index))
}

/// Saves a failed item. `false` if another delivery is ahead.
async fn record_failure(st: &AppState, id: Uuid, index: usize, title: &str, error: &str) -> Result<bool, sqlx::Error> {
    let mut tx = st.db.begin().await?;
    if !claim(&mut tx, id, index).await? {
        return Ok(false);
    }
    let entry = json!([{"index": index, "title": title.chars().take(255).collect::<String>(), "error": error.chars().take(500).collect::<String>()}]);
    sqlx::query(
        "UPDATE import_jobs SET processed = processed + 1, failed_count = failed_count + 1, updated_at = now(),
                errors = CASE WHEN jsonb_array_length(errors) < $2 THEN errors || $3 ELSE errors END
         WHERE id = $1",
    )
    .bind(id)
    .bind(MAX_ERRORS as i32)
    .bind(entry)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

#[allow(clippy::too_many_arguments)]
async fn import_one(
    st: &AppState,
    blog: &BlogRef,
    actor: &Actor,
    options: &Options,
    media: &mut Media,
    categories: &mut HashMap<String, Uuid>,
    id: Uuid,
    index: usize,
    item: Item,
) -> Result<Step, String> {
    let mut content = convert::to_markdown(&item.body, item.body_format);
    let mut cover = item.cover_url.as_deref().and_then(|u| absolute(u, options));
    let mut media_failed = 0;
    if options.import_media {
        let mut urls: Vec<String> = noct_markdown::image_urls(&content);
        urls.extend(cover.clone());
        urls.sort_by_key(|u| std::cmp::Reverse(u.len()));
        urls.dedup();
        for original in urls {
            let Some(source) = absolute(&original, options) else { continue };
            let local = match media.map.get(&source) {
                Some(u) => Some(u.clone()),
                None if media.imported < media.max => {
                    match fetch_image(st, blog, actor.user_id, &media.client, &source, &media.map).await {
                        Ok(Fetched { url, final_url, reused }) => {
                            if !reused {
                                media.imported += 1;
                            }
                            media.map.insert(final_url, url.clone());
                            media.map.insert(source.clone(), url.clone());
                            Some(url)
                        }
                        Err(e) => {
                            tracing::info!(error = %e, "immagine non importata");
                            media_failed += 1;
                            None
                        }
                    }
                }
                None => None,
            };
            if let Some(local) = local {
                content = content.replace(&original, &local);
                if cover.as_deref() == Some(source.as_str()) {
                    cover = Some(local);
                }
            }
        }
    }
    let mut tx = st.db.begin().await.map_err(|e| e.to_string())?;
    if !claim(&mut tx, id, index).await.map_err(|e| e.to_string())? {
        return Ok(Step::Stop);
    }
    let category_id = match item.category.as_deref() {
        Some(name) if st.module_enabled("taxonomy") => {
            Some(category(&mut tx, blog.id, name, categories).await.map_err(|e| e.to_string())?)
        }
        _ => None,
    };
    let post = ImportedPost {
        title: item.title,
        slug: item.slug,
        subtitle: item.excerpt.map(|e| e.chars().take(255).collect()),
        content,
        locale: item.locale,
        content_kind: None,
        tags: item.tags,
        cover_url: cover,
        publish: !options.all_drafts && item.status == crate::model::SourceStatus::Published,
        published_at: item.published_at,
        category_id,
    };
    let conflict = if options.rename_on_conflict { SlugConflict::Rename } else { SlugConflict::Skip };
    let outcome = match import_post(&mut tx, st, blog, actor, post, conflict).await {
        Ok(o) => o,
        Err(e) => {
            drop(tx);
            // images already in the library stay there and in the map
            save_media(st, id, media).await.map_err(|e| e.to_string())?;
            return Err(e.detail);
        }
    };
    let (created, skipped) = match outcome {
        ImportOutcome::Created { id: post_id, .. } => {
            if !item.custom_fields.is_empty() && st.module_enabled("custom_fields") {
                custom_values(&mut tx, blog.id, post_id, &item.custom_fields).await.map_err(|e| e.to_string())?;
            }
            (1, 0)
        }
        ImportOutcome::Skipped { .. } => (0, 1),
    };
    sqlx::query(
        "UPDATE import_jobs SET processed = processed + 1, created_count = created_count + $2, skipped_count = skipped_count + $3,
                media_imported = $4, media_failed = media_failed + $5, media_map = $6, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(created)
    .bind(skipped)
    .bind(media.imported)
    .bind(media_failed)
    .bind(json!(media.map))
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(Step::Done)
}

async fn save_media(st: &AppState, id: Uuid, media: &Media) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE import_jobs SET media_imported = $2, media_map = $3, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(media.imported)
        .bind(json!(media.map))
        .execute(&st.db)
        .await
        .map(|_| ())
}

/// Absolute `http(s)` URL of an image; relative paths need `base_url`. Data URIs are left alone.
fn absolute(raw: &str, options: &Options) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with("data:") {
        return None;
    }
    let parsed = match url::Url::parse(raw) {
        Ok(u) => u,
        Err(url::ParseError::RelativeUrlWithoutBase) => options.base_url.as_ref()?.join(raw).ok()?,
        Err(_) => return None,
    };
    matches!(parsed.scheme(), "http" | "https").then(|| parsed.to_string())
}

/// Category of the Space with this name, created if missing (module `taxonomy`).
async fn category(
    conn: &mut PgConnection,
    blog: Uuid,
    name: &str,
    cache: &mut HashMap<String, Uuid>,
) -> Result<Uuid, sqlx::Error> {
    let name: String = name.trim().chars().take(50).collect();
    if let Some(id) = cache.get(&name) {
        return Ok(*id);
    }
    let slug: String = slug_from_title(&name).chars().take(60).collect();
    sqlx::query(
        "INSERT INTO categories (blog_id, name, slug) VALUES ($1, $2, $3) ON CONFLICT (blog_id, slug) DO NOTHING",
    )
    .bind(blog)
    .bind(&name)
    .bind(&slug)
    .execute(&mut *conn)
    .await?;
    let id: Uuid = sqlx::query_scalar("SELECT id FROM categories WHERE blog_id = $1 AND slug = $2")
        .bind(blog)
        .bind(&slug)
        .fetch_one(&mut *conn)
        .await?;
    cache.insert(name, id);
    Ok(id)
}

/// Result of [`fetch_image`]: the local URL, the source URL after redirects, and whether that
/// final URL was already imported (so nothing new was stored).
struct Fetched {
    url: String,
    final_url: String,
    reused: bool,
}

/// Downloads an image (following at most three redirects, each checked again) and adds it to the
/// library of the Space. A redirect to an image already imported reuses it.
async fn fetch_image(
    st: &AppState,
    blog: &BlogRef,
    user: Uuid,
    client: &OutboundClient,
    source: &str,
    known: &HashMap<String, String>,
) -> Result<Fetched, String> {
    let mut url = url::Url::parse(source).map_err(|e| e.to_string())?;
    for hop in 0..=MAX_REDIRECTS {
        if hop > 0
            && let Some(local) = known.get(url.as_str())
        {
            return Ok(Fetched { url: local.clone(), final_url: url.to_string(), reused: true });
        }
        let mut request = OutboundRequest::new(Method::GET, url.clone());
        request.timeout = Duration::from_secs(30);
        request.max_response_bytes = MAX_IMAGE_BYTES;
        let response = client.send(request).await.map_err(|e| e.to_string())?;
        if response.status.is_redirection() {
            let location = response
                .headers
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or("redirect senza Location")?;
            url = url.join(location).map_err(|e| e.to_string())?;
            continue;
        }
        if response.status != StatusCode::OK {
            return Err(format!("HTTP {}", response.status.as_u16()));
        }
        let name = url.path_segments().and_then(|mut s| s.next_back()).filter(|s| !s.is_empty()).unwrap_or("image");
        let (_, local) = noct_media::handlers::import_image(st, blog, user, name, response.body)
            .await
            .map_err(|e: ApiError| e.detail)?;
        return Ok(Fetched { url: local, final_url: url.to_string(), reused: false });
    }
    Err("troppi redirect".into())
}

async fn fail(st: &AppState, id: Uuid, error: &str) -> Result<(), String> {
    let key: Option<String> = sqlx::query_scalar("SELECT source_key FROM import_jobs WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.db)
        .await
        .map_err(|e| e.to_string())?
        .flatten();
    sqlx::query(
        "UPDATE import_jobs SET status = 'failed', error = $2, finished_at = now(), updated_at = now(), source_key = NULL
         WHERE id = $1",
    )
    .bind(id)
    .bind(error)
    .execute(&st.db)
    .await
    .map_err(|e| e.to_string())?;
    if let Some(key) = key {
        let _ = st.services.storage.delete(&st.config.storage.bucket_audit, &key).await;
    }
    Ok(())
}

async fn finish(st: &AppState, id: Uuid, blog: &BlogRef, key: &str, user: Uuid) -> Result<(), String> {
    let mut tx = st.db.begin().await.map_err(|e| e.to_string())?;
    let counts: (i32, i32, i32, i32, i32) = sqlx::query_as(
        "UPDATE import_jobs SET status = 'done', finished_at = now(), updated_at = now(), source_key = NULL WHERE id = $1
         RETURNING created_count, skipped_count, failed_count, media_imported, media_failed",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    let who = noct_audit::user_actor(&mut tx, user).await.map_err(|e| e.to_string())?;
    noct_audit::record(
        &mut tx,
        noct_audit::Entry {
            action: "import.completed",
            actor: who,
            target: Some(("blog", blog.id)),
            blog_id: Some(blog.id),
            meta: &RequestMeta::default(),
            payload: json!({"import_id": id, "created": counts.0, "skipped": counts.1, "failed": counts.2,
                            "media_imported": counts.3, "media_failed": counts.4}),
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())?;
    if let Err(e) = st.services.storage.delete(&st.config.storage.bucket_audit, key).await {
        tracing::warn!(error = %e, "file sorgente dell'importazione non cancellato");
    }
    st.services.revalidate.spawn(vec![revalidate::feed(), revalidate::blog(&blog.slug)]);
    Ok(())
}
