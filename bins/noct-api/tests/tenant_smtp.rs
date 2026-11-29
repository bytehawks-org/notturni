//! SMTP proprio di blog e utenti su PostgreSQL reale: autorizzazione, interruttore di piattaforma,
//! segreti in sola scrittura, trasferimento di proprietà, prova di invio e audit.

mod common;

use axum::http::{Method, StatusCode, header};
use common::*;
use noct_core::{
    bus::{HandlerError, Kind, Message},
    security::secrets,
};
use noct_newsletter::{
    jobs,
    mailer::{Level, ResolveError, resolve_mailer},
};
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

const BLOG: &str = "/blogs/diario/newsletter/smtp";
const BLOG_TEST: &str = "/blogs/diario/newsletter/smtp/test";
const ME: &str = "/me/newsletter/smtp";
const ME_TEST: &str = "/me/newsletter/smtp/test";
const ADMIN: &str = "/admin/newsletter/settings";
const PRIVATE: (&str, &str) = ("NOCT_SMTP_ALLOW_PRIVATE_HOSTS", "true");

/// Router con la chiave dedicata (se `key`).
async fn smtp_env(vars: &[(&str, &str)], key: bool) -> Env {
    let env = setup(&["newsletter"], vars).await;
    with_key(env, key.then_some("synthetic-dedicated-key-0123456789"))
}

fn with_key(env: Env, key: Option<&str>) -> Env {
    let mut state = env.state.clone();
    let mut config = (*state.config).clone();
    config.secrets_key = key.map(str::to_string);
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    Env { app, state, ..env }
}

struct People {
    owner: Uuid,
    coauthor: Uuid,
    other: Uuid,
    admin: Uuid,
    root: Uuid,
    blog: Uuid,
}

async fn people(env: &Env) -> People {
    let owner = env.user("anna", "utente").await;
    let coauthor = env.user("bruno", "utente").await;
    let other = env.user("carla", "utente").await;
    let admin = env.user("capo", "amministratore").await;
    let root = env.user("radice", "super_admin").await;
    let blog = env.blog("diario", owner, "public").await;
    env.member(blog, coauthor, "co_autore").await;
    People { owner, coauthor, other, admin, root, blog }
}

async fn allow(env: &Env, root: Uuid, allowed: bool) {
    let (status, body) = env.patch(ADMIN, Some(root), json!({"custom_smtp_allowed": allowed})).await;
    assert_eq!((status, &body["custom_smtp_allowed"]), (StatusCode::OK, &json!(allowed)), "{body}");
}

fn body() -> Value {
    json!({"host": "127.0.0.1", "port": 465, "security": "tls", "user": "synthetic-mailer",
           "from": "no-reply@example.com", "password": "synthetic-password"})
}

fn without_password(mut body: Value) -> Value {
    body.as_object_mut().unwrap().remove("password");
    body
}

fn with(mut body: Value, key: &str, value: Value) -> Value {
    body[key] = value;
    body
}

async fn audit_rows(env: &Env) -> Vec<(String, Value, Option<Uuid>)> {
    sqlx::query_as(
        "SELECT action, payload, blog_id FROM audit_log
         WHERE action LIKE 'newsletter.%smtp%' ORDER BY occurred_at",
    )
    .fetch_all(&env.pool)
    .await
    .unwrap()
}

async fn sealed(env: &Env, table: &str) -> Vec<Option<String>> {
    sqlx::query_scalar(&format!("SELECT password_sealed FROM {table}")).fetch_all(&env.pool).await.unwrap()
}

#[tokio::test]
async fn blog_settings_are_for_the_owner_only() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    assert_eq!(env.put(BLOG, Some(p.owner), body()).await.0, StatusCode::OK);
    let before = sealed(&env, "newsletter_smtp_blog").await;

    for (method, path, payload) in [
        (Method::GET, BLOG, None),
        (Method::PUT, BLOG, Some(body())),
        (Method::DELETE, BLOG, None),
        (Method::POST, BLOG_TEST, Some(json!({}))),
    ] {
        for (who, expected) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some(p.coauthor), StatusCode::FORBIDDEN),
            (Some(p.other), StatusCode::FORBIDDEN),
            (Some(p.admin), StatusCode::FORBIDDEN),
            (Some(p.root), StatusCode::FORBIDDEN),
        ] {
            let (status, out, _) = env.call(method.clone(), path, who, payload.clone()).await;
            assert_eq!(status, expected, "{method} {path} {who:?}: {out}");
            assert!(!out.to_string().contains("synthetic-"), "{out}");
        }
    }
    // un amministratore che è anche co-autore resta fuori
    env.member(p.blog, p.admin, "co_autore").await;
    assert_eq!(env.get(BLOG, Some(p.admin)).await.0, StatusCode::FORBIDDEN);
    assert_eq!(sealed(&env, "newsletter_smtp_blog").await, before);
    assert_eq!(env.get("/blogs/assente/newsletter/smtp", Some(p.owner)).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn user_settings_are_visible_to_that_user_only() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    for (method, path) in [(Method::GET, ME), (Method::PUT, ME), (Method::DELETE, ME), (Method::POST, ME_TEST)] {
        let (status, _, _) = env.call(method, path, None, Some(body())).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
    }
    assert_eq!(env.put(ME, Some(p.owner), body()).await.0, StatusCode::OK);
    for who in [p.other, p.admin, p.root] {
        let (status, out) = env.get(ME, Some(who)).await;
        assert_eq!((status, &out["configured"], &out["user"]), (StatusCode::OK, &json!(false), &Value::Null));
        assert_eq!(env.post(ME_TEST, Some(who), json!({})).await.0, StatusCode::CONFLICT);
        assert_eq!(env.delete(ME, Some(who)).await, StatusCode::NO_CONTENT);
        // la password salvata da altri non si può riusare
        assert_eq!(env.put(ME, Some(who), without_password(body())).await.0, StatusCode::BAD_REQUEST);
    }
    assert_eq!(env.get(ME, Some(p.owner)).await.1["configured"], json!(true));
    env.teardown().await;
}

#[tokio::test]
async fn the_password_is_write_only_sealed_and_bound_to_its_destination() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    for (path, table) in [(BLOG, "newsletter_smtp_blog"), (ME, "newsletter_smtp_user")] {
        let (status, out, headers) = env.call(Method::PUT, path, Some(p.owner), Some(body())).await;
        assert_eq!(status, StatusCode::OK, "{out}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        assert!(!out.to_string().contains("synthetic-password"), "{out}");
        assert_eq!(
            (&out["configured"], &out["stale"], &out["password_set"], &out["user"], &out["security"]),
            (&json!(true), &json!(false), &json!(true), &json!("synthetic-mailer"), &json!("tls"))
        );
        let stored = sealed(&env, table).await.remove(0).unwrap();
        assert!(stored.starts_with("enc:v2:") && !stored.contains("synthetic"));
        let (_, _, headers) = env.call(Method::GET, path, Some(p.owner), None).await;
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");

        // salvataggio identico: nessuna scrittura
        assert_eq!(env.put(path, Some(p.owner), body()).await.0, StatusCode::OK);
        assert_eq!(env.put(path, Some(p.owner), without_password(body())).await.0, StatusCode::OK);
        assert_eq!(sealed(&env, table).await, vec![Some(stored.clone())]);

        for changed in [("host", json!("localhost")), ("port", json!(587)), ("user", json!("synthetic-other"))] {
            let request = with(without_password(body()), changed.0, changed.1);
            let (status, out) = env.put(path, Some(p.owner), request.clone()).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{out}");
            let test = format!("{path}/test");
            assert_eq!(env.post(&test, Some(p.owner), request).await.0, StatusCode::BAD_REQUEST);
        }
        // cambiare solo TLS/STARTTLS o mittente conserva la password
        let request = with(without_password(body()), "security", json!("starttls"));
        let (_, out) = env.put(path, Some(p.owner), request).await;
        assert_eq!(out["password_set"], json!(true), "{out}");
        let (_, out) = env.put(path, Some(p.owner), with(body(), "password", Value::Null)).await;
        assert_eq!(out["password_set"], json!(false), "{out}");
        assert_eq!(sealed(&env, table).await, vec![None]);

        assert_eq!(env.delete(path, Some(p.owner)).await, StatusCode::NO_CONTENT);
        assert_eq!(env.delete(path, Some(p.owner)).await, StatusCode::NO_CONTENT);
        assert!(sealed(&env, table).await.is_empty());
    }

    let rows = audit_rows(&env).await;
    let actions: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    let expected: Vec<String> = ["blog", "user"]
        .iter()
        .flat_map(|s| ["updated", "updated", "updated", "deleted"].map(|a| format!("newsletter.smtp_{s}_{a}")))
        .collect();
    assert_eq!(actions[1..], expected, "dopo il cambio dell'interruttore");
    assert_eq!(actions[0], "newsletter.custom_smtp_allowed_changed");
    assert_eq!(rows[1].2, Some(p.blog));
    assert_eq!(rows[1].1["secrets"], json!({"password": "changed"}));
    let text = format!("{rows:?}");
    assert!(!text.contains("synthetic-"), "{text}");
    env.teardown().await;
}

#[tokio::test]
async fn invalid_or_unsafe_destinations_are_refused() {
    // senza il flag: solo nomi pubblici
    let env = smtp_env(&[], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    for (key, value) in [
        ("host", json!("127.0.0.1")),
        ("host", json!("10.0.0.5")),
        ("host", json!("localhost")),
        ("security", json!("none")),
        ("port", json!(25000)),
        ("port", json!(0)),
        ("from", json!("not an address")),
        ("password", json!("")),
        ("password", json!(5)),
    ] {
        let mut request = with(body(), key, value.clone());
        if key != "host" {
            request = with(request, "host", json!("localhost"));
        }
        for path in [BLOG, ME] {
            let (status, out) = env.put(path, Some(p.owner), request.clone()).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{key}={value}: {out}");
            assert!(!out.to_string().contains("synthetic-password"), "{out}");
        }
    }
    // la prova non distingue un nome interno da uno inesistente
    let (status, out) = env.post(ME_TEST, Some(p.owner), with(body(), "host", json!("localhost"))).await;
    assert_eq!((status, out), (StatusCode::OK, json!({"ok": false, "error": "dns"})));
    assert!(sealed(&env, "newsletter_smtp_blog").await.is_empty());
    assert!(sealed(&env, "newsletter_smtp_user").await.is_empty());
    env.teardown().await;
}

#[tokio::test]
async fn saving_needs_the_dedicated_key_and_unreadable_passwords_are_reported() {
    let env = smtp_env(&[PRIVATE], false).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    for request in [body(), with(body(), "password", Value::Null)] {
        assert_eq!(env.put(ME, Some(p.owner), request).await.0, StatusCode::CONFLICT);
    }
    assert_eq!(env.get(ME, Some(p.owner)).await.1["can_save"], json!(false));

    let env = with_key(env, Some("synthetic-dedicated-key-0123456789"));
    assert_eq!(env.put(ME, Some(p.owner), body()).await.0, StatusCode::OK);
    let env = with_key(env, Some("another-synthetic-key-0123456789ab"));
    let (_, out) = env.get(ME, Some(p.owner)).await;
    assert_eq!((&out["problem"], &out["password_set"]), (&json!("secrets_unreadable"), &json!(false)), "{out}");
    assert_eq!(env.post(ME_TEST, Some(p.owner), json!({})).await.0, StatusCode::CONFLICT);
    assert_eq!(env.put(ME, Some(p.owner), without_password(body())).await.0, StatusCode::BAD_REQUEST);
    let (_, out) = env.put(ME, Some(p.owner), body()).await;
    assert_eq!(out["problem"], Value::Null, "{out}");
    env.teardown().await;
}

#[tokio::test]
async fn the_platform_toggle_blocks_writes_but_not_reads_and_removal() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;

    // spento per default
    assert_eq!(env.get(ADMIN, Some(p.admin)).await.1["custom_smtp_allowed"], json!(false));
    for path in [BLOG, ME] {
        assert_eq!(env.put(path, Some(p.owner), body()).await.0, StatusCode::FORBIDDEN);
        assert_eq!(env.post(&format!("{path}/test"), Some(p.owner), body()).await.0, StatusCode::FORBIDDEN);
        let (status, out) = env.get(path, Some(p.owner)).await;
        assert_eq!((status, &out["allowed"], &out["can_save"]), (StatusCode::OK, &json!(false), &json!(false)));
    }
    // solo il super admin lo cambia; l'amministratore modifica il resto
    for (who, expected) in [(p.admin, StatusCode::FORBIDDEN), (p.owner, StatusCode::FORBIDDEN)] {
        let request = json!({"custom_smtp_allowed": true, "newsletter_sender_name": "Intruso"});
        assert_eq!(env.patch(ADMIN, Some(who), request).await.0, expected);
    }
    let (status, out) = env.patch(ADMIN, Some(p.admin), json!({"newsletter_sender_name": "Digest"})).await;
    assert_eq!((status, &out["newsletter_sender_name"]), (StatusCode::OK, &json!("Digest")), "{out}");
    assert_eq!(out["custom_smtp_allowed"], json!(false));

    allow(&env, p.root, true).await;
    allow(&env, p.root, true).await;
    for path in [BLOG, ME] {
        assert_eq!(env.put(path, Some(p.owner), body()).await.0, StatusCode::OK);
    }
    allow(&env, p.root, false).await;
    for path in [BLOG, ME] {
        assert_eq!(env.get(path, Some(p.owner)).await.1["configured"], json!(true));
        assert_eq!(env.post(&format!("{path}/test"), Some(p.owner), json!({})).await.0, StatusCode::FORBIDDEN);
        assert_eq!(env.delete(path, Some(p.owner)).await, StatusCode::NO_CONTENT);
    }
    let toggles = audit_rows(&env).await.into_iter().filter(|r| r.0.ends_with("allowed_changed")).count();
    assert_eq!(toggles, 2, "un cambio uguale non va in audit");
    env.teardown().await;
}

#[tokio::test]
async fn solo_always_allows_a_custom_smtp() {
    let env = smtp_env(&[PRIVATE, ("NOCT_DEPLOYMENT_MODE", "solo")], true).await;
    let owner = env.user("anna", "super_admin").await;
    env.blog("diario", owner, "public").await;
    for path in [BLOG, ME] {
        let (status, out) = env.put(path, Some(owner), body()).await;
        assert_eq!((status, &out["allowed"]), (StatusCode::OK, &json!(true)), "{out}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn a_transferred_blog_never_exposes_or_uses_the_previous_owners_settings() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    assert_eq!(env.put(BLOG, Some(p.owner), body()).await.0, StatusCode::OK);
    let (status, out) = env.post("/blogs/diario/transfer", Some(p.owner), json!({"username": "bruno"})).await;
    assert_eq!(status, StatusCode::OK, "{out}");
    let new_owner = p.coauthor;

    // il vecchio proprietario, ora co-autore, è fuori
    assert_eq!(env.get(BLOG, Some(p.owner)).await.0, StatusCode::FORBIDDEN);
    let (status, out) = env.get(BLOG, Some(new_owner)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        out,
        json!({"configured": false, "stale": true, "allowed": true, "host": null, "port": null,
               "security": null, "user": null, "from": null, "password_set": false, "can_save": true,
               "problem": null, "updated_at": null})
    );
    let mut conn = env.pool.acquire().await.unwrap();
    assert!(noct_newsletter::smtp_settings::blog_smtp(&env.state, &mut conn, p.blog).await.unwrap().is_none());
    drop(conn);
    assert_eq!(env.post(BLOG_TEST, Some(new_owner), json!({})).await.0, StatusCode::CONFLICT);
    // stessi host, porta e utente: la password vecchia non si riusa comunque
    for path in [BLOG_TEST, BLOG] {
        let method = if path == BLOG { Method::PUT } else { Method::POST };
        let (status, out, _) = env.call(method, path, Some(new_owner), Some(without_password(body()))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{out}");
    }
    let (_, out) = env.put(BLOG, Some(new_owner), body()).await;
    assert_eq!((&out["configured"], &out["stale"]), (&json!(true), &json!(false)), "{out}");
    let by: Uuid =
        sqlx::query_scalar("SELECT configured_by_id FROM newsletter_smtp_blog").fetch_one(&env.pool).await.unwrap();
    assert_eq!(by, new_owner);

    // una riga vecchia si può anche solo cancellare
    sqlx::query("UPDATE newsletter_smtp_blog SET configured_by_id = $1")
        .bind(p.owner)
        .execute(&env.pool)
        .await
        .unwrap();
    assert_eq!(env.delete(BLOG, Some(new_owner)).await, StatusCode::NO_CONTENT);
    assert!(sealed(&env, "newsletter_smtp_blog").await.is_empty());
    env.teardown().await;
}

#[tokio::test]
async fn test_sends_are_limited_per_user_and_report_only_a_category() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    assert_eq!(env.put(ME, Some(p.owner), body()).await.0, StatusCode::OK);
    // le richieste rifiutate prima dell'invio non consumano il limite
    for _ in 0..4 {
        assert_eq!(env.post(BLOG_TEST, Some(p.owner), json!({})).await.0, StatusCode::CONFLICT);
    }
    // nessuno ascolta sulla porta 465 del loopback
    for (path, request) in [(ME_TEST, json!({})), (BLOG_TEST, body()), (ME_TEST, body())] {
        let (status, out, headers) = env.call(Method::POST, path, Some(p.owner), Some(request)).await;
        assert_eq!((status, &out), (StatusCode::OK, &json!({"ok": false, "error": "connect"})), "{path}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    }
    for path in [ME_TEST, BLOG_TEST] {
        assert_eq!(env.post(path, Some(p.owner), body()).await.0, StatusCode::TOO_MANY_REQUESTS, "{path}");
    }
    // il limite è dell'utente, non dell'istanza
    assert_eq!(env.post(ME_TEST, Some(p.other), body()).await.0, StatusCode::OK);
    let tested: Vec<_> = audit_rows(&env).await.into_iter().filter(|r| r.0.ends_with("_tested")).collect();
    assert_eq!(tested.len(), 4);
    assert_eq!(tested[0].1, json!({"source": "saved", "ok": false, "error": "connect"}));
    assert_eq!(tested[1].1["source"], json!("submitted"));
    assert!(!format!("{tested:?}").contains("synthetic-"));
    env.teardown().await;
}

// ---- scelta del mailer ----------------------------------------------------------------------------------------------

const SOLO: (&str, &str) = ("NOCT_DEPLOYMENT_MODE", "solo");

async fn level(env: &Env, blog: Option<Uuid>) -> Level {
    resolve_mailer(&env.state, blog).await.unwrap().level
}

fn job(key: &str, id: Uuid, delivered: u32) -> Message {
    Message { kind: Kind::Job, subject: "synthetic".into(), id: id.to_string(), payload: json!({ key: id }), delivered }
}

async fn subscriber(env: &Env, blog: Uuid, status: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO newsletter_subscribers (list_key, blog_id, email, status, confirm_nonce)
         VALUES ($1, $2, 'lettore@example.com', $3::newsletter_subscriber_status, gen_random_uuid()) RETURNING id",
    )
    .bind(noct_newsletter::list_key(Some(blog)))
    .bind(blog)
    .bind(status)
    .fetch_one(&env.pool)
    .await
    .unwrap()
}

async fn campaign(env: &Env, blog: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO newsletter_campaigns (blog_id, kind, subject, body_markdown, status)
         VALUES ($1, 'manual', 'Prova', 'Testo', 'sending') RETURNING id",
    )
    .bind(blog)
    .fetch_one(&env.pool)
    .await
    .unwrap()
}

/// `(stato, destinatari, falliti)`.
async fn outcome(env: &Env, campaign: Uuid) -> (String, i32, i32) {
    sqlx::query_as("SELECT status::text, recipient_count, failed_count FROM newsletter_campaigns WHERE id = $1")
        .bind(campaign)
        .fetch_one(&env.pool)
        .await
        .unwrap()
}

async fn sql(env: &Env, statement: &str) {
    sqlx::query(statement).execute(&env.pool).await.unwrap();
}

#[tokio::test]
async fn the_cascade_goes_from_blog_to_owner_to_global() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    assert_eq!(level(&env, Some(p.blog)).await, Level::Global);
    // l'SMTP di chi non è proprietario non conta
    assert_eq!(env.put(ME, Some(p.coauthor), body()).await.0, StatusCode::OK);
    assert_eq!(level(&env, Some(p.blog)).await, Level::Global);
    assert_eq!(env.put(ME, Some(p.owner), body()).await.0, StatusCode::OK);
    assert_eq!(level(&env, Some(p.blog)).await, Level::Owner);
    assert_eq!(env.put(BLOG, Some(p.owner), body()).await.0, StatusCode::OK);
    assert_eq!(level(&env, Some(p.blog)).await, Level::Blog);
    // il digest non ha un blog
    assert_eq!(level(&env, None).await, Level::Global);
    // interruttore spento: le righe salvate non si usano, nemmeno se rotte
    allow(&env, p.root, false).await;
    sql(&env, "UPDATE newsletter_smtp_blog SET security = 'none'").await;
    assert_eq!(level(&env, Some(p.blog)).await, Level::Global);
    env.teardown().await;
}

/// La password si apre solo per l'ambito, l'identificativo e la destinazione con cui è stata salvata.
#[tokio::test]
async fn a_row_edited_in_the_database_no_longer_opens_its_password() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    for (path, table) in [(BLOG, "newsletter_smtp_blog"), (ME, "newsletter_smtp_user")] {
        for change in [
            "host = 'localhost'",
            "port = 587",
            "security = 'starttls'",
            "username = 'synthetic-other'",
            "username = NULL",
            "from_email = 'evil@example.com'",
            // un valore non legato, anche se cifrato con la chiave giusta
            "password_sealed = 'UNBOUND'",
        ] {
            assert_eq!(env.delete(path, Some(p.owner)).await, StatusCode::NO_CONTENT);
            assert_eq!(env.put(path, Some(p.owner), body()).await.0, StatusCode::OK);
            assert_eq!(env.get(path, Some(p.owner)).await.1["problem"], Value::Null);
            let unbound = secrets::seal(&env.state.config.web_settings_key().unwrap(), "synthetic-password");
            sql(&env, &format!("UPDATE {table} SET {}", change.replace("UNBOUND", &unbound))).await;
            let (_, out) = env.get(path, Some(p.owner)).await;
            assert_eq!(
                (&out["problem"], &out["password_set"]),
                (&json!("secrets_unreadable"), &json!(false)),
                "{change}"
            );
        }
    }
    // la password di un ambito non vale per l'altro, né quella di un blog per un altro blog
    for path in [BLOG, ME] {
        assert_eq!(env.delete(path, Some(p.owner)).await, StatusCode::NO_CONTENT);
        assert_eq!(env.put(path, Some(p.owner), body()).await.0, StatusCode::OK);
    }
    let blog_value = sealed(&env, "newsletter_smtp_blog").await.remove(0).unwrap();
    sql(&env, "UPDATE newsletter_smtp_blog SET password_sealed = (SELECT password_sealed FROM newsletter_smtp_user)")
        .await;
    assert_eq!(env.get(BLOG, Some(p.owner)).await.1["problem"], json!("secrets_unreadable"));
    let second = env.blog("taccuino", p.owner, "public").await;
    sql(&env, &format!("UPDATE newsletter_smtp_blog SET password_sealed = '{blog_value}', blog_id = '{second}'")).await;
    assert_eq!(
        env.get("/blogs/taccuino/newsletter/smtp", Some(p.owner)).await.1["problem"],
        json!("secrets_unreadable")
    );

    // salvare di nuovo con la password ripara la riga; cambiare un campo legato la cifra di nuovo
    assert_eq!(env.put(ME, Some(p.owner), body()).await.0, StatusCode::OK);
    let request = with(without_password(body()), "from", json!("other@example.com"));
    let (status, out) = env.put(ME, Some(p.owner), request).await;
    assert_eq!((status, &out["problem"], &out["password_set"]), (StatusCode::OK, &Value::Null, &json!(true)), "{out}");
    env.teardown().await;
}

#[tokio::test]
async fn a_stale_blog_row_is_ignored() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    assert_eq!(env.put(BLOG, Some(p.owner), body()).await.0, StatusCode::OK);
    assert_eq!(env.put(ME, Some(p.owner), body()).await.0, StatusCode::OK);
    let (status, out) = env.post("/blogs/diario/transfer", Some(p.owner), json!({"username": "bruno"})).await;
    assert_eq!(status, StatusCode::OK, "{out}");
    // né la riga del blog né quella del vecchio proprietario
    assert_eq!(level(&env, Some(p.blog)).await, Level::Global);
    assert_eq!(env.put(ME, Some(p.coauthor), body()).await.0, StatusCode::OK);
    assert_eq!(level(&env, Some(p.blog)).await, Level::Owner);
    env.teardown().await;
}

#[tokio::test]
async fn a_broken_row_fails_without_falling_back() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    assert_eq!(env.put(ME, Some(p.owner), body()).await.0, StatusCode::OK);
    subscriber(&env, p.blog, "confirmed").await;

    for (change, category) in [
        ("security = 'none'", "invalid_data"),
        ("port = 70000", "invalid_data"),
        ("password_sealed = 'synthetic-plaintext'", "secrets_unreadable"),
        ("port = 22", "secrets_unreadable"),
        // senza password salvata la riga arriva ai controlli sulla destinazione e sul mittente
        ("port = 22, password_sealed = NULL", "destination_refused"),
        ("from_email = 'synthetic not an address', password_sealed = NULL", "invalid_settings"),
    ] {
        assert_eq!(env.put(BLOG, Some(p.owner), body()).await.0, StatusCode::OK);
        sql(&env, &format!("UPDATE newsletter_smtp_blog SET {change}")).await;
        let error = resolve_mailer(&env.state, Some(p.blog)).await.err().unwrap();
        assert!(
            matches!(error, ResolveError::Broken { level: Level::Blog, category: c } if c == category),
            "{change}: {error}"
        );
        assert!(!error.to_string().contains("synthetic"), "{error}");
        let id = campaign(&env, p.blog).await;
        let result = jobs::send_campaign(env.state.clone(), job("campaign_id", id, 1)).await;
        assert!(matches!(result, Err(HandlerError::Permanent(_))), "{change}: {result:?}");
        assert_eq!(outcome(&env, id).await.0, "failed");
        sql(&env, "DELETE FROM newsletter_smtp_blog").await;
    }
    // anche la riga rotta del proprietario ferma il job
    sql(&env, "UPDATE newsletter_smtp_user SET security = 'none'").await;
    let error = resolve_mailer(&env.state, Some(p.blog)).await.err().unwrap();
    assert!(matches!(error, ResolveError::Broken { level: Level::Owner, .. }), "{error}");
    assert!(env.mailer.sent().is_empty());
    env.teardown().await;
}

#[tokio::test]
async fn an_unresolvable_host_is_retried_and_fails_the_campaign_at_the_last_delivery() {
    let env = smtp_env(&[PRIVATE], true).await;
    let p = people(&env).await;
    allow(&env, p.root, true).await;
    assert_eq!(env.put(BLOG, Some(p.owner), body()).await.0, StatusCode::OK);
    // il TLD `.invalid` non risolve mai
    sql(&env, "UPDATE newsletter_smtp_blog SET host = 'smtp.example.invalid', password_sealed = NULL").await;
    let id = campaign(&env, p.blog).await;
    for (delivered, expected) in [(1, "sending"), (5, "failed")] {
        let result = jobs::send_campaign(env.state.clone(), job("campaign_id", id, delivered)).await;
        assert!(matches!(result, Err(HandlerError::Retry(_))), "{result:?}");
        assert_eq!(outcome(&env, id).await.0, expected);
    }
    assert!(env.mailer.sent().is_empty());
    env.teardown().await;
}

#[tokio::test]
async fn jobs_send_through_the_chosen_server() {
    // in piattaforma la conferma esce sempre dal mailer globale, la campagna segue la cascata
    for (solo, confirmation_is_global) in [(false, true), (true, false)] {
        let mut vars = vec![PRIVATE];
        if solo {
            vars.push(SOLO);
        }
        let env = smtp_env(&vars, true).await;
        let owner = env.user("anna", "super_admin").await;
        let blog = env.blog("diario", owner, "public").await;
        if !solo {
            allow(&env, owner, true).await;
        }
        // nessuno ascolta sulla porta 465 del loopback
        assert_eq!(env.put(BLOG, Some(owner), body()).await.0, StatusCode::OK);

        let pending = subscriber(&env, blog, "pending").await;
        let result = jobs::send_confirmation(env.state.clone(), job("subscriber_id", pending, 1)).await;
        if confirmation_is_global {
            assert_eq!(result, Ok(()));
            assert_eq!(env.mailer.sent().len(), 1);
        } else {
            assert_eq!(result, Err(HandlerError::Retry("invio fallito (blog): connect".into())));
            assert!(env.mailer.sent().is_empty());
        }

        let before = env.mailer.sent().len();
        sql(&env, "UPDATE newsletter_subscribers SET status = 'confirmed'").await;
        let id = campaign(&env, blog).await;
        assert_eq!(jobs::send_campaign(env.state.clone(), job("campaign_id", id, 1)).await, Ok(()));
        assert_eq!(outcome(&env, id).await, ("sent".into(), 0, 1));
        assert_eq!(env.mailer.sent().len(), before);

        // senza righe proprie la campagna esce dal mailer globale, col nome del blog
        sql(&env, "DELETE FROM newsletter_smtp_blog").await;
        let id = campaign(&env, blog).await;
        assert_eq!(jobs::send_campaign(env.state.clone(), job("campaign_id", id, 1)).await, Ok(()));
        assert_eq!(outcome(&env, id).await, ("sent".into(), 1, 0));
        assert_eq!(env.mailer.sent().last().unwrap().from_name.as_deref(), Some("diario"));
        env.teardown().await;
    }
}

#[tokio::test]
async fn account_mail_still_uses_the_global_mailer() {
    let env = setup(&["newsletter", "auth_mfa"], &[PRIVATE, SOLO]).await;
    let env = with_key(env, Some("synthetic-dedicated-key-0123456789"));
    let owner = env.user("anna", "super_admin").await;
    let blog = env.blog("diario", owner, "public").await;
    for path in [BLOG, ME] {
        assert_eq!(env.put(path, Some(owner), body()).await.0, StatusCode::OK);
    }
    assert_eq!(level(&env, Some(blog)).await, Level::Blog);
    let background = env.registry.start_background(&env.enabled, &env.state).await.unwrap();
    for (sent, (path, who, request)) in [
        ("/auth/password/forgot", None, json!({"email": "anna@example.com"})),
        ("/auth/mfa/email/setup", Some(owner), json!({})),
        ("/users/me/email/request", Some(owner), json!({"new_email": "nuova@example.com"})),
    ]
    .into_iter()
    .enumerate()
    {
        let (status, out) = env.post(path, who, request).await;
        assert!(status.is_success(), "{path}: {status} {out}");
        for _ in 0..200 {
            if env.mailer.sent().len() > sent {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert_eq!(env.mailer.sent().len(), sent + 1, "{path}");
    }
    drop(background);
    env.teardown().await;
}
