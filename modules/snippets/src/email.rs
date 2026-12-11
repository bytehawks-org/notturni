//! Inline styles for e-mail. Mail clients ignore the stylesheets of the site, so in a newsletter
//! the classes of the base snippets get the equivalent `style` attribute. The style comes from
//! this table, never from a template: the sanitizer still removes every `style` a snippet writes.

use regex::Regex;
use std::sync::LazyLock;

const STYLES: &[(&str, &str)] = &[
    ("noct-snippet-block", "margin:20px 0;"),
    ("noct-button", "margin:16px 0;border-collapse:separate;"),
    (
        "noct-button-link",
        "display:inline-block;padding:10px 20px;border-radius:6px;background:#222;color:#fff;text-decoration:none;font-weight:bold;",
    ),
    ("noct-latest-media", "font-size:0;line-height:0;"),
    ("noct-media-img", "width:160px;height:160px;object-fit:cover;margin:0 6px 6px 0;border-radius:6px;"),
    ("noct-latest-posts", "padding-left:20px;"),
    ("noct-latest-links", "padding-left:20px;"),
];

static CLASS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"class="([^"]*)""#).expect("regex valida"));

/// Adds the `style` of the known classes after each `class` attribute of sanitized HTML.
pub fn inline_styles(html: &str) -> String {
    CLASS
        .replace_all(html, |c: &regex::Captures| {
            let style: String = c[1]
                .split_whitespace()
                .filter_map(|cls| STYLES.iter().find(|(k, _)| *k == cls).map(|(_, v)| *v))
                .collect();
            if style.is_empty() { c[0].to_string() } else { format!("{} style=\"{style}\"", &c[0]) }
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_classes_get_their_style() {
        let out = inline_styles(r#"<a class="noct-button-link" href="x">a</a><p class="altro">b</p>"#);
        assert!(out.starts_with(r#"<a class="noct-button-link" style="display:inline-block;"#), "{out}");
        assert!(out.contains(r#"<p class="altro">b</p>"#), "{out}");
    }
}
