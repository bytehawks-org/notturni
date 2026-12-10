//! API of the module: start, status and download of the exports of a Space. Owner only.

use crate::{
    ExportIn, SUBJECT_RUN,
    model::{Format, Options},
};
use axum::{
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use noct_audit::{Entry as AuditEntry, user_actor};
use noct_core::{
    Actor, ApiError, BlogRef, RouteCtx, Timestamp,
    bus::{Kind, outbox},
    parse_uuid,
};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

fn actor(ctx: &RouteCtx) -> Result<Actor, ApiError> {
    ctx.actor.clone().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("export.not_authenticated")))
}

/// The Space of the scope, if the caller is its owner.
fn owned_space<'a>(ctx: &'a RouteCtx, actor: &Actor) -> Result<&'a BlogRef, ApiError> {
    let blog = ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope `blog` assente"))?;
    if blog.owner_id != actor.user_id {
        return Err(ApiError::forbidden(noct_core::tr!("export.owner_only")));
    }
    Ok(blog)
}

const SELECT: &str =
    "SELECT id, format, status, options, items_count, media_count, media_skipped, file_size, file_key, error,
        created_at, started_at, finished_at, expires_at FROM export_jobs";

#[derive(FromRow)]
struct JobRow {
    id: Uuid,
    format: String,
    status: String,
    options: Value,
    items_count: i32,
    media_count: i32,
    media_skipped: i32,
    file_size: i64,
    file_key: Option<String>,
    error: Option<String>,
    created_at: Timestamp,
    started_at: Option<Timestamp>,
    finished_at: Option<Timestamp>,
    expires_at: Option<Timestamp>,
}

impl JobRow {
    fn downloadable(&self) -> bool {
        self.status == "done" && self.file_key.is_some() && self.expires_at.is_some_and(|t| t > Timestamp::now())
    }
}

fn render(r: &JobRow) -> Value {
    json!({
        "id": r.id, "format": r.format, "status": r.status, "options": r.options, "items_count": r.items_count,
        "media_count": r.media_count, "media_skipped": r.media_skipped, "file_size": r.file_size,
        "downloadable": r.downloadable(), "error": r.error, "created_at": r.created_at, "started_at": r.started_at,
        "finished_at": r.finished_at, "expires_at": r.expires_at,
    })
}

pub async fn create_export(ctx: RouteCtx, body: ExportIn) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    let format =
        Format::parse(&body.format).ok_or_else(|| ApiError::bad_request(noct_core::tr!("export.format_invalid")))?;
    let markdown = match body.content_format.as_deref().map(str::trim) {
        None | Some("") | Some("markdown") => true,
        Some("html") => false,
        Some(_) => return Err(ApiError::bad_request(noct_core::tr!("export.content_format_invalid"))),
    };
    let options = Options {
        // only the generic formats carry Markdown
        markdown: markdown && format.is_generic(),
        include_drafts: body.include_drafts.unwrap_or(true),
        include_media: body.include_media.unwrap_or(true),
    };
    let st = &ctx.state;
    let mut tx = st.db.begin().await?;
    // one active export per Space (the lock on the Space row serializes two starts)
    sqlx::query("SELECT id FROM blogs WHERE id = $1 FOR UPDATE").bind(blog.id).execute(&mut *tx).await?;
    let running: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM export_jobs WHERE blog_id = $1 AND status IN ('queued', 'running'))",
    )
    .bind(blog.id)
    .fetch_one(&mut *tx)
    .await?;
    if running {
        return Err(ApiError::conflict(noct_core::tr!("export.already_running")).with_code("export_running"));
    }
    let row: JobRow = sqlx::query_as(&format!(
        "INSERT INTO export_jobs (blog_id, user_id, format, options) VALUES ($1, $2, $3, $4)
         RETURNING {}",
        SELECT.trim_start_matches("SELECT ").trim_end_matches(" FROM export_jobs")
    ))
    .bind(blog.id)
    .bind(actor.user_id)
    .bind(format.as_str())
    .bind(options.to_json())
    .fetch_one(&mut *tx)
    .await?;
    outbox::enqueue(&mut tx, Kind::Job, SUBJECT_RUN, &json!({"job_id": row.id})).await.map_err(ApiError::internal)?;
    let who = user_actor(&mut tx, actor.user_id).await.map_err(ApiError::internal)?;
    noct_audit::record(
        &mut tx,
        AuditEntry {
            action: "export.started",
            actor: who,
            target: Some(("blog", blog.id)),
            blog_id: Some(blog.id),
            meta: &ctx.meta,
            payload: json!({"export_id": row.id, "format": format.as_str(), "options": options.to_json()}),
        },
    )
    .await
    .map_err(ApiError::internal)?;
    tx.commit().await?;
    Ok(render(&row))
}

pub async fn list_exports(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    let rows: Vec<JobRow> = sqlx::query_as(&format!("{SELECT} WHERE blog_id = $1 ORDER BY created_at DESC LIMIT 20"))
        .bind(blog.id)
        .fetch_all(&ctx.state.db)
        .await?;
    Ok(rows.iter().map(render).collect())
}

async fn one(ctx: &RouteCtx) -> Result<(JobRow, String), ApiError> {
    let actor = actor(ctx)?;
    let blog = owned_space(ctx, &actor)?;
    let id = parse_uuid(ctx.path.get("export_id").map(String::as_str).unwrap_or_default())?;
    let row: Option<JobRow> = sqlx::query_as(&format!("{SELECT} WHERE id = $1 AND blog_id = $2"))
        .bind(id)
        .bind(blog.id)
        .fetch_optional(&ctx.state.db)
        .await?;
    let row = row.ok_or_else(|| ApiError::not_found(noct_core::tr!("export.not_found")))?;
    Ok((row, blog.slug.clone()))
}

pub async fn get_export(ctx: RouteCtx) -> Result<Value, ApiError> {
    Ok(render(&one(&ctx).await?.0))
}

/// The archive, streamed from the private bucket as an attachment.
pub async fn download_export(ctx: RouteCtx) -> Result<Response, ApiError> {
    let (row, slug) = one(&ctx).await?;
    let not_ready = || ApiError::conflict(noct_core::tr!("export.not_ready")).with_code("export_not_ready");
    if !row.downloadable() {
        return Err(not_ready());
    }
    let key = row.file_key.as_deref().unwrap_or_default();
    let st = &ctx.state;
    let object = st
        .services
        .storage
        .get(&st.config.storage.bucket_audit, key)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(not_ready)?;
    let date = row.finished_at.unwrap_or(row.created_at).format_compact();
    let name = format!("{slug}-{}-{}.zip", row.format, &date[..8]);
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{name}\"")).map_err(ApiError::internal)?;
    let mut res = (StatusCode::OK, object.data).into_response();
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
    res.headers_mut().insert(header::CONTENT_DISPOSITION, disposition);
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    Ok(res)
}
