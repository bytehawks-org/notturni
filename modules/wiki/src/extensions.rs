//! Extension of `posts` for wiki pages (`posts.content_kind = 'wiki'`: every post of a wiki or docs Space,
//! and the pages of a blog with the integrated wiki): position in the tree (`parent_id`, `position`),
//! snapshot of title and content on each change (`revision_summary` as input, `revisions` as output)
//! and internal links. Articles reject the tree fields; in a Space with a wiki their `[[links]]` are
//! still tracked, so an article shows among the backlinks of the pages it cites.

use crate::rules::{self, MAX_REVISIONS};
use crate::tree;
use async_trait::async_trait;
use noct_core::{ApiError, Entity, EntityExtension, ExtCtx, JsonMap};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, QueryBuilder};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn EntityExtension>> {
    vec![Arc::new(PostWiki)]
}

const SUMMARY_MAX: usize = 300;

fn opt_uuid(v: &Value) -> Result<Option<Uuid>, ApiError> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) => {
            Uuid::parse_str(s).map(Some).map_err(|_| ApiError::bad_request(noct_core::tr!("wiki.parent_id_invalid")))
        }
        _ => Err(ApiError::bad_request(noct_core::tr!("wiki.parent_id_type"))),
    }
}

struct PostWiki;

impl PostWiki {
    /// Place of the page in the tree. The place belongs to the translation group: moving a page moves its
    /// translations, and a new translation takes the place of its group.
    async fn place(conn: &mut PgConnection, ctx: &ExtCtx<'_>, input: &JsonMap) -> Result<(), ApiError> {
        let id = ctx.entity_id;
        let pages = tree::pages(&mut *conn, ctx.blog.id).await?;
        let Some(me) = pages.iter().find(|p| p.id == id).cloned() else { return Ok(()) };
        let places = tree::group_places(&pages);
        let (group_parent, group_position) = places.get(&me.group_id).copied().unwrap_or((None, None));
        // the post of the parent group that this page currently points to (its language, or any)
        let current_parent = me.parent_id.filter(|_| me.position.is_some()).or_else(|| {
            group_parent.and_then(|g| {
                tree::member_in(&pages, g, &me.locale).or_else(|| pages.iter().find(|p| p.group_id == g).map(|p| p.id))
            })
        });
        let parent = match input.get("parent_id") {
            Some(v) => opt_uuid(v)?,
            None => current_parent,
        };
        let groups = tree::group_of(&pages);
        if input.contains_key("parent_id") {
            if let Some(p) = parent
                && !groups.contains_key(&p)
            {
                return Err(ApiError::bad_request(noct_core::tr!("wiki.parent_other_space")));
            }
            let moved = (me.group_id, parent.and_then(|p| groups.get(&p).copied()));
            let map = tree::group_parent_map(&pages, Some(moved));
            rules::check_parents(&map, &[me.group_id]).map_err(ApiError::bad_request)?;
        }
        let parent_group = parent.and_then(|p| groups.get(&p).copied());
        let moved = group_position.is_none() || group_parent != parent_group;
        let position = match input.get("position") {
            Some(Value::Number(n)) if n.as_i64().is_some_and(|p| (0..=i64::from(i32::MAX)).contains(&p)) => {
                n.as_i64().unwrap_or_default() as i32
            }
            Some(_) => return Err(ApiError::bad_request(noct_core::tr!("wiki.position_invalid"))),
            // a translation without its own row takes the place of the group
            None if !moved && me.position.is_none() => group_position.unwrap_or(0),
            None if !moved => return Ok(()),
            // New page or moved without a position: at the end of its siblings
            None => places
                .iter()
                .filter(|(g, (p, _))| **g != me.group_id && *p == parent_group)
                .filter_map(|(_, (_, pos))| *pos)
                .max()
                .map_or(0, |position| position.saturating_add(1)),
        };
        tree::place_group(conn, &pages, me.group_id, parent, position).await
    }

    /// New revision only if the title or content differ from the last one.
    async fn snapshot(conn: &mut PgConnection, ctx: &ExtCtx<'_>, input: &JsonMap) -> Result<String, ApiError> {
        let (title, content): (String, String) = sqlx::query_as("SELECT title, content FROM posts WHERE id = $1")
            .bind(ctx.entity_id)
            .fetch_one(&mut *conn)
            .await?;
        let last: Option<(i32, String, String)> = sqlx::query_as(
            "SELECT revision, title, content FROM post_revisions WHERE post_id = $1 ORDER BY revision DESC LIMIT 1",
        )
        .bind(ctx.entity_id)
        .fetch_optional(&mut *conn)
        .await?;
        if last.as_ref().is_none_or(|(_, t, c)| *t != title || *c != content) {
            let next = last.map_or(1, |l| l.0 + 1);
            let summary = match input.get("revision_summary") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) if s.chars().count() <= SUMMARY_MAX => Some(s.trim().to_string()),
                Some(_) => {
                    return Err(ApiError::bad_request(noct_core::tr!("wiki.summary_too_long", max = SUMMARY_MAX)));
                }
            }
            .filter(|s| !s.is_empty());
            sqlx::query(
                "INSERT INTO post_revisions (post_id, revision, title, content, editor_id, summary) VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(ctx.entity_id)
            .bind(next)
            .bind(&title)
            .bind(&content)
            .bind(ctx.actor.user_id)
            .bind(summary)
            .execute(&mut *conn)
            .await?;
            sqlx::query("DELETE FROM post_revisions WHERE post_id = $1 AND revision <= $2")
                .bind(ctx.entity_id)
                .bind(next - MAX_REVISIONS)
                .execute(&mut *conn)
                .await?;
        }
        Ok(content)
    }

    /// After a conversion page → article (whole translation group): the articles of the group leave the
    /// index, and the pages under them move up to the root.
    async fn leave_outline(conn: &mut PgConnection, post: Uuid) -> Result<(), ApiError> {
        let articles: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM posts WHERE content_kind = 'article'
               AND translation_group_id = (SELECT translation_group_id FROM posts WHERE id = $1)",
        )
        .bind(post)
        .fetch_all(&mut *conn)
        .await?;
        if articles.is_empty() {
            return Ok(());
        }
        sqlx::query("UPDATE post_outline SET parent_id = NULL, updated_at = now() WHERE parent_id = ANY($1)")
            .bind(&articles)
            .execute(&mut *conn)
            .await?;
        sqlx::query("DELETE FROM post_outline WHERE post_id = ANY($1)").bind(&articles).execute(conn).await?;
        Ok(())
    }

    async fn sync_links(conn: &mut PgConnection, post: Uuid, content: &str) -> Result<(), ApiError> {
        sqlx::query("DELETE FROM post_wikilinks WHERE post_id = $1").bind(post).execute(&mut *conn).await?;
        let links = rules::extract_wikilinks(content);
        if links.is_empty() {
            return Ok(());
        }
        let mut qb = QueryBuilder::new("INSERT INTO post_wikilinks (post_id, position, target_slug, label) ");
        qb.push_values(links.iter().enumerate(), |mut row, (i, l)| {
            row.push_bind(post).push_bind(i as i32).push_bind(&l.target).push_bind(&l.label);
        });
        qb.build().execute(conn).await?;
        Ok(())
    }
}

#[async_trait]
impl EntityExtension for PostWiki {
    fn module(&self) -> &'static str {
        "wiki"
    }
    fn entity(&self) -> Entity {
        Entity::Post
    }
    fn fields(&self) -> &'static [&'static str] {
        &["parent_id", "position", "revision_summary", "revisions"]
    }

    async fn apply(&self, conn: &mut PgConnection, ctx: &ExtCtx<'_>, input: &JsonMap) -> Result<(), ApiError> {
        let (content_kind, has_wiki, content): (String, bool, String) = sqlx::query_as(
            "SELECT p.content_kind::text, (b.kind <> 'blog' OR b.wiki_enabled), p.content
             FROM posts p JOIN blogs b ON b.id = p.blog_id WHERE p.id = $1",
        )
        .bind(ctx.entity_id)
        .fetch_one(&mut *conn)
        .await?;
        if content_kind != "wiki" {
            if input.get("parent_id").is_some_and(|v| !v.is_null()) || input.contains_key("position") {
                return Err(ApiError::bad_request(noct_core::tr!("wiki.hierarchy_wiki_only")));
            }
            // an article of a Space with a wiki can cite its pages; elsewhere `[[...]]` is plain text
            if has_wiki {
                // a page converted to article (with its translations) leaves the index
                Self::leave_outline(&mut *conn, ctx.entity_id).await?;
                return Self::sync_links(conn, ctx.entity_id, &content).await;
            }
            return Ok(());
        }
        Self::place(&mut *conn, ctx, input).await?;
        let content = Self::snapshot(&mut *conn, ctx, input).await?;
        Self::sync_links(conn, ctx.entity_id, &content).await
    }

    async fn enrich(&self, db: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        let outline: Vec<(Uuid, Option<Uuid>, i32)> =
            sqlx::query_as("SELECT post_id, parent_id, position FROM post_outline WHERE post_id = ANY($1)")
                .bind(ids)
                .fetch_all(db)
                .await?;
        let revisions: Vec<(Uuid, i64)> =
            sqlx::query_as("SELECT post_id, count(*) FROM post_revisions WHERE post_id = ANY($1) GROUP BY post_id")
                .bind(ids)
                .fetch_all(db)
                .await?;
        let outline: HashMap<Uuid, (Option<Uuid>, i32)> = outline.into_iter().map(|(i, p, o)| (i, (p, o))).collect();
        let revisions: HashMap<Uuid, i64> = revisions.into_iter().collect();
        Ok(ids
            .iter()
            .map(|id| {
                let (parent, position) = outline.get(id).copied().unwrap_or((None, 0));
                let fields = json!({
                    "parent_id": parent, "position": position, "revisions": revisions.get(id).copied().unwrap_or(0),
                });
                (*id, fields.as_object().cloned().unwrap_or_default())
            })
            .collect())
    }
}
