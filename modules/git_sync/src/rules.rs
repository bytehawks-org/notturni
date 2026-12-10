//! Pure rules: validation of the URL and the branch, and generation of the files to write in the repository.

use noct_core::Timestamp;
use regex::Regex;
use reqwest::Url;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};
use uuid::Uuid;

/// File at the root of the branch that declares that the content is managed by Notturni: without it, an existing branch
/// is never overwritten.
pub const MARKER_FILE: &str = ".notturni.json";
const MAX_DEPTH: usize = 16;

static BRANCH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._/-]{0,199}$").expect("regex valida"));

/// The repository URL: only `https` with a host, without embedded credentials (the token travels separately).
/// With `allow_private` (development and tests) `file://` is also allowed.
pub fn validate_remote(raw: &str, allow_private: bool) -> Result<Url, String> {
    let invalid = || noct_core::tr!("git_sync.url_invalid").to_string();
    let url = Url::parse(raw.trim()).map_err(|_| invalid())?;
    if url.scheme() == "file" && allow_private {
        return Ok(url);
    }
    if url.scheme() != "https" || url.host_str().is_none_or(str::is_empty) {
        return Err(invalid());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(noct_core::tr!("git_sync.url_credentials"));
    }
    if url.path().trim_matches('/').is_empty() {
        return Err(invalid());
    }
    Ok(url)
}

static SCP_LIKE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Za-z0-9._-]+)@([A-Za-z0-9.-]+):([^\s:][^\s]*)$").expect("regex valida"));
static SSH_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/[A-Za-z0-9._~/+-]+$").expect("regex valida"));

static FINGERPRINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^SHA256:[A-Za-z0-9+/]{43}$").expect("regex valida"));
static HOSTNAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]([a-z0-9.-]{0,253}[a-z0-9])?$").expect("regex valida"));

/// A fingerprint in the format OpenSSH prints: `SHA256:` plus 43 base64 characters without padding.
pub fn validate_fingerprint(f: &str) -> Result<(), String> {
    if FINGERPRINT.is_match(f) { Ok(()) } else { Err(noct_core::tr!("git_sync.fingerprint_invalid", fingerprint = f)) }
}

/// Host (lower case) and port of an entry in the list of known hosts.
pub fn validate_known_host(host: &str, port: i64) -> Result<String, String> {
    let host = host.trim().to_ascii_lowercase();
    if !HOSTNAME.is_match(&host) || host.starts_with('-') {
        return Err(noct_core::tr!("git_sync.host_invalid"));
    }
    if !(1..=65535).contains(&port) {
        return Err(noct_core::tr!("git_sync.port_invalid"));
    }
    Ok(host)
}

/// Of the detected `known_hosts` lines it keeps only those whose fingerprint is in `trusted`, with the fingerprints
/// matching. `lines` and `fingerprints` are parallel (one fingerprint per line, same order).
pub fn keep_trusted(lines: &[String], fingerprints: &[String], trusted: &[String]) -> (Vec<String>, Vec<String>) {
    lines.iter().zip(fingerprints).filter(|(_, f)| trusted.contains(f)).map(|(l, f)| (l.clone(), f.clone())).unzip()
}

pub const METHODS: [&str; 2] = ["https", "ssh"];

/// `https` o `ssh`.
pub fn validate_method(method: &str) -> Result<&'static str, String> {
    METHODS
        .iter()
        .copied()
        .find(|m| *m == method)
        .ok_or_else(|| noct_core::tr!("git_sync.auth_method_invalid").to_string())
}

/// The URL of a repository reached via SSH, in the form `ssh://user@host[:port]/path` or scp
/// (`git@github.com:user/repo.git`, normalized to the first form). The default user is `git`; no
/// embedded passwords; the path uses only harmless characters because it ends up in a remote command.
pub fn validate_ssh_remote(raw: &str) -> Result<Url, String> {
    let invalid = || noct_core::tr!("git_sync.ssh_url_invalid").to_string();
    let raw = raw.trim();
    let normalized = match SCP_LIKE.captures(raw) {
        Some(c) if !raw.contains("://") => format!("ssh://{}@{}/{}", &c[1], &c[2], c[3].trim_start_matches('/')),
        _ => raw.to_string(),
    };
    let mut url = Url::parse(&normalized).map_err(|_| invalid())?;
    let host = url.host_str().unwrap_or_default();
    if url.scheme() != "ssh" || host.is_empty() || host.starts_with('-') || url.password().is_some() {
        return Err(invalid());
    }
    if !SSH_PATH.is_match(url.path()) || url.query().is_some() || url.fragment().is_some() {
        return Err(invalid());
    }
    if url.username().is_empty() {
        url.set_username("git").map_err(|_| invalid())?;
    }
    Ok(url)
}

/// Safe branch name: no `..`, `//`, `@{`, endings `/` `.lock` `.`, nor a start with `-`.
pub fn validate_branch(name: &str) -> Result<(), String> {
    let bad = name.contains("..")
        || name.contains("//")
        || name.contains("@{")
        || name.ends_with('/')
        || name.ends_with('.')
        || name.ends_with(".lock")
        || name.split('/').any(|c| c.starts_with('.') || c.ends_with(".lock"));
    if !BRANCH.is_match(name) || bad {
        return Err(noct_core::tr!("git_sync.branch_invalid"));
    }
    Ok(())
}

/// A page to export.
#[derive(Debug, Clone)]
pub struct ExportPost {
    pub id: Uuid,
    pub slug: String,
    pub locale: String,
    pub title: String,
    pub content: String,
    pub status: String,
    pub published_at: Option<Timestamp>,
    pub updated_at: Timestamp,
    pub author: String,
    pub tags: Vec<String>,
    pub parent_id: Option<Uuid>,
    pub position: i32,
    /// `posts.content_kind = 'wiki'`: in a blog, a page of its integrated wiki
    pub is_wiki: bool,
}

/// A safe path component: only `[A-Za-z0-9_-]` (there is no dot, so never `..`), never empty.
fn component(s: &str) -> String {
    let c: String =
        s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    if c.is_empty() { "pagina".into() } else { c }
}

fn front_matter(p: &ExportPost, parent_slug: Option<&str>, tree: bool) -> String {
    let q = |s: &str| serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into());
    let ts = |t: Option<Timestamp>| t.map_or("null".to_string(), |t| q(&t.to_rfc3339()));
    let mut out = String::from("---\n");
    out.push_str(&format!("title: {}\n", q(&p.title)));
    out.push_str(&format!("slug: {}\n", q(&p.slug)));
    out.push_str(&format!("locale: {}\n", q(&p.locale)));
    out.push_str(&format!("status: {}\n", q(&p.status)));
    out.push_str(&format!("published_at: {}\n", ts(p.published_at)));
    out.push_str(&format!("updated_at: {}\n", ts(Some(p.updated_at))));
    out.push_str(&format!("author: {}\n", q(&p.author)));
    out.push_str(&format!("tags: {}\n", json!(p.tags)));
    if tree {
        out.push_str(&format!("parent: {}\n", parent_slug.map_or("null".to_string(), q)));
        out.push_str(&format!("position: {}\n", p.position));
    }
    out.push_str("---\n\n");
    out
}

/// The repository files: `(path, content)` sorted by path. A blog has `{lang}/{slug}.md`;
/// wiki and docs mirror the tree: a page with subpages becomes `{lang}/…/{slug}/index.md`, the
/// others `{lang}/…/{slug}.md`. A page whose parent is not among the exported ones sits at the root.
/// The pages of a blog's integrated wiki mirror their tree under `wiki/{lang}/…`, apart from the articles.
pub fn build_files(kind: &str, space_slug: &str, posts: &[ExportPost]) -> Vec<(String, String)> {
    let is_blog = kind == "blog";
    let by_id: HashMap<Uuid, &ExportPost> = posts.iter().map(|p| (p.id, p)).collect();
    let parent_of = |p: &ExportPost| {
        p.parent_id.filter(|id| by_id.get(id).is_some_and(|q| q.locale == p.locale && q.is_wiki == p.is_wiki))
    };
    let with_children: HashSet<Uuid> = posts.iter().filter_map(parent_of).collect();

    let mut files: Vec<(String, String)> = vec![(
        MARKER_FILE.to_string(),
        format!("{}\n", json!({"generator": "notturni", "version": 1, "space": space_slug, "kind": kind})),
    )];
    let mut used: HashSet<String> = HashSet::from([MARKER_FILE.to_string()]);
    for p in posts {
        let tree = !is_blog || p.is_wiki;
        let mut dirs: Vec<String> = Vec::new();
        if tree {
            let mut seen = HashSet::from([p.id]);
            let mut cur = parent_of(p);
            while let Some(id) = cur.filter(|id| seen.insert(*id) && dirs.len() < MAX_DEPTH) {
                let parent = by_id[&id];
                dirs.push(component(&parent.slug));
                cur = parent_of(parent);
            }
            dirs.reverse();
        }
        let mut path = component(&p.locale);
        if is_blog && p.is_wiki {
            path = format!("wiki/{path}");
        }
        for d in &dirs {
            path = format!("{path}/{d}");
        }
        path = if tree && with_children.contains(&p.id) {
            format!("{path}/{}/index.md", component(&p.slug))
        } else {
            format!("{path}/{}.md", component(&p.slug))
        };
        if !used.insert(path.clone()) {
            path = format!("{}-{}.md", path.trim_end_matches(".md"), &p.id.to_string()[..8]);
            used.insert(path.clone());
        }
        let parent_slug = parent_of(p).map(|id| by_id[&id].slug.as_str());
        let mut body = front_matter(p, parent_slug, tree);
        body.push_str(p.content.trim_end());
        body.push('\n');
        files.push((path, body));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// Fingerprint of the files: unchanged between two runs = nothing to synchronize.
pub fn fingerprint(files: &[(String, String)]) -> String {
    let mut h = Sha256::new();
    for (path, content) in files {
        h.update(path.len().to_le_bytes());
        h.update(path.as_bytes());
        h.update(content.len().to_le_bytes());
        h.update(content.as_bytes());
    }
    hex::encode(h.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_must_be_plain_https() {
        assert!(validate_remote("https://github.com/anna/testi.git", false).is_ok());
        for bad in [
            "http://github.com/anna/testi.git",
            "git@github.com:anna/testi.git",
            "ssh://git@github.com/anna/testi.git",
            "https://anna:token@github.com/anna/testi.git",
            "https://github.com",
            "file:///tmp/repo",
            "javascript:alert(1)",
            "",
        ] {
            assert!(validate_remote(bad, false).is_err(), "{bad}");
        }
        assert!(validate_remote("file:///tmp/repo", true).is_ok(), "solo con allow_private");
    }

    #[test]
    fn ssh_remotes_are_normalized_and_restricted() {
        let ok = |raw: &str| validate_ssh_remote(raw).map(|u| u.to_string());
        assert_eq!(ok("git@github.com:anna/testi.git").unwrap(), "ssh://git@github.com/anna/testi.git");
        assert_eq!(
            ok("ssh://git@gitlab.example.com:2222/grp/sub/repo.git").unwrap(),
            "ssh://git@gitlab.example.com:2222/grp/sub/repo.git"
        );
        assert_eq!(
            ok("ssh://forgejo.example.com/anna/repo").unwrap(),
            "ssh://git@forgejo.example.com/anna/repo",
            "utente predefinito"
        );
        for bad in [
            "https://github.com/anna/testi.git",
            "github.com:anna/testi.git",
            "ssh://-oProxyCommand=x/anna/repo",
            "ssh://git:pw@github.com/anna/repo.git",
            "ssh://git@github.com/anna/re po.git",
            "ssh://git@github.com/anna/repo.git?x=1",
            "ssh://git@github.com/",
            "ssh://git@github.com/a/b;rm -rf",
            "git@github.com:$(id)",
            "",
        ] {
            assert!(validate_ssh_remote(bad).is_err(), "{bad}");
        }
        assert_eq!(validate_method("ssh"), Ok("ssh"));
        assert!(validate_method("ftp").is_err());
    }

    #[test]
    fn known_hosts_are_validated_and_filter_scanned_keys() {
        assert!(validate_fingerprint("SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU").is_ok());
        for bad in [
            "",
            "SHA256:corta",
            "MD5:aa:bb",
            "+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU",
            "SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOq==",
        ] {
            assert!(validate_fingerprint(bad).is_err(), "{bad}");
        }
        assert_eq!(validate_known_host(" GitHub.com ", 22).unwrap(), "github.com");
        for bad in [
            ("", 22),
            ("-x.com", 22),
            ("a b", 22),
            ("git@github.com", 22),
            ("github.com/x", 22),
            ("github.com", 0),
            ("github.com", 70000),
        ] {
            assert!(validate_known_host(bad.0, bad.1).is_err(), "{bad:?}");
        }
        let lines: Vec<String> =
            ["h ssh-ed25519 A", "h ecdsa-sha2-nistp256 B", "h ssh-rsa C"].map(String::from).to_vec();
        let prints: Vec<String> = ["SHA256:a", "SHA256:b", "SHA256:c"].map(String::from).to_vec();
        let (kept, fp) = keep_trusted(&lines, &prints, &["SHA256:c".to_string(), "SHA256:a".to_string()]);
        assert_eq!(
            (kept, fp),
            (vec![lines[0].clone(), lines[2].clone()], vec!["SHA256:a".to_string(), "SHA256:c".to_string()])
        );
        assert!(keep_trusted(&lines, &prints, &["SHA256:zzz".to_string()]).0.is_empty());
    }

    #[test]
    fn branch_names_are_checked() {
        for ok in ["notturni-backup", "backup/diario", "v1.2", "a"] {
            assert!(validate_branch(ok).is_ok(), "{ok}");
        }
        for bad in
            ["", "-x", "a..b", "a//b", "a/", "a.lock", "x/.hidden", "a b", "a@{u}", "ends.", "é", "--upload-pack=x"]
        {
            assert!(validate_branch(bad).is_err(), "{bad}");
        }
    }

    fn post(slug: &str, parent: Option<&ExportPost>, locale: &str) -> ExportPost {
        ExportPost {
            id: Uuid::new_v4(),
            slug: slug.into(),
            locale: locale.into(),
            title: format!("Titolo \"{slug}\""),
            content: format!("testo di {slug}\n\n"),
            status: "published".into(),
            published_at: None,
            updated_at: Timestamp::from_unix(1_700_000_000).unwrap(),
            author: "anna".into(),
            tags: vec!["uno".into()],
            parent_id: parent.map(|p| p.id),
            position: 0,
            is_wiki: false,
        }
    }

    fn paths(files: &[(String, String)]) -> Vec<&str> {
        files.iter().map(|f| f.0.as_str()).collect()
    }

    #[test]
    fn blogs_are_flat_and_trees_mirror_the_hierarchy() {
        let a = post("intro", None, "it");
        let b = post("install", Some(&a), "it");
        let c = post("deep", Some(&b), "it");
        let d = post("en-page", None, "en");
        let all = [a, b, c, d];
        let blog = build_files("blog", "diario", &all);
        assert_eq!(paths(&blog), [".notturni.json", "en/en-page.md", "it/deep.md", "it/install.md", "it/intro.md"]);
        let wiki = build_files("wiki", "guida", &all);
        assert_eq!(
            paths(&wiki),
            [
                ".notturni.json",
                "en/en-page.md",
                "it/intro/index.md",
                "it/intro/install/deep.md",
                "it/intro/install/index.md"
            ]
        );
        let deep = &wiki.iter().find(|f| f.0.ends_with("deep.md")).unwrap().1;
        assert!(deep.starts_with("---\ntitle: \"Titolo \\\"deep\\\"\"\n"), "{deep}");
        assert!(deep.contains("parent: \"install\"\n") && deep.contains("tags: [\"uno\"]\n"));
        assert!(deep.ends_with("---\n\ntesto di deep\n"));
    }

    #[test]
    fn the_integrated_wiki_of_a_blog_keeps_its_tree_apart() {
        let article = post("articolo", None, "it");
        let page = ExportPost { is_wiki: true, ..post("glossario", None, "it") };
        let term = ExportPost { is_wiki: true, ..post("termine", Some(&page), "it") };
        let files = build_files("blog", "diario", &[article, page, term]);
        assert_eq!(
            paths(&files),
            [".notturni.json", "it/articolo.md", "wiki/it/glossario/index.md", "wiki/it/glossario/termine.md"]
        );
        let article = &files.iter().find(|f| f.0 == "it/articolo.md").unwrap().1;
        assert!(!article.contains("parent:"), "{article}");
    }

    #[test]
    fn orphans_and_hostile_slugs_stay_inside_the_tree() {
        let ghost = post("assente", None, "it");
        let child = post("figlia", Some(&ghost), "it");
        let evil = post("../../etc/passwd", None, "it");
        let files = build_files("docs", "x", &[child, evil]);
        assert_eq!(paths(&files), [".notturni.json", "it/------etc-passwd.md", "it/figlia.md"]);
        assert!(files.iter().all(|f| !f.0.contains("..") && !f.0.starts_with('/')));
    }

    #[test]
    fn fingerprint_tracks_content() {
        let a = vec![("a.md".to_string(), "x".to_string())];
        let b = vec![("a.md".to_string(), "y".to_string())];
        assert_eq!(fingerprint(&a), fingerprint(&a.clone()));
        assert_ne!(fingerprint(&a), fingerprint(&b));
        assert_ne!(fingerprint(&[("ab".into(), "c".into())]), fingerprint(&[("a".into(), "bc".into())]));
    }
}
