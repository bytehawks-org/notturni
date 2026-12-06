//! Pure construction of the graph from the rows read from the database, with the tests.

use chrono::{DateTime, Utc};
use noct_core::permalink::permalink_for;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use url::Url;
use uuid::Uuid;

pub struct BlogIn {
    pub slug: String,
    pub title: String,
    pub kind: String,
}

pub struct PostIn {
    pub id: Uuid,
    pub blog_slug: String,
    pub slug: String,
    pub title: String,
    pub locale: String,
    pub status: String,
    pub published_at: Option<DateTime<Utc>>,
}

#[derive(Default)]
pub struct Inputs {
    pub blogs: Vec<BlogIn>,
    pub posts: Vec<PostIn>,
    /// `(post, tag normalizzato)`
    pub tags: Vec<(Uuid, String)>,
    /// Tags of the images a post uses: `(post, tag normalizzato)`. They merge into the same tag nodes.
    pub image_tags: Vec<(Uuid, String)>,
    /// `(post, id categoria, nome)`
    pub categories: Vec<(Uuid, Uuid, String)>,
    /// URLs cited in the text of posts: `(post, url)`
    pub urls: Vec<(Uuid, String)>,
    /// internal links `[[slug]]`: `(post, target slug)`, in the same Space
    pub wikilinks: Vec<(Uuid, String)>,
    /// Slug of the primary blog in `solo` mode: its posts have the path `/post/<slug>`.
    pub primary_slug: Option<String>,
}

pub struct Graph {
    pub nodes: Vec<Value>,
    pub edges: Vec<Value>,
}

/// `(Space slug, post slug)` that a site URL points to: `https://{fqdn}/{blog}/{post}`,
/// `https://{blog}.{fqdn}/{post}` or the relative path `/{blog}/{post}`. `None` for everything else
/// (external sites, pages that are not posts, personal domains).
pub fn link_target(raw: &str, fqdn: &str) -> Option<(String, String)> {
    link_target_with_primary(raw, fqdn, None)
}

/// Like `link_target`, with the primary blog of `solo` mode: `/post/<slug>` (on the site domain)
/// punta al primario. I link `/{primary}/{slug}` restano riconosciuti.
pub fn link_target_with_primary(raw: &str, fqdn: &str, primary: Option<&str>) -> Option<(String, String)> {
    let fqdn = fqdn.trim().to_ascii_lowercase();
    let base = Url::parse(&format!("https://{fqdn}/")).ok()?;
    let url = if raw.starts_with('/') && !raw.starts_with("//") {
        base.join(raw).ok()?
    } else {
        Url::parse(raw.trim()).ok()?
    };
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let segments: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    if host == fqdn || host == format!("www.{fqdn}") {
        if let Some(primary) = primary
            && segments.len() >= 2
            && segments[0] == "post"
        {
            return Some((primary.to_string(), segments[1].to_string()));
        }
        return (segments.len() >= 2).then(|| (segments[0].to_string(), segments[1].to_string()));
    }
    let blog = host.strip_suffix(&format!(".{fqdn}"))?;
    (!segments.is_empty() && !blog.contains('.')).then(|| (blog.to_string(), segments[0].to_string()))
}

/// The graph: nodes `blog`, `post`, `tag`, `category`; edges `in` (post → Space), `tag`, `image_tag` (a tag of an image the post uses), `category` and `link`
/// (post → post, with `via` = `url` or `wiki`). A tag or a category appears only if it links included posts;
/// links to posts outside the set, to themselves or duplicates are discarded.
pub fn build(inputs: &Inputs, fqdn: &str) -> Graph {
    let post_ids: HashSet<Uuid> = inputs.posts.iter().map(|p| p.id).collect();
    let mut nodes: Vec<Value> = Vec::new();
    let mut edges: Vec<Value> = Vec::new();

    let used_blogs: HashSet<&str> = inputs.posts.iter().map(|p| p.blog_slug.as_str()).collect();
    for b in inputs.blogs.iter().filter(|b| used_blogs.contains(b.slug.as_str())) {
        nodes.push(
            json!({"id": format!("blog:{}", b.slug), "type": "blog", "label": b.title, "slug": b.slug, "kind": b.kind}),
        );
    }
    for p in &inputs.posts {
        nodes.push(json!({
            "id": format!("post:{}", p.id), "type": "post", "label": p.title, "blog": p.blog_slug, "slug": p.slug,
            "locale": p.locale, "status": p.status, "published_at": p.published_at,
            "path": permalink_for(&p.blog_slug, &p.slug, inputs.primary_slug.as_deref(), true),
        }));
        edges
            .push(json!({"source": format!("post:{}", p.id), "target": format!("blog:{}", p.blog_slug), "type": "in"}));
    }

    let mut tag_nodes: BTreeMap<&str, ()> = BTreeMap::new();
    for (post, tag) in inputs.tags.iter().filter(|(p, _)| post_ids.contains(p)) {
        tag_nodes.insert(tag, ());
        edges.push(json!({"source": format!("post:{post}"), "target": format!("tag:{tag}"), "type": "tag"}));
    }
    let own: HashSet<(Uuid, &str)> = inputs.tags.iter().map(|(p, t)| (*p, t.as_str())).collect();
    let mut seen_image: HashSet<(Uuid, &str)> = HashSet::new();
    for (post, tag) in inputs.image_tags.iter().filter(|(p, _)| post_ids.contains(p)) {
        tag_nodes.insert(tag, ());
        if !own.contains(&(*post, tag.as_str())) && seen_image.insert((*post, tag.as_str())) {
            edges.push(json!({"source": format!("post:{post}"), "target": format!("tag:{tag}"), "type": "image_tag"}));
        }
    }
    for tag in tag_nodes.keys() {
        nodes.push(json!({"id": format!("tag:{tag}"), "type": "tag", "label": format!("#{tag}"), "tag": tag}));
    }
    let mut cat_nodes: BTreeMap<Uuid, &str> = BTreeMap::new();
    for (post, cat, name) in inputs.categories.iter().filter(|(p, _, _)| post_ids.contains(p)) {
        cat_nodes.insert(*cat, name);
        edges.push(json!({"source": format!("post:{post}"), "target": format!("cat:{cat}"), "type": "category"}));
    }
    for (id, name) in &cat_nodes {
        nodes.push(json!({"id": format!("cat:{id}"), "type": "category", "label": name}));
    }

    let by_slug: HashMap<(&str, &str), Uuid> =
        inputs.posts.iter().map(|p| ((p.blog_slug.as_str(), p.slug.as_str()), p.id)).collect();
    let blog_of: HashMap<Uuid, &str> = inputs.posts.iter().map(|p| (p.id, p.blog_slug.as_str())).collect();
    let mut seen: HashSet<(Uuid, Uuid)> = HashSet::new();
    let mut link = |from: Uuid, to: Uuid, via: &str, edges: &mut Vec<Value>| {
        if from != to && seen.insert((from, to)) {
            edges.push(
                json!({"source": format!("post:{from}"), "target": format!("post:{to}"), "type": "link", "via": via}),
            );
        }
    };
    for (post, url) in inputs.urls.iter().filter(|(p, _)| post_ids.contains(p)) {
        if let Some((blog, slug)) = link_target_with_primary(url, fqdn, inputs.primary_slug.as_deref())
            && let Some(&to) = by_slug.get(&(blog.as_str(), slug.as_str()))
        {
            link(*post, to, "url", &mut edges);
        }
    }
    for (post, target) in inputs.wikilinks.iter().filter(|(p, _)| post_ids.contains(p)) {
        if let Some(&to) = blog_of.get(post).and_then(|b| by_slug.get(&(*b, target.as_str()))) {
            link(*post, to, "wiki", &mut edges);
        }
    }
    Graph { nodes, edges }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_urls_resolve_to_blog_and_post() {
        let t = |u: &str| link_target(u, "Notturni.EU");
        let want = Some(("diario".to_string(), "primo".to_string()));
        assert_eq!(t("https://notturni.eu/diario/primo"), want);
        assert_eq!(t("http://www.notturni.eu/diario/primo/#nota-1"), want);
        assert_eq!(t("https://diario.notturni.eu/primo"), want);
        assert_eq!(t("/diario/primo"), want);
        assert_eq!(t("/diario/primo?x=1"), want);
        for none in [
            "https://example.com/diario/primo",
            "https://notturni.eu/diario",
            "https://notturni.eu/",
            "https://a.b.notturni.eu/primo",
            "https://diario.notturni.eu/",
            "//evil.com/diario/primo",
            "mailto:a@notturni.eu",
            "javascript:alert(1)",
            "#nota-1",
            "notturni.eu/diario/primo",
            "",
        ] {
            assert_eq!(t(none), None, "{none}");
        }
    }

    fn post(blog: &str, slug: &str) -> PostIn {
        PostIn {
            id: Uuid::new_v4(),
            blog_slug: blog.into(),
            slug: slug.into(),
            title: format!("T {slug}"),
            locale: "it".into(),
            status: "published".into(),
            published_at: None,
        }
    }

    fn count(g: &Graph, key: &str, ty: &str) -> usize {
        g.nodes.iter().chain(g.edges.iter()).filter(|v| v[key] == ty).count()
    }

    #[test]
    fn graph_connects_posts_through_tags_categories_and_links() {
        let (a, b, c) = (post("diario", "a"), post("diario", "b"), post("guida", "c"));
        let outside = Uuid::new_v4();
        let cat = Uuid::new_v4();
        let inputs = Inputs {
            blogs: vec![
                BlogIn { slug: "diario".into(), title: "Diario".into(), kind: "blog".into() },
                BlogIn { slug: "guida".into(), title: "Guida".into(), kind: "wiki".into() },
                BlogIn { slug: "vuoto".into(), title: "Vuoto".into(), kind: "blog".into() },
            ],
            tags: vec![
                (a.id, "rust".into()),
                (b.id, "rust".into()),
                (c.id, "wiki".into()),
                (outside, "fantasma".into()),
            ],
            categories: vec![(a.id, cat, "Appunti".into()), (outside, Uuid::new_v4(), "Fuori".into())],
            urls: vec![
                (a.id, "https://notturni.eu/diario/b".into()),
                (a.id, "/diario/b".into()),                    // duplicato
                (b.id, "https://notturni.eu/diario/b".into()), // su se stesso
                (b.id, "https://diario.notturni.eu/a".into()),
                (c.id, "https://example.com/diario/a".into()), // esterno
                (c.id, "https://notturni.eu/diario/inesistente".into()),
            ],
            wikilinks: vec![(c.id, "c".into()), (c.id, "assente".into())],
            posts: vec![a, b, c],
            primary_slug: None,
            image_tags: vec![],
        };
        let g = build(&inputs, "notturni.eu");
        assert_eq!((count(&g, "type", "blog"), count(&g, "type", "post")), (2, 3), "lo Spazio senza post non compare");
        assert_eq!(count(&g, "type", "tag"), 2 + 3, "2 nodi tag + 3 archi tag (il tag fuori insieme non c'è)");
        assert_eq!(g.nodes.iter().filter(|n| n["type"] == "category").count(), 1);
        assert_eq!(g.edges.iter().filter(|e| e["type"] == "category").count(), 1);
        let links: Vec<_> = g.edges.iter().filter(|e| e["type"] == "link").collect();
        assert_eq!(
            links.len(),
            2,
            "a→b una sola volta, b→a dal sottodominio; niente self-link, esterni o inesistenti: {links:?}"
        );
        assert!(links.iter().all(|l| l["via"] == "url"));
        assert!(g.edges.iter().filter(|e| e["type"] == "in").count() == 3);
        assert!(!g.nodes.iter().any(|n| n["label"] == "#fantasma" || n["label"] == "Fuori"));
    }

    #[test]
    fn image_tags_merge_into_tag_nodes_without_duplicate_edges() {
        let (a, b) = (post("diario", "a"), post("diario", "b"));
        let outside = Uuid::new_v4();
        let inputs = Inputs {
            tags: vec![(a.id, "rust".into())],
            image_tags: vec![
                (a.id, "rust".into()), // the post already has this tag: no image_tag edge
                (b.id, "rust".into()), // merges into the same node
                (b.id, "foto".into()), // node created only by the image
                (b.id, "foto".into()), // duplicate
                (outside, "fantasma".into()),
            ],
            posts: vec![a, b],
            ..Default::default()
        };
        let g = build(&inputs, "notturni.eu");
        assert_eq!(count(&g, "type", "tag"), 2 + 1, "2 nodes (rust, foto) + 1 tag edge");
        let image: Vec<_> = g.edges.iter().filter(|e| e["type"] == "image_tag").collect();
        assert_eq!(image.len(), 2, "{image:?}");
        assert!(!g.nodes.iter().any(|n| n["label"] == "#fantasma"));
    }

    #[test]
    fn solo_primary_post_urls_resolve_to_primary_blog() {
        let want = Some(("anna".to_string(), "ciao".to_string()));
        let t = |u: &str| link_target_with_primary(u, "example.com", Some("anna"));
        assert_eq!(t("/post/ciao"), want);
        assert_eq!(t("https://example.com/post/ciao"), want);
        assert_eq!(t("/anna/ciao"), want, "i link vecchi `/{{primary}}/{{post}}` restano riconosciuti");
        assert_eq!(t("https://anna.example.com/ciao"), want);
    }

    #[test]
    fn without_primary_post_prefix_is_a_blog_slug() {
        assert_eq!(
            link_target_with_primary("/post/ciao", "example.com", None),
            Some(("post".to_string(), "ciao".to_string()))
        );
        assert_eq!(link_target_with_primary("/anna/ciao", "example.com", None), Some(("anna".into(), "ciao".into())));
    }

    #[test]
    fn solo_primary_posts_are_emitted_under_post_prefix() {
        let (a, b) = (post("anna", "ciao"), post("diario", "x"));
        let inputs = Inputs { posts: vec![a, b], primary_slug: Some("anna".into()), ..Default::default() };
        let g = build(&inputs, "notturni.eu");
        let paths: Vec<&str> =
            g.nodes.iter().filter(|n| n["type"] == "post").filter_map(|n| n["path"].as_str()).collect();
        assert_eq!(paths, vec!["/post/ciao", "/diario/x"]);
    }

    #[test]
    fn solo_primary_post_link_written_as_post_prefix_is_detected() {
        let (a, b) = (post("diario", "a"), post("anna", "ciao"));
        let (a_id, b_id) = (a.id, b.id);
        let inputs = Inputs {
            urls: vec![(a_id, "https://notturni.eu/post/ciao".into())],
            posts: vec![a, b],
            primary_slug: Some("anna".into()),
            ..Default::default()
        };
        let g = build(&inputs, "notturni.eu");
        let links: Vec<_> = g.edges.iter().filter(|e| e["type"] == "link").collect();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0]["target"], format!("post:{b_id}"));
    }

    #[test]
    fn wiki_links_resolve_within_the_same_space() {
        let (home, install, other) = (post("guida", "home"), post("guida", "install"), post("altro", "install"));
        let inputs = Inputs {
            blogs: vec![],
            wikilinks: vec![(home.id, "install".into())],
            posts: vec![home, install, other],
            ..Default::default()
        };
        let g = build(&inputs, "notturni.eu");
        let links: Vec<_> = g.edges.iter().filter(|e| e["type"] == "link").collect();
        assert_eq!(links.len(), 1);
        assert_eq!(
            (links[0]["via"].as_str(), links[0]["target"] == format!("post:{}", inputs.posts[1].id)),
            (Some("wiki"), true)
        );
    }
}
