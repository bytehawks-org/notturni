//! Mappa dei collegamenti: nodi e archi da tag, categorie, link citati nei post e link interni, limitati a ciò che
//! chi chiede può vedere; scope della piattaforma solo agli amministratori.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

async fn post(env: &Env, who: Uuid, blog: &str, slug: &str, content: &str, publish: bool, extra: Value) -> Value {
    let mut body = json!({"slug": slug, "title": format!("Titolo {slug}"), "content": content});
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let (s, p) = env.post(&format!("/blogs/{blog}/posts"), Some(who), body).await;
    assert_eq!(s, StatusCode::CREATED, "{p}");
    if publish {
        let (s, b) = env.post(&format!("/posts/{}/publish", p["id"].as_str().unwrap()), Some(who), json!({})).await;
        assert_eq!(s, StatusCode::OK, "{b}");
    }
    p
}

fn ids(g: &Value, key: &str, ty: &str) -> Vec<String> {
    let mut v: Vec<String> = g[key]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["type"] == ty)
        .map(|n| n["label"].as_str().or(n["target"].as_str()).unwrap_or_default().to_string())
        .collect();
    v.sort();
    v
}

fn labels(g: &Value, ty: &str) -> Vec<String> {
    ids(g, "nodes", ty)
}

fn links(g: &Value) -> Vec<(String, String, String)> {
    let label = |id: &str| {
        g["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == id)
            .map_or("?".into(), |n| n["label"].as_str().unwrap().to_string())
    };
    let mut v: Vec<_> = g["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "link")
        .map(|e| {
            (
                label(e["source"].as_str().unwrap()),
                label(e["target"].as_str().unwrap()),
                e["via"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    v.sort();
    v
}

#[tokio::test]
async fn the_graph_links_posts_through_tags_categories_urls_and_wiki_links() {
    let env = setup(&["graph", "taxonomy", "wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki")]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let admin = env.user("ada", "amministratore").await;
    env.blog("diario", anna, "public").await;
    env.blog("riservato", anna, "private").await;
    env.blog("altrui", bruno, "public").await;
    let (s, _) = env.post("/blogs", Some(anna), json!({"slug": "guida", "title": "Guida", "kind": "wiki"})).await;
    assert_eq!(s, StatusCode::CREATED);
    let (_, cat) =
        env.post("/blogs/diario/categories", Some(anna), json!({"name": "Appunti", "slug": "appunti"})).await;

    post(
        &env,
        anna,
        "diario",
        "a",
        "Vedi [b](https://notturni.eu/diario/b) e [fuori](https://notturni.eu/altrui/x) #rust #uno",
        true,
        json!({"category_id": cat["id"]}),
    )
    .await;
    post(&env, anna, "diario", "b", "Rimando ad [a](/diario/a) #rust", true, json!({"category_id": cat["id"]})).await;
    post(&env, anna, "diario", "bozza", "Una bozza #segreto", false, json!({})).await;
    post(&env, anna, "guida", "home", "Vai a [[install]]", true, json!({})).await;
    post(&env, anna, "guida", "install", "Fine", true, json!({})).await;
    post(&env, anna, "riservato", "privato", "Privato #rust", true, json!({})).await;
    post(&env, bruno, "altrui", "x", "Di Bruno #rust", true, json!({})).await;
    let g = |who, q: &str| {
        let env = &env;
        let path = format!("/graph{q}");
        async move { env.get(&path, who).await }
    };

    assert_eq!(g(None, "").await.0, StatusCode::UNAUTHORIZED);

    // i propri Spazi, solo pubblicato: nessuna bozza, nessun contenuto altrui
    let (s, graph) = g(Some(anna), "").await;
    assert_eq!(s, StatusCode::OK, "{graph}");
    assert_eq!((graph["scope"].as_str(), graph["truncated"].as_bool()), (Some("mine"), Some(false)));
    assert_eq!(labels(&graph, "post"), ["Titolo a", "Titolo b", "Titolo home", "Titolo install", "Titolo privato"]);
    assert_eq!(labels(&graph, "blog"), ["Guida", "diario", "riservato"]);
    assert_eq!(labels(&graph, "tag"), ["#rust", "#uno"], "il tag della bozza e quello di Bruno non compaiono");
    assert_eq!(labels(&graph, "category"), ["Appunti"]);
    assert_eq!(
        links(&graph),
        [
            ("Titolo a".into(), "Titolo b".into(), "url".into()),
            ("Titolo b".into(), "Titolo a".into(), "url".into()),
            ("Titolo home".into(), "Titolo install".into(), "wiki".into()),
        ],
        "il link verso lo Spazio di Bruno non è nell'insieme"
    );

    // bozze solo su richiesta; filtri per Spazio e tipo; Spazio sconosciuto → 404
    assert_eq!(labels(&g(Some(anna), "?drafts=true").await.1, "post").len(), 6);
    assert_eq!(labels(&g(Some(anna), "?drafts=true").await.1, "tag"), ["#rust", "#segreto", "#uno"]);
    assert_eq!(labels(&g(Some(anna), "?blog=diario").await.1, "post"), ["Titolo a", "Titolo b"]);
    assert_eq!(labels(&g(Some(anna), "?kind=wiki").await.1, "post"), ["Titolo home", "Titolo install"]);
    assert_eq!(g(Some(anna), "?blog=altrui").await.0, StatusCode::NOT_FOUND, "non è un suo Spazio");
    for bad in ["?scope=tutto", "?kind=forum", "?limit=abc"] {
        assert_eq!(g(Some(anna), bad).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    let limited = g(Some(anna), "?limit=2").await.1;
    assert_eq!((labels(&limited, "post").len(), limited["truncated"].as_bool()), (2, Some(true)));

    // un Super Admin o amministratore vede il pubblico di tutti (mai bozze né Spazi privati); gli altri no
    assert_eq!(g(Some(anna), "?scope=platform").await.0, StatusCode::FORBIDDEN);
    let (s, all) = g(Some(admin), "?scope=platform&drafts=true").await;
    assert_eq!(s, StatusCode::OK, "{all}");
    assert_eq!(labels(&all, "post"), ["Titolo a", "Titolo b", "Titolo home", "Titolo install", "Titolo x"]);
    assert!(
        links(&all).contains(&("Titolo a".into(), "Titolo x".into(), "url".into())),
        "ora il link verso Bruno esiste"
    );
    // Bruno vede solo il suo
    assert_eq!(labels(&g(Some(bruno), "").await.1, "post"), ["Titolo x"]);
    env.teardown().await;
}

#[tokio::test]
async fn personal_graph_limits_unpublished_posts_to_writable_spaces() {
    let env = setup(&["graph"], &[]).await;
    let owner = env.user("anna", "utente").await;
    let collaborator = env.user("bruno", "utente").await;
    let moderated = env.blog("moderato", owner, "members").await;
    let writable = env.blog("condiviso", owner, "public").await;
    let private = env.blog("diario", owner, "private").await;
    env.member(moderated, collaborator, "mediatore").await;
    env.member(writable, collaborator, "co_autore").await;
    env.member(private, collaborator, "co_autore").await;

    post(&env, owner, "moderato", "pubblico", "Post pubblicato", true, json!({})).await;
    post(&env, owner, "moderato", "revisione", "Nota #riservato", false, json!({})).await;
    post(&env, owner, "condiviso", "condivisa", "Nota #condiviso", false, json!({})).await;
    post(&env, owner, "diario", "personale", "Nota #personale", false, json!({})).await;

    let path = "/graph?drafts=true";
    let (status, graph) = env.get(path, Some(collaborator)).await;
    assert_eq!(status, StatusCode::OK, "{graph}");
    assert_eq!(labels(&graph, "post"), ["Titolo condivisa", "Titolo pubblico"]);
    assert_eq!(labels(&graph, "tag"), ["#condiviso"]);
    assert_eq!(labels(&env.get(path, Some(owner)).await.1, "post").len(), 4);

    sqlx::query("UPDATE blogs SET is_suspended = true WHERE id = $1").bind(moderated).execute(&env.pool).await.unwrap();
    for (who, remaining) in [(owner, vec!["condiviso", "diario"]), (collaborator, vec!["condiviso"])] {
        let (status, graph) = env.get(path, Some(who)).await;
        assert_eq!(status, StatusCode::OK, "{graph}");
        assert_eq!(labels(&graph, "blog"), remaining);
        assert!(labels(&graph, "post").iter().all(|label| label != "Titolo pubblico"));
        assert_eq!(env.get("/graph?blog=moderato", Some(who)).await.0, StatusCode::NOT_FOUND);
    }
    env.teardown().await;
}

#[tokio::test]
async fn the_public_space_map_is_opt_in_and_leaks_nothing() {
    let env = setup(&["graph", "taxonomy", "wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki")]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let admin = env.user("ada", "amministratore").await;
    env.blog("diario", anna, "public").await;
    env.blog("secondo", anna, "public").await;
    env.blog("riservato", anna, "private").await;
    env.blog("iscritti", anna, "members").await;

    post(
        &env,
        anna,
        "diario",
        "a",
        "Vedi [b](/diario/b), [altro](/secondo/altro), [p](/riservato/privato) e [bozza](/diario/bozza) #rust",
        true,
        json!({}),
    )
    .await;
    post(&env, anna, "diario", "b", "Fine #rust", true, json!({})).await;
    post(&env, anna, "diario", "bozza", "Una bozza #segreto-bozza", false, json!({})).await;
    let hidden = post(&env, anna, "diario", "nascosto", "x #segreto-nascosto", true, json!({})).await;
    // pianificato = pubblicato con data futura
    let future = post(&env, anna, "diario", "futuro", "x #segreto-futuro", true, json!({})).await;
    for (p, change) in [(&hidden, "is_hidden = true"), (&future, "published_at = now() + interval '1 day'")] {
        sqlx::query(&format!("UPDATE posts SET {change} WHERE id = $1::uuid"))
            .bind(p["id"].as_str().unwrap())
            .execute(&env.pool)
            .await
            .unwrap();
    }
    post(&env, anna, "secondo", "altro", "Altro Spazio #altrove", true, json!({})).await;
    post(&env, anna, "riservato", "privato", "Privato #segreto-privato", true, json!({})).await;
    post(&env, anna, "iscritti", "interno", "Interno", true, json!({})).await;

    // spento di default: 404 per tutti, anche per il proprietario
    let (_, blog) = env.get("/blogs/diario", None).await;
    assert_eq!(blog["public_map_enabled"], false);
    for who in [None, Some(anna)] {
        assert_eq!(env.get("/blogs/diario/graph", who).await.0, StatusCode::NOT_FOUND);
    }

    // solo il proprietario cambia l'impostazione
    let on = json!({"public_map_enabled": true});
    assert_eq!(env.patch("/blogs/diario", None, on.clone()).await.0, StatusCode::UNAUTHORIZED);
    for who in [bruno, admin] {
        assert_eq!(env.patch("/blogs/diario", Some(who), on.clone()).await.0, StatusCode::FORBIDDEN);
    }
    assert_eq!(env.get("/blogs/diario/graph", None).await.0, StatusCode::NOT_FOUND);
    for slug in ["diario", "riservato", "iscritti"] {
        let (s, b) = env.patch(&format!("/blogs/{slug}"), Some(anna), on.clone()).await;
        assert_eq!((s, b["public_map_enabled"].as_bool()), (StatusCode::OK, Some(true)), "{b}");
    }
    // un PATCH che non nomina il campo non lo cambia
    let (_, b) = env.patch("/blogs/diario", Some(anna), json!({"subtitle": "s"})).await;
    assert_eq!(b["public_map_enabled"], true);

    // solo il contenuto visibile di questo Spazio, anche per il proprietario e anche chiedendo altro
    for who in [None, Some(anna), Some(bruno)] {
        let (s, g) = env.get("/blogs/diario/graph?drafts=true&scope=platform&blog=riservato", who).await;
        assert_eq!(s, StatusCode::OK, "{g}");
        assert_eq!((g["scope"].as_str(), g["truncated"].as_bool()), (Some("space"), Some(false)));
        assert_eq!(labels(&g, "post"), ["Titolo a", "Titolo b"]);
        assert_eq!(labels(&g, "blog"), ["diario"]);
        assert_eq!(labels(&g, "tag"), ["#rust"]);
        assert_eq!(links(&g), [("Titolo a".into(), "Titolo b".into(), "url".into())]);
        let ids: Vec<&Value> = g["nodes"].as_array().unwrap().iter().map(|n| &n["id"]).collect();
        for edge in g["edges"].as_array().unwrap() {
            assert!(ids.contains(&&edge["source"]) && ids.contains(&&edge["target"]), "{edge}");
        }
    }
    let (_, limited) = env.get("/blogs/diario/graph?limit=1", None).await;
    assert_eq!((labels(&limited, "post").len(), limited["truncated"].as_bool()), (1, Some(true)));
    assert_eq!(env.get("/blogs/diario/graph?limit=abc", None).await.0, StatusCode::BAD_REQUEST);

    // la visibilità dello Spazio vale come per le altre rotte pubbliche
    for (slug, who) in [("riservato", None), ("riservato", Some(bruno)), ("iscritti", None), ("assente", None)] {
        assert_eq!(env.get(&format!("/blogs/{slug}/graph"), who).await.0, StatusCode::NOT_FOUND, "{slug}");
    }
    assert_eq!(env.get("/blogs/iscritti/graph", Some(bruno)).await.0, StatusCode::OK);
    for change in ["is_paused = true", "is_suspended = true", "deleted_at = now()"] {
        sqlx::query(&format!("UPDATE blogs SET {change} WHERE slug = 'diario'")).execute(&env.pool).await.unwrap();
        assert_eq!(env.get("/blogs/diario/graph", None).await.0, StatusCode::NOT_FOUND, "{change}");
        sqlx::query(
            "UPDATE blogs SET is_paused = false, is_suspended = false, deleted_at = NULL WHERE slug = 'diario'",
        )
        .execute(&env.pool)
        .await
        .unwrap();
    }

    // spento di nuovo: effetto immediato
    let (s, _) = env.patch("/blogs/diario", Some(anna), json!({"public_map_enabled": false})).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(env.get("/blogs/diario/graph", None).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn the_public_space_map_does_not_exist_when_the_module_is_off() {
    let env = setup(&[], &[]).await;
    let anna = env.user("anna", "utente").await;
    env.blog("diario", anna, "public").await;
    let (s, _) = env.patch("/blogs/diario", Some(anna), json!({"public_map_enabled": true})).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(env.get("/blogs/diario/graph", None).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}
