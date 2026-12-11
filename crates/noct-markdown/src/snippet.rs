//! Snippet short-tags in the Markdown: `[[noct:name]]`, `[[noct:name:value]]` (one positional
//! value) and `[[noct:name:key1=value1,key2=value2]]` (named values).
//!
//! This module only finds and parses the tags, and sanitizes what a snippet produces. Rendering
//! is up to the `snippets` module. Rules:
//!
//! * tags inside code (fenced or indented blocks and inline code) are text, never snippets;
//! * the WYSIWYG editor may save the brackets and other punctuation with a backslash
//!   (`\[\[noct:latest\_posts\]\]`): both forms are accepted, and the canonical form of a tag
//!   is the one without the Markdown escapes (what a reader sees in the rendered text);
//! * a value with `,` or `=` goes between double quotes; `]` and line breaks are not allowed.

use ammonia::Builder;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use regex::Regex;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::LazyLock,
};

/// Longest tag body (after `noct:`), in bytes.
pub const MAX_TAG_LEN: usize = 400;

static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:\\?\[){2}noct:((?:[^\]\[\n\\]|\\[^\n]){1,400}?)(?:\\?\]){2}").expect("regex valida")
});
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9_-]{0,39}$").expect("regex valida"));
static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9_]{0,39}$").expect("regex valida"));

/// Values passed to a snippet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    None,
    /// One value, for the first parameter of the snippet.
    Positional(String),
    /// `key=value` pairs, in order.
    Named(Vec<(String, String)>),
    /// The values cannot be read (for example positional and named mixed together).
    Invalid,
}

/// A tag found in the Markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnippetTag {
    /// Bytes of the tag in the source, escapes included.
    pub range: Range<usize>,
    /// `[[noct:...]]` without the Markdown escapes: the key that ties a tag to its result.
    pub canonical: String,
    /// Snippet name; empty if the name is not valid.
    pub name: String,
    pub args: Args,
}

/// Removes the backslash of the Markdown escapes (`\` before ASCII punctuation).
fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && next.is_ascii_punctuation()
        {
            out.push(next);
            chars.next();
            continue;
        }
        out.push(c);
    }
    out
}

/// Splits on the commas outside double quotes.
fn split_items(rest: &str) -> Option<Vec<String>> {
    let (mut items, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    for c in rest.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            ',' if !quoted => items.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    if quoted {
        return None;
    }
    items.push(cur);
    Some(items)
}

/// Value without the surrounding spaces and double quotes. A quote anywhere else is invalid.
fn unquote(raw: &str) -> Option<String> {
    let v = raw.trim();
    if let Some(inner) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return (!inner.contains('"')).then(|| inner.to_string());
    }
    (!v.contains('"')).then(|| v.to_string())
}

fn parse_args(rest: &str) -> Args {
    let Some(items) = split_items(rest) else { return Args::Invalid };
    let named: Option<Vec<(String, String)>> = items
        .iter()
        .map(|item| {
            let (k, v) = item.split_once('=')?;
            let k = k.trim();
            if !KEY.is_match(k) || k.contains('"') {
                return None;
            }
            Some((k.to_string(), unquote(v)?))
        })
        .collect();
    if let Some(named) = named {
        let mut seen = HashSet::new();
        if named.iter().all(|(k, _)| seen.insert(k.clone())) {
            return Args::Named(named);
        }
        return Args::Invalid;
    }
    if items.len() == 1
        && let Some(v) = unquote(&items[0])
    {
        return Args::Positional(v);
    }
    Args::Invalid
}

/// Parses the body of a tag (the text after `noct:`, without escapes).
pub fn parse_body(body: &str) -> (String, Args) {
    let (name, rest) = match body.split_once(':') {
        Some((n, r)) => (n.trim(), Some(r)),
        None => (body.trim(), None),
    };
    if !NAME.is_match(name) {
        return (String::new(), Args::Invalid);
    }
    let args = match rest {
        None => Args::None,
        Some(r) if r.trim().is_empty() => Args::Invalid,
        Some(r) => parse_args(r),
    };
    (name.to_string(), args)
}

/// Byte ranges of the code (blocks and inline) of the Markdown.
fn code_ranges(markdown: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut open: Option<usize> = None;
    for (event, range) in Parser::new(markdown).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(_)) => open = Some(range.start),
            Event::End(TagEnd::CodeBlock) => {
                out.push(open.take().unwrap_or(range.start)..range.end);
            }
            Event::Code(_) => out.push(range),
            _ => {}
        }
    }
    out
}

/// The snippet tags of the Markdown, in order, outside code.
pub fn find_tags(markdown: &str) -> Vec<SnippetTag> {
    if !markdown.contains("noct:") {
        return Vec::new();
    }
    let code = code_ranges(markdown);
    TAG.captures_iter(markdown)
        .filter_map(|c| {
            let whole = c.get(0)?;
            if code.iter().any(|r| r.start < whole.end() && whole.start() < r.end) {
                return None;
            }
            let body = unescape(&c[1]);
            let (name, args) = parse_body(&body);
            Some(SnippetTag { range: whole.range(), canonical: format!("[[noct:{body}]]"), name, args })
        })
        .collect()
}

/// Replaces each tag outside code with what `f` returns.
pub fn replace_tags(markdown: &str, mut f: impl FnMut(&SnippetTag) -> String) -> String {
    let tags = find_tags(markdown);
    if tags.is_empty() {
        return markdown.to_string();
    }
    let mut out = String::with_capacity(markdown.len());
    let mut last = 0;
    for tag in &tags {
        out.push_str(&markdown[last..tag.range.start]);
        out.push_str(&f(tag));
        last = tag.range.end;
    }
    out.push_str(&markdown[last..]);
    out
}

/// The Markdown without the snippet tags (for excerpts and search text).
pub fn strip_tags(markdown: &str) -> String {
    replace_tags(markdown, |_| String::new())
}

const SNIPPET_TAGS: &[&str] = &[
    "a",
    "abbr",
    "b",
    "blockquote",
    "br",
    "caption",
    "cite",
    "code",
    "dd",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "img",
    "li",
    "ol",
    "p",
    "s",
    "small",
    "span",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "u",
    "ul",
];

/// Sanitizes the HTML produced by a snippet: a wider whitelist than the post body (layout
/// elements and the `class` attribute for the styles of the site), still no scripts, styles,
/// forms, frames or event handlers, and only `http`, `https` and `mailto` URLs. The result is
/// also fit for e-mail (no external CSS or scripts are needed to read it).
pub fn sanitize_html(html: &str) -> String {
    let mut b = Builder::empty();
    b.tags(SNIPPET_TAGS.iter().copied().collect::<HashSet<_>>())
        .generic_attributes(HashSet::from(["class", "title", "lang", "dir"]))
        .tag_attributes(HashMap::from([
            ("a", HashSet::from(["href"])),
            ("img", HashSet::from(["src", "alt", "width", "height", "loading"])),
            ("time", HashSet::from(["datetime"])),
            ("td", HashSet::from(["colspan", "rowspan", "align"])),
            ("th", HashSet::from(["colspan", "rowspan", "align", "scope"])),
            ("table", HashSet::from(["role", "width"])),
        ]))
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .link_rel(Some("noopener noreferrer"));
    b.clean(html).to_string()
}

static HTML_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]*>").expect("regex valida"));
static BLOCK_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)</(p|div|li|tr|h[1-6]|blockquote|figure|figcaption|table|ul|ol|dl|dd|dt)>|<br\s*/?>")
        .expect("regex valida")
});
static BLANKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+").expect("regex valida"));
static NEWLINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n[ \t]*(\n[ \t]*)+").expect("regex valida"));

/// Plain text of (sanitized) snippet HTML: block ends become line breaks, tags are removed and
/// the common entities are decoded. A fallback when a snippet has no text template.
pub fn html_to_text(html: &str) -> String {
    let with_breaks = BLOCK_END.replace_all(html, "\n");
    let text = HTML_TAG.replace_all(&with_breaks, "");
    let decoded = text
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    let compact = BLANKS.replace_all(&decoded, " ");
    NEWLINES.replace_all(compact.trim(), "\n\n").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(pairs: &[(&str, &str)]) -> Args {
        Args::Named(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    #[test]
    fn finds_the_three_forms() {
        let tags = find_tags("A [[noct:latest_posts]] b [[noct:field:isbn]] c [[noct:latest_posts:limit=3,tag=libri]]");
        assert_eq!(tags.len(), 3);
        assert_eq!((tags[0].name.as_str(), &tags[0].args), ("latest_posts", &Args::None));
        assert_eq!(tags[1].args, Args::Positional("isbn".into()));
        assert_eq!(tags[2].args, named(&[("limit", "3"), ("tag", "libri")]));
        assert_eq!(tags[2].canonical, "[[noct:latest_posts:limit=3,tag=libri]]");
    }

    #[test]
    fn accepts_the_escaped_form_of_the_editor() {
        let md = r"Vedi \[\[noct:latest\_posts:limit=2\]\] qui";
        let tags = find_tags(md);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].canonical, "[[noct:latest_posts:limit=2]]");
        assert_eq!(&md[tags[0].range.clone()], r"\[\[noct:latest\_posts:limit=2\]\]");
        assert_eq!(tags[0].args, named(&[("limit", "2")]));
    }

    #[test]
    fn ignores_code() {
        let md = "`[[noct:a]]`\n\n```\n[[noct:b]]\n```\n\n    [[noct:c]]\n\nok [[noct:d]]";
        let tags = find_tags(md);
        assert_eq!(tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["d"]);
    }

    #[test]
    fn quoted_values_keep_commas_and_equals() {
        let tags = find_tags(r#"[[noct:button:url="https://example.com/?a=1,b",label="Leggi, ora"]]"#);
        assert_eq!(tags[0].args, named(&[("url", "https://example.com/?a=1,b"), ("label", "Leggi, ora")]));
        let tags = find_tags(r#"[[noct:field:"a, b"]]"#);
        assert_eq!(tags[0].args, Args::Positional("a, b".into()));
    }

    #[test]
    fn invalid_names_and_args() {
        assert_eq!(parse_body("Bad").0, "");
        assert_eq!(parse_body("x:a,b").1, Args::Invalid);
        assert_eq!(parse_body("x:a=1,a=2").1, Args::Invalid);
        assert_eq!(parse_body("x:").1, Args::Invalid);
        assert_eq!(parse_body(r#"x:"open"#).1, Args::Invalid);
        assert!(find_tags("[[noct:]]").is_empty());
        assert!(find_tags("[[page]] [[noct:x\n]]").is_empty());
    }

    #[test]
    fn replace_and_strip() {
        let md = "a [[noct:x]] b `[[noct:y]]`";
        assert_eq!(replace_tags(md, |t| format!("<{}>", t.name)), "a <x> b `[[noct:y]]`");
        assert_eq!(strip_tags(md), "a  b `[[noct:y]]`");
        assert_eq!(strip_tags("niente"), "niente");
    }

    #[test]
    fn sanitizer_keeps_layout_and_drops_scripts() {
        let html = sanitize_html(
            r#"<div class="noct-x" onclick="x()"><a href="javascript:alert(1)">a</a><a href="https://example.com">b</a><script>alert(1)</script><style>p{}</style><img src="https://example.com/i.jpg" alt="i" onerror="x()"></div>"#,
        );
        assert!(html.contains(r#"<div class="noct-x">"#), "{html}");
        assert!(!html.contains("onclick") && !html.contains("onerror") && !html.contains("javascript"), "{html}");
        assert!(!html.contains("<script") && !html.contains("<style"), "{html}");
        assert!(html.contains(r#"href="https://example.com""#) && html.contains("<img"), "{html}");
    }

    #[test]
    fn html_to_text_keeps_the_lines() {
        let text = html_to_text("<ul><li><a href=\"x\">Uno</a></li><li>Due &amp; tre</li></ul><p>Fine</p>");
        assert_eq!(text, "Uno\nDue & tre\n\nFine");
    }
}
