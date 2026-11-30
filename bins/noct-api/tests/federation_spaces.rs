//! Federation sharing of spaces: owner choice, reasons, transfer and the shareable query.
//! Synthetic data only.

mod common;

use axum::http::StatusCode;
use common::*;
use noct_federation::spaces;
use serde_json::{Value, json};
use uuid::Uuid;

const AUDIT: &str = "SELECT count(*) FROM audit_log WHERE action = 'federation.space_sharing_changed'";

fn path(slug: &str) -> String {
    format!("/blogs/{slug}/federation")
}

fn view(shared: bool, reason: Option<&str>) -> Value {
    json!({ "shared": shared, "effective": reason.is_none(), "reason": reason })
}

async fn sql(env: &Env, statement: &str) {
    sqlx::query(statement).execute(&env.pool).await.unwrap();
}

async fn count(env: &Env, query: &str) -> i64 {
    sqlx::query_scalar(query).fetch_one(&env.pool).await.unwrap()
}

async fn read(env: &Env, slug: &str, who: Uuid) -> Value {
    let (status, body) = env.get(&path(slug), Some(who)).await;
    assert_eq!(status, StatusCode::OK, "{slug}: {body}");
    body
}

async fn set(env: &Env, slug: &str, who: Uuid, shared: bool) -> (StatusCode, Value) {
    env.put(&path(slug), Some(who), json!({ "shared": shared })).await
}

async fn share(env: &Env, slug: &str, who: Uuid) {
    let (status, body) = set(env, slug, who, true).await;
    assert_eq!((status, &body), (StatusCode::OK, &view(true, None)), "{slug}");
}

async fn listed(env: &Env) -> Vec<String> {
    spaces::shared_spaces(&env.state).await.unwrap().into_iter().map(|s| s.slug).collect()
}

/// Slugs of the posts that a remote instance may receive.
async fn posts(env: &Env) -> Vec<String> {
    let condition = spaces::shared_posts_condition(&env.state).await.unwrap();
    sqlx::query_scalar(&format!(
        "SELECT p.slug FROM posts p JOIN blogs b ON b.id = p.blog_id WHERE {condition} ORDER BY p.slug"
    ))
    .fetch_all(&env.pool)
    .await
    .unwrap()
}

/// A post with the given SQL values for status, publication date, hidden flag and indexing override.
async fn post(env: &Env, blog: Uuid, author: Uuid, slug: &str, values: &str) {
    sqlx::query(&format!(
        "INSERT INTO posts (blog_id, author_id, author_display_name, translation_group_id, title, slug, content,
                            status, published_at, is_hidden, search_indexing_enabled)
         VALUES ($1, $2, 'Author', gen_random_uuid(), $3, $3, 'synthetic', {values})"
    ))
    .bind(blog)
    .bind(author)
    .bind(slug)
    .execute(&env.pool)
    .await
    .unwrap();
}

const PUBLIC: &str = "'published', now() - interval '1 day', false, NULL";

#[tokio::test]
async fn routes_do_not_exist_when_the_module_is_off() {
    let env = setup(&[], &[]).await;
    let owner = env.user("owner", "utente").await;
    env.blog("space", owner, "public").await;
    assert_eq!(env.get(&path("space"), Some(owner)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(set(&env, "space", owner, true).await.0, StatusCode::NOT_FOUND);
    env.teardown().await;
}

#[tokio::test]
async fn only_the_owner_reads_and_changes_the_choice() {
    let env = setup(&["federation"], &[]).await;
    let owner = env.user("owner", "utente").await;
    let blog = env.blog("space", owner, "public").await;
    env.blog("diary", owner, "private").await;
    let coauthor = env.user("coauthor", "utente").await;
    env.member(blog, coauthor, "co_autore").await;
    let mediator = env.user("mediator", "utente").await;
    env.member(blog, mediator, "mediatore").await;
    let others = [
        coauthor,
        mediator,
        env.user("root", "super_admin").await,
        env.user("admin", "amministratore").await,
        env.user("stranger", "utente").await,
    ];

    assert_eq!(env.get(&path("space"), None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(env.put(&path("space"), None, json!({ "shared": true })).await.0, StatusCode::UNAUTHORIZED);
    for who in others {
        assert_eq!(env.get(&path("space"), Some(who)).await.0, StatusCode::FORBIDDEN);
        for shared in [true, false] {
            assert_eq!(set(&env, "space", who, shared).await.0, StatusCode::FORBIDDEN);
        }
    }
    // a space that the caller cannot see does not reveal that it exists
    assert_eq!(env.get(&path("diary"), Some(others[4])).await.0, StatusCode::NOT_FOUND);
    assert_eq!(env.get(&path("missing"), Some(owner)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(count(&env, "SELECT count(*) FROM federation_space_settings").await, 0);
    assert_eq!(count(&env, AUDIT).await, 0);

    // platform default: off
    assert_eq!(read(&env, "space", owner).await, view(false, Some("not_enabled")));
    assert!(listed(&env).await.is_empty());

    share(&env, "space", owner).await;
    share(&env, "space", owner).await;
    assert_eq!(count(&env, AUDIT).await, 1, "an unchanged choice is not audited");
    assert_eq!(listed(&env).await, ["space"]);
    assert_eq!(set(&env, "space", owner, false).await.1, view(false, Some("not_enabled")));
    assert!(listed(&env).await.is_empty());
    assert_eq!(count(&env, AUDIT).await, 2);
    let (actor_blog, by): (Uuid, Uuid) = sqlx::query_as(
        "SELECT a.blog_id, s.updated_by FROM audit_log a, federation_space_settings s
         WHERE a.action = 'federation.space_sharing_changed' LIMIT 1",
    )
    .fetch_one(&env.pool)
    .await
    .unwrap();
    assert_eq!((actor_blog, by), (blog, owner));
    env.teardown().await;
}

#[tokio::test]
async fn a_space_that_is_not_shareable_is_never_shared() {
    let env = setup(&["federation", "branding"], &[]).await;
    let owner = env.user("owner", "utente").await;
    env.blog("space", owner, "public").await;
    let cases = [
        ("visibility = 'members'", "not_public"),
        ("visibility = 'private'", "not_public"),
        ("is_suspended = true", "suspended"),
        ("is_paused = true", "paused"),
        ("deleted_at = now()", "deleted"),
        ("search_indexing_enabled = false", "search_indexing_off"),
        ("kind = 'wiki'", "experimental_kind"),
        ("kind = 'docs'", "experimental_kind"),
        ("display_mode = 'wiki'", "experimental_kind"),
    ];
    let reset = "UPDATE blogs SET visibility = 'public', is_suspended = false, is_paused = false, deleted_at = NULL,
                 search_indexing_enabled = true, kind = 'blog', display_mode = 'feed'";
    for (change, reason) in cases {
        // turning on is refused
        sql(&env, &format!("UPDATE blogs SET {change}")).await;
        let (status, body) = set(&env, "space", owner, true).await;
        assert_eq!((status, &body["code"]), (StatusCode::CONFLICT, &json!("space_not_shareable")), "{change}: {body}");
        assert_eq!(read(&env, "space", owner).await, view(false, Some(reason)), "{change}");
        // a stored choice has no effect while the obstacle lasts
        sql(&env, reset).await;
        share(&env, "space", owner).await;
        assert_eq!(listed(&env).await, ["space"]);
        sql(&env, &format!("UPDATE blogs SET {change}")).await;
        assert_eq!(read(&env, "space", owner).await, view(true, Some(reason)), "{change}");
        assert!(listed(&env).await.is_empty(), "{change}");
        // turning off always works
        let (status, body) = set(&env, "space", owner, false).await;
        assert_eq!((status, body), (StatusCode::OK, view(false, Some(reason))), "{change}");
        sql(&env, reset).await;
    }

    // a portal closed to search engines shares nothing
    share(&env, "space", owner).await;
    sql(&env, "INSERT INTO site_branding (id, noindex) VALUES (1, true) ON CONFLICT (id) DO UPDATE SET noindex = true")
        .await;
    assert_eq!(read(&env, "space", owner).await, view(true, Some("search_indexing_off")));
    assert!(listed(&env).await.is_empty());
    env.teardown().await;
}

#[tokio::test]
async fn wiki_and_docs_spaces_need_their_experimental_feature() {
    let env = setup(&["federation"], &[("NOCT_EXPERIMENTAL_FEATURES", "wiki")]).await;
    let owner = env.user("owner", "utente").await;
    for slug in ["wiki", "docs", "mixed"] {
        env.blog(slug, owner, "public").await;
    }
    sql(&env, "UPDATE blogs SET kind = 'wiki', display_mode = 'wiki' WHERE slug = 'wiki'").await;
    sql(&env, "UPDATE blogs SET kind = 'docs', display_mode = 'docs' WHERE slug = 'docs'").await;
    sql(&env, "UPDATE blogs SET kind = 'wiki', display_mode = 'docs' WHERE slug = 'mixed'").await;
    share(&env, "wiki", owner).await;
    for slug in ["docs", "mixed"] {
        assert_eq!(set(&env, slug, owner, true).await.0, StatusCode::CONFLICT);
        assert_eq!(read(&env, slug, owner).await, view(false, Some("experimental_kind")));
    }
    assert_eq!(listed(&env).await, ["wiki"]);
    env.teardown().await;
}

#[tokio::test]
async fn a_transfer_ends_the_sharing_until_the_new_owner_opts_in() {
    let env = setup(&["federation"], &[]).await;
    let owner = env.user("owner", "utente").await;
    let heir = env.user("heir", "utente").await;
    let blog = env.blog("space", owner, "public").await;
    env.member(blog, heir, "co_autore").await;
    share(&env, "space", owner).await;
    post(&env, blog, owner, "hello", PUBLIC).await;

    let (status, body) = env.post("/blogs/space/transfer", Some(owner), json!({ "username": "heir" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(read(&env, "space", heir).await, view(false, Some("owner_changed")));
    assert!(listed(&env).await.is_empty());
    assert!(posts(&env).await.is_empty());
    assert_eq!(set(&env, "space", owner, true).await.0, StatusCode::FORBIDDEN);

    share(&env, "space", heir).await;
    assert_eq!(posts(&env).await, ["hello"]);
    assert_eq!(count(&env, AUDIT).await, 2);
    env.teardown().await;
}

#[tokio::test]
async fn the_query_returns_only_public_posts_of_shared_spaces() {
    let env = setup(&["federation"], &[]).await;
    let owner = env.user("owner", "utente").await;
    let good = env.blog("good", owner, "public").await;
    share(&env, "good", owner).await;
    post(&env, good, owner, "visible", PUBLIC).await;
    for (slug, values) in [
        ("draft", "'draft', NULL, false, NULL"),
        ("review", "'pending_review', NULL, false, NULL"),
        ("scheduled", "'published', now() + interval '1 day', false, NULL"),
        ("hidden", "'published', now() - interval '1 day', true, NULL"),
        ("noindex", "'published', now() - interval '1 day', false, false"),
    ] {
        post(&env, good, owner, slug, values).await;
    }
    for (slug, change) in [
        ("members", "visibility = 'members'"),
        ("private", "visibility = 'private'"),
        ("suspended", "is_suspended = true"),
        ("paused", "is_paused = true"),
        ("deleted", "deleted_at = now()"),
        ("unindexed", "search_indexing_enabled = false"),
        ("wikispace", "kind = 'wiki'"),
    ] {
        let blog = env.blog(slug, owner, "public").await;
        share(&env, slug, owner).await;
        post(&env, blog, owner, &format!("post-{slug}"), PUBLIC).await;
        sql(&env, &format!("UPDATE blogs SET {change} WHERE slug = '{slug}'")).await;
    }
    let silent = env.blog("silent", owner, "public").await;
    post(&env, silent, owner, "post-silent", PUBLIC).await;
    let off = env.blog("off", owner, "public").await;
    share(&env, "off", owner).await;
    set(&env, "off", owner, false).await;
    post(&env, off, owner, "post-off", PUBLIC).await;

    assert_eq!(listed(&env).await, ["good"]);
    assert_eq!(posts(&env).await, ["visible"]);
    env.teardown().await;
}
