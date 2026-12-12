//! Per-space toggles for the public Bibliografia, Media and Link sections.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

const SECTIONS: [(&str, &str); 3] = [
    ("public_bibliography_enabled", "bibliography"),
    ("public_media_enabled", "media-bibliography"),
    ("public_links_enabled", "links-bibliography"),
];

#[tokio::test]
async fn section_toggles_default_on_and_gate_the_public_endpoints() {
    let env = setup(&["posts", "notes"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    env.blog("diario", anna, "public").await;

    let (s, blog) = env.get("/blogs/diario", None).await;
    assert_eq!(s, StatusCode::OK, "{blog}");
    for (field, path) in SECTIONS {
        assert_eq!(blog[field], true, "{field}");
        assert_eq!(env.get(&format!("/blogs/diario/{path}"), None).await.0, StatusCode::OK, "{path}");
    }

    // only a writer can change the toggles
    assert_eq!(
        env.patch("/blogs/diario", Some(bruno), json!({"public_media_enabled": false})).await.0,
        StatusCode::FORBIDDEN
    );

    for (field, path) in SECTIONS {
        let (s, b) = env.patch("/blogs/diario", Some(anna), json!({ field: false })).await;
        assert_eq!((s, b[field].as_bool()), (StatusCode::OK, Some(false)), "{b}");
        // the other sections stay on
        for (other, other_path) in SECTIONS.iter().filter(|(f, _)| *f != field) {
            assert_eq!(b[*other], true);
            assert_eq!(env.get(&format!("/blogs/diario/{other_path}"), None).await.0, StatusCode::OK);
        }
        // hidden for everyone, owner included
        for who in [None, Some(anna)] {
            assert_eq!(env.get(&format!("/blogs/diario/{path}"), who).await.0, StatusCode::NOT_FOUND, "{path}");
        }
        let (s, b) = env.patch("/blogs/diario", Some(anna), json!({ field: true })).await;
        assert_eq!((s, b[field].as_bool()), (StatusCode::OK, Some(true)), "{b}");
        assert_eq!(env.get(&format!("/blogs/diario/{path}"), None).await.0, StatusCode::OK, "{path}");
    }
    env.teardown().await;
}

/// The `/page` variants search, filter and paginate on the server, and follow the same toggles.
#[tokio::test]
async fn bibliography_pages_search_and_paginate_on_the_server() {
    let env = setup(&["posts", "notes"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    for i in 0..5 {
        let host = if i < 3 { "molti.example.com" } else { "uno.example.com" };
        let body = json!({
            "slug": format!("p{i}"), "title": format!("Città {i}"),
            "content": format!("Testo [link {i}](https://www.{host}/{i}) e ![img {i}](https://img.example.com/{i}.png)[1](#nota-1)"),
            "notes": [{"idx": 1, "content": format!("Nota numero {i}"), "kind": if i == 0 { "book" } else { "web" }}],
        });
        let (s, p) = env.post("/blogs/diario/posts", Some(anna), body).await;
        assert_eq!(s, StatusCode::CREATED, "{p}");
        let (s, p) = env.post(&format!("/posts/{}/publish", p["id"].as_str().unwrap()), Some(anna), json!({})).await;
        assert_eq!(s, StatusCode::OK, "{p}");
    }

    // links: grouped by host, largest group first; page clamped
    let (s, page) = env.get("/blogs/diario/links-bibliography/page?page_size=2&page=9", None).await;
    assert_eq!(s, StatusCode::OK, "{page}");
    assert_eq!(
        (page["total"].as_i64(), page["page"].as_i64(), page["page_count"].as_i64()),
        (Some(5), Some(3), Some(3))
    );
    let (_, first) = env.get("/blogs/diario/links-bibliography/page?page_size=3", None).await;
    assert!(first["items"].as_array().unwrap().iter().all(|e| e["url"].as_str().unwrap().contains("molti")), "{first}");
    assert_eq!((first["years"].as_array().map(Vec::len), first["hosts"].as_i64()), (Some(1), Some(2)));

    // media: accent-insensitive search over the post titles
    let (_, media) = env.get("/blogs/diario/media-bibliography/page?q=citta%204", None).await;
    assert_eq!(media["total"], 1, "{media}");
    assert_eq!(media["items"][0]["url"], "https://img.example.com/4.png");
    let (_, none) = env.get("/blogs/diario/media-bibliography/page?year=1999", None).await;
    assert_eq!((none["total"].as_i64(), none["page_count"].as_i64()), (Some(0), Some(1)));

    // bibliography: kinds of the whole list, kind filter, search
    let (_, bib) = env.get("/blogs/diario/bibliography/page", None).await;
    assert_eq!((bib["total"].as_i64(), bib["kinds"].clone()), (Some(5), json!(["book", "web"])), "{bib}");
    assert_eq!((bib["all_total"].clone(), bib["post_count"].clone()), (json!(5), json!(5)));
    assert_eq!(bib["kind_counts"], json!({"book": 1, "web": 4}));
    let (_, books) = env.get("/blogs/diario/bibliography/page?kind=book", None).await;
    assert_eq!((books["total"].clone(), books["all_total"].clone()), (json!(1), json!(5)));
    let (_, found) = env.get("/blogs/diario/bibliography/page?q=numero%202&sort=cited", None).await;
    assert_eq!((found["total"].as_i64(), found["items"][0]["content"].as_str()), (Some(1), Some("Nota numero 2")));

    // the toggles gate the pages too
    for (field, path) in SECTIONS {
        env.patch("/blogs/diario", Some(anna), json!({ field: false })).await;
        assert_eq!(env.get(&format!("/blogs/diario/{path}/page"), None).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    env.teardown().await;
}
