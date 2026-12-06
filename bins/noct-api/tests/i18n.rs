//! API messages follow `Accept-Language` (it/en, default it) and every response carries
//! `Vary: Accept-Language`.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

async fn post(env: &Env, path: &str, who: Option<Uuid>, lang: Option<&str>, body: Value) -> (StatusCode, String, bool) {
    let mut req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1{path}"))
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(u) = who {
        req = req.header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(u)));
    }
    if let Some(l) = lang {
        req = req.header(header::ACCEPT_LANGUAGE, l);
    }
    let (s, headers, json) = env.send(req.body(Body::from(body.to_string())).unwrap()).await;
    let vary =
        headers.get_all(header::VARY).iter().any(|v| v.to_str().unwrap().to_lowercase().contains("accept-language"));
    (s, detail(&json).to_string(), vary)
}

#[tokio::test]
async fn generated_validation_uses_the_request_language() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let body = json!({"slug": "altro", "title": "  "});
    let it = "Il titolo del blog non può essere vuoto (max 255 caratteri).";
    let en = "The blog title cannot be empty (max 255 characters).";
    for (lang, want) in
        [(None, it), (Some("en-US,en;q=0.9"), en), (Some("fr"), it), (Some("fr;q=0.9, en;q=0.4"), en), (Some("it"), it)]
    {
        let (s, msg, vary) = post(&env, "/blogs", Some(anna), lang, body.clone()).await;
        assert_eq!((s, msg.as_str(), vary), (StatusCode::BAD_REQUEST, want, true), "{lang:?}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn security_and_core_messages_are_translated() {
    let env = setup(&[], &[]).await;
    let reg = json!({"username": "ab", "email": "ab@example.com", "password": "synthetic-Passw0rd!"});
    let (s, msg, _) = post(&env, "/auth/register", None, None, reg.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::BAD_REQUEST, "Lo username deve avere da 3 a 32 caratteri."));
    let (_, msg, _) = post(&env, "/auth/register", None, Some("en"), reg).await;
    assert_eq!(msg, "The username must be between 3 and 32 characters long.");

    // core: malformed body
    let (s, msg, _) = post(&env, "/auth/register", None, Some("en"), json!("not an object")).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(msg.starts_with("Invalid request body: "), "{msg}");
    let (_, msg, _) = post(&env, "/auth/register", None, None, json!("not an object")).await;
    assert!(msg.starts_with("Corpo della richiesta non valido: "), "{msg}");
    env.teardown().await;
}

#[tokio::test]
async fn vary_is_set_on_success_and_not_found_responses() {
    let env = setup(&[], &[]).await;
    for path in ["/health", "/no-such-route"] {
        let req = Request::builder().uri(format!("/api/v1{path}")).body(Body::empty()).unwrap();
        let (_, headers, _) = env.send(req).await;
        let vary: Vec<_> = headers.get_all(header::VARY).iter().map(|v| v.to_str().unwrap().to_lowercase()).collect();
        assert!(vary.iter().any(|v| v.contains("accept-language")), "{path}: {vary:?}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn admin_messages_follow_the_request_language() {
    let env = setup(&[], &[]).await;
    let root = env.user("root", "super_admin").await;
    let path = format!("/admin/users/{}/reset-password", Uuid::new_v4());
    let (s, msg, vary) = post(&env, &path, Some(root), Some("en"), json!({})).await;
    assert_eq!((s, msg.as_str(), vary), (StatusCode::NOT_FOUND, "User not found.", true));
    let (_, msg, _) = post(&env, &path, Some(root), None, json!({})).await;
    assert_eq!(msg, "Utente non trovato.");
    env.teardown().await;
}

#[tokio::test]
async fn auth_messages_follow_the_request_language() {
    let env = setup(&[], &[]).await;
    let body = json!({"email": "nobody@example.com", "password": "synthetic-Passw0rd!"});
    let (s, msg, _) = post(&env, "/auth/login", None, Some("en-US,en;q=0.9"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::UNAUTHORIZED, "Incorrect email or password."));
    let (_, msg, _) = post(&env, "/auth/login", None, None, body).await;
    assert_eq!(msg, "Email o password non corrette.");
    env.teardown().await;
}

#[tokio::test]
async fn profiles_messages_follow_the_request_language() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let body = json!({"label": "Sito", "url": "ftp://example.com"});
    let (s, msg, vary) = post(&env, "/users/me/social-links", Some(anna), Some("en"), body.clone()).await;
    assert_eq!(
        (s, msg.as_str(), vary),
        (StatusCode::BAD_REQUEST, "The link must be a valid http:// or https:// URL.", true)
    );
    let (_, msg, _) = post(&env, "/users/me/social-links", Some(anna), None, body).await;
    assert_eq!(msg, "Il link deve essere un URL http:// o https:// valido.");
    env.teardown().await;
}

// noct-users has no user-facing message of its own: no assertion here.

/// Sends a request with an optional JSON body and returns the status and the message (`detail`).
async fn call(
    env: &Env,
    method: Method,
    path: &str,
    who: Option<Uuid>,
    lang: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, String) {
    let mut req = Request::builder().method(method).uri(format!("/api/v1{path}"));
    if let Some(u) = who {
        req = req.header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(u)));
    }
    if let Some(l) = lang {
        req = req.header(header::ACCEPT_LANGUAGE, l);
    }
    let body = match body {
        Some(b) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let (s, _, json) = env.send(req.body(body).unwrap()).await;
    (s, detail(&json).to_string())
}

#[tokio::test]
async fn blogs_messages_follow_the_request_language() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    let path = "/blogs/non-esiste";
    let body = Some(json!({"subtitle": "Sottotitolo"}));
    let (s, msg) = call(&env, Method::PATCH, path, Some(anna), Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::NOT_FOUND, "Blog not found."));
    let (_, msg) = call(&env, Method::PATCH, path, Some(anna), None, body).await;
    assert_eq!(msg, "Blog non trovato.");
    env.teardown().await;
}

#[tokio::test]
async fn media_messages_follow_the_request_language() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let path = format!("/blogs/diario/media/{}", Uuid::new_v4());
    let (s, msg) = call(&env, Method::PATCH, &path, Some(anna), Some("en"), Some(json!({}))).await;
    assert_eq!((s, msg.as_str()), (StatusCode::NOT_FOUND, "Media not found."));
    let (_, msg) = call(&env, Method::PATCH, &path, Some(anna), None, Some(json!({}))).await;
    assert_eq!(msg, "Media non trovato.");
    env.teardown().await;
}

#[tokio::test]
async fn posts_messages_follow_the_request_language() {
    let env = setup(&[], &[]).await;
    let path = format!("/posts/{}", Uuid::new_v4());
    let (s, msg) = call(&env, Method::GET, &path, None, Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::NOT_FOUND, "Post not found."));
    let (_, msg) = call(&env, Method::GET, &path, None, None, None).await;
    assert_eq!(msg, "Post non trovato.");
    env.teardown().await;
}

#[tokio::test]
async fn platform_messages_follow_the_request_language() {
    let env = setup(&[], &[]).await;
    let (s, msg) = call(&env, Method::GET, "/site-texts?locale=X1", None, Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::BAD_REQUEST, "Invalid language: two lowercase letters (e.g. it, en)."));
    let (_, msg) = call(&env, Method::GET, "/site-texts?locale=X1", None, None, None).await;
    assert_eq!(msg, "Lingua non valida: due lettere minuscole (es. it, en).");
    env.teardown().await;
}

#[tokio::test]
async fn comments_messages_follow_the_request_language() {
    let env = setup(&["comments"], &[]).await;
    let path = format!("/posts/{}/comments", Uuid::new_v4());
    let body = Some(json!({"content": "Ciao"}));
    let (s, msg) = call(&env, Method::POST, &path, None, Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::NOT_FOUND, "Post not found."));
    let (_, msg) = call(&env, Method::POST, &path, None, None, body).await;
    assert_eq!(msg, "Post non trovato.");
    env.teardown().await;
}

#[tokio::test]
async fn newsletter_messages_follow_the_request_language() {
    let env = setup(&["newsletter"], &[]).await;
    let (s, msg) = call(&env, Method::GET, "/newsletter/confirm", None, Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "The `token` parameter is missing."));
    let (_, msg) = call(&env, Method::GET, "/newsletter/confirm", None, None, None).await;
    assert_eq!(msg, "Parametro `token` mancante.");
    env.teardown().await;
}

#[tokio::test]
async fn gdpr_messages_follow_the_request_language() {
    let env = setup(&["gdpr"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let body = Some(json!({"confirm_username": "altro"}));
    let (s, msg) = call(&env, Method::DELETE, "/users/me", Some(anna), Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::BAD_REQUEST, "The confirmation username is not correct."));
    let (_, msg) = call(&env, Method::DELETE, "/users/me", Some(anna), None, body).await;
    assert_eq!(msg, "Username di conferma non corretto.");
    env.teardown().await;
}

#[tokio::test]
async fn legal_messages_follow_the_request_language() {
    let env = setup(&["legal", "pages"], &[]).await;
    let root = env.user("root", "super_admin").await;
    let path = "/admin/legal/altro/it";
    let (s, msg) = call(&env, Method::GET, path, Some(root), Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::NOT_FOUND, "Unknown document (privacy or cookie)."));
    let (_, msg) = call(&env, Method::GET, path, Some(root), None, None).await;
    assert_eq!(msg, "Documento sconosciuto (privacy o cookie).");
    env.teardown().await;
}

#[tokio::test]
async fn reports_messages_follow_the_request_language() {
    let env = setup(&["reports"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let path = "/blogs/diario/report";
    let body = Some(json!({"reason": "spam"}));
    let (s, msg) = call(&env, Method::POST, path, Some(anna), Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::BAD_REQUEST, "You cannot report your own blog."));
    let (_, msg) = call(&env, Method::POST, path, Some(anna), None, body).await;
    assert_eq!(msg, "Non puoi segnalare il tuo stesso blog.");
    env.teardown().await;
}

#[tokio::test]
async fn federation_messages_follow_the_request_language() {
    let env = setup(&["federation"], &[]).await;
    let root = env.user("root", "super_admin").await;
    let step_up = env.step_up_token(root).await.expect("step-up token");
    let body = json!({"fqdn": "non valido!", "mode": "two_way"});
    let (s, msg) = post_with_step_up(&env, root, &step_up, Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::BAD_REQUEST, "Invalid instance name."));
    let (_, msg) = post_with_step_up(&env, root, &step_up, None, body).await;
    assert_eq!(msg, "Nome dell'istanza non valido.");
    env.teardown().await;
}

/// POST to the federation link admin route, with the step-up token that privileged admin routes require.
async fn post_with_step_up(
    env: &Env,
    who: Uuid,
    step_up: &str,
    lang: Option<&str>,
    body: Value,
) -> (StatusCode, String) {
    let mut req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/admin/federation/links")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {}", env.access_token(who)))
        .header(noct_core::STEP_UP_HEADER, step_up);
    if let Some(l) = lang {
        req = req.header(header::ACCEPT_LANGUAGE, l);
    }
    let (s, _, json) = env.send(req.body(Body::from(body.to_string())).unwrap()).await;
    (s, detail(&json).to_string())
}

#[tokio::test]
async fn git_sync_messages_follow_the_request_language() {
    let env = setup(&["git_sync"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bob = env.user("bob", "utente").await;
    let blog = env.blog("diario", anna, "public").await;
    env.member(blog, bob, "co_autore").await;
    let path = "/blogs/diario/git-sync";
    let (s, msg) = call(&env, Method::GET, path, Some(bob), Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::FORBIDDEN, "Only the owner can manage Git synchronization."));
    let (_, msg) = call(&env, Method::GET, path, Some(bob), None, None).await;
    assert_eq!(msg, "Solo il proprietario può gestire la sincronizzazione Git.");
    env.teardown().await;
}

#[tokio::test]
async fn wiki_messages_follow_the_request_language() {
    let env = setup(&["wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki,docs")]).await;
    let anna = env.user("anna", "utente").await;
    let path = format!("/posts/{}/revisions", Uuid::new_v4());
    let (s, msg) = call(&env, Method::GET, &path, Some(anna), Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::NOT_FOUND, "Post not found."));
    let (_, msg) = call(&env, Method::GET, &path, Some(anna), None, None).await;
    assert_eq!(msg, "Post non trovato.");
    env.teardown().await;
}

#[tokio::test]
async fn discovery_messages_follow_the_request_language() {
    let env = setup(&["discovery"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let path = "/search/posts";
    let (s, msg) = call(&env, Method::GET, path, Some(anna), Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "The `q` parameter is required."));
    let (_, msg) = call(&env, Method::GET, path, Some(anna), None, None).await;
    assert_eq!(msg, "Il parametro `q` è obbligatorio.");
    env.teardown().await;
}

#[tokio::test]
async fn notes_messages_follow_the_request_language() {
    let env = setup(&["notes"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let path = "/blogs/diario/notes/import";
    let body = Some(json!({"bibtex": "testo senza voci"}));
    let (s, msg) = call(&env, Method::POST, path, Some(anna), Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::BAD_REQUEST, "No recognized BibTeX entry."));
    let (_, msg) = call(&env, Method::POST, path, Some(anna), None, body).await;
    assert_eq!(msg, "Nessuna voce BibTeX riconosciuta.");
    env.teardown().await;
}

#[tokio::test]
async fn publications_messages_follow_the_request_language() {
    let env = setup(&["publications"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let path = "/blogs/diario/publications/non-esiste";
    let (s, msg) = call(&env, Method::GET, path, Some(anna), Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::NOT_FOUND, "Publication not found."));
    let (_, msg) = call(&env, Method::GET, path, Some(anna), None, None).await;
    assert_eq!(msg, "Pubblicazione non trovata.");
    env.teardown().await;
}

#[tokio::test]
async fn graph_and_fragments_messages_follow_the_request_language() {
    let env = setup(&["graph", "fragments"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let (s, msg) = call(&env, Method::GET, "/graph?scope=platform", Some(anna), Some("en"), None).await;
    assert_eq!(
        (s, msg.as_str()),
        (StatusCode::FORBIDDEN, "The map of the whole platform is reserved to administrators.")
    );
    let (_, msg) = call(&env, Method::GET, "/graph?scope=platform", Some(anna), None, None).await;
    assert_eq!(msg, "La mappa dell'intera piattaforma è riservata agli amministratori.");
    let post = "/posts/00000000-0000-0000-0000-000000000000/fragments";
    let body = Some(json!({"text": "frammento di prova"}));
    let (s, msg) = call(&env, Method::POST, post, Some(anna), Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::NOT_FOUND, "Post not found."));
    let (_, msg) = call(&env, Method::POST, post, Some(anna), None, body).await;
    assert_eq!(msg, "Post non trovato.");
    env.teardown().await;
}

#[tokio::test]
async fn custom_domains_and_pages_messages_follow_the_request_language() {
    let env = setup(&["custom_domains", "pages"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let path = "/users/me/domain";
    let body = Some(json!({"domain": "non valido"}));
    let (s, msg) = call(&env, Method::POST, path, Some(anna), Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::BAD_REQUEST, "Invalid domain format."));
    let (_, msg) = call(&env, Method::POST, path, Some(anna), None, body).await;
    assert_eq!(msg, "Formato dominio non valido.");
    let (s, msg) = call(&env, Method::GET, "/pages/inizio", Some(anna), Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "The `locale` parameter is required."));
    let (_, msg) = call(&env, Method::GET, "/pages/inizio", Some(anna), None, None).await;
    assert_eq!(msg, "Il parametro `locale` è obbligatorio.");
    env.teardown().await;
}

#[tokio::test]
async fn branding_and_interests_messages_follow_the_request_language() {
    let env = setup(&["branding", "interests"], &[]).await;
    let root = env.user("root", "super_admin").await;
    let body = Some(json!({"twitter_site": "non valido!!"}));
    let (s, msg) = call(&env, Method::PUT, "/admin/seo", Some(root), Some("en"), body.clone()).await;
    assert_eq!(
        (s, msg.as_str()),
        (StatusCode::BAD_REQUEST, "`twitter_site`: an account such as @username (up to 15 characters).")
    );
    let (_, msg) = call(&env, Method::PUT, "/admin/seo", Some(root), None, body).await;
    assert_eq!(msg, "`twitter_site`: un account come @nomeutente (fino a 15 caratteri).");
    env.teardown().await;
}

#[tokio::test]
async fn media_edit_and_link_preview_messages_follow_the_request_language() {
    let env = setup(&["link_preview"], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let path = "/blogs/diario/media/00000000-0000-0000-0000-000000000000/edit";
    let body = Some(json!({"rotate": 45}));
    let (s, msg) = call(&env, Method::POST, path, Some(anna), Some("en"), body.clone()).await;
    assert_eq!((s, msg.as_str()), (StatusCode::BAD_REQUEST, "`rotate` must be 0, 90, 180 or 270."));
    let (_, msg) = call(&env, Method::POST, path, Some(anna), None, body).await;
    assert_eq!(msg, "`rotate` deve essere 0, 90, 180 o 270.");
    let (s, msg) = call(&env, Method::GET, "/link-preview", None, Some("en"), None).await;
    assert_eq!((s, msg.as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "The `url` parameter is required."));
    let (_, msg) = call(&env, Method::GET, "/link-preview", None, None, None).await;
    assert_eq!(msg, "Il parametro `url` è obbligatorio.");
    env.teardown().await;
}
