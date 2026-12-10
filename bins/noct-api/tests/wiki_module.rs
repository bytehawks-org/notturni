//! `wiki` module: page tree, revision history with diffs, internal links and
//! backlink. Router completo + Postgres vero.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};
use uuid::Uuid;

/// A user with a Space of the `kind` type.
async fn space(env: &Env, owner: Uuid, slug: &str, kind: &str) {
    env.blog(slug, owner, "public").await;
    sqlx::query("UPDATE blogs SET kind = $2::space_kind WHERE slug = $1")
        .bind(slug)
        .bind(kind)
        .execute(&env.pool)
        .await
        .unwrap();
}

async fn page(env: &Env, who: Uuid, blog: &str, slug: &str, extra: Value) -> Value {
    let mut body = json!({"slug": slug, "title": format!("Pagina {slug}"), "content": format!("testo di {slug}")});
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let (s, b) = env.post(&format!("/blogs/{blog}/posts"), Some(who), body).await;
    assert_eq!(s, StatusCode::CREATED, "{b}");
    b
}

async fn publish(env: &Env, who: Uuid, p: &Value) {
    let (s, b) = env.post(&format!("/posts/{}/publish", id(p)), Some(who), json!({})).await;
    assert_eq!(s, StatusCode::OK, "{b}");
}

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_string()
}

fn slugs(outline: &Value) -> Vec<(String, i64)> {
    outline
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n["slug"].as_str().unwrap().to_string(), n["depth"].as_i64().unwrap()))
        .collect()
}

fn pairs(list: &[(&str, i64)]) -> Vec<(String, i64)> {
    list.iter().map(|(s, d)| (s.to_string(), *d)).collect()
}

#[tokio::test]
async fn pages_form_a_tree_that_can_be_moved_and_reordered() {
    let env = setup(&["wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki,docs")]).await;
    let anna = env.user("anna", "utente").await;
    space(&env, anna, "manuale", "docs").await;

    let intro = page(&env, anna, "manuale", "intro", json!({})).await;
    assert_eq!(
        (intro["parent_id"].clone(), intro["position"].clone(), intro["revisions"].clone()),
        (Value::Null, json!(0), json!(1))
    );
    let setup_p = page(&env, anna, "manuale", "install", json!({"parent_id": id(&intro)})).await;
    assert_eq!(setup_p["parent_id"], json!(id(&intro)));
    assert_eq!(setup_p["position"], 0);
    let deep = page(&env, anna, "manuale", "deep", json!({"parent_id": id(&setup_p)})).await;
    let other = page(&env, anna, "manuale", "api", json!({})).await;
    assert_eq!(other["position"], 1, "una nuova radice va in coda ai fratelli");

    let (_, o) = env.get("/blogs/manuale/outline", Some(anna)).await;
    assert_eq!(slugs(&o), pairs(&[("intro", 0), ("install", 1), ("deep", 2), ("api", 0)]));

    // cycles, parents of other Spaces, depth
    let (s, b) = env.patch(&format!("/posts/{}", id(&intro)), Some(anna), json!({"parent_id": id(&deep)})).await;
    assert_eq!((s, detail(&b).contains("sotto sé stessa")), (StatusCode::BAD_REQUEST, true), "{b}");
    let (s, _) = env.patch(&format!("/posts/{}", id(&intro)), Some(anna), json!({"parent_id": id(&intro)})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = env.patch(&format!("/posts/{}", id(&intro)), Some(anna), json!({"parent_id": Uuid::new_v4()})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // moves `deep` under `api`, then reorders the whole block
    let (s, b) = env.patch(&format!("/posts/{}", id(&deep)), Some(anna), json!({"parent_id": id(&other)})).await;
    assert_eq!(
        (s, b["parent_id"].clone(), b["position"].clone()),
        (StatusCode::OK, json!(id(&other)), json!(0)),
        "{b}"
    );
    let items = json!({"items": [
        {"id": id(&other), "parent_id": null},
        {"id": id(&deep), "parent_id": id(&other)},
        {"id": id(&intro), "parent_id": null},
        {"id": id(&setup_p), "parent_id": id(&intro)},
    ]});
    let (s, o) = env.put("/blogs/manuale/outline", Some(anna), items).await;
    assert_eq!(s, StatusCode::OK, "{o}");
    assert_eq!(slugs(&o), pairs(&[("api", 0), ("deep", 1), ("intro", 0), ("install", 1)]));

    // the list must match the posts of the Space
    let partial = json!({"items": [{"id": id(&other), "parent_id": null}]});
    assert_eq!(env.put("/blogs/manuale/outline", Some(anna), partial).await.0, StatusCode::CONFLICT);
    let cycle = json!({"items": [
        {"id": id(&other), "parent_id": id(&deep)}, {"id": id(&deep), "parent_id": id(&other)},
        {"id": id(&intro), "parent_id": null}, {"id": id(&setup_p), "parent_id": null},
    ]});
    assert_eq!(env.put("/blogs/manuale/outline", Some(anna), cycle).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(env.put("/blogs/manuale/outline", None, json!({"items": []})).await.0, StatusCode::UNAUTHORIZED);

    // deleting a parent moves its children to the root
    assert_eq!(env.delete(&format!("/posts/{}", id(&other)), Some(anna)).await, StatusCode::NO_CONTENT);
    let (_, o) = env.get("/blogs/manuale/outline", Some(anna)).await;
    assert_eq!(slugs(&o), pairs(&[("deep", 0), ("intro", 0), ("install", 1)]));

    // audit
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'wiki.outline_updated'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
    env.teardown().await;
}

#[tokio::test]
async fn automatic_positions_are_local_to_each_sibling_group() {
    let env = setup(&["wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki,docs")]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    space(&env, anna, "manuale", "docs").await;
    space(&env, bruno, "altro-manuale", "wiki").await;

    let root = page(&env, anna, "manuale", "radice", json!({})).await;
    let independent = page(&env, bruno, "altro-manuale", "radice", json!({})).await;
    assert_eq!(root["position"], 0);
    assert_eq!(independent["position"], 0);
    let child = page(&env, anna, "manuale", "primo", json!({"parent_id": id(&root)})).await;
    let sibling = page(&env, anna, "manuale", "secondo", json!({"parent_id": id(&root)})).await;
    assert_eq!(child["position"], 0);
    assert_eq!(sibling["position"], 1);
    env.teardown().await;
}

#[tokio::test]
async fn outline_preserves_max_position_and_defaults_missing_metadata() {
    let env = setup(&["wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki,docs")]).await;
    let anna = env.user("anna", "utente").await;
    space(&env, anna, "posizioni", "wiki").await;
    let max = page(&env, anna, "posizioni", "massimo", json!({})).await;
    sqlx::query("UPDATE post_outline SET position = $2 WHERE post_id = $1")
        .bind(Uuid::parse_str(&id(&max)).unwrap())
        .bind(i32::MAX)
        .execute(&env.pool)
        .await
        .unwrap();
    let saturated = page(&env, anna, "posizioni", "saturo", json!({})).await;
    assert_eq!(saturated["position"], i32::MAX, "l'accodamento resta nel dominio int32");
    let (_, after_max) = env.get("/blogs/posizioni/outline", Some(anna)).await;
    let max_entry = after_max.as_array().unwrap().iter().find(|entry| entry["slug"] == "massimo").unwrap();
    assert_eq!(max_entry["position"], i32::MAX);

    let missing = page(&env, anna, "posizioni", "senza-metadati", json!({})).await;
    sqlx::query("DELETE FROM post_outline WHERE post_id = $1")
        .bind(Uuid::parse_str(&id(&missing)).unwrap())
        .execute(&env.pool)
        .await
        .unwrap();
    let (_, outline) = env.get("/blogs/posizioni/outline", Some(anna)).await;
    let missing_entry = outline.as_array().unwrap().iter().find(|entry| entry["slug"] == "senza-metadati").unwrap();
    assert_eq!(missing_entry["position"], 0);
    env.teardown().await;
}

#[tokio::test]
async fn blogs_have_no_hierarchy_and_readers_see_only_published_pages() {
    let env = setup(&["wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki,docs")]).await;
    let anna = env.user("anna", "utente").await;
    space(&env, anna, "diario", "blog").await;
    let (s, b) = env
        .post(
            "/blogs/diario/posts",
            Some(anna),
            json!({"slug": "a", "title": "A", "content": "x", "parent_id": Uuid::new_v4()}),
        )
        .await;
    assert_eq!((s, detail(&b).contains("pagine wiki")), (StatusCode::BAD_REQUEST, true), "{b}");
    let p = page(&env, anna, "diario", "a", json!({})).await;
    assert_eq!(p["revisions"], 0, "nei blog non ci sono revisioni");
    assert_eq!(env.put("/blogs/diario/outline", Some(anna), json!({"items": []})).await.0, StatusCode::BAD_REQUEST);

    space(&env, anna, "wiki-uno", "wiki").await;
    let a = page(&env, anna, "wiki-uno", "pubblica", json!({})).await;
    let b = page(&env, anna, "wiki-uno", "bozza", json!({"parent_id": id(&a)})).await;
    let c = page(&env, anna, "wiki-uno", "figlia", json!({"parent_id": id(&b)})).await;
    publish(&env, anna, &a).await;
    publish(&env, anna, &c).await;
    let (_, public) = env.get("/blogs/wiki-uno/outline", None).await;
    assert_eq!(
        slugs(&public),
        pairs(&[("pubblica", 0), ("figlia", 0)]),
        "la figlia sale alla radice se il padre non è visibile"
    );
    let (_, writer) = env.get("/blogs/wiki-uno/outline", Some(anna)).await;
    assert_eq!(slugs(&writer), pairs(&[("pubblica", 0), ("bozza", 1), ("figlia", 2)]));
    assert_eq!(env.get("/blogs/wiki-uno/outline?locale=en", Some(anna)).await.1, json!([]));
    env.teardown().await;
}

#[tokio::test]
async fn revisions_record_changes_with_diffs_and_are_for_writers_only() {
    let env = setup(&["wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki,docs")]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    space(&env, anna, "guida", "wiki").await;
    let p = page(&env, anna, "guida", "home", json!({"content": "uno\ndue\ntre"})).await;
    let url = format!("/posts/{}", id(&p));

    // the same text does not create a revision; a change does, with the summary
    let (s, b) = env.patch(&url, Some(anna), json!({"content": "uno\ndue\ntre"})).await;
    assert_eq!((s, b["revisions"].clone()), (StatusCode::OK, json!(1)), "{b}");
    let (_, b) = env
        .patch(&url, Some(anna), json!({"content": "uno\nDUE\ntre\nquattro", "revision_summary": "maiuscole"}))
        .await;
    assert_eq!(b["revisions"], 2);
    let (_, b) = env.patch(&url, Some(anna), json!({"title": "Nuovo titolo"})).await;
    assert_eq!(b["revisions"], 3);
    let (s, _) = env.patch(&url, Some(anna), json!({"content": "x", "revision_summary": 5})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let (s, list) = env.get(&format!("{url}/revisions"), Some(anna)).await;
    assert_eq!(s, StatusCode::OK, "{list}");
    let nums: Vec<_> = list.as_array().unwrap().iter().map(|r| r["revision"].as_i64().unwrap()).collect();
    assert_eq!(nums, [3, 2, 1]);
    assert_eq!((list[1]["summary"].clone(), list[1]["editor"].clone()), (json!("maiuscole"), json!("anna")));
    assert_eq!(list[2]["title"], "Pagina home");

    let (_, r2) = env.get(&format!("{url}/revisions/2"), Some(anna)).await;
    assert_eq!(r2["content"], "uno\nDUE\ntre\nquattro");
    let (s, d) = env.get(&format!("{url}/revisions/2/diff"), Some(anna)).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!((d["from"].clone(), d["to"].clone()), (json!(1), json!(2)));
    assert_eq!(
        d["hunks"],
        json!([
            {"op": "equal", "text": "uno"}, {"op": "delete", "text": "due"}, {"op": "insert", "text": "DUE"},
            {"op": "equal", "text": "tre"}, {"op": "insert", "text": "quattro"},
        ])
    );
    let (_, first) = env.get(&format!("{url}/revisions/1/diff"), Some(anna)).await;
    assert_eq!(first["from"], 0, "la prima revisione si confronta con il testo vuoto");
    assert_eq!(env.get(&format!("{url}/revisions/9"), Some(anna)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get(&format!("{url}/revisions/0"), Some(anna)).await.0, StatusCode::BAD_REQUEST);

    // restore = save the old text again: a new revision is created
    let (_, r1) = env.get(&format!("{url}/revisions/1"), Some(anna)).await;
    let (_, b) =
        env.patch(&url, Some(anna), json!({"content": r1["content"].clone(), "revision_summary": "ripristino"})).await;
    assert_eq!(b["revisions"], 4);

    assert_eq!(env.get(&format!("{url}/revisions"), None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(env.get(&format!("{url}/revisions"), Some(bruno)).await.0, StatusCode::FORBIDDEN);

    // co-authors and reviewers read the history; a reviewer cannot restore (no write access); a mediator sees nothing
    let blog: Uuid =
        sqlx::query_scalar("SELECT id FROM blogs WHERE slug = 'guida'").fetch_one(&env.pool).await.unwrap();
    let (carla, dario, elena) =
        (env.user("carla", "utente").await, env.user("dario", "utente").await, env.user("elena", "utente").await);
    env.member(blog, carla, "co_autore").await;
    env.member(blog, dario, "revisore").await;
    env.member(blog, elena, "mediatore").await;
    for who in [carla, dario] {
        let (s, list) = env.get(&format!("{url}/revisions"), Some(who)).await;
        assert_eq!((s, list.as_array().map(Vec::len)), (StatusCode::OK, Some(4)), "{list}");
        assert_eq!(env.get(&format!("{url}/revisions/2/diff"), Some(who)).await.0, StatusCode::OK);
    }
    assert_eq!(env.patch(&url, Some(dario), json!({"content": "x"})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(env.get(&format!("{url}/revisions"), Some(elena)).await.0, StatusCode::FORBIDDEN);
    env.teardown().await;
}

#[tokio::test]
async fn wikilinks_produce_backlinks_for_visible_pages_only() {
    let env = setup(&["wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki,docs")]).await;
    let anna = env.user("anna", "utente").await;
    space(&env, anna, "guida", "wiki").await;
    let target = page(&env, anna, "guida", "avvio-rapido", json!({})).await;
    let from_pub =
        page(&env, anna, "guida", "home", json!({"content": "Vai a [[Avvio rapido]] e a [[nonesiste|niente]]."})).await;
    let from_draft =
        page(&env, anna, "guida", "bozza", json!({"content": "Bozza: [[avvio-rapido]]\n```\n[[avvio-rapido]]\n```"}))
            .await;
    publish(&env, anna, &target).await;
    publish(&env, anna, &from_pub).await;
    let url = format!("/posts/{}/backlinks", id(&target));

    let (s, public) = env.get(&url, None).await;
    assert_eq!(s, StatusCode::OK, "{public}");
    let names =
        |v: &Value| v.as_array().unwrap().iter().map(|b| b["slug"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(names(&public), ["home"], "la bozza non compare ai lettori");
    let (_, writer) = env.get(&url, Some(anna)).await;
    assert_eq!(names(&writer), ["bozza", "home"]);

    // changing the content rewrites the links
    env.patch(&format!("/posts/{}", id(&from_draft)), Some(anna), json!({"content": "niente"})).await;
    let (_, writer) = env.get(&url, Some(anna)).await;
    assert_eq!(names(&writer), ["home"]);

    // the unpublished target page is invisible to readers
    let hidden = page(&env, anna, "guida", "nascosta", json!({})).await;
    assert_eq!(env.get(&format!("/posts/{}/backlinks", id(&hidden)), None).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

fn slug_list(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|p| p["slug"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn a_blog_with_the_integrated_wiki_keeps_pages_apart_from_articles() {
    let env = setup(&["wiki", "discovery", "publications"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki")]).await;
    let anna = env.user("anna", "utente").await;
    space(&env, anna, "diario", "blog").await;

    // pages need the integrated wiki, which only the experimental feature unlocks
    let (s, b) = env
        .post(
            "/blogs/diario/posts",
            Some(anna),
            json!({"slug": "p", "title": "P", "content": "x", "content_kind": "wiki"}),
        )
        .await;
    assert_eq!((s, detail(&b).contains("wiki integrata")), (StatusCode::BAD_REQUEST, true), "{b}");
    let (s, b) = env.patch("/blogs/diario", Some(anna), json!({"wiki_enabled": true})).await;
    assert_eq!((s, b["wiki_enabled"].clone()), (StatusCode::OK, json!(true)), "{b}");

    let article = page(&env, anna, "diario", "articolo", json!({"content": "Vedi [[Glossario]]."})).await;
    assert_eq!((article["content_kind"].clone(), article["revisions"].clone()), (json!("article"), json!(0)));
    let glossary = page(&env, anna, "diario", "glossario", json!({"content_kind": "wiki"})).await;
    assert_eq!((glossary["content_kind"].clone(), glossary["revisions"].clone()), (json!("wiki"), json!(1)));
    let term = page(&env, anna, "diario", "termine", json!({"content_kind": "wiki", "parent_id": id(&glossary)})).await;
    assert_eq!(term["parent_id"], json!(id(&glossary)));
    // an article is not in the tree and cannot be the parent of a page
    let (s, _) = env.patch(&format!("/posts/{}", id(&article)), Some(anna), json!({"parent_id": id(&glossary)})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = env.patch(&format!("/posts/{}", id(&term)), Some(anna), json!({"parent_id": id(&article)})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let (_, o) = env.get("/blogs/diario/outline", Some(anna)).await;
    assert_eq!(slugs(&o), pairs(&[("glossario", 0), ("termine", 1)]), "solo le pagine wiki nell'indice");
    let items = json!({"items": [{"id": id(&term), "parent_id": null}, {"id": id(&glossary), "parent_id": null}]});
    let (s, o) = env.put("/blogs/diario/outline", Some(anna), items).await;
    assert_eq!((s, slugs(&o)), (StatusCode::OK, pairs(&[("termine", 0), ("glossario", 0)])), "{o}");

    for p in [&article, &glossary, &term] {
        publish(&env, anna, p).await;
    }
    let (_, articles) = env.get("/blogs/diario/posts?content_kind=article", None).await;
    assert_eq!(slug_list(&articles), ["articolo"]);
    let (_, pages) = env.get("/blogs/diario/posts?content_kind=wiki", None).await;
    assert_eq!(slug_list(&pages), ["glossario", "termine"]);
    assert_eq!(env.get("/blogs/diario/posts?content_kind=x", None).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, feed) = env.get("/feed/posts", None).await;
    assert_eq!(slug_list(&feed), ["articolo"], "le pagine wiki non entrano nel feed");

    // an article citing a page appears among its backlinks
    let (_, back) = env.get(&format!("/posts/{}/backlinks", id(&glossary)), None).await;
    assert_eq!(slug_list(&back), ["articolo"]);

    // a page cannot be a chapter of a publication
    let (s, publication) =
        env.post("/blogs/diario/publications", Some(anna), json!({"name": "serie", "title": "Serie"})).await;
    assert_eq!(s, StatusCode::CREATED, "{publication}");
    let (s, _) =
        env.patch(&format!("/posts/{}", id(&glossary)), Some(anna), json!({"publication_id": id(&publication)})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) =
        env.patch(&format!("/posts/{}", id(&article)), Some(anna), json!({"publication_id": id(&publication)})).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = env.patch(&format!("/posts/{}", id(&article)), Some(anna), json!({"content_kind": "wiki"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "un capitolo non diventa pagina");

    // page → article: it leaves the index and its children move up to the root
    let (_, moved) = env.patch(&format!("/posts/{}", id(&term)), Some(anna), json!({"parent_id": id(&glossary)})).await;
    assert_eq!(moved["parent_id"], json!(id(&glossary)));
    let (s, b) = env.patch(&format!("/posts/{}", id(&glossary)), Some(anna), json!({"content_kind": "article"})).await;
    assert_eq!((s, b["content_kind"].clone()), (StatusCode::OK, json!("article")), "{b}");
    let (_, o) = env.get("/blogs/diario/outline", Some(anna)).await;
    assert_eq!(slugs(&o), pairs(&[("termine", 0)]));
    let rows: Vec<(Uuid, Option<Uuid>)> =
        sqlx::query_as("SELECT post_id, parent_id FROM post_outline ORDER BY position")
            .fetch_all(&env.pool)
            .await
            .unwrap();
    assert_eq!(rows, [(Uuid::parse_str(&id(&term)).unwrap(), None)], "nessuna riga orfana nell'indice");
    let (_, feed) = env.get("/feed/posts", None).await;
    assert_eq!(slug_list(&feed).len(), 2, "{feed}");

    // the wiki stays on while pages exist
    let (s, _) = env.patch("/blogs/diario", Some(anna), json!({"wiki_enabled": false})).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = env.patch(&format!("/posts/{}", id(&term)), Some(anna), json!({"content_kind": "article"})).await;
    assert_eq!(s, StatusCode::OK);
    let (s, b) = env.patch("/blogs/diario", Some(anna), json!({"wiki_enabled": false})).await;
    assert_eq!((s, b["wiki_enabled"].clone()), (StatusCode::OK, json!(false)), "{b}");
    let (s, _) = env.patch(&format!("/posts/{}", id(&term)), Some(anna), json!({"content_kind": "wiki"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "senza wiki integrata non si converte");
    env.teardown().await;
}

#[tokio::test]
async fn wiki_spaces_hold_only_pages_and_translations_share_the_nature() {
    let env = setup(&["wiki"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki")]).await;
    let anna = env.user("anna", "utente").await;
    space(&env, anna, "sapere", "wiki").await;
    let (_, b) = env.get("/blogs/sapere", Some(anna)).await;
    assert_eq!(b["wiki_enabled"], true, "wiki e docs hanno sempre pagine wiki");
    let (s, _) = env.patch("/blogs/sapere", Some(anna), json!({"wiki_enabled": false})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = env
        .post(
            "/blogs/sapere/posts",
            Some(anna),
            json!({"slug": "a", "title": "A", "content": "x", "content_kind": "article"}),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let p = page(&env, anna, "sapere", "voce", json!({})).await;
    assert_eq!(p["content_kind"], "wiki");
    let (s, _) = env.patch(&format!("/posts/{}", id(&p)), Some(anna), json!({"content_kind": "article"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // translations inherit the nature; a conversion changes the whole group
    space(&env, anna, "misto", "blog").await;
    env.patch("/blogs/misto", Some(anna), json!({"wiki_enabled": true})).await;
    let it = page(&env, anna, "misto", "ciao", json!({})).await;
    let (s, en) = env
        .post(
            &format!("/posts/{}/translations", id(&it)),
            Some(anna),
            json!({"slug": "hello", "locale": "en", "title": "Hello", "content": "x"}),
        )
        .await;
    assert_eq!((s, en["content_kind"].clone()), (StatusCode::CREATED, json!("article")), "{en}");
    env.patch(&format!("/posts/{}", id(&it)), Some(anna), json!({"content_kind": "wiki"})).await;
    let (_, en) = env.get(&format!("/posts/{}", id(&en)), Some(anna)).await;
    assert_eq!(en["content_kind"], "wiki");
    env.teardown().await;
}

#[tokio::test]
async fn the_integrated_wiki_is_an_experimental_feature() {
    let env = setup(&["wiki"], &[]).await;
    let anna = env.user("anna", "utente").await;
    space(&env, anna, "diario", "blog").await;
    let (s, b) = env.patch("/blogs/diario", Some(anna), json!({"wiki_enabled": true})).await;
    assert_eq!((s, detail(&b).contains("NOCT_EXPERIMENTAL_FEATURES")), (StatusCode::BAD_REQUEST, true), "{b}");
    let (_, b) = env.get("/blogs/diario", Some(anna)).await;
    assert_eq!(b["wiki_enabled"], false);
    env.teardown().await;
}
