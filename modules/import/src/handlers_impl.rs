//! API of the module: preview, start and status of the imports of a Space. Owner only.

use crate::{
    SUBJECT_RUN,
    model::{Entry, Format, MAX_ITEMS, Mapping, Options, Parsed, TARGETS},
    parse,
};
use axum::http::header::CONTENT_TYPE;
use bytes::Bytes;
use futures::stream;
use noct_audit::{Entry as AuditEntry, user_actor};
use noct_core::{
    Actor, ApiError, BlogRef, RouteCtx, Timestamp,
    bus::{Kind, outbox},
    parse_uuid,
};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

/// Items shown by the preview.
const PREVIEW_ITEMS: usize = 5;

fn actor(ctx: &RouteCtx) -> Result<Actor, ApiError> {
    ctx.actor.clone().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("import.not_authenticated")))
}

/// The Space of the scope, if the caller is its owner.
fn owned_space<'a>(ctx: &'a RouteCtx, actor: &Actor) -> Result<&'a BlogRef, ApiError> {
    let blog = ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope `blog` assente"))?;
    if blog.owner_id != actor.user_id {
        return Err(ApiError::forbidden(noct_core::tr!("import.owner_only")));
    }
    Ok(blog)
}

/// The multipart fields of an import request.
struct Upload {
    filename: String,
    data: Bytes,
    format: Format,
    mapping: Option<Mapping>,
    options: Options,
}

fn invalid(_: multer::Error) -> ApiError {
    ApiError::unprocessable(noct_core::tr!("import.multipart_expected"))
}

async fn read_upload(ctx: &RouteCtx) -> Result<Upload, ApiError> {
    let boundary = ctx
        .headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|ct| multer::parse_boundary(ct).ok())
        .ok_or_else(|| ApiError::unprocessable(noct_core::tr!("import.multipart_expected")))?;
    let body = ctx.body.clone();
    let mut mp = multer::Multipart::new(stream::once(async move { Ok::<_, std::convert::Infallible>(body) }), boundary);
    let (mut file, mut format, mut mapping, mut options) = (None, None, None, None);
    while let Some(field) = mp.next_field().await.map_err(invalid)? {
        match field.name() {
            Some("file") if file.is_none() => {
                let name: String = field.file_name().unwrap_or("import").chars().take(255).collect();
                file = Some((name, field.bytes().await.map_err(invalid)?));
            }
            Some("format") => format = Some(field.text().await.map_err(invalid)?),
            Some("mapping") => mapping = Some(field.text().await.map_err(invalid)?),
            Some("options") => options = Some(field.text().await.map_err(invalid)?),
            _ => {}
        }
    }
    let (filename, data) = file
        .filter(|(_, d)| !d.is_empty())
        .ok_or_else(|| ApiError::bad_request(noct_core::tr!("import.file_missing")))?;
    let format = format
        .as_deref()
        .and_then(Format::parse)
        .ok_or_else(|| ApiError::bad_request(noct_core::tr!("import.format_invalid")))?;
    let json_field = |raw: Option<String>| -> Result<Option<Value>, ApiError> {
        match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(s) => serde_json::from_str(s)
                .map(Some)
                .map_err(|e| ApiError::bad_request(noct_core::tr!("import.options_invalid", detail = e))),
        }
    };
    let mapping_json = json_field(mapping)?;
    let options = match json_field(options)? {
        None => Options::default(),
        Some(v) => Options::from_json(&v)
            .map_err(|d| ApiError::bad_request(noct_core::tr!("import.options_invalid", detail = d)))?,
    };
    let mapping = parse::mapping_for(format, mapping_json.as_ref()).map_err(ApiError::bad_request)?;
    Ok(Upload { filename, data, format, mapping, options })
}

/// A generic file sent without a mapping whose fields already carry the names of the targets (as in
/// an export of Notturni) is read with the identity mapping.
async fn auto_mapping(mut up: Upload) -> Result<Upload, ApiError> {
    if !up.format.is_mapped() || up.mapping.is_some() {
        return Ok(up);
    }
    let (data, format, options) = (up.data.clone(), up.format, up.options.clone());
    let fields = tokio::task::spawn_blocking(move || parse::fields(&data, format, &options))
        .await
        .map_err(ApiError::internal)?
        .map(|(_, fields)| fields)
        .unwrap_or_default();
    let identity: serde_json::Map<String, Value> =
        TARGETS.iter().filter(|t| fields.iter().any(|f| f == *t)).map(|t| ((*t).to_string(), json!(t))).collect();
    if identity.contains_key("title") && identity.contains_key("content") {
        up.mapping = Mapping::from_json(&Value::Object(identity)).ok();
    }
    Ok(up)
}

async fn read_items(up: &Upload) -> Result<Parsed, ApiError> {
    let (data, format, mapping, options) = (up.data.clone(), up.format, up.mapping.clone(), up.options.clone());
    let parsed = tokio::task::spawn_blocking(move || parse::read(&data, format, mapping.as_ref(), &options))
        .await
        .map_err(ApiError::internal)?
        .map_err(|detail| {
            ApiError::bad_request(noct_core::tr!("import.parse_failed", format = up.format.as_str(), detail = detail))
        })?;
    if parsed.entries.is_empty() {
        return Err(ApiError::bad_request(noct_core::tr!("import.empty")));
    }
    if parsed.entries.len() > MAX_ITEMS {
        return Err(ApiError::bad_request(noct_core::tr!(
            "import.too_many",
            found = parsed.entries.len(),
            max = MAX_ITEMS
        )));
    }
    Ok(parsed)
}

pub async fn preview_import(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    owned_space(&ctx, &actor)?;
    let up = auto_mapping(read_upload(&ctx).await?).await?;
    if up.format.is_mapped() && up.mapping.is_none() {
        // a generic file without a mapping yet: only its fields, to build one
        let (data, format, options) = (up.data.clone(), up.format, up.options.clone());
        let (total, fields) = tokio::task::spawn_blocking(move || parse::fields(&data, format, &options))
            .await
            .map_err(ApiError::internal)?
            .map_err(|detail| {
                ApiError::bad_request(noct_core::tr!(
                    "import.parse_failed",
                    format = up.format.as_str(),
                    detail = detail
                ))
            })?;
        if total == 0 {
            return Err(ApiError::bad_request(noct_core::tr!("import.empty")));
        }
        return Ok(json!({
            "format": up.format.as_str(), "total": total, "fields": fields, "mapping": Value::Null,
            "items": [], "warnings": [noct_core::tr!("import.mapping_needed")],
        }));
    }
    let parsed = read_items(&up).await?;
    let items: Vec<Value> = parsed
        .entries
        .iter()
        .take(PREVIEW_ITEMS)
        .map(|e| match e {
            Entry::Item(i) => {
                let md = crate::convert::to_markdown(&i.body, i.body_format);
                json!({
                    "title": i.title, "slug": i.slug, "status": format!("{:?}", i.status).to_lowercase(),
                    "published_at": i.published_at, "tags": i.tags, "category": i.category, "cover_image": i.cover_url,
                    "locale": i.locale, "excerpt": md.chars().take(300).collect::<String>(), "error": null,
                })
            }
            Entry::Invalid { title, error } => json!({"title": title, "error": error}),
        })
        .collect();
    Ok(json!({
        "format": up.format.as_str(), "total": parsed.entries.len(), "fields": parsed.fields,
        "mapping": up.mapping.as_ref().map_or(Value::Null, Mapping::to_json),
        "items": items, "warnings": parsed.warnings,
    }))
}

#[derive(FromRow)]
struct JobRow {
    id: Uuid,
    format: String,
    filename: String,
    status: String,
    items_total: i32,
    processed: i32,
    created_count: i32,
    skipped_count: i32,
    failed_count: i32,
    media_imported: i32,
    media_failed: i32,
    errors: Value,
    error: Option<String>,
    mapping: Value,
    options: Value,
    created_at: Timestamp,
    started_at: Option<Timestamp>,
    finished_at: Option<Timestamp>,
}

const SELECT: &str = "SELECT id, format, filename, status, items_total, processed, created_count, skipped_count, failed_count,
    media_imported, media_failed, errors, error, mapping, options, created_at, started_at, finished_at FROM import_jobs";

fn render(r: JobRow) -> Value {
    json!({
        "id": r.id, "format": r.format, "filename": r.filename, "status": r.status, "items_total": r.items_total,
        "processed": r.processed, "created_count": r.created_count, "skipped_count": r.skipped_count,
        "failed_count": r.failed_count, "media_imported": r.media_imported, "media_failed": r.media_failed,
        "errors": r.errors, "error": r.error, "mapping": r.mapping, "options": r.options,
        "created_at": r.created_at, "started_at": r.started_at, "finished_at": r.finished_at,
    })
}

pub async fn create_import(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    let st = &ctx.state;
    let up = auto_mapping(read_upload(&ctx).await?).await?;
    // read it all now: a file that cannot be imported is refused at once, not in the worker
    let parsed = read_items(&up).await?;
    let id = Uuid::new_v4();
    let key = format!("{}/imports/{id}", st.config.site_slug);
    let mut tx = st.db.begin().await?;
    // one active import per Space (the lock on the Space row serializes two starts)
    sqlx::query("SELECT id FROM blogs WHERE id = $1 FOR UPDATE").bind(blog.id).execute(&mut *tx).await?;
    let running: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM import_jobs WHERE blog_id = $1 AND status IN ('queued', 'running'))",
    )
    .bind(blog.id)
    .fetch_one(&mut *tx)
    .await?;
    if running {
        return Err(ApiError::conflict(noct_core::tr!("import.already_running")).with_code("import_running"));
    }
    st.services
        .storage
        .put(&st.config.storage.bucket_audit, &key, up.data.clone(), "application/octet-stream")
        .await
        .map_err(ApiError::internal)?;
    let row: JobRow = sqlx::query_as(&format!(
        "INSERT INTO import_jobs (id, blog_id, user_id, format, filename, mapping, options, source_key, items_total)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING {}",
        SELECT.trim_start_matches("SELECT ").trim_end_matches(" FROM import_jobs")
    ))
    .bind(id)
    .bind(blog.id)
    .bind(actor.user_id)
    .bind(up.format.as_str())
    .bind(&up.filename)
    .bind(up.mapping.as_ref().map_or(json!({}), Mapping::to_json))
    .bind(up.options.to_json())
    .bind(&key)
    .bind(i32::try_from(parsed.entries.len()).unwrap_or(i32::MAX))
    .fetch_one(&mut *tx)
    .await?;
    outbox::enqueue(&mut tx, Kind::Job, SUBJECT_RUN, &json!({"job_id": id})).await.map_err(ApiError::internal)?;
    let who = user_actor(&mut tx, actor.user_id).await.map_err(ApiError::internal)?;
    noct_audit::record(
        &mut tx,
        AuditEntry {
            action: "import.started",
            actor: who,
            target: Some(("blog", blog.id)),
            blog_id: Some(blog.id),
            meta: &ctx.meta,
            payload: json!({"import_id": id, "format": up.format.as_str(), "items": parsed.entries.len()}),
        },
    )
    .await
    .map_err(ApiError::internal)?;
    if let Err(e) = tx.commit().await {
        let _ = st.services.storage.delete(&st.config.storage.bucket_audit, &key).await;
        return Err(e.into());
    }
    Ok(render(row))
}

pub async fn list_imports(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    let rows: Vec<JobRow> = sqlx::query_as(&format!("{SELECT} WHERE blog_id = $1 ORDER BY created_at DESC LIMIT 20"))
        .bind(blog.id)
        .fetch_all(&ctx.state.db)
        .await?;
    Ok(rows.into_iter().map(render).collect())
}

pub async fn get_import(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    let id = parse_uuid(ctx.path.get("import_id").map(String::as_str).unwrap_or_default())?;
    let row: Option<JobRow> = sqlx::query_as(&format!("{SELECT} WHERE id = $1 AND blog_id = $2"))
        .bind(id)
        .bind(blog.id)
        .fetch_optional(&ctx.state.db)
        .await?;
    row.map(render).ok_or_else(|| ApiError::not_found(noct_core::tr!("import.not_found")))
}
