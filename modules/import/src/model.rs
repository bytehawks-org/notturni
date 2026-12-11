//! What an import reads and how it is configured: formats, options, field mapping, items.

use noct_core::Timestamp;
use serde_json::{Map, Value, json};

/// Items read from one file, at most.
pub const MAX_ITEMS: usize = 10_000;
/// Item errors kept in the job report, at most.
pub const MAX_ERRORS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    WordPress,
    Ghost,
    Drupal,
    Joomla,
    Csv,
    Json,
    Xml,
}

impl Format {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "wordpress" | "wxr" => Self::WordPress,
            "ghost" => Self::Ghost,
            "drupal" => Self::Drupal,
            "joomla" => Self::Joomla,
            "csv" => Self::Csv,
            "json" => Self::Json,
            "xml" => Self::Xml,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::WordPress => "wordpress",
            Self::Ghost => "ghost",
            Self::Drupal => "drupal",
            Self::Joomla => "joomla",
            Self::Csv => "csv",
            Self::Json => "json",
            Self::Xml => "xml",
        }
    }

    /// Formats read through a field mapping (generic files and the Drupal and Joomla presets).
    pub fn is_mapped(self) -> bool {
        !matches!(self, Self::WordPress | Self::Ghost)
    }

    /// Default mapping of a preset; `None` for the formats that need none or have no default.
    pub fn preset(self) -> Option<Value> {
        match self {
            // Views Data Export (CSV, JSON or XML) of the content nodes
            Self::Drupal => Some(json!({
                "title": "title", "content": "body", "slug": ["path", "alias"], "status": "status",
                "published_at": ["created", "changed"], "tags": "field_tags", "category": "field_category",
                "cover_image": "field_image", "locale": "langcode",
            })),
            // export of the `#__content` table (phpMyAdmin, CSV, JSON or XML)
            Self::Joomla => Some(json!({
                "title": "title", "slug": "alias", "content": ["introtext", "fulltext"], "status": "state",
                "published_at": ["publish_up", "created"], "tags": "metakey", "locale": "language",
            })),
            _ => None,
        }
    }
}

/// Target fields of a mapping.
pub const TARGETS: &[&str] =
    &["title", "content", "slug", "excerpt", "status", "published_at", "tags", "category", "cover_image", "locale"];

/// Target field -> source fields. With several sources, `content` joins the non-empty values; the other
/// targets take the first non-empty one.
#[derive(Debug, Clone, Default)]
pub struct Mapping(pub Vec<(String, Vec<String>)>);

impl Mapping {
    /// Validates the JSON object sent by the client.
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let obj = v.as_object().ok_or_else(|| noct_core::tr!("import.mapping_invalid"))?;
        let mut out = Vec::new();
        for (target, source) in obj {
            if !TARGETS.contains(&target.as_str()) {
                return Err(noct_core::tr!("import.mapping_target_invalid", target = target));
            }
            let sources: Vec<String> = match source {
                Value::String(s) => vec![s.clone()],
                Value::Array(list) => list.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                Value::Null => continue,
                _ => return Err(noct_core::tr!("import.mapping_invalid")),
            };
            let sources: Vec<String> =
                sources.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.len() <= 200).collect();
            if !sources.is_empty() {
                out.push((target.clone(), sources));
            }
        }
        let has = |t: &str| out.iter().any(|(k, _)| k == t);
        if !has("title") || !has("content") {
            return Err(noct_core::tr!("import.mapping_title_missing"));
        }
        Ok(Self(out))
    }

    pub fn sources(&self, target: &str) -> &[String] {
        self.0.iter().find(|(k, _)| k == target).map(|(_, v)| v.as_slice()).unwrap_or_default()
    }

    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        for (k, v) in &self.0 {
            m.insert(k.clone(), if v.len() == 1 { json!(v[0]) } else { json!(v) });
        }
        Value::Object(m)
    }
}

/// How the text of the generic formats is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentFormat {
    Html,
    Markdown,
    Text,
}

#[derive(Debug, Clone)]
pub struct Options {
    /// `true`: everything becomes a draft; `false`: the source status is kept.
    pub all_drafts: bool,
    /// `true`: a used slug gets a suffix; `false`: the item is skipped.
    pub rename_on_conflict: bool,
    pub import_media: bool,
    /// Pages (WordPress, Ghost) are imported too, as normal items of the Space.
    pub include_pages: bool,
    /// Base for relative image URLs, and the value of `__GHOST_URL__`.
    pub base_url: Option<url::Url>,
    pub content_format: ContentFormat,
    /// Generic JSON: dotted path of the list of records; generic XML: name of the record element.
    pub records: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            all_drafts: false,
            rename_on_conflict: false,
            import_media: true,
            include_pages: false,
            base_url: None,
            content_format: ContentFormat::Html,
            records: None,
        }
    }
}

impl Options {
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let mut o = Self::default();
        let Some(obj) = v.as_object() else {
            return if v.is_null() { Ok(o) } else { Err("not an object".into()) };
        };
        for (k, val) in obj {
            match (k.as_str(), val) {
                (_, Value::Null) => {}
                ("status", Value::String(s)) if s == "keep" || s == "draft" => o.all_drafts = s == "draft",
                ("on_conflict", Value::String(s)) if s == "skip" || s == "rename" => {
                    o.rename_on_conflict = s == "rename"
                }
                ("import_media", Value::Bool(b)) => o.import_media = *b,
                ("include_pages", Value::Bool(b)) => o.include_pages = *b,
                ("base_url", Value::String(s)) if s.is_empty() => {}
                ("base_url", Value::String(s)) => {
                    let u = url::Url::parse(s).map_err(|_| "base_url".to_string())?;
                    if !matches!(u.scheme(), "http" | "https") {
                        return Err("base_url".into());
                    }
                    o.base_url = Some(u);
                }
                ("content_format", Value::String(s)) => {
                    o.content_format = match s.as_str() {
                        "html" => ContentFormat::Html,
                        "markdown" => ContentFormat::Markdown,
                        "text" => ContentFormat::Text,
                        _ => return Err("content_format".into()),
                    }
                }
                ("records", Value::String(s)) if s.len() <= 200 => {
                    o.records = Some(s.trim().to_string()).filter(|s| !s.is_empty())
                }
                (other, _) => return Err(other.to_string()),
            }
        }
        Ok(o)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "status": if self.all_drafts { "draft" } else { "keep" },
            "on_conflict": if self.rename_on_conflict { "rename" } else { "skip" },
            "import_media": self.import_media,
            "include_pages": self.include_pages,
            "base_url": self.base_url.as_ref().map(url::Url::as_str),
            "content_format": match self.content_format {
                ContentFormat::Html => "html",
                ContentFormat::Markdown => "markdown",
                ContentFormat::Text => "text",
            },
            "records": self.records,
        })
    }
}

/// Status of an item in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    Published,
    Draft,
    /// Deleted in the source: not imported.
    Trashed,
}

/// One item read from the source, not yet converted.
#[derive(Debug, Clone)]
pub struct Item {
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub body: String,
    pub body_format: ContentFormat,
    pub status: SourceStatus,
    pub published_at: Option<Timestamp>,
    pub tags: Vec<String>,
    pub category: Option<String>,
    pub cover_url: Option<String>,
    pub locale: Option<String>,
    /// Candidate custom field values (key, raw value), first one wins: only the keys of the fields of the
    /// target Space are applied (module `custom_fields`).
    pub custom_fields: Vec<(String, String)>,
}

/// An item, or the reason why the record cannot become one.
#[derive(Debug, Clone)]
pub enum Entry {
    Item(Box<Item>),
    Invalid { title: String, error: String },
}

/// Everything read from a file.
#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub entries: Vec<Entry>,
    /// Field names found in the records (mapped formats only).
    pub fields: Vec<String>,
    pub warnings: Vec<String>,
}
