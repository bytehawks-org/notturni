//! Expansion of the tags of a document: name resolution, limits, cache.
//!
//! Resolution order of a name: base snippet (reserved names), snippet of the Space of the
//! document, snippet of the platform. A preview can pass a draft definition, used in place of
//! the saved one with the same name (never in place of a base snippet).
//!
//! Results are cached in memory for [`CACHE_TTL`] per (document, tag): a change to the data
//! (a new post) shows up within that time. Saving or deleting a snippet empties the cache of
//! this process; other replicas see the change within the same time.

use crate::{
    engine::{Doc, DocInfo, Rendered, render_all},
    model::{ParamDef, Scope, SnippetDef, base, is_base},
};
use noct_core::{
    ApiError, AppState,
    markdown::snippet::{SnippetTag, find_tags, replace_tags},
    permalink::Permalinks,
};
use serde_json::{Value, json};
use sqlx::FromRow;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use uuid::Uuid;

/// Distinct tags expanded in one document; the others fail with `too_many`.
pub const MAX_TAGS: usize = 20;
pub const CACHE_TTL: Duration = Duration::from_secs(60);
const CACHE_MAX: usize = 5_000;

static GENERATION: AtomicU64 = AtomicU64::new(0);
type Key = (u64, Option<Uuid>, Option<Uuid>, String);
static CACHE: LazyLock<Mutex<HashMap<Key, (Instant, Rendered)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Called after each change to a snippet definition.
pub fn invalidate() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut c) = CACHE.lock() {
        c.clear();
    }
}

fn cached(key: &Key) -> Option<Rendered> {
    let c = CACHE.lock().ok()?;
    c.get(key).filter(|(at, _)| at.elapsed() < CACHE_TTL).map(|(_, r)| r.clone())
}

fn store(key: Key, r: Rendered) {
    if let Ok(mut c) = CACHE.lock() {
        if c.len() >= CACHE_MAX {
            c.retain(|_, (at, _)| at.elapsed() < CACHE_TTL);
            if c.len() >= CACHE_MAX {
                c.clear();
            }
        }
        c.insert(key, (Instant::now(), r));
    }
}

#[derive(FromRow)]
pub(crate) struct SnippetRow {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub params: sqlx::types::Json<Vec<ParamDef>>,
    pub template_html: String,
    pub template_text: String,
    pub created_at: noct_core::Timestamp,
    pub updated_at: noct_core::Timestamp,
}

impl SnippetRow {
    pub fn into_def(self, scope: Scope) -> SnippetDef {
        SnippetDef {
            id: Some(self.id),
            scope,
            name: self.name,
            description: self.description,
            params: self.params.0,
            template_html: self.template_html,
            template_text: self.template_text,
            created_at: Some(self.created_at),
            updated_at: Some(self.updated_at),
        }
    }
}

pub(crate) const COLUMNS: &str = "id, name, description, params, template_html, template_text, created_at, updated_at";

/// Saved definitions with one of `names`: `(space, platform)`.
async fn load_named(
    st: &AppState,
    blog_id: Option<Uuid>,
    names: &[String],
) -> Result<(Vec<SnippetDef>, Vec<SnippetDef>), ApiError> {
    if names.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let space: Vec<SnippetRow> = match blog_id {
        Some(blog) => {
            sqlx::query_as(&format!("SELECT {COLUMNS} FROM space_snippets WHERE blog_id = $1 AND name = ANY($2)"))
                .bind(blog)
                .bind(names)
                .fetch_all(&st.db)
                .await?
        }
        None => Vec::new(),
    };
    let platform: Vec<SnippetRow> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM platform_snippets WHERE name = ANY($1)"))
            .bind(names)
            .fetch_all(&st.db)
            .await?;
    Ok((
        space.into_iter().map(|r| r.into_def(Scope::Space)).collect(),
        platform.into_iter().map(|r| r.into_def(Scope::Platform)).collect(),
    ))
}

async fn doc_info(st: &AppState, doc: &Doc) -> Result<DocInfo, ApiError> {
    let links = Permalinks::load(st).await?;
    let base_url = format!("https://{}", st.config.instance_fqdn);
    let space = match doc.blog_id {
        Some(blog) => {
            let row: Option<(String, String)> =
                sqlx::query_as("SELECT title, slug FROM blogs WHERE id = $1").bind(blog).fetch_optional(&st.db).await?;
            row.map(|(name, slug)| json!({"name": name, "slug": slug, "url": format!("{base_url}{}", links.space(&slug, ""))}))
                .unwrap_or(Value::Null)
        }
        None => Value::Null,
    };
    let post = match doc.post_id {
        Some(post) => {
            let row: Option<(String, String, String, String)> = sqlx::query_as(
                "SELECT p.title, p.slug, p.locale, b.slug FROM posts p JOIN blogs b ON b.id = p.blog_id WHERE p.id = $1",
            )
            .bind(post)
            .fetch_optional(&st.db)
            .await?;
            row.map(|(title, slug, lang, blog_slug)| {
                json!({"title": title, "slug": slug, "lang": lang, "url": format!("{base_url}{}", links.of(&blog_slug, &slug))})
            })
            .unwrap_or(Value::Null)
        }
        None => Value::Null,
    };
    Ok(DocInfo { space, post })
}

/// Expands the tags of `markdown`: one result per distinct tag, in order of appearance.
/// `draft` (preview only) replaces the saved snippet with the same name and is never cached.
pub async fn expand(
    st: &AppState,
    doc: &Doc,
    markdown: &str,
    draft: Option<&SnippetDef>,
) -> Result<Vec<Rendered>, ApiError> {
    let mut seen = HashSet::new();
    let tags: Vec<SnippetTag> = find_tags(markdown).into_iter().filter(|t| seen.insert(t.canonical.clone())).collect();
    if tags.is_empty() {
        return Ok(Vec::new());
    }
    let generation = GENERATION.load(Ordering::Relaxed);
    let mut out: Vec<Option<Rendered>> = vec![None; tags.len()];
    let mut todo: Vec<usize> = Vec::new();
    for (i, tag) in tags.iter().enumerate() {
        if i >= MAX_TAGS {
            out[i] = Some(Rendered::failed(tag, "too_many"));
        } else if tag.name.is_empty() {
            out[i] = Some(Rendered::failed(tag, "args_invalid"));
        } else if draft.is_some_and(|d| d.name == tag.name) {
            todo.push(i);
        } else if let Some(hit) = cached(&(generation, doc.blog_id, doc.post_id, tag.canonical.clone())) {
            out[i] = Some(hit);
        } else {
            todo.push(i);
        }
    }
    if !todo.is_empty() {
        let names: Vec<String> = todo
            .iter()
            .map(|&i| tags[i].name.clone())
            .filter(|n| !is_base(n))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let (space, platform) = load_named(st, doc.blog_id, &names).await?;
        let base = base();
        let mut jobs = Vec::new();
        let mut job_index = Vec::new();
        for &i in &todo {
            let tag = &tags[i];
            let def = base
                .iter()
                .find(|d| d.name == tag.name)
                .or_else(|| draft.filter(|d| d.name == tag.name))
                .or_else(|| space.iter().find(|d| d.name == tag.name))
                .or_else(|| platform.iter().find(|d| d.name == tag.name));
            match def {
                Some(def) => {
                    jobs.push((tag.clone(), def.clone()));
                    job_index.push(i);
                }
                None => out[i] = Some(Rendered::failed(tag, "unknown")),
            }
        }
        if !jobs.is_empty() {
            let info = doc_info(st, doc).await?;
            let rendered = render_all(st, doc, info, jobs).await;
            for (i, r) in job_index.into_iter().zip(rendered) {
                let from_draft = draft.is_some_and(|d| d.name == tags[i].name);
                if !from_draft && r.error.is_none() {
                    store((generation, doc.blog_id, doc.post_id, tags[i].canonical.clone()), r.clone());
                }
                out[i] = Some(r);
            }
        }
    }
    Ok(out.into_iter().flatten().collect())
}

/// HTML and plain text of a Markdown body with its snippets expanded (newsletters). The
/// Markdown is rendered and sanitized as usual; each tag then becomes the HTML of its snippet
/// (a tag alone in its paragraph takes the place of the paragraph). The plain text is the
/// Markdown itself (as in the newsletter text part) with each tag replaced by the text of its
/// snippet. A tag that fails disappears. The HTML carries inline styles for mail clients
/// (see [`crate::email`]).
pub async fn render_document(st: &AppState, doc: &Doc, markdown: &str) -> Result<(String, String), ApiError> {
    let results = expand(st, doc, markdown, None).await?;
    let by_tag: HashMap<&str, &Rendered> = results.iter().map(|r| (r.tag.as_str(), r)).collect();
    let mut index: Vec<&Rendered> = Vec::new();
    // markers made of letters and digits only: they survive Markdown and the sanitizer as text
    let marked = replace_tags(markdown, |t| match by_tag.get(t.canonical.as_str()) {
        Some(r) => {
            index.push(r);
            format!("NOCTSNIPPET{}X", index.len() - 1)
        }
        None => String::new(),
    });
    let mut html = noct_core::markdown::render_safe_html(&marked);
    let mut text = marked.clone();
    for (i, r) in index.iter().enumerate().rev() {
        let marker = format!("NOCTSNIPPET{i}X");
        let snippet_html = if r.error.is_none() { r.html.as_str() } else { "" };
        let snippet_text = if r.error.is_none() { r.text.as_str() } else { "" };
        html = html.replace(&format!("<p>{marker}</p>"), snippet_html).replace(&marker, snippet_html);
        text = text.replace(&marker, snippet_text);
    }
    Ok((crate::email::inline_styles(&html), text))
}

/// Results for a set of posts (post extension): only posts whose text contains a tag are read
/// and expanded.
pub async fn for_posts(st: &AppState, ids: &[Uuid]) -> Result<HashMap<Uuid, Vec<Rendered>>, ApiError> {
    let rows: Vec<(Uuid, Uuid, String)> =
        sqlx::query_as("SELECT id, blog_id, content FROM posts WHERE id = ANY($1) AND content LIKE '%noct:%'")
            .bind(ids)
            .fetch_all(&st.db)
            .await?;
    let mut out = HashMap::new();
    for (id, blog_id, content) in rows {
        let doc = Doc { blog_id: Some(blog_id), post_id: Some(id) };
        out.insert(id, expand(st, &doc, &content, None).await?);
    }
    Ok(out)
}
