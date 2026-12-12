//! WordPress export (WXR: RSS 2.0 with the `wp:` namespace), from Tools → Export.

use super::xml::{self, Node};
use crate::{
    convert,
    model::{ContentFormat, Entry, Item, Options, Parsed, SourceStatus},
};
use std::collections::HashMap;

pub fn parse(text: &str, options: &Options) -> Result<Parsed, String> {
    let root = xml::parse(text)?;
    let channel = root.child("channel").ok_or("elemento <channel> mancante: non è un export WXR")?;
    if root.name != "rss" {
        return Err("elemento <rss> mancante: non è un export WXR".into());
    }
    let language = convert::locale(channel.text_of("language"));
    // attachments: id -> URL, for the featured images
    let attachments: HashMap<&str, &str> = channel
        .children_named("item")
        .filter(|i| i.text_of("wp:post_type") == "attachment")
        .map(|i| (i.text_of("wp:post_id"), i.text_of("wp:attachment_url")))
        .filter(|(id, url)| !id.is_empty() && !url.is_empty())
        .collect();
    let mut parsed = Parsed::default();
    for node in channel.children_named("item") {
        let kind = node.text_of("wp:post_type");
        if !(kind == "post" || (kind == "page" && options.include_pages)) {
            continue;
        }
        let status = match node.text_of("wp:status") {
            "trash" | "auto-draft" | "inherit" => SourceStatus::Trashed,
            "publish" | "future" => SourceStatus::Published,
            _ => SourceStatus::Draft,
        };
        if status == SourceStatus::Trashed {
            continue;
        }
        parsed.entries.push(item(node, status, language.as_deref(), &attachments));
    }
    Ok(parsed)
}

fn meta<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    node.children_named("wp:postmeta")
        .find(|m| m.text_of("wp:meta_key") == key)
        .map(|m| m.text_of("wp:meta_value"))
        .filter(|v| !v.is_empty())
}

fn item(node: &Node, status: SourceStatus, language: Option<&str>, attachments: &HashMap<&str, &str>) -> Entry {
    let title = node.text_of("title").trim().to_string();
    if title.is_empty() {
        return Entry::Invalid { title: node.text_of("wp:post_name").to_string(), error: "titolo vuoto".into() };
    }
    let mut tags = Vec::new();
    let mut category = None;
    for c in node.children_named("category") {
        let name = c.text.trim();
        match c.attr("domain") {
            Some("post_tag") if !name.is_empty() => tags.push(name.to_string()),
            // one category per post: the first that is not the default "Uncategorized"
            Some("category")
                if category.is_none() && c.attr("nicename") != Some("uncategorized") && !name.is_empty() =>
            {
                category = Some(name.to_string())
            }
            _ => {}
        }
    }
    let published_at = convert::date(node.text_of("wp:post_date_gmt"))
        .or_else(|| convert::date(node.text_of("wp:post_date")))
        .or_else(|| convert::date(node.text_of("pubDate")));
    let excerpt = convert::strip_tags(node.text_of("excerpt:encoded"));
    Entry::Item(Box::new(Item {
        title,
        slug: node.text_of("wp:post_name").to_string(),
        excerpt: Some(excerpt).filter(|e| !e.is_empty()),
        body: convert::clean_wordpress(node.text_of("content:encoded")),
        body_format: ContentFormat::Html,
        status,
        published_at,
        tags,
        category,
        cover_url: meta(node, "_thumbnail_id").and_then(|id| attachments.get(id)).map(|u| u.to_string()),
        // an archive of Notturni carries the language of each post
        locale: meta(node, "_notturni_locale").and_then(convert::locale).or_else(|| language.map(str::to_string)),
        // public post meta (WordPress hides the keys that start with `_`)
        custom_fields: node
            .children_named("wp:postmeta")
            .map(|m| (m.text_of("wp:meta_key").trim().to_string(), m.text_of("wp:meta_value").to_string()))
            .filter(|(k, _)| !k.is_empty() && !k.starts_with('_'))
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:excerpt="http://wordpress.org/export/1.2/excerpt/" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:wp="http://wordpress.org/export/1.2/">
<channel>
  <title>Blog</title><language>it-IT</language>
  <item>
    <title>Primo post</title>
    <content:encoded><![CDATA[Ciao <strong>mondo</strong>

<img src="https://example.com/wp-content/uploads/a.jpg" alt="A">]]></content:encoded>
    <excerpt:encoded><![CDATA[<p>Riassunto</p>]]></excerpt:encoded>
    <wp:post_id>10</wp:post_id><wp:post_date_gmt><![CDATA[2023-11-14 22:13:20]]></wp:post_date_gmt>
    <wp:post_name><![CDATA[primo-post]]></wp:post_name><wp:status><![CDATA[publish]]></wp:status>
    <wp:post_type><![CDATA[post]]></wp:post_type>
    <category domain="category" nicename="uncategorized"><![CDATA[Uncategorized]]></category>
    <category domain="category" nicename="viaggi"><![CDATA[Viaggi]]></category>
    <category domain="post_tag" nicename="mare"><![CDATA[mare]]></category>
    <wp:postmeta><wp:meta_key><![CDATA[_thumbnail_id]]></wp:meta_key><wp:meta_value><![CDATA[11]]></wp:meta_value></wp:postmeta>
    <wp:postmeta><wp:meta_key><![CDATA[isbn]]></wp:meta_key><wp:meta_value><![CDATA[978-88]]></wp:meta_value></wp:postmeta>
  </item>
  <item>
    <title>Bozza</title><content:encoded><![CDATA[<p>testo</p>]]></content:encoded>
    <wp:post_id>12</wp:post_id><wp:post_name><![CDATA[]]></wp:post_name><wp:status><![CDATA[draft]]></wp:status>
    <wp:post_type><![CDATA[post]]></wp:post_type>
  </item>
  <item><title>Cestino</title><wp:status>trash</wp:status><wp:post_type>post</wp:post_type></item>
  <item><title>Chi sono</title><wp:status>publish</wp:status><wp:post_type>page</wp:post_type></item>
  <item><title>a.jpg</title><wp:post_id>11</wp:post_id><wp:post_type>attachment</wp:post_type>
    <wp:attachment_url>https://example.com/wp-content/uploads/cover.jpg</wp:attachment_url></item>
</channel></rss>"#;

    #[test]
    fn reads_posts_with_terms_cover_and_status() {
        let parsed = parse(SAMPLE, &Options::default()).unwrap();
        assert_eq!(parsed.entries.len(), 2);
        let Entry::Item(first) = &parsed.entries[0] else { panic!() };
        assert_eq!((first.title.as_str(), first.slug.as_str()), ("Primo post", "primo-post"));
        assert_eq!(first.status, SourceStatus::Published);
        assert_eq!(first.published_at, noct_core::Timestamp::from_unix(1_700_000_000));
        assert_eq!(first.tags, vec!["mare"]);
        assert_eq!(first.category.as_deref(), Some("Viaggi"));
        assert_eq!(first.cover_url.as_deref(), Some("https://example.com/wp-content/uploads/cover.jpg"));
        assert_eq!(first.excerpt.as_deref(), Some("Riassunto"));
        assert_eq!(first.locale.as_deref(), Some("it"));
        assert_eq!(first.custom_fields, vec![("isbn".to_string(), "978-88".to_string())], "private meta left out");
        let Entry::Item(second) = &parsed.entries[1] else { panic!() };
        assert_eq!(second.status, SourceStatus::Draft);
        let with_pages = parse(SAMPLE, &Options { include_pages: true, ..Options::default() }).unwrap();
        assert_eq!(with_pages.entries.len(), 3);
        assert!(parse("<rss><x/></rss>", &Options::default()).is_err());
    }
}
