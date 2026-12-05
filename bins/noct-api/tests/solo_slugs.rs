//! Blog slug rules in solo mode: only format and collision with the real routes
//! of the frontend. The platform mode is unchanged.

mod common;

use axum::http::StatusCode;
use common::*;
use noct_blogs::rules::{INFRASTRUCTURE_SLUGS, SOLO_ROUTE_COLLISIONS};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;

fn new_blog(slug: &str) -> serde_json::Value {
    json!({"slug": slug, "title": format!("Blog {slug}")})
}

#[tokio::test]
async fn solo_accepts_short_and_platform_reserved_slugs_that_are_not_routes() {
    let env = setup(&[], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let anna = env.user("anna", "utente").await;
    for slug in ["ab", "www", "mail", "blog"] {
        let (s, b) = env.post("/blogs", Some(anna), new_blog(slug)).await;
        assert_eq!(s, StatusCode::CREATED, "{slug}: {b}");
        assert_eq!(b["slug"], slug);
    }
    env.teardown().await;
}

#[tokio::test]
async fn solo_rejects_frontend_route_collisions_with_400() {
    let env = setup(&[], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let anna = env.user("anna", "utente").await;
    for slug in ["post", "admin", "login", "u", "p", "api"] {
        let (s, b) = env.post("/blogs", Some(anna), new_blog(slug)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{slug}: {b}");
        assert!(detail(&b).contains(&format!("'{slug}' collides with a site page.")), "{slug}: {b}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn solo_still_checks_the_format() {
    let env = setup(&[], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let anna = env.user("anna", "utente").await;
    for slug in ["Diario", "-diario", "dia_rio"] {
        let (s, b) = env.post("/blogs", Some(anna), new_blog(slug)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{slug}: {b}");
        assert!(detail(&b).contains("minuscole"), "{slug}: {b}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn platform_keeps_its_slug_rules() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    // "www" (3 characters) fails first on the length limit
    let (s, b) = env.post("/blogs", Some(anna), new_blog("www")).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    assert!(detail(&b).contains("almeno 4"), "{b}");
    let (s, b) = env.post("/blogs", Some(anna), new_blog("admin")).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    assert!(detail(&b).contains("riservato"), "{b}");
    let (s, b) = env.post("/blogs", Some(anna), new_blog("abc")).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    assert!(detail(&b).contains("almeno 4"), "{b}");
    env.teardown().await;
}

/// The proxy must skip the subdomain rewrite for the infrastructure names only: an administrator can assign
/// every other reserved name (`blog`, `journal`), which must then resolve on its subdomain.
#[test]
fn proxy_reserved_subdomains_equal_the_infrastructure_slugs() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../frontend/src/proxy.ts");
    let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let list = source.split("const RESERVED_SUBDOMAINS = new Set([").nth(1).and_then(|s| s.split("])").next());
    let found: BTreeSet<&str> = list.expect("RESERVED_SUBDOMAINS").split('"').skip(1).step_by(2).collect();
    assert_eq!(found, INFRASTRUCTURE_SLUGS.iter().copied().collect());
}

/// Every top-level folder of `frontend/src/app` that matches a static route
/// must appear in `SOLO_ROUTE_COLLISIONS`, so that the list does not drift from the frontend.
#[test]
fn route_collisions_cover_every_static_frontend_route() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../frontend/src/app");
    let entries = std::fs::read_dir(&app).unwrap_or_else(|e| panic!("{}: {e}", app.display()));
    let mut missing = Vec::new();
    for entry in entries {
        let entry = entry.expect("voce di directory");
        if !entry.file_type().expect("tipo file").is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        // dynamic/group routes and Next.js internals: they are not fixed space names
        // names with a dot (feed.xml, sitemap.xml...) do not pass the slug format
        if name.starts_with(['[', '(', '_']) || name.contains('.') {
            continue;
        }
        if !SOLO_ROUTE_COLLISIONS.contains(&name.as_str()) {
            missing.push(name);
        }
    }
    assert!(missing.is_empty(), "rotte del frontend non presenti in SOLO_ROUTE_COLLISIONS: {missing:?}");
}
