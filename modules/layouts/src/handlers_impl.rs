//! API of the module: read (public), save, reset and preview of a Space layout (owner) and of a
//! platform layout (administrators).

use crate::{
    LayoutSave, email,
    model::{Owner, text_of, validate},
};
use noct_audit::{Entry as AuditEntry, user_actor};
use noct_core::{Actor, ApiError, BlogRef, RouteCtx, Timestamp, revalidate};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::time::Duration;
use uuid::Uuid;

fn actor(ctx: &RouteCtx) -> Result<Actor, ApiError> {
    ctx.actor.clone().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("layouts.not_authenticated")))
}

fn scope(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope `blog` assente"))
}

fn owned_space<'a>(ctx: &'a RouteCtx, actor: &Actor) -> Result<&'a BlogRef, ApiError> {
    let blog = scope(ctx)?;
    if blog.owner_id != actor.user_id {
        return Err(ApiError::forbidden(noct_core::tr!("layouts.owner_only")));
    }
    Ok(blog)
}

/// The `{page}` of the path, among the pages of `owner` (404 otherwise).
fn page(ctx: &RouteCtx, owner: Owner) -> Result<&'static str, ApiError> {
    let p = ctx.path.get("page").map(String::as_str).unwrap_or_default();
    owner
        .pages()
        .iter()
        .copied()
        .find(|x| *x == p)
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("layouts.page_unknown")))
}

fn owner_of(blog: Option<&BlogRef>) -> Owner {
    if blog.is_some() { Owner::Space } else { Owner::Platform }
}

fn check(owner: Owner, page: &str, body: &LayoutSave) -> Result<Value, ApiError> {
    validate(owner, page, &body.layout).map_err(|e| ApiError::bad_request(noct_core::tr!("layouts.invalid", error = e)))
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

/// Response: the layout (or `null`) with the expansion of the `[[noct:...]]` tags of its text
/// blocks, when the `snippets` module is on.
async fn out(
    ctx: &RouteCtx,
    blog: Option<Uuid>,
    page: &str,
    row: Option<(Value, Timestamp)>,
) -> Result<Value, ApiError> {
    let snippets = match &row {
        Some((layout, _)) => snippets_of(ctx, blog, layout).await?,
        None => Value::Array(vec![]),
    };
    let (layout, updated_at) = match row {
        Some((l, t)) => (l, Some(t)),
        None => (Value::Null, None),
    };
    Ok(json!({"page": page, "layout": layout, "snippets": snippets, "updated_at": updated_at}))
}

/// Expansion of the `[[noct:...]]` tags of the text blocks (empty list with the module off).
async fn snippets_of(ctx: &RouteCtx, blog: Option<Uuid>, layout: &Value) -> Result<Value, ApiError> {
    if !ctx.state.module_enabled("snippets") {
        return Ok(Value::Array(vec![]));
    }
    let text = text_of(layout);
    if text.is_empty() {
        return Ok(Value::Array(vec![]));
    }
    let doc = noct_snippets::engine::Doc { blog_id: blog, post_id: None };
    let list = noct_snippets::expand::expand(&ctx.state, &doc, &text, None).await?;
    Ok(Value::Array(list.iter().map(|r| r.to_json()).collect()))
}

/// Invalidates the frontend cache of the page: the Space pages, or the platform pages (tag `feed`).
fn refresh(ctx: &RouteCtx, blog: Option<&BlogRef>) {
    let tag = blog.map_or_else(revalidate::feed, |b| revalidate::blog(&b.slug));
    ctx.state.services.revalidate.spawn(vec![tag]);
}

async fn load(ctx: &RouteCtx, blog: Option<Uuid>, page: &str) -> Result<Option<(Value, Timestamp)>, ApiError> {
    Ok(match blog {
        Some(b) => {
            sqlx::query_as("SELECT layout, updated_at FROM space_layouts WHERE blog_id = $1 AND page = $2")
                .bind(b)
                .bind(page)
                .fetch_optional(&ctx.state.db)
                .await?
        }
        None => {
            sqlx::query_as("SELECT layout, updated_at FROM platform_layouts WHERE page = $1")
                .bind(page)
                .fetch_optional(&ctx.state.db)
                .await?
        }
    })
}

async fn save(
    ctx: &RouteCtx,
    actor: &Actor,
    blog: Option<&BlogRef>,
    page: &str,
    body: &LayoutSave,
) -> Result<Value, ApiError> {
    let layout = check(owner_of(blog), page, body)?;
    let mut tx = ctx.state.db.begin().await?;
    let saved: (Value, Timestamp) = match blog {
        Some(b) => {
            sqlx::query_as(
                "INSERT INTO space_layouts (blog_id, page, layout, updated_by_id) VALUES ($1, $2, $3, $4)
                 ON CONFLICT (blog_id, page) DO UPDATE SET layout = EXCLUDED.layout,
                   updated_by_id = EXCLUDED.updated_by_id, updated_at = now()
                 RETURNING layout, updated_at",
            )
            .bind(b.id)
            .bind(page)
            .bind(&layout)
            .bind(actor.user_id)
            .fetch_one(&mut *tx)
            .await?
        }
        None => {
            sqlx::query_as(
                "INSERT INTO platform_layouts (page, layout, updated_by_id) VALUES ($1, $2, $3)
                 ON CONFLICT (page) DO UPDATE SET layout = EXCLUDED.layout,
                   updated_by_id = EXCLUDED.updated_by_id, updated_at = now()
                 RETURNING layout, updated_at",
            )
            .bind(page)
            .bind(&layout)
            .bind(actor.user_id)
            .fetch_one(&mut *tx)
            .await?
        }
    };
    let blocks = layout["main"].as_array().map_or(0, Vec::len) + layout["aside"].as_array().map_or(0, Vec::len);
    audit(&mut tx, ctx, actor, blog, "layout.updated", json!({"page": page, "blocks": blocks})).await?;
    tx.commit().await?;
    refresh(ctx, blog);
    out(ctx, blog.map(|b| b.id), page, Some(saved)).await
}

async fn reset(ctx: &RouteCtx, actor: &Actor, blog: Option<&BlogRef>, page: &str) -> Result<(), ApiError> {
    let mut tx = ctx.state.db.begin().await?;
    let gone = match blog {
        Some(b) => {
            sqlx::query("DELETE FROM space_layouts WHERE blog_id = $1 AND page = $2")
                .bind(b.id)
                .bind(page)
                .execute(&mut *tx)
                .await?
        }
        None => sqlx::query("DELETE FROM platform_layouts WHERE page = $1").bind(page).execute(&mut *tx).await?,
    };
    if gone.rows_affected() > 0 {
        audit(&mut tx, ctx, actor, blog, "layout.reset", json!({"page": page})).await?;
    }
    tx.commit().await?;
    refresh(ctx, blog);
    Ok(())
}

pub async fn get_space_layout(ctx: RouteCtx) -> Result<Value, ApiError> {
    let page = page(&ctx, Owner::Space)?;
    let blog = scope(&ctx)?.id;
    let row = load(&ctx, Some(blog), page).await?;
    out(&ctx, Some(blog), page, row).await
}

pub async fn save_space_layout(ctx: RouteCtx, body: LayoutSave) -> Result<Value, ApiError> {
    let page = page(&ctx, Owner::Space)?;
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    save(&ctx, &actor, Some(blog), page, &body).await
}

pub async fn reset_space_layout(ctx: RouteCtx) -> Result<(), ApiError> {
    let page = page(&ctx, Owner::Space)?;
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    reset(&ctx, &actor, Some(blog), page).await
}

pub async fn get_platform_layout(ctx: RouteCtx) -> Result<Value, ApiError> {
    let page = page(&ctx, Owner::Platform)?;
    let row = load(&ctx, None, page).await?;
    out(&ctx, None, page, row).await
}

pub async fn save_platform_layout(ctx: RouteCtx, body: LayoutSave) -> Result<Value, ApiError> {
    let page = page(&ctx, Owner::Platform)?;
    let actor = actor(&ctx)?;
    save(&ctx, &actor, None, page, &body).await
}

pub async fn reset_platform_layout(ctx: RouteCtx) -> Result<(), ApiError> {
    let page = page(&ctx, Owner::Platform)?;
    let actor = actor(&ctx)?;
    reset(&ctx, &actor, None, page).await
}

/// How long a draft stays readable for the preview.
pub const PREVIEW_TTL: Duration = Duration::from_secs(600);

fn preview_key(token: &str) -> String {
    format!("layouts:preview:{token}")
}

/// Stores the validated draft in the cache under a random token; for the newsletter it also
/// renders the email around a sample body.
async fn preview(ctx: &RouteCtx, blog: Option<&BlogRef>, page: &str, body: &LayoutSave) -> Result<Value, ApiError> {
    let layout = check(owner_of(blog), page, body)?;
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let draft =
        json!({"page": page, "blog": blog.map(|b| b.slug.clone()), "blog_id": blog.map(|b| b.id), "layout": layout});
    ctx.state.services.cache.set(&preview_key(&token), &draft.to_string(), Some(PREVIEW_TTL)).await.map_err(|e| {
        tracing::warn!(error = %e, "layouts: anteprima non salvata in cache");
        ApiError::new(503, noct_core::tr!("layouts.preview_unavailable"))
    })?;
    let (mut html, mut text) = (Value::Null, Value::Null);
    if page == "newsletter" {
        let space = blog.map(|b| email::Space { id: b.id, slug: &b.slug });
        let body = email::Body { html: email::SAMPLE_HTML, text: email::SAMPLE_TEXT };
        let (h, t) = email::render(&ctx.state, space, &layout, body).await?;
        (html, text) = (Value::String(h), Value::String(t));
    }
    Ok(json!({"token": token, "expires_in": PREVIEW_TTL.as_secs(), "html": html, "text": text}))
}

pub async fn preview_space_layout(ctx: RouteCtx, body: LayoutSave) -> Result<Value, ApiError> {
    let page = page(&ctx, Owner::Space)?;
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    preview(&ctx, Some(blog), page, &body).await
}

pub async fn preview_platform_layout(ctx: RouteCtx, body: LayoutSave) -> Result<Value, ApiError> {
    let page = page(&ctx, Owner::Platform)?;
    preview(&ctx, None, page, &body).await
}

/// The draft of a preview token, with its snippets expanded; 404 once expired. The token is the
/// capability: whoever has it reads what the editor is drafting, as on the published page.
pub async fn get_layout_preview(ctx: RouteCtx) -> Result<Value, ApiError> {
    let token = ctx.path.get("token").map(String::as_str).unwrap_or_default();
    let expired = || ApiError::not_found(noct_core::tr!("layouts.preview_expired"));
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(expired());
    }
    let raw = ctx.state.services.cache.get(&preview_key(token)).await.map_err(|e| {
        tracing::warn!(error = %e, "layouts: anteprima non letta dalla cache");
        ApiError::new(503, noct_core::tr!("layouts.preview_unavailable"))
    })?;
    let draft: Value = raw.and_then(|r| serde_json::from_str(&r).ok()).ok_or_else(expired)?;
    let blog = draft["blog_id"].as_str().and_then(|b| Uuid::parse_str(b).ok());
    let snippets = snippets_of(&ctx, blog, &draft["layout"]).await?;
    Ok(json!({"page": draft["page"], "blog": draft["blog"], "layout": draft["layout"], "snippets": snippets}))
}
