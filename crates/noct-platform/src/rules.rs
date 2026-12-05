//! Pure rules for the interface texts that administrators can edit.

use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

/// Groups of frontend messages that administrators can rewrite: the home (manifesto, pillars,
/// buttons) and the newsletter sign-up form. Extending the list is a product choice, not only a technical one.
pub const EDITABLE_PREFIXES: &[&str] = &["Home.", "NewsletterSignup."];
pub const MAX_VALUE_CHARS: usize = 2000;
pub const MAX_CHANGES: usize = 200;

static KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9]*(\.[A-Za-z][A-Za-z0-9]*)+$").expect("regex valida"));
static LOCALE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]{2}$").expect("regex valida"));

pub fn validate_text_locale(locale: &str) -> Result<(), String> {
    if LOCALE.is_match(locale) { Ok(()) } else { Err(noct_core::tr!("platform.locale_invalid")) }
}

pub fn validate_key(key: &str) -> Result<(), String> {
    if key.len() > 120 || !KEY.is_match(key) || !EDITABLE_PREFIXES.iter().any(|p| key.starts_with(p)) {
        return Err(noct_core::tr!("platform.key_read_only", key = key));
    }
    Ok(())
}

/// Tags allowed per key: the component that shows that message provides the tag renderer (here the link
/// to the privacy notice). For all other keys, no tag.
pub const RICH_TAGS: &[(&str, &[&str])] = &[("NewsletterSignup.consent", &["privacy"])];

/// The text is shown by an ICU message renderer: braces and angle brackets would break it (or inject
/// markup), so it is plain text, one line, without control characters. Only the tags of
/// `RICH_TAGS` for that key are allowed, well formed (opened and closed, never nested or repeated).
pub fn validate_value(key: &str, value: &str) -> Result<(), String> {
    if value.chars().count() > MAX_VALUE_CHARS {
        return Err(noct_core::tr!("platform.value_too_long", key = key, max = MAX_VALUE_CHARS));
    }
    // an apostrophe before an angle bracket starts a quote in ICU messages
    if value.contains("'<") || value.contains("'>") {
        return Err(noct_core::tr!("platform.value_apostrophe", key = key));
    }
    let tags = RICH_TAGS.iter().find(|(k, _)| *k == key).map_or(&[][..], |(_, t)| *t);
    let mut rest = value.to_string();
    for tag in tags {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        let (o, c) = (rest.matches(&open).count(), rest.matches(&close).count());
        let ordered = rest.find(&open).zip(rest.find(&close)).is_none_or(|(a, b)| a < b);
        if o != c || o > 1 || !ordered {
            return Err(noct_core::tr!("platform.tag_repeated", key = key, tag = tag));
        }
        rest = rest.replace(&open, "").replace(&close, "");
    }
    if rest.chars().any(|c| c.is_control() || matches!(c, '{' | '}' | '<' | '>'))
        || rest.contains("'<")
        || rest.contains("'>")
    {
        return Err(noct_core::tr!("platform.value_plain_text", key = key));
    }
    Ok(())
}

/// The requested changes: `(key, Some(text))` to set, `(key, None)` to restore (value
/// `null` or an empty or whitespace-only string).
pub fn parse_changes(texts: &Value) -> Result<Vec<(String, Option<String>)>, String> {
    let map = texts.as_object().ok_or(noct_core::tr!("platform.texts_not_object"))?;
    if map.is_empty() || map.len() > MAX_CHANGES {
        return Err(noct_core::tr!("platform.changes_range", max = MAX_CHANGES));
    }
    let mut out = Vec::with_capacity(map.len());
    for (key, value) in map {
        validate_key(key)?;
        let value = match value {
            Value::Null => None,
            Value::String(s) if s.trim().is_empty() => None,
            Value::String(s) => {
                validate_value(key, s.trim())?;
                Some(s.trim().to_string())
            }
            _ => return Err(noct_core::tr!("platform.value_text_or_null", key = key)),
        };
        out.push((key.clone(), value));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_editable_groups_and_plain_text_are_accepted() {
        assert!(validate_key("Home.pillars.noAi.title").is_ok());
        assert!(validate_key("NewsletterSignup.title").is_ok());
        for bad in [
            "Home",
            "Home.",
            "Nav.overview",
            "Admin.title",
            "home.title",
            "Home..x",
            "Home.x y",
            "Home.pillars.",
            "../Home.x",
        ] {
            assert!(validate_key(bad).is_err(), "{bad}");
        }
        assert!(validate_value("Home.eyebrow", "Open source · multilingua").is_ok());
        for bad in ["{count} blog", "<b>x</b>", "a\nb", "x\u{0}y", &"x".repeat(2001)] {
            assert!(validate_value("Home.eyebrow", bad).is_err(), "{bad:?}");
        }
        // the privacy link tag is allowed only on the key that expects it, well formed
        let consent = "NewsletterSignup.consent";
        assert!(validate_value(consent, "Accetto la <privacy>informativa</privacy> e l'email").is_ok());
        assert!(validate_value(consent, "Accetto l'informativa").is_ok(), "il tag si può anche togliere");
        for bad in [
            "<privacy>aperto",
            "chiuso</privacy>",
            "<privacy>a</privacy><privacy>b</privacy>",
            "</privacy>x<privacy>",
            "<b>x</b>",
            "l'<privacy>x</privacy>",
        ] {
            assert!(validate_value(consent, bad).is_err(), "{bad}");
        }
        assert!(validate_value("Home.eyebrow", "<privacy>x</privacy>").is_err(), "tag non ammesso su altre chiavi");
        assert!(validate_text_locale("it").is_ok());
        assert!(["", "ita", "IT", "i1"].iter().all(|l| validate_text_locale(l).is_err()));
    }

    #[test]
    fn changes_set_or_restore_and_reject_anything_odd() {
        let ok =
            parse_changes(&json!({"Home.eyebrow": "  Ciao ", "Home.limits": null, "Home.startBlog": "  "})).unwrap();
        assert!(ok.contains(&("Home.eyebrow".to_string(), Some("Ciao".to_string()))));
        assert!(ok.contains(&("Home.limits".to_string(), None)) && ok.contains(&("Home.startBlog".to_string(), None)));
        for bad in [
            json!({}),
            json!([]),
            json!("x"),
            json!({"Home.eyebrow": 3}),
            json!({"Nav.home": "x"}),
            json!({"Home.x": "{y}"}),
        ] {
            assert!(parse_changes(&bad).is_err(), "{bad}");
        }
    }
}
