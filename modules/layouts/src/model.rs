//! The block model of a layout and its validation.
//!
//! A layout is `{"main": [block], "aside": [block]}`. Every block has an `id` (unique in the
//! layout, chosen by the editor) and a `type`; the other keys depend on the type. Unknown keys
//! are an error, so what is stored is exactly what the frontend knows how to render. The
//! validated layout is rebuilt key by key ([`validate`] returns the normalized value).

use regex::Regex;
use serde_json::{Map, Value, json};
use std::{collections::HashSet, sync::LazyLock};

/// Pages of a Space that can have a layout: the home, the home filtered by category
/// (`?category=`) and the frame of the newsletter emails.
pub const SPACE_PAGES: &[&str] = &["home", "category", "newsletter"];
/// Pages of the platform that can have a layout: the home, the directories of Spaces and users,
/// the tag page, the home filtered by category and the frame of the digest emails.
pub const PLATFORM_PAGES: &[&str] = &["home", "blogs", "users", "tag", "category", "newsletter"];
/// Block types allowed in the newsletter frame: they have an email-safe rendering
/// (`crate::email`). The newsletter has no `aside` and no `columns`.
pub const EMAIL_TYPES: &[&str] = &["content", "text", "image", "button", "divider", "posts"];
/// Most blocks in a layout, children of `columns` included.
pub const MAX_BLOCKS: usize = 40;
/// Most blocks in `main` and `aside` (top level).
pub const MAX_MAIN: usize = 30;
pub const MAX_ASIDE: usize = 15;
/// Most characters of one `text` block and of all of them.
pub const MAX_TEXT: usize = 20_000;
pub const MAX_TEXT_TOTAL: usize = 60_000;

/// Who owns the layout: some block types exist only in one of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Space,
    Platform,
}

impl Owner {
    pub fn pages(self) -> &'static [&'static str] {
        match self {
            Owner::Space => SPACE_PAGES,
            Owner::Platform => PLATFORM_PAGES,
        }
    }
}

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9_-]{1,40}$").unwrap());
static SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").unwrap());
static LOCALE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]{2}$").unwrap());

/// Region of a block: `columns` only in `main`, and not inside another `columns`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Main,
    Aside,
    Column,
}

struct Ctx {
    owner: Owner,
    page: String,
    contents: usize,
    ids: HashSet<String>,
    blocks: usize,
    text: usize,
    feeds: usize,
}

type R<T> = Result<T, String>;

/// Validates and normalizes the layout of `page`. The error is a short technical description with
/// the path of the block (`main[2].limit: ...`).
///
/// Every page but `home` holds exactly one `content` block: the page's own content (the
/// directory, the list of the tag or category, the campaign body), placed by the editor.
pub fn validate(owner: Owner, page: &str, layout: &Value) -> R<Value> {
    if !owner.pages().contains(&page) {
        return Err(format!("unknown page `{page}`"));
    }
    let obj = layout.as_object().ok_or("the layout must be an object {main, aside}")?;
    if let Some(k) = obj.keys().find(|k| !matches!(k.as_str(), "main" | "aside")) {
        return Err(format!("unknown key `{k}`"));
    }
    let mut ctx = Ctx { owner, page: page.to_string(), contents: 0, ids: HashSet::new(), blocks: 0, text: 0, feeds: 0 };
    let main = region(&mut ctx, obj.get("main"), "main", Place::Main, MAX_MAIN)?;
    let aside = region(&mut ctx, obj.get("aside"), "aside", Place::Aside, MAX_ASIDE)?;
    if main.is_empty() {
        return Err("`main` needs at least one block".into());
    }
    if page == "newsletter" && !aside.is_empty() {
        return Err("the newsletter has no `aside`".into());
    }
    if page != "home" && ctx.contents == 0 {
        return Err("this page needs the `content` block".into());
    }
    Ok(json!({"main": main, "aside": aside}))
}

fn region(ctx: &mut Ctx, v: Option<&Value>, path: &str, place: Place, max: usize) -> R<Vec<Value>> {
    let list = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) => a,
        Some(_) => return Err(format!("{path}: must be a list")),
    };
    if list.len() > max {
        return Err(format!("{path}: at most {max} blocks"));
    }
    list.iter().enumerate().map(|(i, b)| block(ctx, b, &format!("{path}[{i}]"), place)).collect()
}

/// Reads the options of one block, checking that no other key is present.
struct Fields<'a> {
    obj: &'a Map<String, Value>,
    path: &'a str,
    used: Vec<&'static str>,
}

impl<'a> Fields<'a> {
    fn get(&mut self, key: &'static str) -> Option<&'a Value> {
        self.used.push(key);
        self.obj.get(key).filter(|v| !v.is_null())
    }

    fn string(&mut self, key: &'static str, max: usize, required: bool) -> R<Option<String>> {
        let path = self.path;
        match self.get(key) {
            None if required => Err(format!("{path}.{key}: required")),
            None => Ok(None),
            Some(Value::String(s)) => {
                let s = s.trim();
                if s.chars().count() > max {
                    return Err(format!("{path}.{key}: at most {max} characters"));
                }
                if s.chars().any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r') {
                    return Err(format!("{path}.{key}: control characters"));
                }
                match (s.is_empty(), required) {
                    (true, true) => Err(format!("{path}.{key}: required")),
                    (true, false) => Ok(None),
                    _ => Ok(Some(s.to_string())),
                }
            }
            Some(_) => Err(format!("{path}.{key}: must be a string")),
        }
    }

    fn matching(&mut self, key: &'static str, re: &Regex, max: usize) -> R<Option<String>> {
        let path = self.path;
        let v = self.string(key, max, false)?;
        match v {
            Some(s) if !re.is_match(&s) => Err(format!("{path}.{key}: invalid value")),
            v => Ok(v),
        }
    }

    fn choice(&mut self, key: &'static str, allowed: &[&str], default: &str) -> R<String> {
        let path = self.path;
        let v = self.string(key, 40, false)?.unwrap_or_else(|| default.to_string());
        if !allowed.contains(&v.as_str()) {
            return Err(format!("{path}.{key}: one of {}", allowed.join(", ")));
        }
        Ok(v)
    }

    fn int(&mut self, key: &'static str, min: i64, max: i64, default: i64) -> R<i64> {
        let path = self.path;
        match self.get(key) {
            None => Ok(default),
            Some(v) => match v.as_i64() {
                Some(n) if (min..=max).contains(&n) => Ok(n),
                _ => Err(format!("{path}.{key}: an integer between {min} and {max}")),
            },
        }
    }

    fn bool(&mut self, key: &'static str, default: bool) -> R<bool> {
        let path = self.path;
        match self.get(key) {
            None => Ok(default),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(format!("{path}.{key}: must be true or false")),
        }
    }

    fn url(&mut self, key: &'static str, required: bool) -> R<Option<String>> {
        let path = self.path;
        let v = self.string(key, 2000, required)?;
        if let Some(u) = &v {
            let lower = u.to_ascii_lowercase();
            let ok = lower.starts_with("https://")
                || lower.starts_with("http://")
                || lower.starts_with("mailto:")
                || (u.starts_with('/') && !u.starts_with("//"));
            if !ok || u.chars().any(char::is_whitespace) {
                return Err(format!("{path}.{key}: an http(s) or mailto address, or a path starting with /"));
            }
        }
        Ok(v)
    }

    fn done(self) -> R<()> {
        match self.obj.keys().find(|k| !self.used.contains(&k.as_str())) {
            Some(k) => Err(format!("{}: unknown key `{k}`", self.path)),
            None => Ok(()),
        }
    }
}

fn put(out: &mut Map<String, Value>, key: &str, v: Option<String>) {
    if let Some(v) = v {
        out.insert(key.into(), Value::String(v));
    }
}

const SPACE_VIEWS: &[&str] = &["list", "masonry", "featured", "index", "stream"];
const PLATFORM_VIEWS: &[&str] = &["list", "masonry", "featured", "index"];

fn block(ctx: &mut Ctx, v: &Value, path: &str, place: Place) -> R<Value> {
    let obj = v.as_object().ok_or_else(|| format!("{path}: must be an object"))?;
    ctx.blocks += 1;
    if ctx.blocks > MAX_BLOCKS {
        return Err(format!("at most {MAX_BLOCKS} blocks"));
    }
    let mut f = Fields { obj, path, used: vec![] };
    let id = f.string("id", 40, true)?.unwrap_or_default();
    if !ID.is_match(&id) {
        return Err(format!("{path}.id: lowercase letters, digits, `_` and `-`, max 40"));
    }
    if !ctx.ids.insert(id.clone()) {
        return Err(format!("{path}.id: `{id}` is used twice"));
    }
    let kind = f.string("type", 40, true)?.unwrap_or_default();
    let mut out = Map::new();
    out.insert("id".into(), Value::String(id));
    out.insert("type".into(), Value::String(kind.clone()));
    let space = ctx.owner == Owner::Space;
    if ctx.page == "newsletter" && !EMAIL_TYPES.contains(&kind.as_str()) {
        return Err(format!("{path}.type: `{kind}` is not available in the newsletter"));
    }
    match kind.as_str() {
        "text" => {
            put(&mut out, "title", f.string("title", 120, false)?);
            let md = f.string("markdown", MAX_TEXT, true)?.unwrap_or_default();
            ctx.text += md.len();
            if ctx.text > MAX_TEXT_TOTAL {
                return Err(format!("the `text` blocks have more than {MAX_TEXT_TOTAL} characters in all"));
            }
            out.insert("markdown".into(), Value::String(md));
        }
        "posts" => {
            put(&mut out, "title", f.string("title", 120, false)?);
            let views = if space { SPACE_VIEWS } else { PLATFORM_VIEWS };
            out.insert("view".into(), json!(f.choice("view", views, "list")?));
            out.insert("limit".into(), json!(f.int("limit", 1, 50, 10)?));
            put(&mut out, "tag", f.string("tag", 50, false)?);
            put(&mut out, "category", f.matching("category", &SLUG, 80)?);
            if !space {
                put(&mut out, "locale", f.matching("locale", &LOCALE, 2)?);
            }
            out.insert("filterable".into(), json!(f.bool("filterable", false)?));
        }
        "image" => {
            put(&mut out, "url", f.url("url", true)?);
            put(&mut out, "alt", f.string("alt", 300, false)?);
            put(&mut out, "caption", f.string("caption", 300, false)?);
            put(&mut out, "link", f.url("link", false)?);
        }
        "button" => {
            put(&mut out, "label", f.string("label", 80, true)?);
            put(&mut out, "url", f.url("url", true)?);
            out.insert("style".into(), json!(f.choice("style", &["primary", "secondary"], "primary")?));
        }
        "newsletter" | "divider" => {}
        "content" if ctx.page != "home" => {
            if place != Place::Main {
                return Err(format!("{path}: `content` only at the top level of `main`"));
            }
            ctx.contents += 1;
            if ctx.contents > 1 {
                return Err(format!("{path}: at most one `content` block"));
            }
        }
        "columns" => {
            if place != Place::Main {
                return Err(format!("{path}: `columns` only at the top level of `main`"));
            }
            let cols = match f.get("columns") {
                Some(Value::Array(c)) if (2..=3).contains(&c.len()) => c,
                _ => return Err(format!("{path}.columns: a list of 2 or 3 columns")),
            };
            let mut list = Vec::with_capacity(cols.len());
            for (i, col) in cols.iter().enumerate() {
                let cpath = format!("{path}.columns[{i}]");
                let items = col.as_array().ok_or_else(|| format!("{cpath}: must be a list"))?;
                if items.len() > 10 {
                    return Err(format!("{cpath}: at most 10 blocks"));
                }
                let items: R<Vec<Value>> = items
                    .iter()
                    .enumerate()
                    .map(|(j, b)| block(ctx, b, &format!("{cpath}[{j}]"), Place::Column))
                    .collect();
                list.push(Value::Array(items?));
            }
            out.insert("columns".into(), Value::Array(list));
        }
        // Space only
        "identity" if space => {
            out.insert("cover".into(), json!(f.bool("cover", true)?));
        }
        "categories" | "archive" | "about" | "publications" if space => {}
        // the index of the sections of a wiki or docs Space
        "index" if space => {
            put(&mut out, "title", f.string("title", 120, false)?);
        }
        // platform only
        "manifesto" | "start" if !space => {}
        "trending" if !space => {
            out.insert("limit".into(), json!(f.int("limit", 1, 20, 8)?));
        }
        "blogs" if !space => {
            out.insert("limit".into(), json!(f.int("limit", 1, 24, 6)?));
        }
        "feed" if !space => {
            if place != Place::Main {
                return Err(format!("{path}: `feed` only at the top level of `main`"));
            }
            ctx.feeds += 1;
            if ctx.feeds > 1 {
                return Err(format!("{path}: at most one `feed` block"));
            }
            out.insert("limit".into(), json!(f.int("limit", 1, 50, 20)?));
        }
        other => return Err(format!("{path}.type: `{other}` is not a block type here")),
    }
    f.done()?;
    Ok(Value::Object(out))
}

/// Markdown of every `text` block, in order, joined by blank lines (for the snippet expansion).
pub fn text_of(layout: &Value) -> String {
    fn walk(v: &Value, out: &mut Vec<String>) {
        for b in v.as_array().into_iter().flatten() {
            if b["type"] == "text"
                && let Some(md) = b["markdown"].as_str()
            {
                out.push(md.to_string());
            }
            for col in b["columns"].as_array().into_iter().flatten() {
                walk(col, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&layout["main"], &mut out);
    walk(&layout["aside"], &mut out);
    out.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(owner: Owner, v: Value) -> Value {
        validate(owner, "home", &v).unwrap_or_else(|e| panic!("{e}"))
    }

    fn err(owner: Owner, v: Value) -> String {
        validate(owner, "home", &v).expect_err("must fail")
    }

    #[test]
    fn normalizes_with_defaults() {
        let v = ok(
            Owner::Space,
            json!({"main": [{"id": "a", "type": "posts", "title": "  Ultimi  "}, {"id": "b", "type": "identity"}]}),
        );
        assert_eq!(
            v,
            json!({"main": [
                {"id": "a", "type": "posts", "title": "Ultimi", "view": "list", "limit": 10, "filterable": false},
                {"id": "b", "type": "identity", "cover": true}
            ], "aside": []})
        );
    }

    #[test]
    fn rejects_bad_layouts() {
        assert!(err(Owner::Space, json!([])).contains("object"));
        assert!(err(Owner::Space, json!({"main": []})).contains("at least one"));
        assert!(err(Owner::Space, json!({"main": [{"id": "a", "type": "divider", "x": 1}]})).contains("unknown key"));
        assert!(
            err(Owner::Space, json!({"main": [{"id": "a", "type": "divider"}, {"id": "a", "type": "divider"}]}))
                .contains("twice")
        );
        assert!(err(Owner::Space, json!({"main": [{"id": "A", "type": "divider"}]})).contains(".id"));
        assert!(err(Owner::Space, json!({"main": [{"id": "a", "type": "posts", "limit": 0}]})).contains("limit"));
        assert!(err(Owner::Space, json!({"main": [{"id": "a", "type": "feed"}]})).contains("not a block type"));
        assert!(err(Owner::Platform, json!({"main": [{"id": "a", "type": "identity"}]})).contains("not a block type"));
        assert!(
            err(Owner::Platform, json!({"main": [{"id": "a", "type": "posts", "view": "stream"}]})).contains("view")
        );
        assert!(
            err(Owner::Space, json!({"main": [{"id": "a", "type": "image", "url": "javascript:alert(1)"}]}))
                .contains("url")
        );
        assert!(
            err(Owner::Space, json!({"main": [{"id": "a", "type": "image", "url": "//evil.example"}]})).contains("url")
        );
        assert!(
            err(Owner::Platform, json!({"main": [{"id": "a", "type": "feed"}, {"id": "b", "type": "feed"}]}))
                .contains("one `feed`")
        );
        let many: Vec<Value> = (0..31).map(|i| json!({"id": format!("d{i}"), "type": "divider"})).collect();
        assert!(err(Owner::Space, json!({"main": many})).contains("at most 30"));
    }

    #[test]
    fn columns_are_one_level_and_main_only() {
        let col =
            json!({"id": "c", "type": "columns", "columns": [[{"id": "t", "type": "text", "markdown": "x"}], []]});
        ok(Owner::Space, json!({"main": [col.clone()]}));
        assert!(
            err(Owner::Space, json!({"main": [{"id": "x", "type": "divider"}], "aside": [col]})).contains("top level")
        );
        let nested = json!({"main": [{"id": "c", "type": "columns", "columns": [[{"id": "d", "type": "columns", "columns": [[], []]}], []]}]});
        assert!(err(Owner::Space, nested).contains("top level"));
        assert!(
            err(Owner::Space, json!({"main": [{"id": "c", "type": "columns", "columns": [[]]}]})).contains("2 or 3")
        );
    }

    #[test]
    fn collects_the_text_of_every_text_block() {
        let v = ok(
            Owner::Space,
            json!({"main": [{"id": "a", "type": "text", "markdown": "uno"},
                            {"id": "c", "type": "columns", "columns": [[{"id": "b", "type": "text", "markdown": "due"}], []]}],
                   "aside": [{"id": "z", "type": "text", "markdown": "tre"}]}),
        );
        assert_eq!(text_of(&v), "uno\n\ndue\n\ntre");
        let long = "x".repeat(MAX_TEXT);
        let blocks: Vec<Value> =
            (0..4).map(|i| json!({"id": format!("t{i}"), "type": "text", "markdown": long})).collect();
        assert!(err(Owner::Space, json!({"main": blocks})).contains("in all"));
    }

    #[test]
    fn pages_other_than_home_need_one_content_block() {
        let page = |owner, page: &str, v: Value| validate(owner, page, &v);
        assert!(
            page(Owner::Space, "blogs", json!({"main": [{"id": "c", "type": "content"}]}))
                .unwrap_err()
                .contains("unknown page")
        );
        assert!(
            page(Owner::Platform, "blogs", json!({"main": [{"id": "d", "type": "divider"}]}))
                .unwrap_err()
                .contains("`content`")
        );
        page(
            Owner::Platform,
            "blogs",
            json!({"main": [{"id": "c", "type": "content"}], "aside": [{"id": "s", "type": "start"}]}),
        )
        .unwrap();
        assert!(
            page(
                Owner::Platform,
                "tag",
                json!({"main": [{"id": "c", "type": "content"}, {"id": "d", "type": "content"}]})
            )
            .unwrap_err()
            .contains("one `content`")
        );
        assert!(
            page(
                Owner::Platform,
                "users",
                json!({"main": [{"id": "x", "type": "divider"}], "aside": [{"id": "c", "type": "content"}]})
            )
            .unwrap_err()
            .contains("top level")
        );
        assert!(
            page(Owner::Space, "home", json!({"main": [{"id": "c", "type": "content"}]}))
                .unwrap_err()
                .contains("not a block type")
        );
        page(
            Owner::Space,
            "category",
            json!({"main": [{"id": "i", "type": "identity"}, {"id": "c", "type": "content"}]}),
        )
        .unwrap();
    }

    #[test]
    fn the_newsletter_takes_only_email_blocks() {
        let nl = |v: Value| validate(Owner::Space, "newsletter", &v);
        nl(json!({"main": [{"id": "t", "type": "text", "markdown": "Ciao"}, {"id": "c", "type": "content"},
                           {"id": "p", "type": "posts", "limit": 3}, {"id": "b", "type": "button", "label": "Vai", "url": "/x"}]}))
        .unwrap();
        assert!(
            nl(json!({"main": [{"id": "c", "type": "content"}, {"id": "i", "type": "identity"}]}))
                .unwrap_err()
                .contains("newsletter")
        );
        assert!(
            nl(json!({"main": [{"id": "c", "type": "content"}], "aside": [{"id": "d", "type": "divider"}]}))
                .unwrap_err()
                .contains("aside")
        );
    }

    #[test]
    fn the_index_block_is_for_spaces() {
        let v = ok(Owner::Space, json!({"main": [{"id": "i", "type": "index", "title": "Sezioni"}]}));
        assert_eq!(v["main"][0], json!({"id": "i", "type": "index", "title": "Sezioni"}));
        assert!(err(Owner::Platform, json!({"main": [{"id": "i", "type": "index"}]})).contains("not a block type"));
    }
}
