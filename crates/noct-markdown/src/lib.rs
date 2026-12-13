//! Safe Markdown → HTML. Same contract as v1 (`markdown` + `nh3`): HTML
//! embedded in the source is never trusted, and the result goes through a
//! whitelist of tags, attributes and URL schemes.

use ammonia::Builder;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};
use std::collections::{HashMap, HashSet};

pub mod snippet;

const TAGS: &[&str] = &[
    "p",
    "br",
    "hr",
    "strong",
    "em",
    "s",
    "del",
    "code",
    "pre",
    "a",
    "ul",
    "ol",
    "li",
    "blockquote",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "img",
];
const URL_SCHEMES: &[&str] = &["http", "https", "mailto"];

fn sanitizer() -> Builder<'static> {
    let mut b = Builder::empty();
    b.tags(TAGS.iter().copied().collect::<HashSet<_>>())
        .tag_attributes(HashMap::from([
            ("a", HashSet::from(["href", "title"])),
            ("img", HashSet::from(["src", "alt", "title"])),
        ]))
        .url_schemes(URL_SCHEMES.iter().copied().collect::<HashSet<_>>())
        .link_rel(Some("noopener noreferrer"));
    b
}

/// Rewrites the ```` ```gallery ```` blocks into image lines separated by an
/// empty line, so that each image becomes a normal paragraph with `<img>`.
///
/// A block opens with a ```` ```gallery ```` line and closes with a line
/// ```` ``` ````. A block without a closing line, and every other fence, stay unchanged.
/// The non-empty lines of the block are kept: validating the content is
/// up to the caller (see `noct-posts`).
pub fn expand_gallery_fences(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut lines = markdown.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if !is_gallery_fence(line) {
            out.push_str(line);
            continue;
        }
        // Looks for the closing line without consuming the lines until it finds it.
        let rest: Vec<&str> = lines.clone().collect();
        let Some(close) = rest.iter().position(|l| l.trim_end() == "```") else {
            out.push_str(line);
            continue;
        };
        for item in rest[..close].iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
            out.push_str(item);
            out.push_str("\n\n");
        }
        for _ in 0..=close {
            lines.next();
        }
    }
    out
}

/// Opening line of a gallery block: ```` ```gallery ```` or ```` ```gallery carousel ```` (the second word only
/// chooses how the frontend shows the images; everywhere else the block is the same list of images).
pub fn is_gallery_fence(line: &str) -> bool {
    let Some(info) = line.trim_end().strip_prefix("```") else { return false };
    let mut words = info.split_whitespace();
    words.next() == Some("gallery") && matches!(words.next(), None | Some("carousel")) && words.next().is_none()
}

/// URLs of the images that the Markdown shows, gallery blocks included. Images quoted inside
/// code are not shown, so they are not returned.
pub fn image_urls(markdown: &str) -> Vec<String> {
    let expanded = expand_gallery_fences(markdown);
    Parser::new(&expanded)
        .filter_map(|event| match event {
            Event::Start(Tag::Image { dest_url, .. }) => Some(dest_url.into_string()),
            _ => None,
        })
        .collect()
}

/// The text that the Markdown shows, without markup: raw HTML (with the content of `script` and
/// `style`) and images (with their alternative text) are left out. Entities are decoded, so the
/// result is untrusted text and may contain `<`. Snippet tags (see [`snippet`]) are left out too.
pub fn plain_text(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    let expanded = expand_gallery_fences(&snippet::strip_tags(markdown));
    let mut out = String::new();
    let (mut images, mut hidden) = (0usize, false);
    for event in Parser::new_ext(&expanded, options) {
        match event {
            Event::Start(Tag::Image { .. }) => images += 1,
            Event::End(TagEnd::Image) => images = images.saturating_sub(1),
            Event::InlineHtml(tag) => {
                let tag = tag.to_ascii_lowercase();
                if tag.starts_with("<script") || tag.starts_with("<style") {
                    hidden = true;
                } else if tag.starts_with("</script") || tag.starts_with("</style") {
                    hidden = false;
                }
            }
            Event::Text(text) | Event::Code(text) if images == 0 && !hidden => out.push_str(&text),
            // inline markup does not split words; blocks and line breaks do
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. })
            | Event::End(TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link) => {}
            Event::Start(_) | Event::End(_) | Event::SoftBreak | Event::HardBreak | Event::Rule => out.push(' '),
            _ => {}
        }
    }
    out
}

/// Converts Markdown to HTML and sanitizes it.
pub fn render_safe_html(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    let expanded = expand_gallery_fences(markdown);
    let mut raw = String::new();
    html::push_html(&mut raw, Parser::new_ext(&expanded, options));
    sanitizer().clean(&raw).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_basic_markdown() {
        let html = render_safe_html("# Titolo\n\nUn **testo** con ~~barrato~~ e `codice`.\n\n- a\n- b\n");
        assert!(html.contains("<h1>Titolo</h1>"));
        assert!(
            html.contains("<strong>testo</strong>")
                && html.contains("<del>barrato</del>")
                && html.contains("<code>codice</code>")
        );
        assert!(html.contains("<ul>") && html.contains("<li>a</li>"));
    }

    #[test]
    fn image_urls_cover_galleries_and_skip_code() {
        let md = "![a](https://example.com/a.png \"t\")\n\n```gallery\n![b](/b.png)\n```\n\n`![c](/c.png)`\n\n```\n![d](/d.png)\n```\n";
        assert_eq!(image_urls(md), ["https://example.com/a.png", "/b.png"]);
    }

    #[test]
    fn renders_tables() {
        let html = render_safe_html("| a | b |\n|---|---|\n| 1 | 2 |\n");
        assert!(html.contains("<table>") && html.contains("<th>a</th>") && html.contains("<td>2</td>"));
    }

    #[test]
    fn strips_scripts_handlers_and_dangerous_urls() {
        let html =
            render_safe_html("<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n[x](javascript:alert(1))\n");
        assert!(!html.contains("<script") && !html.contains("alert(1)</script"));
        assert!(!html.contains("onerror"));
        assert!(!html.contains("javascript:"));
    }

    #[test]
    fn links_get_rel_and_keep_allowed_schemes() {
        let html = render_safe_html("[sito](https://example.com) [mail](mailto:a@example.com)");
        assert!(html.contains(r#"href="https://example.com""#) && html.contains(r#"rel="noopener noreferrer""#));
        assert!(html.contains("mailto:a@example.com"));
    }

    #[test]
    fn disallowed_tags_are_removed_but_text_survives() {
        let html = render_safe_html("<div><span>ciao</span></div>");
        assert!(!html.contains("<div") && !html.contains("<span") && html.contains("ciao"));
    }

    #[test]
    fn gallery_fence_renders_each_image() {
        let md = "Intro\n\n```gallery\n![uno](https://example.com/1.jpg)\n![due](https://example.com/2.jpg \"t\")\n![tre](https://example.com/3.jpg)\n```\n\nFine\n";
        let html = render_safe_html(md);
        assert_eq!(html.matches("<img ").count(), 3, "{html}");
        assert!(!html.contains("<pre"), "{html}");
        assert!(!html.contains("!["), "{html}");
        assert!(html.contains(r#"src="https://example.com/2.jpg""#));
        assert!(html.contains("Fine"));
    }

    #[test]
    fn normal_fenced_code_is_unchanged() {
        let md = "```rust\nfn main() {}\n```\n";
        assert_eq!(expand_gallery_fences(md), md);
        let html = render_safe_html(md);
        assert!(html.contains("<pre>") && html.contains("fn main() {}"));
    }

    #[test]
    fn a_carousel_gallery_expands_like_a_grid() {
        let md = "```gallery carousel\n![a](https://example.com/a.jpg)\n![b](https://example.com/b.jpg)\n```\n";
        assert_eq!(expand_gallery_fences(md), "![a](https://example.com/a.jpg)\n\n![b](https://example.com/b.jpg)\n\n");
        assert!(is_gallery_fence("```gallery") && is_gallery_fence("```gallery carousel\n"));
        assert!(
            !is_gallery_fence("```gallery slides")
                && !is_gallery_fence("```gallerytext")
                && !is_gallery_fence(" ```gallery")
        );
    }

    #[test]
    fn gallery_fence_with_other_info_is_untouched() {
        let md = "```gallerytext\n![a](https://example.com/a.jpg)\n```\n";
        assert_eq!(expand_gallery_fences(md), md);
    }

    #[test]
    fn unclosed_gallery_fence_does_not_panic_and_is_kept() {
        let md = "```gallery\n![a](https://example.com/a.jpg)\n";
        assert_eq!(expand_gallery_fences(md), md);
        let html = render_safe_html(md);
        assert!(!html.contains("<img"));
    }

    #[test]
    fn gallery_alt_and_url_are_sanitized() {
        let md = "```gallery\n![<script>alert(1)</script>](javascript:alert(1))\n![x\" onerror=\"alert(2)](https://example.com/b.jpg)\n```\n";
        let html = render_safe_html(md);
        // Alt text is escaped inside the attribute: no live element or handler.
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains(r#"src="javascript"#), "{html}");
        assert!(!html.contains(r#"" onerror"#) && !html.contains("<img onerror"), "{html}");
        assert!(html.contains(r#"src="https://example.com/b.jpg""#), "{html}");
    }

    #[test]
    fn gallery_fence_is_not_rewritten_inside_other_fence_content() {
        // A gallery block without a closing line before another fence must not
        // swallow the rest of the document.
        let md = "```gallery\n![a](https://example.com/a.jpg)\n\n```rust\nlet x = 1;\n```\n";
        let out = expand_gallery_fences(md);
        assert!(out.contains("```rust"), "{out}");
    }
}
