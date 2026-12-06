//! Searches and space lists answered to linked instances (design sections 5 and 10).
//!
//! Only the local database is read: nothing is forwarded to other instances. The search text can be
//! personal data and is never logged.

use crate::{
    inbound::verify_peer,
    jobs,
    links::State,
    peers::{self, clean_text},
    spaces::{shared_posts_condition, shared_spaces_condition},
    store,
    wire::*,
};
use chrono::{DateTime, Utc};
use noct_core::{ApiError, AppState, RouteCtx, http::outbound::Url, permalink::Permalinks};
use noct_posts::rules::{UserNames, pick_display_name};
use sqlx::{FromRow, Postgres, Transaction};
use std::time::Duration;
use uuid::Uuid;

/// Longest wait for the state of an own request before a search of its receiver is answered. With the
/// query, it must leave room in the 2 seconds that a caller waits.
const CONFIRM_WAIT: Duration = Duration::from_secs(1);

/// Offsets beyond these give an empty page without a query.
const MAX_POST_OFFSET: i64 = 1000;
const MAX_SPACE_OFFSET: i64 = 10_000;
/// Longest run of one query; shorter than the time a caller waits.
const STATEMENT_TIMEOUT: &str = "SET LOCAL statement_timeout = '1500ms'";
/// Characters of the Markdown source that can feed an excerpt.
const EXCERPT_SOURCE_CHARS: i32 = 20_000;

/// Authenticates the caller and requires an effective link in which this instance shares with it.
///
/// The receiver of a request may search before this instance has learned that it accepted. In that
/// case the state of the pending request is asked first, within [`CONFIRM_WAIT`].
async fn linked_peer(ctx: &RouteCtx) -> Result<(), ApiError> {
    let peer = verify_peer(ctx).await?;
    let st = &ctx.state;
    if shares_with(st, &peer.fqdn).await? {
        return Ok(());
    }
    let open = store::open_of_peer(&mut *st.db.acquire().await?, &peer.fqdn).await?;
    if let Some(row) = open
        && row.link()?.state == State::PendingOut
    {
        // on timeout the task goes on, and a later search finds its result
        let check = jobs::confirm_in_background(st.clone(), row.id);
        if tokio::time::timeout(CONFIRM_WAIT, check).await.is_ok() && shares_with(st, &peer.fqdn).await? {
            return Ok(());
        }
    }
    Err(ApiError::forbidden(noct_core::tr!("federation.link_inactive")).with_code("link_inactive"))
}

async fn shares_with(st: &AppState, fqdn: &str) -> Result<bool, ApiError> {
    let links = store::effective_links(st).await?;
    Ok(links.iter().any(|l| l.share_out && l.peer_fqdn == fqdn))
}

fn invalid(detail: impl Into<String>) -> ApiError {
    ApiError::bad_request(detail).with_code("invalid_request")
}

/// A numeric parameter, clamped to `min..`; unknown parameters are ignored, as in local routes.
fn number(ctx: &RouteCtx, name: &str, default: i64, min: i64) -> Result<i64, ApiError> {
    match ctx.query.get(name) {
        None => Ok(default),
        Some(raw) => {
            raw.parse::<i64>().map(|n| n.max(min)).map_err(|_| invalid(noct_core::tr!("federation.integer_invalid")))
        }
    }
}

async fn bounded(st: &AppState) -> Result<Transaction<'static, Postgres>, ApiError> {
    let mut tx = st.db.begin().await?;
    sqlx::query(STATEMENT_TIMEOUT).execute(&mut *tx).await?;
    Ok(tx)
}

/// A cancelled query (timeout) is a temporary condition, not an internal error.
fn query_error(e: sqlx::Error) -> ApiError {
    if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("57014") {
        ApiError::new(503, noct_core::tr!("federation.unavailable")).with_code("federation_unavailable")
    } else {
        e.into()
    }
}

/// One line of clean text with at most `max` characters.
fn text(raw: &str, max: usize) -> String {
    let words: Vec<String> = raw.split_whitespace().map(clean_text).filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(max).collect::<String>().trim_end().to_string()
}

/// Words that carry the address of a file or page, or leftovers of Markdown links.
fn is_address(word: &str) -> bool {
    let w = word.to_ascii_lowercase();
    let image = [".avif", ".bmp", ".gif", ".heic", ".jpeg", ".jpg", ".png", ".svg", ".tif", ".webp"];
    w.contains("://")
        || w.contains("](")
        || w.contains(";base64,")
        || w.contains("data:image")
        || w.starts_with("//")
        || (w.contains('/') && image.iter().any(|ext| w.contains(ext)))
}

/// Plain text of a Markdown source: no HTML, angle brackets, image or link addresses, control or
/// direction characters; at most [`MAX_EXCERPT_CHARS`] characters.
fn excerpt(markdown: &str) -> String {
    let plain = noct_markdown::plain_text(markdown);
    let words: Vec<String> = plain
        .split_whitespace()
        // cleaned first, so that invisible characters cannot hide an address or a tag
        .map(|w| clean_text(w).replace(['<', '>'], ""))
        .filter(|w| !w.is_empty() && !is_address(w))
        .collect();
    text(&words.join(" "), MAX_EXCERPT_CHARS)
}

/// The URLs of this instance. They always use the configured name: a custom domain or a subdomain of
/// a space never appears.
struct Urls {
    base: Url,
    fqdn: String,
}

impl Urls {
    fn new(st: &AppState) -> Result<Self, ApiError> {
        let fqdn = st.config.instance_fqdn.clone();
        // plain http only with the development switch
        let scheme = if peers::allow_private(st) { "http" } else { "https" };
        let base = Url::parse(&format!("{scheme}://{fqdn}/")).map_err(ApiError::internal)?;
        let authority = match (base.host_str(), base.port()) {
            (Some(host), Some(port)) => format!("{host}:{port}"),
            (Some(host), None) => host.to_string(),
            (None, _) => String::new(),
        };
        if authority != fqdn || !base.username().is_empty() || base.password().is_some() {
            return Err(ApiError::internal("the instance name is not usable in a URL"));
        }
        Ok(Self { base, fqdn })
    }

    /// The identifier of a space or post (design section 2). It is always `https`.
    fn id(&self, collection: &str, id: Uuid) -> String {
        format!("https://{}/api/v1/federation/{collection}/{id}", self.fqdn)
    }

    /// The public page at `path`, or `None` if the path would not be kept as it is.
    fn page(&self, path: &str) -> Option<String> {
        if !path.starts_with('/') || path.contains('\\') || path.split('/').any(|s| s == "." || s == "..") {
            return None;
        }
        let mut url = self.base.clone();
        url.set_path(path);
        Some(url.to_string()).filter(|u| u.len() <= MAX_URL_BYTES)
    }

    fn space(&self, row: SpaceRow) -> RemoteSpace {
        RemoteSpace {
            id: self.id("spaces", row.space_id),
            slug: text(&row.space_slug, MAX_SLUG_CHARS),
            title: text(&row.space_title, MAX_SPACE_TITLE_CHARS),
            kind: row.space_kind,
        }
    }
}

#[derive(FromRow)]
struct SpaceRow {
    space_id: Uuid,
    space_slug: String,
    space_title: String,
    space_kind: String,
}

const SPACE_COLUMNS: &str =
    "b.id AS space_id, b.slug AS space_slug, b.title AS space_title, b.kind::text AS space_kind";

#[derive(FromRow)]
struct PostRow {
    #[sqlx(flatten)]
    space: SpaceRow,
    id: Uuid,
    title: String,
    slug: String,
    source: String,
    locale: String,
    published_at: DateTime<Utc>,
    stored_author: String,
    membership_alias: Option<String>,
    blog_author: Option<String>,
    username: Option<String>,
    display_name: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    style: Option<String>,
    verified_domain: Option<String>,
}

impl PostRow {
    /// The name that the public view of the post shows (`noct_posts::render`).
    fn author(&self) -> String {
        match (&self.username, &self.style) {
            (Some(username), Some(style)) => pick_display_name(
                self.membership_alias.as_deref(),
                self.blog_author.as_deref(),
                &UserNames {
                    username: username.clone(),
                    display_name: self.display_name.clone(),
                    first_name: self.first_name.clone(),
                    last_name: self.last_name.clone(),
                    style: style.clone(),
                    verified_domain: self.verified_domain.clone(),
                },
            ),
            _ => self.stored_author.clone(),
        }
    }
}

pub async fn search_shared_posts(ctx: RouteCtx) -> Result<Vec<RemotePost>, ApiError> {
    linked_peer(&ctx).await?;
    let q = ctx.query.get("q").map(|q| q.trim()).unwrap_or_default();
    if q.is_empty() || q.chars().count() > MAX_QUERY_CHARS || q.chars().any(char::is_control) {
        return Err(invalid("`q` must have 1 to 200 characters."));
    }
    let limit = number(&ctx, "limit", MAX_POSTS, 1)?.min(MAX_POSTS);
    let offset = number(&ctx, "offset", 0, 0)?;
    if offset > MAX_POST_OFFSET {
        return Ok(Vec::new());
    }
    // `%`, `_` and `\` of the text are literal characters
    let needle = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let st = &ctx.state;
    let condition = shared_posts_condition(st).await?;
    let urls = Urls::new(st)?;
    let links = Permalinks::load(st).await?;
    let mut tx = bounded(st).await?;
    // a post without a publication date cannot be ordered by the receiver: it is not sent
    let rows: Vec<PostRow> = sqlx::query_as(&format!(
        "SELECT {SPACE_COLUMNS}, p.id, p.title, p.slug, left(p.content, $4) AS source, p.locale, p.published_at,
                p.author_display_name AS stored_author, m.author_display_name AS membership_alias,
                b.default_author_display_name AS blog_author, u.username, u.display_name, u.first_name,
                u.last_name, u.post_author_name_style::text AS style, u.verified_domain
         FROM posts p JOIN blogs b ON b.id = p.blog_id
         LEFT JOIN users u ON u.id = p.author_id
         LEFT JOIN blog_memberships m ON m.user_id = p.author_id AND m.blog_id = p.blog_id
         WHERE {condition} AND p.published_at IS NOT NULL AND (p.title ILIKE $1 OR p.content ILIKE $1)
         ORDER BY p.published_at DESC, p.id LIMIT $2 OFFSET $3"
    ))
    .bind(needle)
    .bind(limit)
    .bind(offset)
    .bind(EXCERPT_SOURCE_CHARS)
    .fetch_all(&mut *tx)
    .await
    .map_err(query_error)?;
    tx.commit().await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let url = urls.page(&links.of(&row.space.space_slug, &row.slug))?;
            Some(RemotePost {
                id: urls.id("posts", row.id),
                title: text(&row.title, MAX_TITLE_CHARS),
                excerpt: excerpt(&row.source),
                author_display_name: text(&row.author(), MAX_AUTHOR_CHARS),
                locale: text(&row.locale, MAX_LOCALE_CHARS),
                published_at: row.published_at,
                url,
                space: urls.space(row.space),
            })
        })
        .collect())
}

pub async fn shared_space_list(ctx: RouteCtx) -> Result<Vec<RemoteSpace>, ApiError> {
    linked_peer(&ctx).await?;
    let limit = number(&ctx, "limit", MAX_SPACES, 1)?.min(MAX_SPACES);
    let offset = number(&ctx, "offset", 0, 0)?;
    if offset > MAX_SPACE_OFFSET {
        return Ok(Vec::new());
    }
    let st = &ctx.state;
    let condition = shared_spaces_condition(st).await?;
    let urls = Urls::new(st)?;
    let mut tx = bounded(st).await?;
    let rows: Vec<SpaceRow> = sqlx::query_as(&format!(
        "SELECT {SPACE_COLUMNS} FROM blogs b WHERE {condition} ORDER BY b.slug, b.id LIMIT $1 OFFSET $2"
    ))
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut *tx)
    .await
    .map_err(query_error)?;
    tx.commit().await?;
    Ok(rows.into_iter().map(|row| urls.space(row)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::MAX_RESPONSE_BYTES;

    #[test]
    fn the_excerpt_of_hostile_markdown_is_plain_text() {
        let markdown = concat!(
            "# Title\n\n**bold** and *it*alic [link](https://evil.example/x) ",
            "![secret alt](https://img.example/a.png)\n\n",
            "<script>alert(1)</script>\n\n<div onclick=\"x()\">block</div>\n\n",
            "inline <b>tag</b> <script>steal()</script> &lt;iframe&gt; `<img src=/s.png>`\n\n",
            "```gallery\n![g](/storage/content/g.jpg)\n```\n\n",
            "```\n![c](/c.png) data:image/png;base64,AAAA HTTPS\u{200b}://hidden.example/h.gif\n```\n\n",
            "bidi\u{202e}evil\u{2066}x\u{7}\u{0}y <https://auto.example/i.webp> //cdn.example/p /m/p.PNG?x=1 end\n",
        );
        let got = excerpt(markdown);
        assert_eq!(got, "Title bold and italic link inline tag iframe img bidievilxy end");
    }

    #[test]
    fn the_excerpt_is_short_and_survives_odd_input() {
        assert_eq!(excerpt(&"é".repeat(1000)).chars().count(), MAX_EXCERPT_CHARS);
        assert!(excerpt(&"word ".repeat(1000)).chars().count() <= MAX_EXCERPT_CHARS);
        assert_eq!(excerpt(""), "");
        assert_eq!(excerpt("![a](data:image/png;base64,AA"), "");
        excerpt(&"> ".repeat(10_000));
        excerpt(&"[".repeat(20_000));
    }

    #[test]
    fn full_pages_of_the_largest_items_fit_in_a_response() {
        // four bytes per character, or two after JSON escaping
        let long = |n: usize| "\u{1f600}".repeat(n);
        let id = format!("https://{}/api/v1/federation/spaces/{}", "a".repeat(253), Uuid::nil());
        let space = RemoteSpace {
            id: id.clone(),
            slug: long(MAX_SLUG_CHARS),
            title: long(MAX_SPACE_TITLE_CHARS),
            kind: "blog".into(),
        };
        let post = RemotePost {
            id,
            space: space.clone(),
            title: long(MAX_TITLE_CHARS),
            excerpt: long(MAX_EXCERPT_CHARS),
            author_display_name: long(MAX_AUTHOR_CHARS),
            locale: long(MAX_LOCALE_CHARS),
            published_at: Utc::now(),
            url: "u".repeat(MAX_URL_BYTES),
        };
        let size = |v: serde_json::Result<Vec<u8>>| v.unwrap().len();
        assert!(size(serde_json::to_vec(&vec![post; MAX_POSTS as usize])) < MAX_RESPONSE_BYTES);
        assert!(size(serde_json::to_vec(&vec![space; MAX_SPACES as usize])) < MAX_RESPONSE_BYTES);
    }
}
