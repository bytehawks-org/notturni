//! Pure parts of the federated search of a platform (design section 5): validation of the answers of
//! peers, merge and cursor. A peer is hostile input: what is not clearly valid is dropped.

use crate::{fqdn, peers::clean_text, wire::*};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, TimeDelta, Utc};
use noct_core::http::outbound::Url;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet, VecDeque};
use uuid::Uuid;

/// Items asked to each peer, and items of one page of the hub.
pub const PAGE: usize = MAX_POSTS as usize;
/// Most peers of one search, and most entries of a cursor.
pub const MAX_PEERS: usize = 25;
/// Largest offset that an origin answers.
pub const MAX_OFFSET: u32 = 1000;
/// Longest encoded cursor, in bytes: enough for [`MAX_PEERS`] of the longest names.
pub const MAX_CURSOR_BYTES: usize = 12 * 1024;
/// A publication date may be this far in the future (clock differences).
const SKEW: TimeDelta = TimeDelta::minutes(5);
const SPACE_KINDS: [&str; 3] = ["blog", "wiki", "docs"];

/// A validated item with its position in the answer of the peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ranked {
    pub index: u32,
    pub post: RemotePost,
}

/// The validated answer of one peer; only this is cached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerPage {
    /// Positions of the answer that were looked at, valid or not: at most [`PAGE`].
    pub received: u32,
    pub items: Vec<Ranked>,
}

/// One line of clean text, or `None` if it is longer than `max` characters or empty without leave.
fn text(raw: &str, max: usize, may_be_empty: bool) -> Option<String> {
    let words: Vec<String> = raw.split_whitespace().map(clean_text).filter(|w| !w.is_empty()).collect();
    let out = words.join(" ");
    ((may_be_empty || !out.is_empty()) && out.chars().count() <= max).then_some(out)
}

/// `true` if `raw` is exactly the federated identifier of an object of `collection` on `peer`.
fn is_id(raw: &str, peer: &str, collection: &str) -> bool {
    raw.strip_prefix("https://")
        .and_then(|r| r.strip_prefix(peer))
        .and_then(|r| r.strip_prefix("/api/v1/federation/"))
        .and_then(|r| r.strip_prefix(collection))
        .and_then(|r| r.strip_prefix('/'))
        .is_some_and(|id| Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id))
}

/// `true` if a reader may be sent to `raw` as a page of `peer`: an `https` URL (or `http` with the
/// development switch) in canonical form, without user information, on the peer name or below it.
fn is_page_url(raw: &str, peer: &str, allow_private: bool) -> bool {
    // only visible ASCII: parsers disagree about the rest
    if raw.len() > MAX_URL_BYTES || !raw.bytes().all(|b| b.is_ascii_graphic() && b != b'\\') {
        return false;
    }
    let Ok(url) = Url::parse(raw) else { return false };
    let scheme = url.scheme() == "https" || (allow_private && url.scheme() == "http");
    // a URL that the parser rewrites may be read differently by another one
    if !scheme || url.as_str() != raw || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let name = fqdn::host(peer);
    let port = peer.split_once(':').and_then(|(_, p)| p.parse::<u16>().ok());
    url.port() == port
        && url.host_str().is_some_and(|host| {
            host == name
                || host
                    .strip_suffix(name)
                    .and_then(|sub| sub.strip_suffix('.'))
                    .is_some_and(|sub| sub.split('.').all(|label| !label.is_empty()))
        })
}

fn item(value: serde_json::Value, peer: &str, allow_private: bool, now: DateTime<Utc>) -> Option<RemotePost> {
    let post: RemotePost = serde_json::from_value(value).ok()?;
    let valid = is_id(&post.id, peer, "posts")
        && is_id(&post.space.id, peer, "spaces")
        && SPACE_KINDS.contains(&post.space.kind.as_str())
        && is_page_url(&post.url, peer, allow_private)
        && post.published_at <= now + SKEW
        && !post.locale.is_empty()
        && post.locale.len() <= MAX_LOCALE_CHARS
        && post.locale.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return None;
    }
    Some(RemotePost {
        title: text(&post.title, MAX_TITLE_CHARS, false)?,
        excerpt: text(&post.excerpt, MAX_EXCERPT_CHARS, true)?,
        author_display_name: text(&post.author_display_name, MAX_AUTHOR_CHARS, true)?,
        space: RemoteSpace {
            slug: text(&post.space.slug, MAX_SLUG_CHARS, false)?,
            title: text(&post.space.title, MAX_SPACE_TITLE_CHARS, false)?,
            ..post.space
        },
        ..post
    })
}

/// The valid items of the answer `body` of `peer` to a request of [`PAGE`] items. `None` if the
/// answer is not a JSON array. Invalid, repeated and excess items are dropped.
pub fn parse_page(body: &[u8], peer: &str, allow_private: bool, now: DateTime<Utc>) -> Option<PeerPage> {
    let mut values: Vec<serde_json::Value> = serde_json::from_slice(body).ok()?;
    values.truncate(PAGE);
    let received = values.len() as u32;
    let mut seen = HashSet::new();
    let items = (0..)
        .zip(values)
        .filter_map(|(index, value)| {
            let post = item(value, peer, allow_private, now)?;
            seen.insert(post.id.clone()).then_some(Ranked { index, post })
        })
        .collect();
    Some(PeerPage { received, items })
}

/// Positions to read next, by peer name.
pub type Cursor = BTreeMap<String, u32>;

pub fn encode_cursor(cursor: &Cursor) -> Option<String> {
    serde_json::to_vec(cursor).ok().map(|json| URL_SAFE_NO_PAD.encode(json))
}

/// `None` for anything that [`encode_cursor`] cannot have produced within the bounds. The names are
/// not trusted: the caller only compares them with the names of its links.
pub fn decode_cursor(raw: &str) -> Option<Cursor> {
    if raw.len() > MAX_CURSOR_BYTES {
        return None;
    }
    let cursor: Cursor = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(raw).ok()?).ok()?;
    (!cursor.is_empty() && cursor.len() <= MAX_PEERS && cursor.values().all(|o| *o <= MAX_OFFSET)).then_some(cursor)
}

/// What one peer contributes to a page.
#[derive(Debug, Clone)]
pub struct Source {
    pub fqdn: String,
    /// The position that was asked.
    pub offset: u32,
    /// `None`: the peer failed or was skipped.
    pub page: Option<PeerPage>,
}

/// A page of the hub.
#[derive(Debug)]
pub struct Merged {
    /// Source name and item.
    pub items: Vec<(String, RemotePost)>,
    /// `None` if there is nothing more to read, or if this page made no progress.
    pub next: Option<Cursor>,
}

/// Merges the answers, newest first; equal dates are ordered by peer name. Only the first item of
/// each list can be taken, so that what is consumed of a peer is always a prefix of its answer, also
/// if it did not sort it.
pub fn merge(mut sources: Vec<Source>) -> Merged {
    sources.sort_by(|a, b| a.fqdn.cmp(&b.fqdn));
    let mut queues: Vec<VecDeque<Ranked>> = sources
        .iter_mut()
        .map(|s| s.page.as_mut().map(|p| std::mem::take(&mut p.items).into()).unwrap_or_default())
        .collect();
    let mut items = Vec::new();
    while items.len() < PAGE {
        let newest = queues
            .iter()
            .enumerate()
            .filter_map(|(i, q)| q.front().map(|r| (i, r.post.published_at)))
            // the first of equal dates wins: sources are in name order
            .reduce(|best, next| if next.1 > best.1 { next } else { best });
        let Some((i, _)) = newest else { break };
        let Some(ranked) = queues[i].pop_front() else { break };
        items.push((sources[i].fqdn.clone(), ranked.post));
    }
    let mut progress = !items.is_empty();
    let mut next = Cursor::new();
    for (source, queue) in sources.into_iter().zip(queues) {
        let offset = match &source.page {
            // read again later
            None => Some(source.offset),
            Some(page) => {
                let offset = match queue.front() {
                    Some(first_left) => Some(source.offset.saturating_add(first_left.index)),
                    // a short answer is the last one
                    None => (page.received as usize >= PAGE).then(|| source.offset.saturating_add(page.received)),
                };
                progress |= offset.is_some_and(|o| o > source.offset);
                offset
            }
        };
        if let Some(offset) = offset.filter(|o| *o <= MAX_OFFSET) {
            next.insert(source.fqdn, offset);
        }
    }
    Merged { items, next: Some(next).filter(|n| progress && !n.is_empty()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const PEER: &str = "peer.example.com";

    fn now() -> DateTime<Utc> {
        "2026-06-01T12:00:00Z".parse().unwrap()
    }

    fn post(n: u128) -> Value {
        let base = format!("https://{PEER}/api/v1/federation");
        json!({
            "id": format!("{base}/posts/{}", Uuid::from_u128(n)),
            "space": { "id": format!("{base}/spaces/{}", Uuid::from_u128(1)), "slug": "s", "title": "Space", "kind": "blog" },
            "title": "Title", "excerpt": "Text", "author_display_name": "Author", "locale": "en",
            "published_at": "2026-05-01T00:00:00Z", "url": format!("https://{PEER}/s/{n}"),
        })
    }

    fn parse(items: &[Value]) -> PeerPage {
        parse_page(json!(items).to_string().as_bytes(), PEER, false, now()).unwrap()
    }

    fn with(path: &str, value: Value) -> Value {
        let mut item = post(1);
        *item.pointer_mut(path).unwrap() = value;
        item
    }

    #[test]
    fn only_urls_on_the_peer_name_or_below_are_accepted() {
        for good in
            ["https://peer.example.com/a", "https://blog.peer.example.com/", "https://a.b.peer.example.com/p?x=1#y"]
        {
            assert!(is_page_url(good, PEER, false), "{good}");
        }
        for bad in [
            "javascript:alert(1)",
            "javascript://peer.example.com/%0aalert(1)",
            "data:text/html,x",
            "ftp://peer.example.com/",
            "http://peer.example.com/",
            "//peer.example.com/",
            "/relative",
            "https://evil.example/",
            "https://peer.example.com.evil.example/",
            "https://evilpeer.example.com/",
            "https://example.com/",
            "https://.peer.example.com/",
            "https://a..peer.example.com/",
            "https://peer.example.com./",
            "https://user@peer.example.com/",
            "https://:pw@peer.example.com/",
            "https://@peer.example.com/",
            "https://peer.example.com@evil.example/",
            "https://evil.example\\@peer.example.com/",
            "https://evil.example/?peer.example.com",
            "https://peer.example.com:8443/",
            "https://peer.example.com:443/",
            "https://PEER.example.com/",
            "https://peer%2eexample.com/",
            "https:peer.example.com/",
            "https:///peer.example.com/",
            "https://peer.example.com",
            "https://peer.example.com/a b",
            " https://peer.example.com/",
            "https://peer.example.com/\n",
            "https://p\u{435}er.example.com/",
            "https://peer.example.com/../x",
        ] {
            assert!(!is_page_url(bad, PEER, false), "{bad:?}");
        }
        assert!(!is_page_url(&format!("https://{PEER}/{}", "a".repeat(MAX_URL_BYTES)), PEER, false));
        // development switch: plain http and the port of the peer, no other port or host
        assert!(is_page_url("http://127.0.0.1:81/p", "127.0.0.1:81", true));
        for bad in ["http://127.0.0.1:82/p", "http://127.0.0.1/p", "http://localhost:81/p", "ftp://127.0.0.1:81/"] {
            assert!(!is_page_url(bad, "127.0.0.1:81", true), "{bad}");
        }
    }

    #[test]
    fn invalid_items_are_dropped_one_by_one() {
        let base = format!("https://{PEER}/api/v1/federation");
        let id = Uuid::from_u128(0xabc);
        let bad = [
            json!(null),
            json!("text"),
            json!({}),
            with("/url", json!("javascript:alert(1)")),
            with("/url", json!("https://peer.example.com.evil.example/")),
            with("/id", json!(format!("https://evil.example/api/v1/federation/posts/{id}"))),
            with("/id", json!(format!("{base}/spaces/{id}"))),
            with("/id", json!(format!("{base}/posts/{id}/x"))),
            with("/id", json!(format!("{base}/posts/{}", id.to_string().to_uppercase()))),
            with("/id", json!(format!("{base}/posts/{}", id.simple()))),
            with("/space/id", json!(format!("https://evil.example/api/v1/federation/spaces/{id}"))),
            with("/space/kind", json!("forum")),
            with("/space/slug", json!("")),
            with("/space/title", json!("a".repeat(MAX_SPACE_TITLE_CHARS + 1))),
            with("/space/slug", json!("a".repeat(MAX_SLUG_CHARS + 1))),
            with("/title", json!("a".repeat(MAX_TITLE_CHARS + 1))),
            with("/title", json!("\u{202e}\u{7} ")),
            with("/title", json!(5)),
            with("/excerpt", json!("a".repeat(MAX_EXCERPT_CHARS + 1))),
            with("/author_display_name", json!("a".repeat(MAX_AUTHOR_CHARS + 1))),
            with("/locale", json!("en<script>")),
            with("/locale", json!("a".repeat(MAX_LOCALE_CHARS + 1))),
            with("/published_at", json!("2026-06-01T12:06:00Z")),
            with("/published_at", json!("yesterday")),
        ];
        for value in bad {
            assert!(parse(std::slice::from_ref(&value)).items.is_empty(), "{value}");
        }
        let page = parse(&[json!(1), post(2)]);
        assert_eq!((page.received, page.items.len(), page.items[0].index), (2, 1, 1));
        assert_eq!(parse(&[with("/published_at", json!("2026-06-01T12:04:00Z"))]).items.len(), 1);
    }

    #[test]
    fn text_is_cleaned_unknown_fields_are_lost_and_pages_are_bounded() {
        let mut dirty = with("/title", json!(" A\u{0}\n\u{202e}B\u{2066}\u{200b} \t C "));
        dirty["tracking"] = json!("x");
        dirty["source"] = json!("evil.example");
        dirty["space"]["extra"] = json!(1);
        let page = parse(&[dirty, post(1)]);
        assert_eq!(page.items.len(), 1, "a repeated id is dropped");
        assert_eq!(page.items[0].post.title, "A B C");
        let out = serde_json::to_string(&page).unwrap();
        assert!(!out.contains("tracking") && !out.contains("evil.example") && !out.contains("extra"), "{out}");
        let many = parse(&(0..100).map(post).collect::<Vec<_>>());
        assert_eq!((many.received as usize, many.items.len()), (PAGE, PAGE));
        for body in [&b"{}"[..], b"<html>", b"", b"[", "[".repeat(100_000).as_bytes()] {
            assert!(parse_page(body, PEER, false, now()).is_none());
        }
    }

    #[test]
    fn cursors_are_bounded() {
        let cursor = Cursor::from([("a.example".to_string(), 0), ("b.example".to_string(), MAX_OFFSET)]);
        assert_eq!(decode_cursor(&encode_cursor(&cursor).unwrap()), Some(cursor));
        let longest: Cursor = (0..MAX_PEERS).map(|i| (format!("{i:0>259}"), MAX_OFFSET)).collect();
        assert!(decode_cursor(&encode_cursor(&longest).unwrap()).is_some());
        let encoded = |json: &str| URL_SAFE_NO_PAD.encode(json);
        let many: Cursor = (0..=MAX_PEERS).map(|i| (i.to_string(), 0)).collect();
        for bad in [
            String::new(),
            "!!".into(),
            encoded("{}"),
            encoded("[]"),
            encoded(r#"{"a":-1}"#),
            encoded(r#"{"a":1001}"#),
            encoded(r#"{"a":1.5}"#),
            encoded(r#"{"a":"1"}"#),
            encode_cursor(&many).unwrap(),
            "a".repeat(MAX_CURSOR_BYTES + 1),
        ] {
            assert_eq!(decode_cursor(&bad), None, "{bad:.60}");
        }
    }

    /// An origin whose post `n` is `age(n)` minutes old, newest first.
    fn origin(name: &str, ages: &[i64], offset: u32) -> Source {
        let items = ages
            .iter()
            .skip(offset as usize)
            .take(PAGE)
            .zip(0..)
            .map(|(age, index)| {
                let mut post: RemotePost = serde_json::from_value(post(1)).unwrap();
                post.id = format!("{name}-{}", offset + index);
                post.published_at = now() - TimeDelta::minutes(*age);
                Ranked { index, post }
            })
            .collect::<Vec<_>>();
        Source { fqdn: name.into(), offset, page: Some(PeerPage { received: items.len() as u32, items }) }
    }

    #[test]
    fn pages_have_no_duplicates_and_no_gaps() {
        let data: [(&str, Vec<i64>); 3] =
            [("a", (0..47).map(|n| n / 2).collect()), ("b", (0..20).collect()), ("c", (100..103).collect())];
        let mut cursor: Option<Cursor> = None;
        let mut all = Vec::new();
        for _ in 0..10 {
            let sources = data
                .iter()
                .filter(|(name, _)| cursor.as_ref().is_none_or(|c| c.contains_key(*name)))
                .map(|(name, ages)| origin(name, ages, cursor.as_ref().map_or(0, |c| c[*name])))
                .collect();
            let merged = merge(sources);
            assert!(merged.items.len() <= PAGE);
            all.extend(merged.items);
            cursor = merged.next;
            if cursor.is_none() {
                break;
            }
        }
        assert!(cursor.is_none());
        assert_eq!(all.len(), 70);
        assert_eq!(all.iter().map(|(_, p)| &p.id).collect::<HashSet<_>>().len(), 70);
        assert!(all.windows(2).all(|w| w[0].1.published_at >= w[1].1.published_at));
        assert_eq!((all[0].0.as_str(), all[1].0.as_str()), ("a", "a"), "equal dates: by name, then origin order");
    }

    #[test]
    fn failures_and_invalid_items_keep_the_cursor_consistent() {
        let failed = |name: &str, offset| Source { fqdn: name.into(), offset, page: None };
        assert!(merge(vec![failed("a", 0)]).next.is_none(), "no progress, no cursor");
        let merged = merge(vec![failed("a", 7), origin("b", &(0..30).collect::<Vec<_>>(), 0)]);
        assert_eq!(merged.next, Some(Cursor::from([("a".into(), 7), ("b".into(), 20)])));
        // a full answer without a valid item is skipped, up to the largest offset
        let empty = |offset| Source { fqdn: "a".into(), offset, page: Some(PeerPage { received: 20, items: vec![] }) };
        assert_eq!(merge(vec![empty(0)]).next, Some(Cursor::from([("a".into(), 20)])));
        assert!(merge(vec![empty(990)]).next.is_none());
    }
}
