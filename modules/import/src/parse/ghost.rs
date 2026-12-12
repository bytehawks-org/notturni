//! Ghost export (Settings → Labs → Export your content): `{"db": [{"data": {posts, tags, posts_tags, ...}}]}`.

use crate::{
    convert,
    model::{ContentFormat, Entry, Item, Options, Parsed, SourceStatus},
};
use serde_json::Value;
use std::collections::HashMap;

/// Ghost writes its own address as `__GHOST_URL__` in the exported content.
const GHOST_URL: &str = "__GHOST_URL__";

pub fn parse(text: &str, options: &Options) -> Result<Parsed, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let data = root
        .pointer("/db/0/data")
        .or_else(|| root.get("data"))
        .ok_or("oggetto db[0].data mancante: non è un export di Ghost")?;
    let list = |name: &str| data.get(name).and_then(Value::as_array).cloned().unwrap_or_default();
    let posts = data.get("posts").and_then(Value::as_array).ok_or("elenco posts mancante")?;
    let str_of = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    // public tags (internal ones start with `#`), in the order of each post
    let tags: HashMap<String, String> = list("tags")
        .iter()
        .filter(|t| !str_of(t, "name").starts_with('#'))
        .map(|t| (str_of(t, "id"), str_of(t, "name")))
        .collect();
    let mut links: Vec<(String, i64, String)> = list("posts_tags")
        .iter()
        .map(|pt| {
            (str_of(pt, "post_id"), pt.get("sort_order").and_then(Value::as_i64).unwrap_or(0), str_of(pt, "tag_id"))
        })
        .collect();
    links.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    // feature image moved to posts_meta in recent versions
    let meta_images: HashMap<String, String> = list("posts_meta")
        .iter()
        .map(|m| (str_of(m, "post_id"), str_of(m, "feature_image")))
        .filter(|(_, img)| !img.is_empty())
        .collect();
    let base = options.base_url.as_ref().map(|u| u.as_str().trim_end_matches('/').to_string());
    let fix = |s: &str| match &base {
        Some(b) => s.replace(GHOST_URL, b),
        None => s.to_string(),
    };
    let mut parsed = Parsed::default();
    if base.is_none() && text.contains(GHOST_URL) {
        parsed.warnings.push("i link a __GHOST_URL__ restano relativi: indica l'indirizzo del sito (base_url)".into());
    }
    for p in posts {
        let kind = str_of(p, "type");
        if !(kind.is_empty() || kind == "post" || (kind == "page" && options.include_pages)) {
            continue;
        }
        let id = str_of(p, "id");
        let title = str_of(p, "title").trim().to_string();
        if title.is_empty() {
            parsed.entries.push(Entry::Invalid { title: str_of(p, "slug"), error: "titolo vuoto".into() });
            continue;
        }
        let (body, body_format) = match p.get("html").and_then(Value::as_str).filter(|h| !h.is_empty()) {
            Some(html) => (fix(html), ContentFormat::Html),
            None => (str_of(p, "plaintext"), ContentFormat::Text),
        };
        let cover = Some(str_of(p, "feature_image"))
            .filter(|s| !s.is_empty())
            .or_else(|| meta_images.get(&id).cloned())
            .map(|s| fix(&s));
        parsed.entries.push(Entry::Item(Box::new(Item {
            title,
            slug: str_of(p, "slug"),
            excerpt: Some(str_of(p, "custom_excerpt")).filter(|s| !s.is_empty()),
            body,
            body_format,
            status: convert::status(&str_of(p, "status")),
            published_at: convert::date(&str_of(p, "published_at")),
            tags: links.iter().filter(|(pid, _, _)| *pid == id).filter_map(|(_, _, t)| tags.get(t).cloned()).collect(),
            category: None,
            cover_url: cover,
            locale: convert::locale(&str_of(p, "locale")),
            // Ghost has no custom fields
            custom_fields: Vec::new(),
        })));
    }
    parsed.entries.retain(|e| !matches!(e, Entry::Item(i) if i.status == SourceStatus::Trashed));
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_posts_tags_and_images() {
        let text = r##"{"db":[{"meta":{"version":"5.0"},"data":{
            "posts":[
              {"id":"p1","title":"Uno","slug":"uno","html":"<p>Ciao <img src=\"__GHOST_URL__/content/images/a.png\"></p>","status":"published",
               "published_at":"2023-11-14T22:13:20.000Z","type":"post","feature_image":null,"custom_excerpt":"Breve"},
              {"id":"p2","title":"Due","slug":"due","html":null,"plaintext":"solo testo","status":"draft","type":"post"},
              {"id":"p3","title":"Pagina","slug":"pagina","html":"<p>x</p>","status":"published","type":"page"}],
            "posts_meta":[{"post_id":"p1","feature_image":"__GHOST_URL__/content/images/cover.png"}],
            "tags":[{"id":"t1","name":"Rust"},{"id":"t2","name":"#interno"},{"id":"t3","name":"Web"}],
            "posts_tags":[{"post_id":"p1","tag_id":"t3","sort_order":1},{"post_id":"p1","tag_id":"t1","sort_order":0},{"post_id":"p1","tag_id":"t2","sort_order":2}]
        }}]}"##;
        let options =
            Options { base_url: Some(url::Url::parse("https://old.example.com/").unwrap()), ..Options::default() };
        let parsed = parse(text, &options).unwrap();
        assert_eq!(parsed.entries.len(), 2);
        let Entry::Item(a) = &parsed.entries[0] else { panic!() };
        assert_eq!(a.tags, vec!["Rust", "Web"]);
        assert_eq!(a.status, SourceStatus::Published);
        assert!(a.body.contains("https://old.example.com/content/images/a.png"), "{}", a.body);
        assert_eq!(a.cover_url.as_deref(), Some("https://old.example.com/content/images/cover.png"));
        assert_eq!(a.excerpt.as_deref(), Some("Breve"));
        let Entry::Item(b) = &parsed.entries[1] else { panic!() };
        assert_eq!(
            (b.status, b.body_format, b.body.as_str()),
            (SourceStatus::Draft, ContentFormat::Text, "solo testo")
        );
        assert!(parse("{}", &Options::default()).is_err());
        assert!(parse(text, &Options::default()).unwrap().warnings.len() == 1);
    }
}
