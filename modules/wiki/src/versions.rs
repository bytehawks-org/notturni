//! Versions of the documentation: a read-only snapshot (`doc_versions`, `doc_version_pages`) of the
//! published wiki pages of a wiki/docs Space. The current version is the posts themselves; the older
//! ones stay readable next to it at `/{space}/v/{version}`. A writer can still fix a typo in a page of
//! a version, but the version does not follow the posts any more.

use crate::{DocVersionCreate, DocVersionPageUpdate, DocVersionUpdate, tree};
use noct_audit::{Entry, user_actor};
use noct_core::{ApiError, AppState, BlogRef, RouteCtx, Timestamp, parse_uuid, revalidate};
use noct_posts::{UNPROTECTED_SQL, VISIBLE_SQL};
use serde_json::{Value, json};
use std::collections::HashMap;
use uuid::Uuid;

/// Versions per Space.
pub const MAX_VERSIONS: i64 = 20;

/// `v1`, `2.0`, `2024-lts`: 1-40 characters a-z 0-9 . _ -, starting with a letter or a digit.
pub fn valid_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}

fn blog(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope `blog` assente"))
}

fn label_of(raw: &str) -> Result<String, ApiError> {
    let label = raw.trim();
    if label.is_empty() || label.chars().count() > 80 {
        return Err(ApiError::bad_request(noct_core::tr!("wiki.version_label_invalid")));
    }
    Ok(label.to_string())
}

#[derive(sqlx::FromRow)]
struct VersionRow {
    id: Uuid,
    slug: String,
    label: String,
    pages: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl VersionRow {
    fn json(&self) -> Value {
        json!({"slug": self.slug, "label": self.label, "pages": self.pages, "created_at": self.created_at, "updated_at": self.updated_at})
    }
}

const VERSION_SQL: &str = "SELECT v.id, v.slug, v.label, v.created_at, v.updated_at,
        (SELECT count(*) FROM doc_version_pages p WHERE p.version_id = v.id) AS pages
     FROM doc_versions v";

async fn version(st: &AppState, blog: Uuid, slug: &str) -> Result<VersionRow, ApiError> {
    sqlx::query_as(&format!("{VERSION_SQL} WHERE v.blog_id = $1 AND v.slug = $2"))
        .bind(blog)
        .bind(slug)
        .fetch_optional(&st.db)
        .await?
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("wiki.version_not_found")))
}

fn version_param(ctx: &RouteCtx) -> &str {
    ctx.path.get("version").map(String::as_str).unwrap_or_default()
}

fn locale_param(ctx: &RouteCtx) -> Option<&str> {
    ctx.query.get("locale").map(String::as_str).filter(|l| !l.is_empty())
}

async fn audit(ctx: &RouteCtx, blog: &BlogRef, action: &'static str, payload: Value) -> Result<(), ApiError> {
    let Some(actor) = &ctx.actor else { return Ok(()) };
    let mut tx = ctx.state.db.begin().await?;
    let who = user_actor(&mut tx, actor.user_id).await.map_err(ApiError::internal)?;
    noct_audit::record(
        &mut tx,
        Entry { action, actor: who, target: Some(("blog", blog.id)), blog_id: Some(blog.id), meta: &ctx.meta, payload },
    )
    .await
    .map_err(ApiError::internal)?;
    tx.commit().await?;
    Ok(())
}

pub async fn list_versions(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let b = blog(&ctx)?;
    let rows: Vec<VersionRow> =
        sqlx::query_as(&format!("{VERSION_SQL} WHERE v.blog_id = $1 ORDER BY v.created_at DESC, v.slug"))
            .bind(b.id)
            .fetch_all(&ctx.state.db)
            .await?;
    Ok(rows.iter().map(VersionRow::json).collect())
}

pub async fn create_version(ctx: RouteCtx, body: DocVersionCreate) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let actor = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("wiki.not_authenticated")))?;
    let slug = body.slug.trim().to_lowercase();
    if !valid_slug(&slug) {
        return Err(ApiError::bad_request(noct_core::tr!("wiki.version_slug_invalid")));
    }
    let label = label_of(&body.label)?;
    let mut tx = st.db.begin().await?;
    let kind: String = sqlx::query_scalar("SELECT kind::text FROM blogs WHERE id = $1 FOR UPDATE")
        .bind(b.id)
        .fetch_one(&mut *tx)
        .await?;
    if kind == "blog" {
        return Err(ApiError::bad_request(noct_core::tr!("wiki.versions_docs_only")));
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM doc_versions WHERE blog_id = $1")
        .bind(b.id)
        .fetch_one(&mut *tx)
        .await?;
    if count >= MAX_VERSIONS {
        return Err(ApiError::conflict(noct_core::tr!("wiki.versions_limit", max = MAX_VERSIONS)));
    }
    let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM doc_versions WHERE blog_id = $1 AND slug = $2)")
        .bind(b.id)
        .bind(&slug)
        .fetch_one(&mut *tx)
        .await?;
    if taken {
        return Err(ApiError::conflict(noct_core::tr!("wiki.version_exists")).with_code("version_exists"));
    }
    let version_id: Uuid = sqlx::query_scalar(
        "INSERT INTO doc_versions (blog_id, slug, label, created_by) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(b.id)
    .bind(&slug)
    .bind(&label)
    .bind(actor.user_id)
    .fetch_one(&mut *tx)
    .await?;
    // the place in the tree is computed on all the pages, like the current index; only the pages that
    // readers can see today go into the snapshot
    let pages = tree::pages(&mut tx, b.id).await?;
    let places = tree::group_places(&pages);
    let visible: Vec<(Uuid, Uuid, String, String, String, String)> = sqlx::query_as(&format!(
        "SELECT p.id, p.translation_group_id, p.slug, p.locale, p.title, p.content FROM posts p
         WHERE p.blog_id = $1 AND p.content_kind = 'wiki' AND ({VISIBLE_SQL}) AND {UNPROTECTED_SQL}
         ORDER BY p.created_at, p.id"
    ))
    .bind(b.id)
    .fetch_all(&mut *tx)
    .await?;
    for (post, group, page_slug, locale, title, content) in &visible {
        let (parent, position) = places.get(group).copied().unwrap_or((None, None));
        sqlx::query(
            "INSERT INTO doc_version_pages (version_id, post_id, group_id, slug, locale, title, content, parent_group_id, position)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(version_id)
        .bind(post)
        .bind(group)
        .bind(page_slug)
        .bind(locale)
        .bind(title)
        .bind(content)
        .bind(parent)
        .bind(position.unwrap_or(0))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    audit(&ctx, b, "wiki.version_created", json!({"blog_slug": b.slug, "version": slug, "pages": visible.len()}))
        .await?;
    st.services.revalidate.spawn(vec![revalidate::blog(&b.slug)]);
    Ok(version(st, b.id, &slug).await?.json())
}

pub async fn update_version(ctx: RouteCtx, body: DocVersionUpdate) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let v = version(st, b.id, version_param(&ctx)).await?;
    let label = label_of(&body.label)?;
    sqlx::query("UPDATE doc_versions SET label = $2, updated_at = now() WHERE id = $1")
        .bind(v.id)
        .bind(&label)
        .execute(&st.db)
        .await?;
    st.services.revalidate.spawn(vec![revalidate::blog(&b.slug)]);
    Ok(version(st, b.id, &v.slug).await?.json())
}

pub async fn delete_version(ctx: RouteCtx) -> Result<(), ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let v = version(st, b.id, version_param(&ctx)).await?;
    sqlx::query("DELETE FROM doc_versions WHERE id = $1").bind(v.id).execute(&st.db).await?;
    audit(&ctx, b, "wiki.version_deleted", json!({"blog_slug": b.slug, "version": v.slug})).await?;
    st.services.revalidate.spawn(vec![revalidate::blog(&b.slug)]);
    Ok(())
}

#[derive(sqlx::FromRow)]
struct PageRow {
    id: Uuid,
    group_id: Uuid,
    slug: String,
    locale: String,
    title: String,
    content: String,
    parent_group_id: Option<Uuid>,
    position: i32,
    updated_at: Timestamp,
}

async fn version_pages(st: &AppState, version: Uuid) -> Result<Vec<PageRow>, ApiError> {
    Ok(sqlx::query_as(
        "SELECT id, group_id, slug, locale, title, content, parent_group_id, position, updated_at
         FROM doc_version_pages WHERE version_id = $1 ORDER BY created_at, id",
    )
    .bind(version)
    .fetch_all(&st.db)
    .await?)
}

async fn default_locale(st: &AppState, blog: Uuid) -> Result<String, ApiError> {
    Ok(sqlx::query_scalar("SELECT default_locale FROM blogs WHERE id = $1").bind(blog).fetch_one(&st.db).await?)
}

pub async fn get_version_outline(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let v = version(st, b.id, version_param(&ctx)).await?;
    let rows = version_pages(st, v.id).await?;
    let places: HashMap<Uuid, (Option<Uuid>, Option<i32>)> =
        rows.iter().map(|r| (r.group_id, (r.parent_group_id, Some(r.position)))).collect();
    let shown: Vec<tree::NodeRow> = rows
        .into_iter()
        .map(|r| tree::NodeRow {
            id: r.id,
            group_id: r.group_id,
            slug: r.slug,
            title: r.title,
            locale: r.locale,
            status: "published".into(),
            visible: true,
        })
        .collect();
    Ok(tree::nodes(&shown, &places, locale_param(&ctx), &default_locale(st, b.id).await?))
}

fn page_json(v: &VersionRow, page: &PageRow, all: &[PageRow]) -> Value {
    let mut translations: Vec<&PageRow> = all.iter().filter(|r| r.group_id == page.group_id).collect();
    translations.sort_by(|a, b| a.locale.cmp(&b.locale));
    let translations: Vec<Value> = translations
        .into_iter()
        .map(|t| json!({"id": t.id, "slug": t.slug, "title": t.title, "locale": t.locale}))
        .collect();
    json!({
        "id": page.id, "version": v.slug, "version_label": v.label, "slug": page.slug, "locale": page.locale,
        "title": page.title, "content": page.content, "translations": translations, "updated_at": page.updated_at,
    })
}

pub async fn get_version_page(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let v = version(st, b.id, version_param(&ctx)).await?;
    let slug = ctx.path.get("page").map(String::as_str).unwrap_or_default();
    let rows = version_pages(st, v.id).await?;
    let fallback = default_locale(st, b.id).await?;
    let candidates: Vec<&PageRow> = rows.iter().filter(|r| r.slug == slug).collect();
    let page = locale_param(&ctx)
        .and_then(|l| candidates.iter().find(|r| r.locale == l))
        .or_else(|| candidates.iter().find(|r| r.locale == fallback))
        .or_else(|| candidates.first())
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("wiki.version_page_not_found")))?;
    Ok(page_json(&v, page, &rows))
}

pub async fn update_version_page(ctx: RouteCtx, body: DocVersionPageUpdate) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let v = version(st, b.id, version_param(&ctx)).await?;
    let id = parse_uuid(ctx.path.get("page").map(String::as_str).unwrap_or_default())?;
    let title = match &body.title {
        Some(t) if t.trim().is_empty() => {
            return Err(ApiError::bad_request(noct_core::tr!("wiki.version_title_invalid")));
        }
        Some(t) => Some(t.trim().to_string()),
        None => None,
    };
    let done = sqlx::query(
        "UPDATE doc_version_pages SET title = COALESCE($3, title), content = COALESCE($4, content), updated_at = now()
         WHERE id = $1 AND version_id = $2",
    )
    .bind(id)
    .bind(v.id)
    .bind(title)
    .bind(&body.content)
    .execute(&st.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::not_found(noct_core::tr!("wiki.version_page_not_found")));
    }
    audit(&ctx, b, "wiki.version_page_updated", json!({"blog_slug": b.slug, "version": v.slug, "page": id})).await?;
    st.services.revalidate.spawn(vec![revalidate::blog(&b.slug)]);
    let rows = version_pages(st, v.id).await?;
    let page = rows
        .iter()
        .find(|r| r.id == id)
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("wiki.version_page_not_found")))?;
    Ok(page_json(&v, page, &rows))
}

#[cfg(test)]
mod tests {
    use super::valid_slug;

    #[test]
    fn version_slugs() {
        for ok in ["v1", "2.0", "2024-lts", "v1_beta"] {
            assert!(valid_slug(ok), "{ok}");
        }
        for bad in ["", "V1", "-v1", ".v1", "v 1", "v/1", &"a".repeat(41)] {
            assert!(!valid_slug(bad), "{bad}");
        }
    }
}
