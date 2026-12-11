//! API of the module: read (public), save and reset of a Space layout (owner) and of a platform
//! layout (administrators).

use crate::{
    LayoutSave,
    model::{Owner, PAGES, text_of, validate},
};
use noct_audit::{Entry as AuditEntry, user_actor};
use noct_core::{Actor, ApiError, BlogRef, RouteCtx, Timestamp, revalidate};
use serde_json::{Value, json};
use sqlx::PgConnection;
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

/// The `{page}` of the path, among [`PAGES`] (404 otherwise).
fn page(ctx: &RouteCtx) -> Result<&'static str, ApiError> {
    let p = ctx.path.get("page").map(String::as_str).unwrap_or_default();
    PAGES.iter().copied().find(|x| *x == p).ok_or_else(|| ApiError::not_found(noct_core::tr!("layouts.page_unknown")))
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
    let mut snippets = Value::Array(vec![]);
    if let Some((layout, _)) = &row
        && ctx.state.module_enabled("snippets")
    {
        let text = text_of(layout);
        if !text.is_empty() {
            let doc = noct_snippets::engine::Doc { blog_id: blog, post_id: None };
            let list = noct_snippets::expand::expand(&ctx.state, &doc, &text, None).await?;
            snippets = Value::Array(list.iter().map(|r| r.to_json()).collect());
        }
    }
    let (layout, updated_at) = match row {
        Some((l, t)) => (l, Some(t)),
        None => (Value::Null, None),
    };
    Ok(json!({"page": page, "layout": layout, "snippets": snippets, "updated_at": updated_at}))
}

/// Invalidates the frontend cache of the page: the Space pages, or the platform home (tag `feed`).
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
    let owner = if blog.is_some() { Owner::Space } else { Owner::Platform };
    let layout = validate(owner, &body.layout)
        .map_err(|e| ApiError::bad_request(noct_core::tr!("layouts.invalid", error = e)))?;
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
    let page = page(&ctx)?;
    let blog = scope(&ctx)?.id;
    let row = load(&ctx, Some(blog), page).await?;
    out(&ctx, Some(blog), page, row).await
}

pub async fn save_space_layout(ctx: RouteCtx, body: LayoutSave) -> Result<Value, ApiError> {
    let page = page(&ctx)?;
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    save(&ctx, &actor, Some(blog), page, &body).await
}

pub async fn reset_space_layout(ctx: RouteCtx) -> Result<(), ApiError> {
    let page = page(&ctx)?;
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    reset(&ctx, &actor, Some(blog), page).await
}

pub async fn get_platform_layout(ctx: RouteCtx) -> Result<Value, ApiError> {
    let page = page(&ctx)?;
    let row = load(&ctx, None, page).await?;
    out(&ctx, None, page, row).await
}

pub async fn save_platform_layout(ctx: RouteCtx, body: LayoutSave) -> Result<Value, ApiError> {
    let page = page(&ctx)?;
    let actor = actor(&ctx)?;
    save(&ctx, &actor, None, page, &body).await
}

pub async fn reset_platform_layout(ctx: RouteCtx) -> Result<(), ApiError> {
    let page = page(&ctx)?;
    let actor = actor(&ctx)?;
    reset(&ctx, &actor, None, page).await
}
