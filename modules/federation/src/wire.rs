//! Bodies that one instance sends to another. The answering and the receiving side use these
//! definitions; `api.toml` mirrors them for the OpenAPI document.
//!
//! Receivers must not trust the content: lengths, characters and URLs are the choice of the peer.
//! Unknown fields are ignored, so that fields can be added within a protocol version.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Items of one page of `GET /federation/search/posts`.
pub const MAX_POSTS: i64 = 20;
/// Items of one page of `GET /federation/spaces`.
pub const MAX_SPACES: i64 = 50;
/// Longest search text, in characters.
pub const MAX_QUERY_CHARS: usize = 200;

/// Field limits, in characters.
pub const MAX_TITLE_CHARS: usize = 200;
pub const MAX_SPACE_TITLE_CHARS: usize = 100;
pub const MAX_SLUG_CHARS: usize = 100;
pub const MAX_AUTHOR_CHARS: usize = 100;
pub const MAX_LOCALE_CHARS: usize = 35;
pub const MAX_EXCERPT_CHARS: usize = 300;
/// Longest post URL, in bytes. A post with a longer one is not sent.
pub const MAX_URL_BYTES: usize = 1024;

/// A shared space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteSpace {
    /// `https://<fqdn>/api/v1/federation/spaces/<uuid>`
    pub id: String,
    pub slug: String,
    pub title: String,
    /// `blog` | `wiki` | `docs`
    pub kind: String,
}

/// A search result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemotePost {
    /// `https://<fqdn>/api/v1/federation/posts/<uuid>`
    pub id: String,
    pub space: RemoteSpace,
    pub title: String,
    /// Plain text.
    pub excerpt: String,
    pub author_display_name: String,
    pub locale: String,
    pub published_at: DateTime<Utc>,
    /// Public page of the post on the origin.
    pub url: String,
}
