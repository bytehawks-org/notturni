//! Privacy notice and cookie policy: templates per language, controller data, adaptation to the active features,
//! publication as site pages, added languages and protections (missing data, pre-existing page).

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

fn doc<'a>(overview: &'a Value, doc: &str, locale: &str) -> &'a Value {
    overview["documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["doc"] == doc && d["locale"] == locale)
        .expect("documento")
}

fn complete() -> Value {
    json!({
        "controller_name": "Associazione Esempio APS",
        "controller_address": "Via Roma 1, 00100 Roma (RM), Italia",
        "controller_email": "privacy@example.com",
        "hosting_description": "Hetzner Online GmbH (Germania, UE) per server e storage",
        // the audit archive is active by default: the text must say how long it is kept
        "audit_archive_retention": "24 mesi",
    })
}

#[tokio::test]
async fn templates_adapt_to_active_features_and_publish_as_site_pages() {
    let env = setup(&["legal", "pages", "newsletter", "comments"], &[]).await;
    let root = env.user("root", "super_admin").await;
    let anna = env.user("anna", "utente").await;

    // only the administrators
    assert_eq!(env.get("/admin/legal", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(env.get("/admin/legal", Some(anna)).await.0, StatusCode::FORBIDDEN);

    // the four templates are there at once, not published and incomplete; the active features are detected
    let (s, ov) = env.get("/admin/legal", Some(root)).await;
    assert_eq!(s, StatusCode::OK, "{ov}");
    assert_eq!(ov["documents"].as_array().unwrap().len(), 4);
    assert_eq!(ov["template_locales"], json!(["it", "en"]));
    assert_eq!(
        (ov["flags"]["newsletter"].clone(), ov["flags"]["sso"].clone(), ov["flags"]["backup"].clone()),
        (json!(true), json!(false), json!(false))
    );
    let privacy_it = doc(&ov, "privacy", "it");
    assert_eq!((privacy_it["published"].clone(), privacy_it["customized"].clone()), (json!(false), json!(false)));
    for name in ["controller_name", "controller_address", "controller_email", "hosting_description"] {
        assert!(privacy_it["missing"].as_array().unwrap().contains(&json!(name)), "{name} manca");
    }
    assert_eq!(privacy_it["issues"], json!([]), "i modelli forniti non hanno errori");
    assert_eq!(
        (ov["values"]["audit_days"].clone(), ov["values"]["audit_archive_days"].clone()),
        (json!("35"), json!("365"))
    );

    // without the controller data it is not published
    let (s, b) = env.post("/admin/legal/privacy/it/publish", Some(root), json!({})).await;
    assert_eq!((s, detail(&b).contains("dati mancanti")), (StatusCode::BAD_REQUEST, true), "{b}");
    assert_eq!(env.get("/pages/privacy?locale=it", None).await.0, StatusCode::NOT_FOUND);

    // invalid data
    for bad in [
        json!({"controller_email": "non-una-email"}),
        json!({"controller_name": "a{{b}}c"}),
        json!({"controller_name": "a\nb"}),
        json!({"minimum_age": 5}),
    ] {
        assert_eq!(env.put("/admin/legal/settings", Some(root), bad.clone()).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (s, ov) = env.put("/admin/legal/settings", Some(root), complete()).await;
    assert_eq!(s, StatusCode::OK, "{ov}");
    assert_eq!(ov["settings"]["controller_name"], "Associazione Esempio APS");
    assert_eq!(doc(&ov, "privacy", "it")["missing"], json!([]));

    // publication: the resolved text becomes a public page, adapted to the active modules
    let (s, d) = env.post("/admin/legal/privacy/it/publish", Some(root), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!((d["published"].clone(), d["stale"].clone()), (json!(true), json!(false)));
    let (s, page) = env.get("/pages/privacy?locale=it", None).await;
    assert_eq!(s, StatusCode::OK, "{page}");
    let text = page["content"].as_str().unwrap();
    assert_eq!(page["title"], "Informativa sulla privacy");
    assert!(
        text.contains("Associazione Esempio APS") && text.contains("privacy@example.com") && text.contains("Hetzner")
    );
    assert!(text.contains("**Newsletter.**") && text.contains("**Commenti.**"), "funzioni attive descritte");
    assert!(
        !text.contains("Accesso con un account esterno") && !text.contains("Analisi automatica delle immagini"),
        "funzioni spente assenti"
    );
    assert!(
        text.contains("non ha designato un Responsabile") && text.contains("35 giorni"),
        "valori dedotti e DPO assente"
    );
    assert!(!text.contains("{{") && !text.contains("}}"), "nessun segnaposto residuo");
    assert!(!text.starts_with("# "), "il titolo lo mostra la pagina: il testo non lo ripete");

    // the cookie policy lists the cookies really used and not those of disabled features
    env.post("/admin/legal/cookie/it/publish", Some(root), json!({})).await;
    let cookie = env.get("/pages/cookie-policy?locale=it", None).await.1["content"].as_str().unwrap().to_string();
    for name in ["noct_refresh_token", "noct_csrf_token", "notturni_ui_locale", "notturni_theme_mode"] {
        assert!(cookie.contains(name), "{name}");
    }
    assert!(!cookie.contains("noct_sso_state") && !cookie.contains("Turnstile"), "SSO e Turnstile non sono attivi");

    // public list for the footer links; non-existent language → the best available
    let (s, links) = env.get("/legal/public?locale=it", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        links.as_array().unwrap().iter().map(|l| l["slug"].as_str().unwrap()).collect::<Vec<_>>(),
        ["privacy", "cookie-policy"]
    );
    assert_eq!(env.get("/legal/public?locale=fr", None).await.1[0]["locale"], "it");

    // changing the data rewrites the published pages; emptying a datum they use is refused
    let mut renamed = complete();
    renamed["controller_name"] = json!("Nuova Associazione");
    assert_eq!(env.put("/admin/legal/settings", Some(root), renamed).await.0, StatusCode::OK);
    assert!(
        env.get("/pages/privacy?locale=it", None).await.1["content"].as_str().unwrap().contains("Nuova Associazione")
    );
    let (s, b) = env.put("/admin/legal/settings", Some(root), json!({"controller_name": "X"})).await;
    assert_eq!((s, detail(&b).contains("pubblicato")), (StatusCode::BAD_REQUEST, true), "{b}");

    let audit: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action LIKE 'legal.%'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert!(audit >= 4, "{audit}");
    env.teardown().await;

    // the optional features appear only if active: same installation without newsletter or comments
    let env = setup(&["legal", "pages"], &[]).await;
    let root = env.user("root", "super_admin").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;
    env.post("/admin/legal/privacy/it/publish", Some(root), json!({})).await;
    let text = env.get("/pages/privacy?locale=it", None).await.1["content"].as_str().unwrap().to_string();
    assert!(
        !text.contains("**Newsletter.**") && !text.contains("**Commenti.**"),
        "senza i moduli il testo non li cita"
    );
    env.teardown().await;
}

#[tokio::test]
async fn editing_translations_stale_detection_and_page_conflicts() {
    let env = setup(&["legal", "pages"], &[]).await;
    let root = env.user("root", "super_admin").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;
    let url = "/admin/legal/privacy";

    // an edit makes the document «customized»; the restore brings it back to the template
    let (_, d) = env.get(&format!("{url}/it"), Some(root)).await;
    let original = d["content"].as_str().unwrap().to_string();
    let (s, d) = env
        .put(
            &format!("{url}/it"),
            Some(root),
            json!({"title": "Privacy", "content": format!("{original}\nUna riga in più.\n")}),
        )
        .await;
    assert_eq!((s, d["customized"].clone()), (StatusCode::OK, json!(true)), "{d}");
    let (_, d) = env.post(&format!("{url}/it/reset"), Some(root), json!({})).await;
    assert_eq!((d["customized"].clone(), d["content"].as_str().unwrap()), (json!(false), original.as_str()));

    // a typo in the template (non-existent variable) blocks the publication
    let (_, d) = env
        .put(
            &format!("{url}/it"),
            Some(root),
            json!({"title": "Privacy", "content": "Ciao {{non_esiste}} e {{#if boh}}x{{/if}}"}),
        )
        .await;
    assert_eq!(d["issues"].as_array().unwrap().len(), 2, "{d}");
    let (s, b) = env.post(&format!("{url}/it/publish"), Some(root), json!({})).await;
    assert_eq!((s, detail(&b).contains("errori nel testo")), (StatusCode::BAD_REQUEST, true), "{b}");
    env.post(&format!("{url}/it/reset"), Some(root), json!({})).await;

    // pubblicato → modificato = da ripubblicare
    assert_eq!(env.post(&format!("{url}/it/publish"), Some(root), json!({})).await.0, StatusCode::OK);
    let (_, d) = env
        .put(
            &format!("{url}/it"),
            Some(root),
            json!({"title": "Informativa", "content": format!("{original}\nIntegrazione.\n")}),
        )
        .await;
    assert_eq!((d["published"].clone(), d["stale"].clone()), (json!(true), json!(true)));
    let (_, d) = env.post(&format!("{url}/it/publish"), Some(root), json!({})).await;
    assert_eq!(d["stale"], false);
    assert_eq!(env.get("/pages/privacy?locale=it", None).await.1["title"], "Informativa");

    // new language: starts from a copy of another, is published as a translation of the same page
    let (s, b) = env.post(&format!("{url}/de/reset"), Some(root), json!({})).await;
    assert_eq!((s, detail(&b).contains("from")), (StatusCode::BAD_REQUEST, true), "{b}");
    let (s, d) = env.post(&format!("{url}/de/reset"), Some(root), json!({"from": "en"})).await;
    assert_eq!(
        (s, d["has_template"].clone(), d["customized"].clone()),
        (StatusCode::OK, json!(false), json!(true)),
        "{d}"
    );
    assert_eq!(env.post(&format!("{url}/de/publish"), Some(root), json!({})).await.0, StatusCode::OK);
    assert_eq!(env.get("/pages/privacy?locale=de", None).await.0, StatusCode::OK);
    let page_id = env.get("/pages/privacy?locale=it", None).await.1["id"].as_str().unwrap().to_string();
    let (_, tr) = env.get(&format!("/pages/{page_id}/translations"), None).await;
    let mut langs: Vec<_> = tr.as_array().unwrap().iter().map(|p| p["locale"].as_str().unwrap().to_string()).collect();
    langs.sort();
    assert_eq!(langs, ["de", "it"]);
    assert_eq!(env.get("/legal/public?locale=de", None).await.1[0]["locale"], "de");

    // the languages of the template cannot be deleted; the added one can, with its page
    assert_eq!(env.delete(&format!("{url}/it"), Some(root)).await, StatusCode::BAD_REQUEST);
    assert_eq!(env.delete(&format!("{url}/de"), Some(root)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.get("/pages/privacy?locale=de", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get(&format!("{url}/de"), Some(root)).await.0, StatusCode::NOT_FOUND);

    // withdrawing the page removes it from the site but keeps the text
    let (_, d) = env.post(&format!("{url}/it/unpublish"), Some(root), json!({})).await;
    assert_eq!(d["published"], false);
    assert_eq!(env.get("/pages/privacy?locale=it", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get("/legal/public?locale=it", None).await.1.as_array().unwrap().len(), 0);

    // a page with the same address created by hand is not overwritten without confirmation
    let (s, _) = env
        .post("/pages", Some(root), json!({"slug": "cookie-policy", "locale": "it", "title": "Vecchia", "content": "testo manuale", "is_published": true}))
        .await;
    assert_eq!(s, StatusCode::CREATED);
    let (s, b) = env.post("/admin/legal/cookie/it/publish", Some(root), json!({})).await;
    assert_eq!((s, detail(&b).contains("conferma")), (StatusCode::CONFLICT, true), "{b}");
    assert_eq!(env.get("/pages/cookie-policy?locale=it", None).await.1["content"], "testo manuale");
    assert_eq!(
        env.post("/admin/legal/cookie/it/publish", Some(root), json!({"replace_existing": true})).await.0,
        StatusCode::OK
    );
    assert!(
        env.get("/pages/cookie-policy?locale=it", None).await.1["content"]
            .as_str()
            .unwrap()
            .contains("noct_refresh_token")
    );

    // documento o lingua sconosciuti
    assert_eq!(env.get("/admin/legal/termini/it", Some(root)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get("/admin/legal/privacy/ita", Some(root)).await.0, StatusCode::BAD_REQUEST);
    env.teardown().await;
}

#[tokio::test]
async fn tenant_smtp_sentence_follows_toggle_and_saved_rows() {
    const MARKER: &str = "fornitore di posta elettronica scelto dall'autore del blog";
    let env = setup(&["legal", "pages", "newsletter"], &[]).await;
    let root = env.user("root", "super_admin").await;
    let anna = env.user("anna", "utente").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;

    // di default: interruttore spento e nessuna riga SMTP di tenant → fatto falso, frase assente
    let (_, ov) = env.get("/admin/legal", Some(root)).await;
    assert_eq!(ov["flags"]["tenant_smtp"], json!(false), "{ov}");
    env.post("/admin/legal/privacy/it/publish", Some(root), json!({})).await;
    let text = env.get("/pages/privacy?locale=it", None).await.1["content"].as_str().unwrap().to_string();
    assert!(text.contains("**Newsletter.**") && !text.contains(MARKER), "frase assente senza SMTP proprio");

    // interruttore di piattaforma acceso → fatto vero, frase presente
    let (s, b) = env.patch("/admin/newsletter/settings", Some(root), json!({"custom_smtp_allowed": true})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (_, ov) = env.get("/admin/legal", Some(root)).await;
    assert_eq!(ov["flags"]["tenant_smtp"], json!(true), "{ov}");
    env.post("/admin/legal/privacy/it/publish", Some(root), json!({})).await;
    let text = env.get("/pages/privacy?locale=it", None).await.1["content"].as_str().unwrap().to_string();
    assert!(text.contains(MARKER), "frase presente con interruttore acceso");

    // switch off but with a saved user SMTP row → true fact
    env.patch("/admin/newsletter/settings", Some(root), json!({"custom_smtp_allowed": false})).await;
    sqlx::query(
        "INSERT INTO newsletter_smtp_user (user_id, host, port, security, username, password_sealed, from_email)
         VALUES ($1, 'smtp.anna.example.com', 587, 'starttls', 'anna-smtp', 'SEALED-ANNA-USER', 'anna@example.com')",
    )
    .bind(anna)
    .execute(&env.pool)
    .await
    .unwrap();
    let (_, ov) = env.get("/admin/legal", Some(root)).await;
    assert_eq!(ov["flags"]["tenant_smtp"], json!(true), "{ov}");
    env.post("/admin/legal/privacy/it/publish", Some(root), json!({})).await;
    let text = env.get("/pages/privacy?locale=it", None).await.1["content"].as_str().unwrap().to_string();
    assert!(text.contains(MARKER), "frase presente con riga salvata");
    env.teardown().await;
}

/// In `solo` the own SMTP is always allowed: the sentence appears only if a configuration is saved,
/// even with the platform switch left on.
#[tokio::test]
async fn tenant_smtp_sentence_in_solo_needs_a_saved_row() {
    let env = setup(&["legal", "pages", "newsletter"], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let root = env.user("root", "super_admin").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;
    sqlx::query(
        "INSERT INTO newsletter_platform_settings (id, custom_smtp_allowed) VALUES (1, true)
         ON CONFLICT (id) DO UPDATE SET custom_smtp_allowed = true",
    )
    .execute(&env.pool)
    .await
    .unwrap();

    let (_, ov) = env.get("/admin/legal", Some(root)).await;
    assert_eq!(ov["flags"]["tenant_smtp"], json!(false), "{ov}");

    sqlx::query(
        "INSERT INTO newsletter_smtp_user (user_id, host, port, security, username, password_sealed, from_email)
         VALUES ($1, 'smtp.root.example.com', 587, 'starttls', 'root-smtp', 'SEALED-ROOT-USER', 'root@example.com')",
    )
    .bind(root)
    .execute(&env.pool)
    .await
    .unwrap();
    let (_, ov) = env.get("/admin/legal", Some(root)).await;
    assert_eq!(ov["flags"]["tenant_smtp"], json!(true), "{ov}");
    env.teardown().await;
}

async fn reader_flag(env: &Env, root: uuid::Uuid) -> Value {
    env.get("/admin/legal", Some(root)).await.1["flags"]["reader_accounts"].clone()
}

/// `reader_accounts` follows the effective sign-up: `solo`, enabled by the admin, with SMTP and a captcha secret.
/// The notice describes the two-step flow and says that readers are not in the directory.
#[tokio::test]
async fn reader_accounts_sentence_follows_the_effective_signup() {
    use noct_core::{
        Config,
        mail::{SmtpConfig, SmtpSecurity},
    };
    let full = |c: &mut Config| {
        c.smtp = Some(SmtpConfig {
            host: "smtp.example.com".into(),
            connect_addr: None,
            port: 25,
            security: SmtpSecurity::None,
            user: None,
            password: None,
            from: "noct@example.com".into(),
        });
        c.turnstile_secret_key = Some("s3cret".into());
    };
    let env = setup_configured(&["legal", "pages"], &[("NOCT_DEPLOYMENT_MODE", "solo")], &full).await;
    let root = env.user("root", "super_admin").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;
    assert_eq!(reader_flag(&env, root).await, json!(false));
    sqlx::query("UPDATE platform_config SET reader_signup_enabled = TRUE").execute(&env.pool).await.unwrap();
    assert_eq!(reader_flag(&env, root).await, json!(true));
    env.post("/admin/legal/privacy/en/publish", Some(root), json!({})).await;
    let text = env.get("/pages/privacy?locale=en", None).await.1["content"].as_str().unwrap().to_string();
    assert!(text.contains("never listed in the public user directory"), "{text}");
    assert!(text.contains("we first process only your email address"), "{text}");
    env.teardown().await;

    // SMTP without a captcha secret: the sign-up is off, the notice does not mention it
    let no_captcha = |c: &mut Config| {
        full(c);
        c.turnstile_secret_key = None;
    };
    let env = setup_configured(&["legal", "pages"], &[("NOCT_DEPLOYMENT_MODE", "solo")], &no_captcha).await;
    let root = env.user("root", "super_admin").await;
    sqlx::query("UPDATE platform_config SET reader_signup_enabled = TRUE").execute(&env.pool).await.unwrap();
    assert_eq!(env.get("/admin/legal", Some(root)).await.1["flags"]["reader_accounts"], json!(false));
    env.teardown().await;
}

const HUB_IT: &str = "Ricerca federata: testo cercato";
const HUB_EN: &str = "Federated search: text searched";
const ORIGIN_IT: &str = "Ricerca federata: post pubblici";
const ORIGIN_EN: &str = "Federated search: public posts";

/// Inserts a link of the synthetic peer `peer`. One-way links follow `noct-federation` `links::shares`:
/// the requester (outbound) answers the peer, the receiver (inbound) queries it.
async fn federation_link(env: &Env, peer: &str, direction: &str) {
    let (share_out, share_in) = (direction == "outbound", direction == "inbound");
    sqlx::query(
        "INSERT INTO federation_links (id, peer_fqdn, direction, requested_mode, mode, peer_kind, state,
                                       share_out, share_in, expires_at)
         VALUES (gen_random_uuid(), $1, $2::federation_link_direction, 'one_way', 'one_way', 'platform',
                 'active', $3, $4, now() + interval '1 day')",
    )
    .bind(peer)
    .bind(direction)
    .bind(share_out)
    .bind(share_in)
    .execute(&env.pool)
    .await
    .unwrap();
}

/// Marks one public space of `owner` as shared with the federation.
async fn share_space(env: &Env, owner: uuid::Uuid) {
    let blog = env.blog("cronache", owner, "public").await;
    sqlx::query("INSERT INTO federation_space_settings (blog_id, shared, owner_id) VALUES ($1, true, $2)")
        .bind(blog)
        .bind(owner)
        .execute(&env.pool)
        .await
        .unwrap();
}

async fn federation_flags(env: &Env, root: uuid::Uuid) -> Value {
    env.get("/admin/legal", Some(root)).await.1["flags"].clone()
}

/// Checks the three flags of the federation: hub, origin and the module as a whole.
fn assert_roles(flags: &Value, hub: bool, origin: bool) {
    assert_eq!(flags["federation_hub"], json!(hub), "{flags}");
    assert_eq!(flags["federation_origin"], json!(origin), "{flags}");
    assert_eq!(flags["federation"], json!(hub || origin), "{flags}");
}

/// Publishes the privacy page in `locale` and returns its text.
async fn published_privacy(env: &Env, root: uuid::Uuid, locale: &str) -> String {
    let (s, b) = env.post(&format!("/admin/legal/privacy/{locale}/publish"), Some(root), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    env.get(&format!("/pages/privacy?locale={locale}"), None).await.1["content"].as_str().unwrap().to_string()
}

/// The federation sentences follow the active links, the block of a peer and the shared spaces.
#[tokio::test]
async fn federation_sentences_follow_links_blocks_and_shared_spaces() {
    let env = setup(&["legal", "pages", "federation"], &[]).await;
    let root = env.user("root", "super_admin").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;

    assert_roles(&federation_flags(&env, root).await, false, false);
    let it = published_privacy(&env, root, "it").await;
    assert!(!it.contains(HUB_IT) && !it.contains(ORIGIN_IT), "nessuna frase senza collegamenti");

    // link in which this instance queries the peer: the search text goes there, 15 minutes of cache in memory
    federation_link(&env, "hub.example.com", "inbound").await;
    assert_roles(&federation_flags(&env, root).await, true, false);
    let it = published_privacy(&env, root, "it").await;
    assert!(it.contains(HUB_IT) && it.contains("hub.example.com") && it.contains("15 minuti"), "{it}");
    assert!(!it.contains(ORIGIN_IT));
    let en = published_privacy(&env, root, "en").await;
    assert!(en.contains(HUB_EN) && en.contains("hub.example.com") && en.contains("15 minutes"), "{en}");

    // link in which the peer queries this instance, but no space is shared yet: no origin sentence
    federation_link(&env, "origin.example.com", "outbound").await;
    assert_roles(&federation_flags(&env, root).await, true, false);
    share_space(&env, root).await;
    assert_roles(&federation_flags(&env, root).await, true, true);
    let it = published_privacy(&env, root, "it").await;
    assert!(it.contains(HUB_IT) && it.contains(ORIGIN_IT) && it.contains("origin.example.com"), "{it}");
    assert!(it.contains("60 minuti"), "{it}");
    let en = published_privacy(&env, root, "en").await;
    assert!(en.contains(ORIGIN_EN) && en.contains("origin.example.com"), "{en}");

    // a blocked peer is out of the hub role, the other role stays
    sqlx::query("INSERT INTO federation_peers (fqdn, blocked) VALUES ('hub.example.com', true)")
        .execute(&env.pool)
        .await
        .unwrap();
    assert_roles(&federation_flags(&env, root).await, false, true);
    let it = published_privacy(&env, root, "it").await;
    assert!(!it.contains(HUB_IT) && it.contains(ORIGIN_IT), "{it}");

    // a revoked link ends the origin role
    sqlx::query(
        "UPDATE federation_links SET state = 'revoked', share_out = false, share_in = false
        WHERE peer_fqdn = 'origin.example.com'",
    )
    .execute(&env.pool)
    .await
    .unwrap();
    assert_roles(&federation_flags(&env, root).await, false, false);
    let it = published_privacy(&env, root, "it").await;
    assert!(!it.contains(ORIGIN_IT), "{it}");
    env.teardown().await;
}

/// In `solo` a link with a platform gives no hub role, while the origin role can apply (one-way link).
#[tokio::test]
async fn federation_hub_sentence_never_applies_in_solo_towards_a_platform() {
    let env = setup(&["legal", "pages", "federation"], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let root = env.user("root", "super_admin").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;

    federation_link(&env, "hub.example.com", "inbound").await;
    assert_roles(&federation_flags(&env, root).await, false, false);

    federation_link(&env, "origin.example.com", "outbound").await;
    share_space(&env, root).await;
    assert_roles(&federation_flags(&env, root).await, false, true);
    let it = published_privacy(&env, root, "it").await;
    assert!(!it.contains(HUB_IT) && it.contains(ORIGIN_IT), "{it}");
    env.teardown().await;
}

/// A two-way link between solo instances gives both roles.
#[tokio::test]
async fn federation_sentences_apply_between_solo_instances() {
    let env = setup(&["legal", "pages", "federation"], &[("NOCT_DEPLOYMENT_MODE", "solo")]).await;
    let root = env.user("root", "super_admin").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;
    sqlx::query(
        "INSERT INTO federation_links (id, peer_fqdn, direction, requested_mode, mode, peer_kind, state,
                                       share_out, share_in, expires_at)
         VALUES (gen_random_uuid(), 'solo.example.com', 'inbound', 'two_way', 'two_way', 'solo', 'active',
                 true, true, now() + interval '1 day')",
    )
    .execute(&env.pool)
    .await
    .unwrap();
    assert_roles(&federation_flags(&env, root).await, true, false);
    share_space(&env, root).await;
    assert_roles(&federation_flags(&env, root).await, true, true);
    for (locale, hub, origin) in [("it", HUB_IT, ORIGIN_IT), ("en", HUB_EN, ORIGIN_EN)] {
        let text = published_privacy(&env, root, locale).await;
        assert!(text.contains(hub) && text.contains(origin) && text.contains("solo.example.com"), "{text}");
    }
    env.teardown().await;
}

/// Without the federation module there are no tables to read and no sentence.
#[tokio::test]
async fn federation_sentences_are_absent_when_the_module_is_off() {
    let env = setup(&["legal", "pages"], &[]).await;
    let root = env.user("root", "super_admin").await;
    env.put("/admin/legal/settings", Some(root), complete()).await;
    assert_roles(&federation_flags(&env, root).await, false, false);
    let it = published_privacy(&env, root, "it").await;
    assert!(!it.contains(HUB_IT) && !it.contains(ORIGIN_IT), "{it}");
    env.teardown().await;
}
