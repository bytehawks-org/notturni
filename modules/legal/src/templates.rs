//! Templates shipped with the platform. The text follows the installed version until the administrator
//! edits it; languages without a template (added translations) start from a copy of another language.

pub const DOCS: [&str; 2] = ["privacy", "cookie"];
pub const TEMPLATE_LOCALES: [&str; 2] = ["it", "en"];

/// Address of the published page (`/p/{slug}`): fixed, because other site texts link to it.
pub fn slug(doc: &str) -> Option<&'static str> {
    match doc {
        "privacy" => Some("privacy"),
        "cookie" => Some("cookie-policy"),
        _ => None,
    }
}

/// `(title, text)` of the template per document and language.
pub fn template(doc: &str, locale: &str) -> Option<(&'static str, &'static str)> {
    match (doc, locale) {
        ("privacy", "it") => Some(("Informativa sulla privacy", include_str!("../templates/privacy.it.md"))),
        ("privacy", "en") => Some(("Privacy policy", include_str!("../templates/privacy.en.md"))),
        ("cookie", "it") => Some(("Cookie policy", include_str!("../templates/cookie.it.md"))),
        ("cookie", "en") => Some(("Cookie policy", include_str!("../templates/cookie.en.md"))),
        _ => None,
    }
}
