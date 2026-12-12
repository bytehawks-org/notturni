//! Formats, options and the contents handed to the writers.

use std::collections::BTreeMap;

use noct_core::Timestamp;
use serde_json::{Value, json};
use uuid::Uuid;

/// Format of the exported file. Drupal and Joomla use the field names their import presets read.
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

    /// Name of the main file in the archive.
    pub fn file_name(self) -> &'static str {
        match self {
            Self::WordPress => "wordpress.xml",
            Self::Ghost => "ghost.json",
            Self::Drupal => "drupal.json",
            Self::Joomla => "joomla.json",
            Self::Csv => "posts.csv",
            Self::Json => "posts.json",
            Self::Xml => "posts.xml",
        }
    }

    /// Generic formats: the text can be Markdown or HTML.
    pub fn is_generic(self) -> bool {
        matches!(self, Self::Csv | Self::Json | Self::Xml)
    }
}

/// Options of an export, as stored on the job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Generic formats only; the others always carry HTML.
    pub markdown: bool,
    pub include_drafts: bool,
    pub include_media: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { markdown: true, include_drafts: true, include_media: true }
    }
}

impl Options {
    pub fn to_json(&self) -> Value {
        json!({
            "content_format": if self.markdown { "markdown" } else { "html" },
            "include_drafts": self.include_drafts,
            "include_media": self.include_media,
        })
    }

    /// Reads the stored options; missing keys take the defaults.
    pub fn from_json(v: &Value) -> Self {
        let d = Self::default();
        Self {
            markdown: v.get("content_format").and_then(Value::as_str).map_or(d.markdown, |s| s != "html"),
            include_drafts: v.get("include_drafts").and_then(Value::as_bool).unwrap_or(d.include_drafts),
            include_media: v.get("include_media").and_then(Value::as_bool).unwrap_or(d.include_media),
        }
    }
}

/// The Space being exported.
#[derive(Debug, Clone, Default)]
pub struct Space {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub locale: String,
    /// Absolute address of the Space (empty when the public origin is not configured).
    pub link: String,
    pub author_login: String,
    pub author_name: String,
    /// Keys of the custom fields of the Space (module `custom_fields`), by position.
    pub custom_fields: Vec<String>,
}

/// One post (a translation is a post of its own).
#[derive(Debug, Clone)]
pub struct Post {
    pub id: Uuid,
    pub title: String,
    pub subtitle: Option<String>,
    pub slug: String,
    pub locale: String,
    /// `article` or `wiki`
    pub kind: String,
    /// `published` or `draft` (texts under review count as drafts)
    pub published: bool,
    pub markdown: String,
    pub html: String,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub tags: Vec<String>,
    pub category: Option<(String, String)>,
    pub cover: Option<String>,
    pub link: String,
    /// Values of the custom fields, by key (only the fields with a value).
    pub custom: BTreeMap<String, String>,
}

impl Post {
    /// Date shown as the publication date: the real one, otherwise the creation.
    pub fn date(&self) -> Timestamp {
        self.published_at.unwrap_or(self.created_at)
    }
}

/// An image of the media library.
#[derive(Debug, Clone)]
pub struct Media {
    pub url: String,
    pub title: String,
    pub alt: String,
    pub content_type: String,
    /// Path in the archive, when its file is included.
    pub file: Option<String>,
}
