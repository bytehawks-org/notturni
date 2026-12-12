//! Sandboxed rendering of the snippet templates (minijinja).
//!
//! The environment has no loader (no `include`, `import` or `extends`), no macros, a fuel
//! limit on the instructions of each render and a size limit on the output. The only way to
//! read data are the functions below, which see only public data of the Space of the document:
//! published, not hidden and not password-protected posts, non-sensitive images, public custom
//! fields. They run synchronous queries from a blocking thread (see [`render_all`]), at most
//! [`MAX_DATA_CALLS`] per document.
//!
//! Context of each template: `params` (values of the tag), `space` (`name`, `slug`, `url`) and
//! `post` (`title`, `slug`, `url`, `lang`; `none` outside a post).

use crate::model::{SnippetDef, bind};
use minijinja::{
    AutoEscape, Environment, Error, ErrorKind, Value,
    value::{Kwargs, Serde},
};
use noct_core::{
    AppState,
    markdown::snippet::{SnippetTag, html_to_text, sanitize_html},
    permalink::Permalinks,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::runtime::Handle;
use uuid::Uuid;

/// Instructions one template may run.
pub const FUEL: u64 = 50_000;
/// Longest HTML (and text) of one snippet, in bytes.
pub const MAX_OUTPUT: usize = 64 * 1024;
/// Data functions one document may call.
pub const MAX_DATA_CALLS: usize = 20;

/// Visible, published, not protected post (same rule as `noct_posts::VISIBLE_SQL` and
/// `UNPROTECTED_SQL`, repeated here so that the module needs no dependency on `noct-posts`).
const PUBLIC_POST: &str = "NOT p.is_hidden AND p.status = 'published' \
     AND (p.published_at IS NULL OR p.published_at <= now()) AND p.password_hash IS NULL";

/// Checks that both templates compile.
pub fn check_templates(html: &str, text: &str) -> Result<(), String> {
    let env = Environment::new();
    for src in [html, text] {
        env.template_from_str(src).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Document being expanded: where the data come from.
pub struct Doc {
    pub blog_id: Option<Uuid>,
    pub post_id: Option<Uuid>,
}

/// State shared by the data functions of one document.
struct Data {
    st: AppState,
    handle: Handle,
    blog_id: Option<Uuid>,
    post_id: Option<Uuid>,
    links: Permalinks,
    base_url: String,
    calls: AtomicUsize,
    tables: OnceLock<(bool, bool)>,
}

fn err(msg: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidOperation, msg.into())
}

fn int_arg(kwargs: &Kwargs, key: &str, default: i64, max: i64) -> Result<i64, Error> {
    let v: Option<Value> = kwargs.get(key)?;
    let n = match v {
        None => default,
        Some(v) if v.is_none() || v.is_undefined() => default,
        Some(v) => v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).ok_or_else(|| err(key))?,
    };
    Ok(n.clamp(1, max))
}

fn str_arg(kwargs: &Kwargs, key: &str) -> Result<Option<String>, Error> {
    let v: Option<Value> = kwargs.get(key)?;
    Ok(v.and_then(|v| v.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()))
}

impl Data {
    fn spend(&self) -> Result<(), Error> {
        if self.calls.fetch_add(1, Ordering::Relaxed) >= MAX_DATA_CALLS {
            return Err(err("troppe letture di dati nel documento"));
        }
        Ok(())
    }

    fn block<T>(&self, fut: impl Future<Output = Result<T, sqlx::Error>>) -> Result<T, Error> {
        self.handle.block_on(fut).map_err(|e| err(e.to_string()))
    }

    /// `(taxonomy, custom_fields)`: the optional tables that exist, of modules that are active.
    fn tables(&self) -> Result<(bool, bool), Error> {
        if let Some(t) = self.tables.get() {
            return Ok(*t);
        }
        let t: (bool, bool) = self.block(
            sqlx::query_as(
                "SELECT to_regclass('post_categories') IS NOT NULL, to_regclass('post_custom_values') IS NOT NULL",
            )
            .fetch_one(&self.st.db),
        )?;
        // a module switched off keeps its tables, but its data no longer shows in the snippets
        let t = (t.0 && self.st.module_enabled("taxonomy"), t.1 && self.st.module_enabled("custom_fields"));
        Ok(*self.tables.get_or_init(|| t))
    }

    fn url(&self, blog: &str, post: &str) -> String {
        format!("{}{}", self.base_url, self.links.of(blog, post))
    }

    fn posts(&self, kwargs: Kwargs) -> Result<Value, Error> {
        let limit = int_arg(&kwargs, "limit", 5, 20)?;
        let tag = str_arg(&kwargs, "tag")?.map(|t| t.trim_start_matches('#').to_lowercase());
        let category = str_arg(&kwargs, "category")?;
        let lang = str_arg(&kwargs, "lang")?;
        kwargs.assert_all_used()?;
        let Some(blog) = self.blog_id else { return Ok(Value::from(Vec::<Value>::new())) };
        self.spend()?;
        let (taxonomy, _) = self.tables()?;
        if category.is_some() && !taxonomy {
            return Ok(Value::from(Vec::<Value>::new()));
        }
        let category_sql = if taxonomy {
            "AND ($5::text IS NULL OR EXISTS (SELECT 1 FROM post_categories pc JOIN categories c ON c.id = pc.category_id
                 WHERE pc.post_id = p.id AND c.slug = $5))"
        } else {
            "AND $5::text IS NULL"
        };
        let sql = format!(
            "SELECT p.title, p.slug, b.slug, p.locale, p.published_at, left(p.content, 4000)
             FROM posts p JOIN blogs b ON b.id = p.blog_id
             WHERE p.blog_id = $1 AND {PUBLIC_POST} AND ($2::uuid IS NULL OR p.id <> $2)
               AND ($3::text IS NULL OR EXISTS (SELECT 1 FROM post_tags pt JOIN tags t ON t.id = pt.tag_id
                    WHERE pt.post_id = p.id AND lower(t.name) = $3))
               AND ($4::text IS NULL OR p.locale = $4)
               {category_sql}
             ORDER BY p.published_at DESC NULLS LAST, p.created_at DESC
             LIMIT $6"
        );
        type Row = (String, String, String, String, Option<noct_core::Timestamp>, String);
        let rows: Vec<Row> = self.block(
            sqlx::query_as(&sql)
                .bind(blog)
                .bind(self.post_id)
                .bind(tag)
                .bind(lang)
                .bind(category)
                .bind(limit)
                .fetch_all(&self.st.db),
        )?;
        let items: Vec<serde_json::Value> = rows
            .into_iter()
            .map(|(title, slug, blog_slug, lang, published, content)| {
                let date = published.as_ref().map(|t| t.to_string().chars().take(10).collect::<String>());
                json!({
                    "title": title, "url": self.url(&blog_slug, &slug), "lang": lang,
                    "published_at": published, "date": date, "excerpt": excerpt(&content, 200),
                })
            })
            .collect();
        Ok(Value::from(Serde(&items)))
    }

    fn media(&self, kwargs: Kwargs) -> Result<Value, Error> {
        let limit = int_arg(&kwargs, "limit", 6, 24)?;
        kwargs.assert_all_used()?;
        let Some(blog) = self.blog_id else { return Ok(Value::from(Vec::<Value>::new())) };
        self.spend()?;
        let sql = format!(
            "SELECT m.url, m.alt_text, p.title, p.slug, b.slug
             FROM post_media m JOIN posts p ON p.id = m.post_id JOIN blogs b ON b.id = p.blog_id
             WHERE p.blog_id = $1 AND {PUBLIC_POST} AND NOT m.is_sensitive AND cardinality(m.categories) = 0
             ORDER BY p.published_at DESC NULLS LAST, m.position
             LIMIT $2"
        );
        let rows: Vec<(String, String, String, String, String)> =
            self.block(sqlx::query_as(&sql).bind(blog).bind(limit).fetch_all(&self.st.db))?;
        let items: Vec<serde_json::Value> = rows
            .into_iter()
            .map(|(url, alt, title, slug, blog_slug)| {
                json!({"url": url, "alt": alt, "post_title": title, "post_url": self.url(&blog_slug, &slug)})
            })
            .collect();
        Ok(Value::from(Serde(&items)))
    }

    fn links(&self, kwargs: Kwargs) -> Result<Value, Error> {
        let limit = int_arg(&kwargs, "limit", 5, 20)?;
        kwargs.assert_all_used()?;
        let Some(blog) = self.blog_id else { return Ok(Value::from(Vec::<Value>::new())) };
        self.spend()?;
        // the same URL cited by more posts appears once, with its latest post
        let sql = format!(
            "SELECT url, link_text, title, slug, blog_slug FROM (
               SELECT DISTINCT ON (l.url) l.url, l.link_text, p.title, p.slug, b.slug AS blog_slug,
                      p.published_at, p.created_at
               FROM post_links l JOIN posts p ON p.id = l.post_id JOIN blogs b ON b.id = p.blog_id
               WHERE p.blog_id = $1 AND {PUBLIC_POST} AND l.url ~* '^https?://'
               ORDER BY l.url, p.published_at DESC NULLS LAST
             ) x ORDER BY published_at DESC NULLS LAST, created_at DESC LIMIT $2"
        );
        let rows: Vec<(String, String, String, String, String)> =
            self.block(sqlx::query_as(&sql).bind(blog).bind(limit).fetch_all(&self.st.db))?;
        let items: Vec<serde_json::Value> = rows
            .into_iter()
            .map(|(url, text, title, slug, blog_slug)| {
                json!({"url": url, "text": text, "post_title": title, "post_url": self.url(&blog_slug, &slug)})
            })
            .collect();
        Ok(Value::from(Serde(&items)))
    }

    fn field(&self, key: String) -> Result<Value, Error> {
        let Some(post) = self.post_id else { return Ok(Value::from(())) };
        self.spend()?;
        if !self.tables()?.1 {
            return Ok(Value::from(()));
        }
        let row: Option<(String, String)> = self.block(
            sqlx::query_as(
                "SELECT f.label, v.value FROM post_custom_values v JOIN space_custom_fields f ON f.id = v.field_id
                 WHERE v.post_id = $1 AND f.key = $2 AND f.public",
            )
            .bind(post)
            .bind(key)
            .fetch_optional(&self.st.db),
        )?;
        Ok(match row {
            Some((label, value)) => Value::from(Serde(json!({"label": label, "value": value}))),
            None => Value::from(()),
        })
    }
}

/// Plain text of the start of a Markdown body, cut at a word.
fn excerpt(markdown: &str, max: usize) -> String {
    let text = noct_core::markdown::plain_text(markdown);
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out = String::new();
    for w in words {
        if out.chars().count() + w.chars().count() + 1 > max {
            out.push('…');
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

fn environment(data: &Arc<Data>, escape: bool) -> Environment<'static> {
    let mut env = Environment::new();
    env.set_fuel(Some(FUEL));
    env.set_recursion_limit(20);
    if escape {
        env.set_auto_escape_callback(|_| AutoEscape::Html);
    } else {
        env.set_auto_escape_callback(|_| AutoEscape::None);
    }
    let d = data.clone();
    env.add_function("posts", move |kwargs: Kwargs| d.posts(kwargs));
    let d = data.clone();
    env.add_function("media", move |kwargs: Kwargs| d.media(kwargs));
    let d = data.clone();
    env.add_function("links", move |kwargs: Kwargs| d.links(kwargs));
    let d = data.clone();
    env.add_function("field", move |key: String| d.field(key));
    env
}

/// Result of one tag.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub tag: String,
    pub name: String,
    pub html: String,
    pub text: String,
    pub error: Option<&'static str>,
}

impl Rendered {
    pub fn failed(tag: &SnippetTag, error: &'static str) -> Self {
        Rendered {
            tag: tag.canonical.clone(),
            name: tag.name.clone(),
            html: String::new(),
            text: String::new(),
            error: Some(error),
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        json!({"tag": self.tag, "name": self.name, "html": self.html, "text": self.text, "error": self.error})
    }
}

/// Context values of the document (`space`, `post`), loaded once.
pub struct DocInfo {
    pub space: serde_json::Value,
    pub post: serde_json::Value,
}

fn render_one(
    html_env: &Environment<'static>,
    text_env: &Environment<'static>,
    info: &DocInfo,
    tag: &SnippetTag,
    def: &SnippetDef,
) -> Rendered {
    let params = match bind(&def.params, &tag.args) {
        Ok(p) => p,
        Err(_) => return Rendered::failed(tag, "args_invalid"),
    };
    let params: BTreeMap<String, Option<String>> = params;
    let ctx = Value::from(Serde(json!({"params": params, "space": info.space, "post": info.post})));
    let html = match html_env.render_str(&def.template_html, ctx.clone()) {
        Ok(h) => h,
        Err(_) => return Rendered::failed(tag, "render_failed"),
    };
    if html.len() > MAX_OUTPUT {
        return Rendered::failed(tag, "too_large");
    }
    let html = sanitize_html(html.trim());
    let text = if def.template_text.trim().is_empty() {
        html_to_text(&html)
    } else {
        match text_env.render_str(&def.template_text, ctx) {
            Ok(t) => t.trim().to_string(),
            Err(_) => return Rendered::failed(tag, "render_failed"),
        }
    };
    if text.len() > MAX_OUTPUT {
        return Rendered::failed(tag, "too_large");
    }
    Rendered { tag: tag.canonical.clone(), name: tag.name.clone(), html, text, error: None }
}

/// Renders `jobs` (tag and its definition) in a blocking thread: the templates are synchronous
/// and their data functions wait for the database there.
pub async fn render_all(st: &AppState, doc: &Doc, info: DocInfo, jobs: Vec<(SnippetTag, SnippetDef)>) -> Vec<Rendered> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let links = Permalinks::load(st).await.unwrap_or_default();
    let data = Arc::new(Data {
        st: st.clone(),
        handle: Handle::current(),
        blog_id: doc.blog_id,
        post_id: doc.post_id,
        links,
        base_url: format!("https://{}", st.config.instance_fqdn),
        calls: AtomicUsize::new(0),
        tables: OnceLock::new(),
    });
    let fallback: Vec<Rendered> = jobs.iter().map(|(t, _)| Rendered::failed(t, "render_failed")).collect();
    let task = tokio::task::spawn_blocking(move || {
        let html_env = environment(&data, true);
        let text_env = environment(&data, false);
        jobs.iter().map(|(tag, def)| render_one(&html_env, &text_env, &info, tag, def)).collect::<Vec<_>>()
    });
    match tokio::time::timeout(std::time::Duration::from_secs(5), task).await {
        Ok(Ok(out)) => out,
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_checked() {
        assert!(check_templates("{{ params.a }}", "").is_ok());
        assert!(check_templates("{% for %}", "").is_err());
        assert!(check_templates("ok", "{{ x").is_err());
        // no loader: include parses but cannot load anything at render time
        let env = Environment::new();
        assert!(env.render_str("{% include 'x' %}", ()).is_err());
    }

    #[test]
    fn fuel_stops_endless_templates() {
        let mut env = Environment::new();
        env.set_fuel(Some(FUEL));
        let err = env.render_str("{% for i in range(10000) %}{% for j in range(10000) %}x{% endfor %}{% endfor %}", ());
        assert!(err.is_err());
    }

    #[test]
    fn excerpt_cuts_at_a_word() {
        assert_eq!(excerpt("Uno **due** tre quattro", 9), "Uno due…");
        assert_eq!(excerpt("breve", 100), "breve");
    }
}
