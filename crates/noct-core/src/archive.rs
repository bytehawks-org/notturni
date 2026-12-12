//! Server-side search and pagination of the public archive pages (bibliography, media, links).
//!
//! The same rules as the frontend helpers (`frontend/src/lib/archive.ts`): every word of `q` must appear
//! in the searched strings (case and accent insensitive); the period filter (`year`, `month`) keeps an
//! entry if any of its dates falls in the period; the requested page is clamped to the valid range.

use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Longest accepted search text; a longer one is ignored, like the frontend does.
pub const QUERY_MAX_LENGTH: usize = 100;
/// Largest page size a client can ask for.
pub const MAX_PAGE_SIZE: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveQuery {
    pub q: String,
    pub year: Option<i32>,
    pub month: Option<u8>,
    /// 1-based.
    pub page: usize,
    pub page_size: usize,
}

impl ArchiveQuery {
    /// Reads `q`, `year`, `month`, `page` and `page_size` from the query string. Invalid values fall back
    /// to the default; they are never rejected.
    pub fn from_params(params: &HashMap<String, String>, default_page_size: usize) -> Self {
        let get = |k: &str| params.get(k).map(|v| v.trim()).unwrap_or_default();
        let q = get("q");
        let year = get("year");
        let year = (year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()))
            .then(|| year.parse::<i32>().ok())
            .flatten()
            .filter(|y| *y > 0);
        let month = get("month").parse::<u8>().ok().filter(|m| (1..=12).contains(m));
        let page = get("page").parse::<usize>().ok().filter(|p| *p >= 1 && *p <= 999_999).unwrap_or(1);
        let page_size = get("page_size")
            .parse::<usize>()
            .ok()
            .filter(|s| (1..=MAX_PAGE_SIZE).contains(s))
            .unwrap_or(default_page_size);
        Self {
            q: if q.chars().count() <= QUERY_MAX_LENGTH { q.to_string() } else { String::new() },
            year,
            month,
            page,
            page_size,
        }
    }

    pub fn filtering(&self) -> bool {
        !self.q.is_empty() || self.year.is_some() || self.month.is_some()
    }
}

/// Lower case, accent free, single spaces.
pub fn normalize(value: &str) -> String {
    let folded: String = value.nfkd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn year_month(value: &str) -> Option<(i32, u8)> {
    let t = OffsetDateTime::parse(value, &Rfc3339).ok()?.to_offset(time::UtcOffset::UTC);
    Some((t.year(), u8::from(t.month())))
}

/// Strings of `value` at the given JSON pointers; a pointer ending in `/*` reads every element of an array
/// (and `/*/name` a field of every element).
pub fn strings_at(value: &Value, pointers: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for p in pointers {
        if let Some((list, field)) = p.split_once("/*") {
            if let Some(items) = value.pointer(list).and_then(Value::as_array) {
                for item in items {
                    let v = if field.is_empty() { Some(item) } else { item.pointer(field) };
                    if let Some(s) = v.and_then(Value::as_str) {
                        out.push(s.to_string());
                    }
                }
            }
        } else if let Some(s) = value.pointer(p).and_then(Value::as_str) {
            out.push(s.to_string());
        }
    }
    out
}

/// Whether the entry matches the query, given its searched strings and its dates.
pub fn matches(query: &ArchiveQuery, text: &[String], dates: &[String]) -> bool {
    let words: Vec<String> = normalize(&query.q).split(' ').filter(|w| !w.is_empty()).map(str::to_string).collect();
    if !words.is_empty() {
        let haystack = text.iter().map(|s| normalize(s)).collect::<Vec<_>>().join("\n");
        if !words.iter().all(|w| haystack.contains(w.as_str())) {
            return false;
        }
    }
    if query.year.is_some() || query.month.is_some() {
        let hit = dates
            .iter()
            .filter_map(|d| year_month(d))
            .any(|(y, m)| query.year.is_none_or(|qy| qy == y) && query.month.is_none_or(|qm| qm == m));
        if !hit {
            return false;
        }
    }
    true
}

/// Distinct years of the dates, newest first.
pub fn years<'a>(dates: impl IntoIterator<Item = &'a String>) -> Vec<i32> {
    let set: BTreeSet<i32> = dates.into_iter().filter_map(|d| year_month(d).map(|(y, _)| y)).collect();
    set.into_iter().rev().collect()
}

/// One page of `items`: `{items, total, page, page_count, page_size, offset, years}`.
pub fn page(items: Vec<Value>, query: &ArchiveQuery, years: Vec<i32>) -> Value {
    let total = items.len();
    let size = query.page_size.max(1);
    let page_count = total.div_ceil(size).max(1);
    let page = query.page.clamp(1, page_count);
    let offset = (page - 1) * size;
    let slice: Vec<Value> = items.into_iter().skip(offset).take(size).collect();
    json!({
        "items": slice, "total": total, "page": page, "page_count": page_count, "page_size": size,
        "offset": offset, "years": years,
    })
}

/// Host of a URL without `www.`, as `new URL(url).hostname` gives it; the URL itself if it has no host.
pub fn host_of(url: &str) -> String {
    let Some((_, rest)) = url.split_once("://") else { return url.to_string() };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if host.starts_with('[') {
        host.split_once(']').map_or(host, |(h, _)| h).trim_start_matches('[')
    } else {
        host.split(':').next().unwrap_or_default()
    };
    if host.is_empty() {
        return url.to_string();
    }
    let host = host.to_ascii_lowercase();
    host.strip_prefix("www.").map(str::to_string).unwrap_or(host)
}

/// Groups the entries by the host of their `url`, the largest groups first (stable: on a tie, the group
/// seen first), then flattens them back. The order of the public link page.
pub fn by_host(entries: Vec<Value>) -> Vec<Value> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<Value>> = HashMap::new();
    for e in entries {
        let host = host_of(e.get("url").and_then(Value::as_str).unwrap_or_default());
        if !groups.contains_key(&host) {
            order.push(host.clone());
        }
        groups.entry(host).or_default().push(e);
    }
    let mut list: Vec<Vec<Value>> = order.into_iter().filter_map(|h| groups.remove(&h)).collect();
    list.sort_by_key(|g| std::cmp::Reverse(g.len()));
    list.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(pairs: &[(&str, &str)]) -> ArchiveQuery {
        ArchiveQuery::from_params(&pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), 20)
    }

    #[test]
    fn query_parameters_fall_back_to_the_defaults() {
        assert_eq!(q(&[]), ArchiveQuery { q: String::new(), year: None, month: None, page: 1, page_size: 20 });
        let p = q(&[("q", " Città "), ("year", "2026"), ("month", "3"), ("page", "2"), ("page_size", "50")]);
        assert_eq!((p.q.as_str(), p.year, p.month, p.page, p.page_size), ("Città", Some(2026), Some(3), 2, 50));
        let bad = q(&[("year", "26"), ("month", "13"), ("page", "0"), ("page_size", "500"), ("q", &"x".repeat(101))]);
        assert_eq!(bad, q(&[]));
    }

    #[test]
    fn search_ignores_case_and_accents_and_needs_every_word() {
        let text = vec!["La Città di Roma".to_string(), "Viaggio".to_string()];
        let dates = vec!["2026-03-10T10:00:00Z".to_string()];
        assert!(matches(&q(&[("q", "citta ROMA")]), &text, &dates));
        assert!(matches(&q(&[("q", "roma viaggio")]), &text, &dates));
        assert!(!matches(&q(&[("q", "roma milano")]), &text, &dates));
        assert!(matches(&q(&[("year", "2026"), ("month", "3")]), &text, &dates));
        assert!(matches(&q(&[("month", "3")]), &text, &dates));
        assert!(!matches(&q(&[("year", "2025")]), &text, &dates));
        assert!(!matches(&q(&[("year", "2026")]), &text, &[]));
    }

    #[test]
    fn pages_are_clamped_and_hosts_grouped() {
        let items: Vec<Value> = (0..5).map(|i| json!(i)).collect();
        let p = page(items.clone(), &q(&[("page", "9"), ("page_size", "2")]), vec![2026]);
        assert_eq!((p["page"].as_u64(), p["page_count"].as_u64(), p["total"].as_u64()), (Some(3), Some(3), Some(5)));
        assert_eq!(p["items"], json!([4]));
        assert_eq!(page(Vec::new(), &q(&[]), vec![])["page_count"], 1);
        assert_eq!(host_of("https://www.Example.com:8080/x?y"), "example.com");
        assert_eq!(host_of("https://user@[::1]:80/"), "::1");
        assert_eq!(host_of("not a url"), "not a url");
        let e = |u: &str| json!({"url": u});
        let out = by_host(vec![e("https://a.it/1"), e("https://b.it/1"), e("https://b.it/2"), e("https://c.it/")]);
        let urls: Vec<&str> = out.iter().map(|v| v["url"].as_str().unwrap()).collect();
        assert_eq!(urls, ["https://b.it/1", "https://b.it/2", "https://a.it/1", "https://c.it/"]);
        assert_eq!(years(&["2025-01-01T00:00:00Z".to_string(), "2026-01-01T00:00:00Z".to_string()]), vec![2026, 2025]);
        let v = json!({"title": "T", "citations": [{"post_title": "A"}, {"post_title": "B"}], "tags": ["x"]});
        assert_eq!(strings_at(&v, &["/title", "/citations/*/post_title", "/tags/*"]), ["T", "A", "B", "x"]);
    }
}
