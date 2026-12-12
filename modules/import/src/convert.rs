//! Value conversions shared by the parsers: dates, statuses, languages, tags, and HTML to Markdown.

use crate::model::{ContentFormat, SourceStatus};
use noct_core::Timestamp;
use regex::Regex;
use std::sync::LazyLock;
use time::{
    Date, OffsetDateTime, PrimitiveDateTime,
    format_description::well_known::{Rfc2822, Rfc3339},
    macros::format_description,
};

/// A date in the formats found in exports: RFC 3339, RFC 2822 (RSS), `YYYY-MM-DD HH:MM:SS` and
/// `YYYY-MM-DD` (read as UTC), or Unix seconds. Empty and zero dates (`0000-00-00 ...`) give `None`.
pub fn date(raw: &str) -> Option<Timestamp> {
    let s = raw.trim();
    if s.is_empty() || s.starts_with("0000-00-00") {
        return None;
    }
    let odt = if s.bytes().all(|b| b.is_ascii_digit()) && s.len() <= 11 {
        OffsetDateTime::from_unix_timestamp(s.parse().ok()?).ok()?
    } else if let Ok(d) = OffsetDateTime::parse(s, &Rfc3339) {
        d
    } else if let Ok(d) = OffsetDateTime::parse(s, &Rfc2822) {
        d
    } else if let Ok(d) =
        PrimitiveDateTime::parse(s, format_description!("[year]-[month]-[day] [hour]:[minute]:[second]"))
    {
        d.assume_utc()
    } else if let Ok(d) =
        PrimitiveDateTime::parse(s, format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]"))
    {
        d.assume_utc()
    } else if let Ok(d) = Date::parse(s, format_description!("[year]-[month]-[day]")) {
        d.midnight().assume_utc()
    } else {
        return None;
    };
    Timestamp::from_unix(odt.unix_timestamp())
}

/// Status from a free value. Unknown values are drafts: nothing is published by mistake.
pub fn status(raw: &str) -> SourceStatus {
    match raw.trim().to_ascii_lowercase().as_str() {
        "publish" | "published" | "1" | "2" | "true" | "yes" | "active" | "public" | "live" | "future"
        | "scheduled" | "sent" => SourceStatus::Published,
        "trash" | "trashed" | "deleted" | "-2" | "auto-draft" | "inherit" => SourceStatus::Trashed,
        _ => SourceStatus::Draft,
    }
}

/// Two-letter language from `it`, `it-IT`, `it_IT`, `en-GB`...; `*` and anything else give `None`.
pub fn locale(raw: &str) -> Option<String> {
    let head: String = raw.trim().chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    (head.len() == 2).then(|| head.to_ascii_lowercase())
}

/// Tags from a list written as text (`a, b; c|d`), without empty or repeated values.
pub fn split_tags(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in raw.split([',', ';', '|', '\n']) {
        let t = t.trim().trim_start_matches('#').trim();
        if !t.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(t)) {
            out.push(t.to_string());
        }
    }
    out
}

/// Last segment of a path or URL (`/blog/my-post/` -> `my-post`); a plain slug stays as it is.
pub fn slug_of(raw: &str) -> String {
    let s = raw.trim();
    let s = s.split(['?', '#']).next().unwrap_or_default();
    s.split('/').rfind(|p| !p.is_empty()).unwrap_or_default().to_string()
}

static WP_BLOCK_COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<!--\s*/?wp:[^>]*-->").expect("regex"));
static CAPTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)\[caption[^\]]*\](.*?)\[/caption\]").expect("regex"));
static EMBED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\[embed[^\]]*\](.*?)\[/embed\]").expect("regex"));
static DROPPED_SHORTCODES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\[/?(gallery|audio|video|playlist|contact-form-7|contact-form|wpforms|vc_[a-z_]+|et_pb_[a-z_]+)(\s[^\]]*)?\]",
    )
    .expect("regex")
});
static BLOCK_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<(p|div|h[1-6]|ul|ol|blockquote|figure|table|pre)[\s>]").expect("regex"));
static BLANK_LINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{3,}").expect("regex"));

/// WordPress markup that is not HTML: block comments and the common shortcodes (captions and embeds
/// keep their content, form and gallery shortcodes are removed).
pub fn clean_wordpress(html: &str) -> String {
    let s = WP_BLOCK_COMMENT.replace_all(html, "");
    let s = CAPTION.replace_all(&s, "$1");
    let s = EMBED.replace_all(&s, "\n\n$1\n\n");
    DROPPED_SHORTCODES.replace_all(&s, "").into_owned()
}

/// Classic-editor text has no paragraphs: blank lines separate them and a single line break is a
/// `<br>` (what WordPress `wpautop` does). Text that already has block tags is left alone.
pub fn autop(html: &str) -> String {
    if BLOCK_TAG.is_match(html) {
        return html.to_string();
    }
    let normalized = html.replace("\r\n", "\n");
    normalized
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("<p>{}</p>", p.replace('\n', "<br>\n")))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The body of an item as Markdown.
pub fn to_markdown(body: &str, format: ContentFormat) -> String {
    let md = match format {
        ContentFormat::Markdown => body.replace("\r\n", "\n"),
        ContentFormat::Text => body.replace("\r\n", "\n"),
        ContentFormat::Html => {
            let html = autop(body);
            htmd::HtmlToMarkdown::builder()
                .skip_tags(vec!["script", "style", "iframe", "object", "embed", "form", "noscript"])
                .build()
                .convert(&html)
                .unwrap_or_else(|_| strip_tags(&html))
        }
    };
    BLANK_LINES.replace_all(md.trim(), "\n\n").into_owned()
}

/// Plain text of a fragment of HTML (excerpts).
pub fn strip_tags(html: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").expect("regex"));
    let text = TAG.replace_all(html, " ");
    let text = text.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_in_the_export_formats() {
        let expected = Timestamp::from_unix(1_700_000_000);
        assert_eq!(date("1700000000"), expected);
        assert_eq!(date("2023-11-14T22:13:20Z"), expected);
        assert_eq!(date("2023-11-14 22:13:20"), expected);
        assert_eq!(date("Tue, 14 Nov 2023 22:13:20 +0000"), expected);
        assert_eq!(date("2023-11-14"), Timestamp::from_unix(1_699_920_000));
        assert_eq!(date("0000-00-00 00:00:00"), None);
        assert_eq!(date("ieri"), None);
    }

    #[test]
    fn statuses_languages_tags_and_slugs() {
        assert_eq!(status("publish"), SourceStatus::Published);
        assert_eq!(status("1"), SourceStatus::Published);
        assert_eq!(status("0"), SourceStatus::Draft);
        assert_eq!(status("pending"), SourceStatus::Draft);
        assert_eq!(status("trash"), SourceStatus::Trashed);
        assert_eq!(locale("it-IT").as_deref(), Some("it"));
        assert_eq!(locale("EN"), Some("en".into()));
        assert_eq!(locale("*"), None);
        assert_eq!(split_tags("rust, #Web; rust | db"), vec!["rust", "Web", "db"]);
        assert_eq!(slug_of("/blog/il-mio-post/"), "il-mio-post");
        assert_eq!(slug_of("https://example.com/a/b?x=1"), "b");
        assert_eq!(slug_of("plain"), "plain");
    }

    #[test]
    fn wordpress_markup_becomes_markdown() {
        let html = "<!-- wp:paragraph -->Prima riga\nseconda riga\n\nAltro paragrafo<!-- /wp:paragraph -->\n\n\
            [caption id=\"x\"]<img src=\"https://example.com/a.jpg\" alt=\"A\"> Didascalia[/caption]\n\n[gallery ids=\"1,2\"]";
        let md = to_markdown(&clean_wordpress(html), ContentFormat::Html);
        assert!(md.contains("Prima riga"), "{md}");
        assert!(md.contains("Altro paragrafo"), "{md}");
        assert!(md.contains("![A](https://example.com/a.jpg)"), "{md}");
        assert!(!md.contains("gallery") && !md.contains("wp:"), "{md}");
    }

    #[test]
    fn html_with_blocks_and_scripts() {
        let md = to_markdown(
            "<h2>Titolo</h2><p>Testo <strong>forte</strong> e <a href=\"https://example.com\">link</a>.</p><script>alert(1)</script>",
            ContentFormat::Html,
        );
        assert!(md.contains("## Titolo"), "{md}");
        assert!(md.contains("**forte**"), "{md}");
        assert!(md.contains("[link](https://example.com)"), "{md}");
        assert!(!md.contains("alert"), "{md}");
    }
}
