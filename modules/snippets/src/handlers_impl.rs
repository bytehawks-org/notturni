//! API of the module: snippets of a Space (owner; members read), of the platform
//! (administrators), and the preview of a text.

use crate::{
    MAX_PLATFORM_SNIPPETS, MAX_SPACE_SNIPPETS, SnippetCreate, SnippetPreview, SnippetUpdate,
    engine::{Doc, check_templates},
    expand::{COLUMNS, SnippetRow, expand, invalidate},
    model::{ParamDef, Scope, SnippetDef, base, is_base, parse_params},
};
use noct_audit::{Entry as AuditEntry, user_actor};
use noct_core::{Actor, ApiError, BlogRef, RouteCtx, load_blog, map_db_error, membership_role, parse_uuid};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

fn actor(ctx: &RouteCtx) -> Result<Actor, ApiError> {
    ctx.actor.clone().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("snippets.not_authenticated")))
}

fn scope(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope `blog` assente"))
}

fn owned_space<'a>(ctx: &'a RouteCtx, actor: &Actor) -> Result<&'a BlogRef, ApiError> {
    let blog = scope(ctx)?;
    if blog.owner_id != actor.user_id {
        return Err(ApiError::forbidden(noct_core::tr!("snippets.owner_only")));
    }
    Ok(blog)
}

async fn require_member(ctx: &RouteCtx, actor: &Actor, blog: &BlogRef) -> Result<(), ApiError> {
    if blog.owner_id == actor.user_id || membership_role(&ctx.state, actor.user_id, blog.id).await?.is_some() {
        return Ok(());
    }
    Err(ApiError::forbidden(noct_core::tr!("snippets.members_only")))
}

fn snippet_id(ctx: &RouteCtx) -> Result<Uuid, ApiError> {
    parse_uuid(ctx.path.get("snippet_id").map(String::as_str).unwrap_or_default())
}

fn not_found() -> ApiError {
    ApiError::not_found(noct_core::tr!("snippets.not_found"))
}

async fn audit(
    tx: &mut PgConnection,
    ctx: &RouteCtx,
    actor: &Actor,
    blog: Option<&BlogRef>,
    action: &str,
    payload: Value,
) -> Result<(), ApiError> {
    let who = user_actor(&mut *tx, actor.user_id).await.map_err(ApiError::internal)?;
    noct_audit::record(
        tx,
        AuditEntry {
            action,
            actor: who,
            target: blog.map(|b| ("blog", b.id)),
            blog_id: blog.map(|b| b.id),
            meta: &ctx.meta,
            payload,
        },
    )
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

/// Validated fields of a definition.
struct Checked {
    description: String,
    params: Vec<ParamDef>,
    template_html: String,
    template_text: String,
}

fn check(
    description: Option<&str>,
    params: Option<&Value>,
    template_html: &str,
    template_text: Option<&str>,
) -> Result<Checked, ApiError> {
    let params =
        parse_params(params).ok_or_else(|| ApiError::bad_request(noct_core::tr!("snippets.params_invalid")))?;
    let template_html = template_html.trim().to_string();
    let template_text = template_text.unwrap_or_default().trim().to_string();
    if template_html.is_empty() {
        return Err(ApiError::bad_request(noct_core::tr!("snippets.template_invalid")));
    }
    check_templates(&template_html, &template_text)
        .map_err(|e| ApiError::bad_request(noct_core::tr!("snippets.template_syntax", error = e)))?;
    Ok(Checked {
        description: description.unwrap_or_default().trim().to_string(),
        params,
        template_html,
        template_text,
    })
}

fn check_name(name: &str) -> Result<(), ApiError> {
    if is_base(name) {
        return Err(ApiError::conflict(noct_core::tr!("snippets.name_reserved")));
    }
    Ok(())
}

/// Table and owner filter of a scope: `(table, blog)`.
fn table(scope: &Scope) -> &'static str {
    match scope {
        Scope::Space => "space_snippets",
        _ => "platform_snippets",
    }
}

async fn list_saved(conn: &mut PgConnection, scope: Scope, blog: Option<Uuid>) -> Result<Vec<SnippetDef>, ApiError> {
    let rows: Vec<SnippetRow> = match blog {
        Some(blog) => {
            sqlx::query_as(&format!("SELECT {COLUMNS} FROM space_snippets WHERE blog_id = $1 ORDER BY name"))
                .bind(blog)
                .fetch_all(conn)
                .await?
        }
        None => {
            sqlx::query_as(&format!("SELECT {COLUMNS} FROM platform_snippets ORDER BY name")).fetch_all(conn).await?
        }
    };
    Ok(rows.into_iter().map(|r| r.into_def(scope.clone())).collect())
}

fn defs(list: &[SnippetDef]) -> Value {
    Value::Array(list.iter().map(SnippetDef::render).collect())
}

async fn create(ctx: &RouteCtx, actor: &Actor, blog: Option<&BlogRef>, body: SnippetCreate) -> Result<Value, ApiError> {
    check_name(&body.name)?;
    let c =
        check(body.description.as_deref(), body.params.as_ref(), &body.template_html, body.template_text.as_deref())?;
    let mut tx = ctx.state.db.begin().await?;
    let (count, max): (i64, i64) = match blog {
        Some(b) => {
            // serializes the creations of one Space (limit)
            sqlx::query("SELECT id FROM blogs WHERE id = $1 FOR UPDATE").bind(b.id).execute(&mut *tx).await?;
            let n = sqlx::query_scalar("SELECT count(*) FROM space_snippets WHERE blog_id = $1")
                .bind(b.id)
                .fetch_one(&mut *tx)
                .await?;
            (n, MAX_SPACE_SNIPPETS)
        }
        None => {
            sqlx::query("LOCK TABLE platform_snippets IN SHARE ROW EXCLUSIVE MODE").execute(&mut *tx).await?;
            let n = sqlx::query_scalar("SELECT count(*) FROM platform_snippets").fetch_one(&mut *tx).await?;
            (n, MAX_PLATFORM_SNIPPETS)
        }
    };
    if count >= max {
        return Err(ApiError::bad_request(noct_core::tr!("snippets.too_many", max = max)));
    }
    let taken = noct_core::tr!("snippets.name_taken");
    let params = sqlx::types::Json(&c.params);
    let row: SnippetRow = match blog {
        Some(b) => sqlx::query_as(&format!(
            "INSERT INTO space_snippets (blog_id, name, description, params, template_html, template_text, updated_by_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {COLUMNS}"
        ))
        .bind(b.id)
        .bind(&body.name)
        .bind(&c.description)
        .bind(params)
        .bind(&c.template_html)
        .bind(&c.template_text)
        .bind(actor.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| map_db_error(e, &[("uq_space_snippet_name", 409, taken.as_str())]))?,
        None => sqlx::query_as(&format!(
            "INSERT INTO platform_snippets (name, description, params, template_html, template_text, updated_by_id)
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING {COLUMNS}"
        ))
        .bind(&body.name)
        .bind(&c.description)
        .bind(params)
        .bind(&c.template_html)
        .bind(&c.template_text)
        .bind(actor.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| map_db_error(e, &[("uq_platform_snippet_name", 409, taken.as_str())]))?,
    };
    audit(&mut tx, ctx, actor, blog, "snippet.created", json!({"snippet_id": row.id, "name": row.name})).await?;
    tx.commit().await?;
    invalidate();
    Ok(row.into_def(if blog.is_some() { Scope::Space } else { Scope::Platform }).render())
}

async fn load(conn: &mut PgConnection, scope: &Scope, blog: Option<Uuid>, id: Uuid) -> Result<SnippetRow, ApiError> {
    let sql = match scope {
        Scope::Space => format!("SELECT {COLUMNS} FROM space_snippets WHERE id = $1 AND blog_id = $2 FOR UPDATE"),
        _ => format!("SELECT {COLUMNS} FROM platform_snippets WHERE id = $1 AND $2::uuid IS NULL FOR UPDATE"),
    };
    sqlx::query_as(&sql).bind(id).bind(blog).fetch_optional(conn).await?.ok_or_else(not_found)
}

async fn update(ctx: &RouteCtx, actor: &Actor, blog: Option<&BlogRef>, body: SnippetUpdate) -> Result<Value, ApiError> {
    let id = snippet_id(ctx)?;
    let scope = if blog.is_some() { Scope::Space } else { Scope::Platform };
    let mut tx = ctx.state.db.begin().await?;
    let current = load(&mut tx, &scope, blog.map(|b| b.id), id).await?;
    let params_json = match &body.params {
        Some(p) => Some(p.clone()),
        None => Some(serde_json::to_value(&current.params.0).map_err(ApiError::internal)?),
    };
    let c = check(
        Some(body.description.as_deref().unwrap_or(&current.description)),
        params_json.as_ref(),
        body.template_html.as_deref().unwrap_or(&current.template_html),
        Some(body.template_text.as_deref().unwrap_or(&current.template_text)),
    )?;
    let row: SnippetRow = sqlx::query_as(&format!(
        "UPDATE {} SET description = $2, params = $3, template_html = $4, template_text = $5, updated_by_id = $6,
             updated_at = now()
         WHERE id = $1 RETURNING {COLUMNS}",
        table(&scope)
    ))
    .bind(id)
    .bind(&c.description)
    .bind(sqlx::types::Json(&c.params))
    .bind(&c.template_html)
    .bind(&c.template_text)
    .bind(actor.user_id)
    .fetch_one(&mut *tx)
    .await?;
    audit(&mut tx, ctx, actor, blog, "snippet.updated", json!({"snippet_id": row.id, "name": row.name})).await?;
    tx.commit().await?;
    invalidate();
    Ok(row.into_def(scope).render())
}

async fn delete(ctx: &RouteCtx, actor: &Actor, blog: Option<&BlogRef>) -> Result<(), ApiError> {
    let id = snippet_id(ctx)?;
    let scope = if blog.is_some() { Scope::Space } else { Scope::Platform };
    let mut tx = ctx.state.db.begin().await?;
    let current = load(&mut tx, &scope, blog.map(|b| b.id), id).await?;
    sqlx::query(&format!("DELETE FROM {} WHERE id = $1", table(&scope))).bind(id).execute(&mut *tx).await?;
    audit(&mut tx, ctx, actor, blog, "snippet.deleted", json!({"snippet_id": id, "name": current.name})).await?;
    tx.commit().await?;
    invalidate();
    Ok(())
}

/// Draft definition of a preview: `{name, description?, params?, template_html, template_text?}`.
fn draft(raw: Option<&Value>, scope: Scope) -> Result<Option<SnippetDef>, ApiError> {
    let Some(raw) = raw.filter(|v| !v.is_null()) else { return Ok(None) };
    let invalid = || ApiError::bad_request(noct_core::tr!("snippets.draft_invalid"));
    let obj = raw.as_object().ok_or_else(invalid)?;
    let name = obj.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
    if noct_core::markdown::snippet::parse_body(&name).0 != name || name.is_empty() {
        return Err(invalid());
    }
    check_name(&name)?;
    let html = obj.get("template_html").and_then(Value::as_str).unwrap_or_default();
    if html.len() > 16_384 || obj.get("template_text").and_then(Value::as_str).is_some_and(|t| t.len() > 16_384) {
        return Err(invalid());
    }
    let c = check(None, obj.get("params"), html, obj.get("template_text").and_then(Value::as_str))?;
    Ok(Some(SnippetDef {
        id: None,
        scope,
        name,
        description: String::new(),
        params: c.params,
        template_html: c.template_html,
        template_text: c.template_text,
        created_at: None,
        updated_at: None,
    }))
}

async fn preview(ctx: &RouteCtx, blog: Option<Uuid>, scope: Scope, body: &SnippetPreview) -> Result<Value, ApiError> {
    let draft = draft(body.draft.as_ref(), scope)?;
    let results = expand(&ctx.state, &Doc { blog_id: blog, post_id: None }, &body.content, draft.as_ref()).await?;
    Ok(json!({"snippets": results.iter().map(|r| r.to_json()).collect::<Vec<_>>()}))
}

// ---- Space ---------------------------------------------------------------------------

pub async fn list_space_snippets(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = scope(&ctx)?;
    require_member(&ctx, &actor, blog).await?;
    let mut conn = ctx.state.db.acquire().await?;
    let space = list_saved(&mut conn, Scope::Space, Some(blog.id)).await?;
    let platform = list_saved(&mut conn, Scope::Platform, None).await?;
    Ok(json!({"base": defs(&base()), "platform": defs(&platform), "space": defs(&space)}))
}

pub async fn create_space_snippet(ctx: RouteCtx, body: SnippetCreate) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    create(&ctx, &actor, Some(blog), body).await
}

pub async fn update_space_snippet(ctx: RouteCtx, body: SnippetUpdate) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    update(&ctx, &actor, Some(blog), body).await
}

pub async fn delete_space_snippet(ctx: RouteCtx) -> Result<(), ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    delete(&ctx, &actor, Some(blog)).await
}

pub async fn preview_space_snippets(ctx: RouteCtx, body: SnippetPreview) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = scope(&ctx)?;
    require_member(&ctx, &actor, blog).await?;
    preview(&ctx, Some(blog.id), Scope::Space, &body).await
}

// ---- platform ------------------------------------------------------------------------

pub async fn list_platform_snippets(ctx: RouteCtx) -> Result<Value, ApiError> {
    let mut conn = ctx.state.db.acquire().await?;
    let platform = list_saved(&mut conn, Scope::Platform, None).await?;
    Ok(json!({"base": defs(&base()), "platform": defs(&platform), "space": null}))
}

pub async fn create_platform_snippet(ctx: RouteCtx, body: SnippetCreate) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    create(&ctx, &actor, None, body).await
}

pub async fn update_platform_snippet(ctx: RouteCtx, body: SnippetUpdate) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    update(&ctx, &actor, None, body).await
}

pub async fn delete_platform_snippet(ctx: RouteCtx) -> Result<(), ApiError> {
    let actor = actor(&ctx)?;
    delete(&ctx, &actor, None).await
}

pub async fn preview_platform_snippets(ctx: RouteCtx, body: SnippetPreview) -> Result<Value, ApiError> {
    let blog = match body.space.as_deref().filter(|s| !s.is_empty()) {
        Some(slug) => Some(load_blog(&ctx.state, slug).await?.ok_or_else(not_found)?.id),
        None => None,
    };
    preview(&ctx, blog, Scope::Platform, &body).await
}
