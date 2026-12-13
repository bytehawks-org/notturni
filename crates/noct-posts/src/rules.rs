//! Domain rules of the posts: tags and hashtags, slugs and permalinks, media and links cited in the
//! Markdown, public name of the author, effect of the crawler options. All pure.

use regex::Regex;
use std::sync::LazyLock;

// ---- tags ------------------------------------------------------------------------------------------

pub const MAX_TAGS_PER_POST: usize = 5;
const MAX_TAG_LENGTH: usize = 30;

static TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").expect("regex statica"));
static HASHTAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"#([A-Za-z0-9][A-Za-z0-9_-]{0,29})").expect("regex statica"));

/// Lowercase, without `#`, `_`, and spaces as hyphens; only `[a-z0-9]` with single hyphens.
pub fn normalize_tag(raw: &str) -> Result<String, String> {
    let lowered = raw.trim().trim_start_matches('#').to_lowercase().replace('_', "-");
    let value = lowered.split_whitespace().collect::<Vec<_>>().join("-");
    if value.is_empty() || value.chars().count() > MAX_TAG_LENGTH || !TAG_RE.is_match(&value) {
        return Err(noct_core::tr!("posts.tag_invalid", raw = format!("{raw:?}"), max = MAX_TAG_LENGTH));
    }
    Ok(value)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Hashtags written in the text, normalized and deduplicated in the order they appear. A malformed one
/// (for example too long) is ignored: in free text it is not an explicit choice.
pub fn extract_hashtags(content: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for m in HASHTAG_RE.captures_iter(content) {
        let whole = m.get(0).expect("gruppo 0");
        // `#` preceded by a word character (for example an address or an anchor) is not a hashtag
        if content[..whole.start()].chars().next_back().is_some_and(is_word_char) {
            continue;
        }
        // `](#anchor)`: destination of a Markdown link inside the page (for example the note
        // markers `[1](#nota-1)`), not a hashtag
        if content[..whole.start()].ends_with("](") {
            continue;
        }
        if let Ok(tag) = normalize_tag(&m[1])
            && !seen.contains(&tag)
        {
            seen.push(tag);
        }
    }
    seen
}

/// Strictly validates explicit tags: normalized and deduplicated, in the given order. No cap.
pub fn normalize_tags(raw: &[String]) -> Result<Vec<String>, String> {
    let mut normalized: Vec<String> = Vec::new();
    for value in raw {
        let tag = normalize_tag(value)?;
        if !normalized.contains(&tag) {
            normalized.push(tag);
        }
    }
    Ok(normalized)
}

/// Tags of the dedicated field (strictly validated) plus the hashtags of the text, without duplicates and
/// with a cap of [`MAX_TAGS_PER_POST`]: above it, an explicit error and not a silent truncation.
/// Returns `(normalized manual tags, effective tags)`.
pub fn resolve_tags(manual: &[String], content: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let normalized = normalize_tags(manual)?;
    let mut effective = normalized.clone();
    for tag in extract_hashtags(content) {
        if !effective.contains(&tag) {
            effective.push(tag);
        }
    }
    if effective.len() > MAX_TAGS_PER_POST {
        return Err(noct_core::tr!(
            "posts.tags_too_many",
            max = MAX_TAGS_PER_POST,
            found = effective.len(),
            tags = effective.join(", ")
        ));
    }
    Ok((normalized, effective))
}

/// Like [`resolve_tags`] for data already saved: it does not fail, it truncates at the cap.
pub fn effective_tags(manual: &[String], content: &str) -> Vec<String> {
    let mut out: Vec<String> = manual.to_vec();
    for tag in extract_hashtags(content) {
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    out.truncate(MAX_TAGS_PER_POST);
    out
}

// ---- slugs and permalinks ----------------------------------------------------------------------------------

/// Static segments already used by the frontend under `/{blog_slug}/...`: a slug equal to one of
/// these would be unreachable (the static segment always wins over the dynamic one).
pub const RESERVED_POST_SLUGS: &[&str] = &[
    "archivio",
    "bibliografia",
    "cronologia",
    "link",
    "mappa",
    "media",
    "pagina",
    "pub",
    "search",
    "versioni",
    "wiki",
    "feed.xml",
    "atom.xml",
];

static SLUG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._~-]{0,254}$").expect("regex statica"));

pub fn validate_post_slug(slug: &str) -> Result<(), String> {
    if !SLUG_RE.is_match(slug) {
        return Err(noct_core::tr!("posts.slug_charset"));
    }
    if RESERVED_POST_SLUGS.contains(&slug) {
        return Err(noct_core::tr!("posts.slug_reserved_frontend", slug = slug));
    }
    Ok(())
}

// ---- content warning -----------------------------------------------------------------------------------

/// Vocabulary of the "Add a content warning" modal (Bluesky style).
pub const SENSITIVITY_CATEGORIES: &[&str] = &["suggestive", "nudity", "explicit", "other"];

pub fn validate_categories(categories: &[String]) -> Result<Vec<String>, String> {
    let bad: Vec<&str> =
        categories.iter().map(String::as_str).filter(|c| !SENSITIVITY_CATEGORIES.contains(c)).collect();
    if !bad.is_empty() {
        return Err(noct_core::tr!("posts.categories_invalid", categories = bad.join(", ")));
    }
    let mut out: Vec<String> = Vec::new();
    for c in categories {
        if !out.contains(c) {
            out.push(c.clone());
        }
    }
    Ok(out)
}

// ---- media and links in the Markdown --------------------------------------------------------------------

// A URL can contain one level of balanced parentheses (for example Wikipedia `.../Esempio_(disambigua)`).
// The `regex` engine runs in linear time: no risk of catastrophic backtracking.
const URL_PATTERN: &str = r"[^\s()]+(?:\([^\s()]*\)[^\s()]*)*";

static IMAGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r#"!\[([^\]]*)\]\(\s*({URL_PATTERN})(?:\s+"([^"]*)")?\s*\)"#)).expect("regex statica")
});
static LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r#"\[([^\]]*)\]\(\s*({URL_PATTERN})(?:\s+"([^"]*)")?\s*\)"#)).expect("regex statica")
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaRef {
    pub position: i32,
    pub url: String,
    pub alt_text: String,
    pub categories: Vec<String>,
    /// Separate from `categories`: flagged by automoderation alone, it has an empty `categories`.
    pub is_sensitive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRef {
    pub position: i32,
    pub url: String,
    pub link_text: String,
}

/// Markdown `title` of the image: absent, `sensitive` or `sensitive:cat1,cat2`.
fn sensitivity(title: Option<&str>) -> (Vec<String>, bool) {
    let Some(title) = title.filter(|t| t.starts_with("sensitive")) else {
        return (Vec::new(), false);
    };
    let cats = title
        .split_once(':')
        .map(|(_, raw)| raw)
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|c| SENSITIVITY_CATEGORIES.contains(c))
        .map(str::to_string)
        .collect();
    (cats, true)
}

pub fn extract_media(content: &str) -> Vec<MediaRef> {
    IMAGE_RE
        .captures_iter(content)
        .enumerate()
        .map(|(i, m)| {
            let (categories, is_sensitive) = sensitivity(m.get(3).map(|t| t.as_str()));
            MediaRef { position: i as i32, url: m[2].to_string(), alt_text: m[1].to_string(), categories, is_sensitive }
        })
        .collect()
}

/// Excludes the images and the internal note markers (`#nota-n`), which are not cited links.
/// The position counts the real links, including those excluded for the anchor.
pub fn extract_links(content: &str) -> Vec<LinkRef> {
    let is_image = |start: usize| content[..start].ends_with('!');
    LINK_RE
        .captures_iter(content)
        .filter(|m| !is_image(m.get(0).expect("gruppo 0").start()))
        .enumerate()
        .filter(|(_, m)| !m[2].starts_with('#'))
        .map(|(i, m)| LinkRef { position: i as i32, url: m[2].to_string(), link_text: m[1].to_string() })
        .collect()
}

// ---- image galleries -----------------------------------------------------------------------------

/// Maximum number of images in a ```` ```gallery ```` block.
pub const MAX_GALLERY_IMAGES: usize = 10;

/// Rejects a ```` ```gallery ```` block with more than [`MAX_GALLERY_IMAGES`] image lines.
/// The other code fences are not checked. A block that is not closed runs to the
/// end of the content. Lines that are not images are not counted.
pub fn validate_galleries(content: &str) -> Result<(), String> {
    // `None` outside any block; `Some(is_gallery)` inside a fenced block
    let mut open: Option<bool> = None;
    let mut images = 0usize;
    for line in content.lines() {
        let trimmed = line.trim();
        match open {
            Some(is_gallery) => {
                if trimmed.starts_with("```") {
                    open = None;
                } else if is_gallery && IMAGE_RE.is_match(line) {
                    images += 1;
                }
            }
            None => {
                if let Some(info) = trimmed.strip_prefix("```") {
                    // ```gallery or ```gallery carousel (same check as noct_markdown::is_gallery_fence)
                    let words: Vec<&str> = info.split_whitespace().collect();
                    open = Some(matches!(words.as_slice(), ["gallery"] | ["gallery", "carousel"]));
                    images = 0;
                }
            }
        }
        if open == Some(true) && images > MAX_GALLERY_IMAGES {
            return Err(noct_core::tr!("posts.gallery_too_many", max = MAX_GALLERY_IMAGES, found = images));
        }
    }
    Ok(())
}

// ---- public name of the author ------------------------------------------------------------------------

/// Profile data from which the personal name derives.
#[derive(Debug, Clone, Default)]
pub struct UserNames {
    pub username: String,
    pub display_name: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    /// `username` | `full_name` | `display_name` | `verified_domain`
    pub style: String,
    /// Verified personal domain (`custom_domains` module)
    pub verified_domain: Option<String>,
}

/// Optional subtitle: trimmed; empty or blank becomes `None` (stored as NULL). The length limit
/// (255 characters) is checked by the generated request validation, not here.
pub fn normalize_subtitle(s: Option<&str>) -> Option<String> {
    s.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

fn non_empty(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

/// Name chosen by the user to sign their posts, based on the profile preference.
pub fn personal_display_name(user: &UserNames) -> String {
    match user.style.as_str() {
        "full_name" => {
            let full = [non_empty(&user.first_name), non_empty(&user.last_name)]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");
            if full.is_empty() { user.username.clone() } else { full }
        }
        "display_name" => non_empty(&user.display_name).unwrap_or(&user.username).to_string(),
        // without a verified domain (removed or never verified) the user signs with the username
        "verified_domain" => non_empty(&user.verified_domain).unwrap_or(&user.username).to_string(),
        _ => user.username.clone(),
    }
}

/// Public name of an author on a blog: the alias of their membership wins, then the name
/// set by the blog, then the profile preference. There is no value per single post.
pub fn pick_display_name(membership_alias: Option<&str>, blog_default: Option<&str>, user: &UserNames) -> String {
    membership_alias
        .filter(|s| !s.is_empty())
        .or(blog_default.filter(|s| !s.is_empty()))
        .map(str::to_string)
        .unwrap_or_else(|| personal_display_name(user))
}

// ---- crawler options -------------------------------------------------------------------------------

/// An excluded blog is not reopened by the override of a post.
pub fn effective_flag(blog: bool, post: Option<bool>) -> bool {
    blog && post.unwrap_or(blog)
}

/// Nature of a new post (`article` or `wiki`) from the Space type, the integrated wiki switch and the
/// requested value. Wiki and docs Spaces hold only wiki pages; a blog holds articles, and also wiki
/// pages when its integrated wiki is on.
pub fn resolve_content_kind(
    space_kind: &str,
    wiki_enabled: bool,
    requested: Option<&str>,
) -> Result<&'static str, String> {
    match (space_kind, requested) {
        ("blog", None | Some("article")) => Ok("article"),
        ("blog", Some("wiki")) if wiki_enabled => Ok("wiki"),
        ("blog", Some("wiki")) => Err(noct_core::tr!("posts.wiki_not_enabled")),
        (_, None | Some("wiki")) => Ok("wiki"),
        (_, Some("article")) => Err(noct_core::tr!("posts.wiki_space_pages_only")),
        (_, Some(_)) => Err(noct_core::tr!("posts.content_kind_invalid")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn tags_are_normalized_strictly() {
        assert_eq!(normalize_tag("  #Rust_Lang ").unwrap(), "rust-lang");
        assert_eq!(normalize_tag("due  parole").unwrap(), "due-parole");
        for bad in ["", "#", "a--b", "-a", "a-", "è", "a/b", &"x".repeat(31)] {
            assert!(normalize_tag(bad).is_err(), "{bad:?}");
        }
        assert!(normalize_tag(&"x".repeat(30)).is_ok());
    }

    #[test]
    fn hashtags_come_from_text_but_not_from_words_or_anchors() {
        let text = "Ciao #Rust e #web-dev, ma non a#b né https://x.org/p#ancora né #rust di nuovo, né #-no";
        assert_eq!(extract_hashtags(text), ["rust", "web-dev"]);
        assert_eq!(extract_hashtags("#".repeat(3).as_str()), Vec::<String>::new());
        // too long: ignored without failing the save
        assert!(extract_hashtags(&format!("#{}", "a".repeat(40))).len() <= 1);
        assert_eq!(extract_hashtags("nota[1](#nota-1) e #vero"), ["vero"]);
        assert_eq!(extract_hashtags("inizio #uno\n#due\t#tre"), ["uno", "due", "tre"]);
    }

    #[test]
    fn tag_union_is_capped_with_an_explicit_error() {
        let (manual, effective) = resolve_tags(&s(&["Uno", "#due", "uno"]), "testo #tre #due").unwrap();
        assert_eq!(manual, ["uno", "due"]);
        assert_eq!(effective, ["uno", "due", "tre"]);
        let err = resolve_tags(&s(&["a", "b", "c"]), "#d #e #f").unwrap_err();
        assert!(err.contains("Massimo 5") && err.contains("a, b, c, d, e, f"), "{err}");
        assert!(resolve_tags(&s(&["non valido!"]), "").is_err());
        // data already saved: truncated without error
        assert_eq!(effective_tags(&s(&["a", "b", "c"]), "#d #e #f").len(), 5);
    }

    #[test]
    fn post_slugs_are_url_safe_and_not_reserved() {
        for ok in ["ciao-mondo", "Post_1", "v1.2", "a", "x~y"] {
            assert!(validate_post_slug(ok).is_ok(), "{ok}");
        }
        for bad in ["", "ciao mondo", "a/b", "../x", "-inizio", ".nascosto", "è", "a?b", "a#b", &"x".repeat(256)] {
            assert!(validate_post_slug(bad).is_err(), "{bad:?}");
        }
        for reserved in RESERVED_POST_SLUGS {
            assert!(validate_post_slug(reserved).unwrap_err().contains("riservato"), "{reserved}");
        }
    }

    #[test]
    fn categories_are_checked_and_deduplicated() {
        assert_eq!(validate_categories(&s(&["nudity", "other", "nudity"])).unwrap(), ["nudity", "other"]);
        assert!(validate_categories(&s(&["nudity", "boh"])).unwrap_err().contains("boh"));
        assert!(validate_categories(&[]).unwrap().is_empty());
    }

    #[test]
    fn media_are_extracted_with_their_warnings() {
        let md = r#"Testo ![un gatto](https://x.org/a.png) e ![nudo](https://x.org/b.jpg "sensitive:nudity,boh,explicit")
poi ![auto](https://x.org/c.webp "sensitive") e ![](https://x.org/d.gif)
![wiki](https://it.wikipedia.org/wiki/Gatto_(animale) "titolo qualunque") ![vuota]()"#;
        let m = extract_media(md);
        assert_eq!(m.len(), 5, "{m:?}");
        assert_eq!(
            (m[0].url.as_str(), m[0].alt_text.as_str(), m[0].is_sensitive),
            ("https://x.org/a.png", "un gatto", false)
        );
        assert_eq!(m[1].categories, ["nudity", "explicit"], "le categorie sconosciute sono scartate");
        assert!(m[1].is_sensitive);
        assert!(m[2].is_sensitive && m[2].categories.is_empty(), "segnalata dalla sola automoderazione");
        assert_eq!(m[3].alt_text, "");
        assert_eq!(m[4].url, "https://it.wikipedia.org/wiki/Gatto_(animale)");
        assert!(!m[4].is_sensitive);
        assert_eq!(m.iter().map(|x| x.position).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn links_exclude_images_and_note_anchors_but_count_positions() {
        let md = "[uno](https://a.org) ![img](https://b.org/i.png) testo[^1] [nota](#nota-1) [tre](https://c.org \"titolo\") [vuoto]()";
        let l = extract_links(md);
        let urls: Vec<_> = l.iter().map(|x| x.url.as_str()).collect();
        assert_eq!(urls, ["https://a.org", "https://c.org"]);
        assert_eq!(l.iter().map(|x| x.position).collect::<Vec<_>>(), [0, 2], "l'ancora occupa la posizione 1");
        assert_eq!(l[0].link_text, "uno");
        // two adjacent links and an image right before a link
        let adj = extract_links("[a](https://1.org)[b](https://2.org) ![i](https://3.org)[c](https://4.org)");
        assert_eq!(
            adj.iter().map(|x| x.url.as_str()).collect::<Vec<_>>(),
            ["https://1.org", "https://2.org", "https://4.org"]
        );
    }

    fn gallery(n: usize) -> String {
        let items: String = (0..n).map(|i| format!("![foto {i}](https://example.com/{i}.jpg)\n")).collect();
        format!("```gallery\n{items}```\n")
    }

    #[test]
    fn gallery_with_ten_images_is_accepted_and_eleven_rejected() {
        assert!(validate_galleries(&gallery(10)).is_ok());
        let err = validate_galleries(&gallery(11)).unwrap_err();
        assert!(err.contains("10"), "{err}");
    }

    #[test]
    fn a_carousel_gallery_has_the_same_limit() {
        let carousel = gallery(11).replacen("```gallery", "```gallery carousel", 1);
        assert!(validate_galleries(&carousel).is_err());
        assert!(validate_galleries(&gallery(10).replacen("```gallery", "```gallery carousel", 1)).is_ok());
    }

    #[test]
    fn gallery_limit_is_per_block() {
        let two = format!("{}\nTesto.\n\n{}", gallery(6), gallery(6));
        assert!(validate_galleries(&two).is_ok());
    }

    #[test]
    fn gallery_with_one_image_is_accepted() {
        assert!(validate_galleries(&gallery(1)).is_ok());
    }

    #[test]
    fn non_gallery_fence_is_not_checked() {
        let text = format!("```text\n{}```\n", "![x](https://example.com/x.jpg)\n".repeat(12));
        assert!(validate_galleries(&text).is_ok());
    }

    #[test]
    fn unclosed_gallery_counts_until_end_of_content() {
        let open = gallery(11).trim_end().trim_end_matches("```").to_string();
        assert!(validate_galleries(&open).is_err());
        let ok = gallery(10).trim_end().trim_end_matches("```").to_string();
        assert!(validate_galleries(&ok).is_ok());
    }

    #[test]
    fn non_image_lines_in_gallery_are_not_counted() {
        let mut text = String::from("```gallery\n");
        text.push_str(&"Didascalia senza immagine\n".repeat(12));
        text.push_str("![a](https://example.com/a.jpg)\n```\n");
        assert!(validate_galleries(&text).is_ok());
    }

    #[test]
    fn extract_media_still_returns_gallery_images_in_order_with_sensitivity() {
        let text = "Intro\n```gallery\n![uno](https://example.com/1.jpg)\n![due](https://example.com/2.jpg \"sensitive:nudity\")\n![tre](https://example.com/3.jpg)\n```\n";
        let m = extract_media(text);
        assert_eq!(
            m.iter().map(|x| x.url.as_str()).collect::<Vec<_>>(),
            ["https://example.com/1.jpg", "https://example.com/2.jpg", "https://example.com/3.jpg"]
        );
        assert_eq!(m.iter().map(|x| x.position).collect::<Vec<_>>(), [0, 1, 2]);
        assert!(!m[0].is_sensitive && m[1].is_sensitive && !m[2].is_sensitive);
        assert_eq!(m[1].categories, ["nudity"]);
    }

    #[test]
    fn pathological_input_is_linear() {
        let t = std::time::Instant::now();
        let evil = "![](".repeat(40_000);
        assert!(extract_media(&evil).is_empty());
        assert!(extract_links(&format!("[x]({}", "a".repeat(100_000))).is_empty());
        assert!(t.elapsed().as_secs() < 2, "regex lineari");
    }

    #[test]
    fn author_name_precedence() {
        let user = UserNames {
            username: "anna".into(),
            display_name: Some("Anna B.".into()),
            first_name: Some("Anna".into()),
            last_name: Some("Bianchi".into()),
            style: "full_name".into(),
            verified_domain: Some("anna.example.org".into()),
        };
        assert_eq!(pick_display_name(Some("Firma"), Some("Blog"), &user), "Firma");
        assert_eq!(pick_display_name(None, Some("Blog"), &user), "Blog");
        assert_eq!(pick_display_name(Some(""), Some(""), &user), "Anna Bianchi");
        let signed_with_domain = UserNames { style: "verified_domain".into(), ..user.clone() };
        assert_eq!(personal_display_name(&signed_with_domain), "anna.example.org");
        let lost_domain = UserNames { verified_domain: None, ..signed_with_domain };
        assert_eq!(personal_display_name(&lost_domain), "anna", "senza dominio verificato si torna allo username");
        let mut u = user.clone();
        u.style = "display_name".into();
        assert_eq!(personal_display_name(&u), "Anna B.");
        u.display_name = None;
        assert_eq!(personal_display_name(&u), "anna", "senza nome visualizzato ricade sullo username");
        u.style = "username".into();
        assert_eq!(personal_display_name(&u), "anna");
        u.style = "full_name".into();
        u.first_name = None;
        u.last_name = Some("  ".into());
        assert_eq!(personal_display_name(&u), "anna");
    }

    #[test]
    fn a_closed_blog_cannot_be_reopened_by_a_post() {
        assert!(effective_flag(true, None));
        assert!(!effective_flag(true, Some(false)));
        assert!(effective_flag(true, Some(true)));
        assert!(!effective_flag(false, Some(true)), "l'override del post non riapre un blog escluso");
        assert!(!effective_flag(false, None));
    }

    #[test]
    fn subtitle_is_trimmed_and_blank_means_none() {
        assert_eq!(normalize_subtitle(None), None);
        assert_eq!(normalize_subtitle(Some("  ")), None);
        assert_eq!(normalize_subtitle(Some("")), None);
        assert_eq!(normalize_subtitle(Some(" Foo ")), Some("Foo".to_string()));
    }

    #[test]
    fn subtitle_length_limit_counts_chars() {
        let ok = "è".repeat(255);
        assert_eq!(normalize_subtitle(Some(&ok)).map(|v| v.chars().count()), Some(255));
    }

    #[test]
    fn content_kind_follows_the_space() {
        assert_eq!(resolve_content_kind("blog", false, None), Ok("article"));
        assert_eq!(resolve_content_kind("blog", true, None), Ok("article"));
        assert_eq!(resolve_content_kind("blog", true, Some("wiki")), Ok("wiki"));
        assert!(resolve_content_kind("blog", false, Some("wiki")).is_err());
        assert_eq!(resolve_content_kind("wiki", false, None), Ok("wiki"));
        assert_eq!(resolve_content_kind("docs", true, Some("wiki")), Ok("wiki"));
        assert!(resolve_content_kind("docs", true, Some("article")).is_err());
        assert!(resolve_content_kind("blog", true, Some("page")).is_err());
    }
}
