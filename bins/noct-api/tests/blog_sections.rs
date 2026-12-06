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
