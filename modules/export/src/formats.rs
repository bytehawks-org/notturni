//! Writers of the exported file. Pure functions: the contents are loaded by `run`.
//!
//! The field names follow what the target platforms read, and what the `import` module reads back:
//! an archive made here can be imported again into another Space or instance.

use crate::model::{Format, Media, Post, Space};
use noct_core::Timestamp;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use time::{format_description::well_known::Rfc2822, macros::format_description};

/// `yyyy-mm-dd hh:mm:ss` in UTC (WordPress and Joomla dates).
pub fn sql_date(t: Timestamp) -> String {
    t.inner().format(format_description!("[year]-[month]-[day] [hour]:[minute]:[second]")).unwrap_or_default()
}

fn rfc2822(t: Timestamp) -> String {
    t.inner().format(&Rfc2822).unwrap_or_default()
}

/// Lowercase ASCII slug of a term.
pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "term".into() } else { out }
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // characters XML 1.0 does not allow
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// CDATA section; a `]]>` inside the text is split in two sections.
fn cdata(s: &str) -> String {
    format!("<![CDATA[{}]]>", s.replace("]]>", "]]]]><![CDATA[>"))
}

/// WordPress eXtended RSS 1.2: attachments first (the library and the covers), then posts and pages.
pub fn wxr(space: &Space, posts: &[Post], media: &[Media]) -> String {
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    x.push_str(
        "<rss version=\"2.0\" xmlns:excerpt=\"http://wordpress.org/export/1.2/excerpt/\" \
         xmlns:content=\"http://purl.org/rss/1.0/modules/content/\" xmlns:wfw=\"http://wellformedweb.org/CommentAPI/\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:wp=\"http://wordpress.org/export/1.2/\">\n<channel>\n",
    );
    let _ = writeln!(x, "<title>{}</title>", esc(&space.title));
    let _ = writeln!(x, "<link>{}</link>", esc(&space.link));
    let _ = writeln!(x, "<description>{}</description>", esc(&space.description));
    let _ = writeln!(x, "<language>{}</language>", esc(&space.locale));
    x.push_str("<wp:wxr_version>1.2</wp:wxr_version>\n");
    let _ = writeln!(
        x,
        "<wp:base_site_url>{0}</wp:base_site_url>\n<wp:base_blog_url>{0}</wp:base_blog_url>",
        esc(&space.link)
    );
    let _ = writeln!(
        x,
        "<wp:author><wp:author_id>1</wp:author_id><wp:author_login>{}</wp:author_login><wp:author_display_name>{}</wp:author_display_name></wp:author>",
        cdata(&space.author_login),
        cdata(&space.author_name)
    );
    // terms
    let mut term_id = 0;
    let mut categories: BTreeMap<String, String> = BTreeMap::new();
    let mut tags: BTreeMap<String, String> = BTreeMap::new();
    for p in posts {
        if let Some((name, slug)) = &p.category {
            categories.entry(slug.clone()).or_insert_with(|| name.clone());
        }
        for t in &p.tags {
            tags.entry(slugify(t)).or_insert_with(|| t.clone());
        }
    }
    for (slug, name) in &categories {
        term_id += 1;
        let _ = writeln!(
            x,
            "<wp:category><wp:term_id>{term_id}</wp:term_id><wp:category_nicename>{}</wp:category_nicename><wp:category_parent></wp:category_parent><wp:cat_name>{}</wp:cat_name></wp:category>",
            esc(slug),
            cdata(name)
        );
    }
    for (slug, name) in &tags {
        term_id += 1;
        let _ = writeln!(
            x,
            "<wp:tag><wp:term_id>{term_id}</wp:term_id><wp:tag_slug>{}</wp:tag_slug><wp:tag_name>{}</wp:tag_name></wp:tag>",
            esc(slug),
            cdata(name)
        );
    }
    // attachments: the library, then the covers that are not in it
    let mut next_id = 0u32;
    let mut attachment: BTreeMap<String, u32> = BTreeMap::new();
    let mut attachments: Vec<(u32, String, String, String)> = Vec::new();
    for m in media {
        if !attachment.contains_key(&m.url) {
            next_id += 1;
            attachment.insert(m.url.clone(), next_id);
            attachments.push((next_id, m.url.clone(), m.title.clone(), m.alt.clone()));
        }
    }
    for p in posts {
        if let Some(cover) = &p.cover
            && !attachment.contains_key(cover)
        {
            next_id += 1;
            attachment.insert(cover.clone(), next_id);
            attachments.push((next_id, cover.clone(), String::new(), String::new()));
        }
    }
    for (id, url, title, alt) in &attachments {
        let name = url.rsplit('/').next().unwrap_or("image");
        let title = if title.is_empty() { name } else { title };
        x.push_str("<item>\n");
        let _ = writeln!(x, "<title>{}</title>", esc(title));
        let _ = writeln!(x, "<guid isPermaLink=\"false\">{}</guid>", esc(url));
        let _ = writeln!(x, "<wp:post_id>{id}</wp:post_id>");
        let _ = writeln!(x, "<wp:post_name>{}</wp:post_name>", esc(&slugify(name)));
        x.push_str("<wp:status>inherit</wp:status>\n<wp:post_parent>0</wp:post_parent>\n<wp:post_type>attachment</wp:post_type>\n");
        let _ = writeln!(x, "<wp:attachment_url>{}</wp:attachment_url>", esc(url));
        if !alt.is_empty() {
            let _ = writeln!(
                x,
                "<wp:postmeta><wp:meta_key>_wp_attachment_image_alt</wp:meta_key><wp:meta_value>{}</wp:meta_value></wp:postmeta>",
                cdata(alt)
            );
        }
        x.push_str("</item>\n");
    }
    for p in posts {
        next_id += 1;
        let date = p.date();
        x.push_str("<item>\n");
        let _ = writeln!(x, "<title>{}</title>", esc(&p.title));
        let _ = writeln!(x, "<link>{}</link>", esc(&p.link));
        let _ = writeln!(x, "<pubDate>{}</pubDate>", rfc2822(date));
        let _ = writeln!(x, "<dc:creator>{}</dc:creator>", cdata(&space.author_login));
        let _ = writeln!(x, "<guid isPermaLink=\"false\">{}</guid>", p.id);
        x.push_str("<description></description>\n");
        let _ = writeln!(x, "<content:encoded>{}</content:encoded>", cdata(&p.html));
        let _ = writeln!(x, "<excerpt:encoded>{}</excerpt:encoded>", cdata(p.subtitle.as_deref().unwrap_or_default()));
        let _ = writeln!(x, "<wp:post_id>{next_id}</wp:post_id>");
        let _ =
            writeln!(x, "<wp:post_date>{0}</wp:post_date>\n<wp:post_date_gmt>{0}</wp:post_date_gmt>", sql_date(date));
        let _ = writeln!(
            x,
            "<wp:post_modified>{0}</wp:post_modified>\n<wp:post_modified_gmt>{0}</wp:post_modified_gmt>",
            sql_date(p.updated_at)
        );
        let _ = writeln!(x, "<wp:comment_status>closed</wp:comment_status>\n<wp:ping_status>closed</wp:ping_status>");
        let _ = writeln!(x, "<wp:post_name>{}</wp:post_name>", esc(&p.slug));
        let _ = writeln!(x, "<wp:status>{}</wp:status>", if p.published { "publish" } else { "draft" });
        x.push_str("<wp:post_parent>0</wp:post_parent>\n<wp:menu_order>0</wp:menu_order>\n");
        let _ = writeln!(x, "<wp:post_type>{}</wp:post_type>", if p.kind == "wiki" { "page" } else { "post" });
        x.push_str("<wp:post_password></wp:post_password>\n<wp:is_sticky>0</wp:is_sticky>\n");
        if let Some((name, slug)) = &p.category {
            let _ = writeln!(x, "<category domain=\"category\" nicename=\"{}\">{}</category>", esc(slug), cdata(name));
        }
        for t in &p.tags {
            let _ =
                writeln!(x, "<category domain=\"post_tag\" nicename=\"{}\">{}</category>", esc(&slugify(t)), cdata(t));
        }
        if let Some(id) = p.cover.as_ref().and_then(|c| attachment.get(c)) {
            let _ = writeln!(
                x,
                "<wp:postmeta><wp:meta_key>_thumbnail_id</wp:meta_key><wp:meta_value>{}</wp:meta_value></wp:postmeta>",
                cdata(&id.to_string())
            );
        }
        // the language of each post, which WXR does not carry
        let _ = writeln!(
            x,
            "<wp:postmeta><wp:meta_key>_notturni_locale</wp:meta_key><wp:meta_value>{}</wp:meta_value></wp:postmeta>",
            cdata(&p.locale)
        );
        x.push_str("</item>\n");
    }
    x.push_str("</channel>\n</rss>\n");
    x
}

/// Ghost JSON export (`db[0].data`): posts, tags (the category first) and their links.
pub fn ghost(space: &Space, posts: &[Post], exported_at: Timestamp) -> Value {
    let mut tag_ids: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut posts_tags = Vec::new();
    let mut out_posts = Vec::new();
    for p in posts {
        let mut names: Vec<String> = Vec::new();
        if let Some((name, _)) = &p.category {
            names.push(name.clone());
        }
        for t in &p.tags {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(t)) {
                names.push(t.clone());
            }
        }
        for (order, name) in names.iter().enumerate() {
            let slug = slugify(name);
            let next = format!("tag-{}", tag_ids.len() + 1);
            let id = tag_ids.entry(slug.clone()).or_insert_with(|| (next, name.clone())).0.clone();
            posts_tags.push(json!({"post_id": p.id, "tag_id": id, "sort_order": order}));
        }
        let date = p.published.then(|| p.date().to_rfc3339());
        out_posts.push(json!({
            "id": p.id, "uuid": p.id, "title": p.title, "slug": p.slug, "html": p.html,
            "feature_image": p.cover, "custom_excerpt": p.subtitle,
            "type": if p.kind == "wiki" { "page" } else { "post" },
            "status": if p.published { "published" } else { "draft" },
            "locale": p.locale, "visibility": "public",
            "created_at": p.created_at.to_rfc3339(), "updated_at": p.updated_at.to_rfc3339(),
            "published_at": date, "author_id": "1",
        }));
    }
    let tags: Vec<Value> =
        tag_ids.iter().map(|(slug, (id, name))| json!({"id": id, "name": name, "slug": slug})).collect();
    let authors: Vec<Value> =
        posts.iter().map(|p| json!({"post_id": p.id, "author_id": "1", "sort_order": 0})).collect();
    json!({"db": [{
        "meta": {"exported_on": exported_at.unix() * 1000, "version": "5.0.0"},
        "data": {
            "posts": out_posts, "tags": tags, "posts_tags": posts_tags,
            "users": [{"id": "1", "name": space.author_name, "slug": slugify(&space.author_login)}],
            "posts_authors": authors,
        }
    }]})
}

/// One record per post, with the field names of the format, in a fixed order.
pub fn records(format: Format, posts: &[Post], markdown: bool) -> Vec<Vec<(&'static str, String)>> {
    posts
        .iter()
        .map(|p| {
            let tags = p.tags.join(", ");
            let category = p.category.as_ref().map(|(n, _)| n.clone()).unwrap_or_default();
            let cover = p.cover.clone().unwrap_or_default();
            let subtitle = p.subtitle.clone().unwrap_or_default();
            match format {
                Format::Drupal => vec![
                    ("nid", p.id.to_string()),
                    ("type", if p.kind == "wiki" { "page" } else { "article" }.into()),
                    ("title", p.title.clone()),
                    ("body", p.html.clone()),
                    ("path", format!("/{}", p.slug)),
                    ("status", if p.published { "1" } else { "0" }.into()),
                    ("created", p.date().unix().to_string()),
                    ("changed", p.updated_at.unix().to_string()),
                    ("field_tags", tags),
                    ("field_category", category),
                    ("field_image", cover),
                    ("langcode", p.locale.clone()),
                ],
                Format::Joomla => vec![
                    ("id", p.id.to_string()),
                    ("title", p.title.clone()),
                    ("alias", p.slug.clone()),
                    ("introtext", p.html.clone()),
                    ("fulltext", String::new()),
                    ("state", if p.published { "1" } else { "0" }.into()),
                    ("created", sql_date(p.created_at)),
                    ("publish_up", sql_date(p.date())),
                    ("modified", sql_date(p.updated_at)),
                    ("metakey", tags),
                    ("metadesc", subtitle),
                    (
                        "images",
                        if cover.is_empty() { String::new() } else { json!({"image_intro": cover}).to_string() },
                    ),
                    ("language", p.locale.clone()),
                ],
                _ => vec![
                    ("title", p.title.clone()),
                    ("slug", p.slug.clone()),
                    ("content", if markdown { p.markdown.clone() } else { p.html.clone() }),
                    ("excerpt", subtitle),
                    ("status", if p.published { "published" } else { "draft" }.into()),
                    ("published_at", p.published_at.map(|t| t.to_rfc3339()).unwrap_or_default()),
                    ("tags", tags),
                    ("category", category),
                    ("cover_image", cover),
                    ("locale", p.locale.clone()),
                    ("kind", p.kind.clone()),
                ],
            }
        })
        .collect()
}

pub fn to_json(records: &[Vec<(&'static str, String)>]) -> Value {
    Value::Array(
        records
            .iter()
            .map(|r| {
                Value::Object(
                    r.iter().map(|(k, v)| ((*k).to_string(), Value::String(v.clone()))).collect::<Map<_, _>>(),
                )
            })
            .collect(),
    )
}

pub fn to_csv(records: &[Vec<(&'static str, String)>], header: &[&str]) -> Result<Vec<u8>, String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(header).map_err(|e| e.to_string())?;
    for r in records {
        w.write_record(r.iter().map(|(_, v)| v.as_str())).map_err(|e| e.to_string())?;
    }
    w.into_inner().map_err(|e| e.to_string())
}

/// `<posts><post><field>…</field></post></posts>`; texts go in CDATA sections.
pub fn to_xml(records: &[Vec<(&'static str, String)>]) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<posts>\n");
    for r in records {
        x.push_str("  <post>\n");
        for (k, v) in r {
            if v.contains(['<', '&', '\n']) {
                let _ = writeln!(x, "    <{k}>{}</{k}>", cdata(v));
            } else {
                let _ = writeln!(x, "    <{k}>{}</{k}>", esc(v));
            }
        }
        x.push_str("  </post>\n");
    }
    x.push_str("</posts>\n");
    x
}

/// Header of the records of a format (also for an empty export).
pub fn header(format: Format) -> Vec<&'static str> {
    let sample = Post {
        id: uuid::Uuid::nil(),
        title: String::new(),
        subtitle: None,
        slug: String::new(),
        locale: String::new(),
        kind: String::new(),
        published: false,
        markdown: String::new(),
        html: String::new(),
        published_at: None,
        created_at: Timestamp::now(),
        updated_at: Timestamp::now(),
        tags: vec![],
        category: None,
        cover: None,
        link: String::new(),
    };
    records(format, &[sample], true).remove(0).into_iter().map(|(k, _)| k).collect()
}

/// The main file of the archive.
pub fn main_file(
    format: Format,
    space: &Space,
    posts: &[Post],
    media: &[Media],
    markdown: bool,
) -> Result<Vec<u8>, String> {
    let pretty = |v: &Value| serde_json::to_vec_pretty(v).map_err(|e| e.to_string());
    match format {
        Format::WordPress => Ok(wxr(space, posts, media).into_bytes()),
        Format::Ghost => pretty(&ghost(space, posts, Timestamp::now())),
        Format::Drupal | Format::Joomla | Format::Json => pretty(&to_json(&records(format, posts, markdown))),
        Format::Csv => to_csv(&records(format, posts, markdown), &header(format)),
        Format::Xml => Ok(to_xml(&records(format, posts, markdown)).into_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn post(slug: &str, published: bool) -> Post {
        Post {
            id: Uuid::new_v4(),
            title: format!("Titolo {slug}"),
            subtitle: Some("Sotto".into()),
            slug: slug.into(),
            locale: "it".into(),
            kind: "article".into(),
            published,
            markdown: "Testo **forte** ]]> fine".into(),
            html: "<p>Testo <strong>forte</strong> ]]&gt; fine</p>".into(),
            published_at: published.then(|| Timestamp::from_unix(1_700_000_000).unwrap()),
            created_at: Timestamp::from_unix(1_690_000_000).unwrap(),
            updated_at: Timestamp::from_unix(1_700_000_100).unwrap(),
            tags: vec!["mare".into(), "Città vecchia".into()],
            category: Some(("Viaggi".into(), "viaggi".into())),
            cover: Some("https://example.com/c.png".into()),
            link: format!("https://example.com/blog/{slug}"),
        }
    }

    fn space() -> Space {
        Space {
            slug: "blog".into(),
            title: "Il <blog>".into(),
            locale: "it".into(),
            link: "https://example.com/blog".into(),
            author_login: "anna".into(),
            author_name: "Anna".into(),
            ..Space::default()
        }
    }

    #[test]
    fn slugs_and_dates() {
        assert_eq!(slugify(" Città vecchia! "), "citt-vecchia");
        assert_eq!(slugify("***"), "term");
        assert_eq!(sql_date(Timestamp::from_unix(1_700_000_000).unwrap()), "2023-11-14 22:13:20");
    }

    #[test]
    fn wxr_has_terms_attachments_and_escaped_text() {
        let media = vec![Media {
            url: "https://example.com/a.png".into(),
            title: String::new(),
            alt: "alt".into(),
            content_type: "image/png".into(),
            file: None,
        }];
        let x = wxr(&space(), &[post("uno", true), post("due", false)], &media);
        assert!(x.contains("<title>Il &lt;blog&gt;</title>"));
        assert!(x.contains("<wp:category_nicename>viaggi</wp:category_nicename>"));
        assert!(x.contains("<wp:tag_slug>citt-vecchia</wp:tag_slug>"));
        // the library image and the cover are attachments 1 and 2; the cover is the thumbnail
        assert!(x.contains("<wp:attachment_url>https://example.com/a.png</wp:attachment_url>"));
        assert!(x.contains("<wp:meta_value><![CDATA[2]]></wp:meta_value>"));
        assert!(x.contains("<wp:status>publish</wp:status>") && x.contains("<wp:status>draft</wp:status>"));
        assert!(x.contains("<content:encoded><![CDATA[<p>Testo"));
        assert_eq!(cdata("a]]>b"), "<![CDATA[a]]]]><![CDATA[>b]]>", "a CDATA end inside the text is split");
        assert!(x.contains("<wp:post_date>2023-11-14 22:13:20</wp:post_date>"));
    }

    #[test]
    fn ghost_puts_the_category_first_among_tags() {
        let v = ghost(&space(), &[post("uno", true)], Timestamp::from_unix(1).unwrap());
        let data = &v["db"][0]["data"];
        assert_eq!(data["posts"][0]["status"], "published");
        assert_eq!(data["tags"].as_array().unwrap().len(), 3);
        let first = data["posts_tags"].as_array().unwrap().iter().find(|t| t["sort_order"] == 0).unwrap();
        let tag = data["tags"].as_array().unwrap().iter().find(|t| t["id"] == first["tag_id"]).unwrap();
        assert_eq!(tag["name"], "Viaggi");
    }

    #[test]
    fn records_follow_the_format() {
        let posts = [post("uno", true)];
        let generic = &records(Format::Csv, &posts, true)[0];
        assert_eq!(generic[2], ("content", "Testo **forte** ]]> fine".into()));
        assert_eq!(&records(Format::Json, &posts, false)[0][2].1, &posts[0].html);
        let drupal = &records(Format::Drupal, &posts, true)[0];
        assert!(drupal.contains(&("path", "/uno".into())) && drupal.contains(&("status", "1".into())));
        let joomla = &records(Format::Joomla, &posts, true)[0];
        assert!(joomla.contains(&("publish_up", "2023-11-14 22:13:20".into())));
        let csv =
            String::from_utf8(to_csv(&records(Format::Csv, &posts, true), &header(Format::Csv)).unwrap()).unwrap();
        assert!(
            csv.starts_with("title,slug,content,excerpt,status,published_at,tags,category,cover_image,locale,kind\n")
        );
        let xml = to_xml(&records(Format::Xml, &posts, false));
        assert!(xml.contains("<slug>uno</slug>") && xml.contains("<content><![CDATA[<p>Testo"));
        let md = to_xml(&records(Format::Xml, &posts, true));
        assert!(md.contains("<content>Testo **forte** ]]&gt; fine</content>"));
    }
}
