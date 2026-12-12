//! Extension of `posts`: `publication_id` (tri-state: absent leaves it, `null` removes it) on
//! ingresso; `publication_id`, `publication` e `chapter_order` in uscita.

use async_trait::async_trait;
use noct_core::{ApiError, Entity, EntityExtension, ExtCtx, JsonMap, Op};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn EntityExtension>> {
    vec![Arc::new(PostPublication)]
}

struct PostPublication;

#[async_trait]
impl EntityExtension for PostPublication {
    fn module(&self) -> &'static str {
        "publications"
    }
    fn entity(&self) -> Entity {
        Entity::Post
    }
    fn fields(&self) -> &'static [&'static str] {
        &["publication_id"]
    }

    async fn apply(&self, conn: &mut PgConnection, ctx: &ExtCtx<'_>, input: &JsonMap) -> Result<(), ApiError> {
        match input.get("publication_id") {
            // A translation without its own publication stays in the same one as the original
            None if ctx.op == Op::Translate => {
                if let Some(source) = ctx.source_id {
                    sqlx::query(
                        "INSERT INTO post_publications (post_id, publication_id)
                         SELECT $1, publication_id FROM post_publications WHERE post_id = $2",
                    )
                    .bind(ctx.entity_id)
                    .bind(source)
                    .execute(&mut *conn)
                    .await?;
                }
            }
            None => {}
            Some(Value::Null) => {
                sqlx::query("DELETE FROM post_publications WHERE post_id = $1")
                    .bind(ctx.entity_id)
                    .execute(&mut *conn)
                    .await?;
            }
            Some(Value::String(raw)) => {
                let invalid = || ApiError::bad_request(noct_core::tr!("publications.invalid_for_blog"));
                let id: Uuid = raw.parse().map_err(|_| invalid())?;
                let belongs: Option<(Uuid,)> =
                    sqlx::query_as("SELECT id FROM publications WHERE id = $1 AND blog_id = $2")
                        .bind(id)
                        .bind(ctx.blog.id)
                        .fetch_optional(&mut *conn)
                        .await?;
                if belongs.is_none() {
                    return Err(invalid());
                }
                // Changing publication resets the explicit position of the chapter
                sqlx::query(
                    "INSERT INTO post_publications (post_id, publication_id) VALUES ($1, $2)
                     ON CONFLICT (post_id) DO UPDATE SET
                       chapter_order = CASE WHEN post_publications.publication_id = EXCLUDED.publication_id
                                            THEN post_publications.chapter_order END,
                       publication_id = EXCLUDED.publication_id",
                )
                .bind(ctx.entity_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            }
            Some(_) => return Err(ApiError::bad_request(noct_core::tr!("publications.id_invalid"))),
        }
        // Publications are series of articles: a wiki page cannot be a chapter. In a blog the check
        // runs on every save, so it also catches a chapter converted to a page (with its translations);
        // in wiki and docs Spaces only a new link is refused, so older chapters stay editable.
        let (wiki_chapter, in_blog): (bool, bool) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM posts p JOIN post_publications pp ON pp.post_id = p.id
                    WHERE p.content_kind = 'wiki'
                      AND p.translation_group_id = (SELECT translation_group_id FROM posts WHERE id = $1)),
                    (SELECT kind = 'blog' FROM blogs WHERE id = $2)",
        )
        .bind(ctx.entity_id)
        .bind(ctx.blog.id)
        .fetch_one(conn)
        .await?;
        if wiki_chapter && (in_blog || input.get("publication_id").is_some_and(|v| !v.is_null())) {
            return Err(ApiError::bad_request(noct_core::tr!("publications.wiki_page_not_allowed")));
        }
        Ok(())
    }

    async fn enrich(&self, db: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        let rows: Vec<(Uuid, Uuid, String, String, Option<i32>)> = sqlx::query_as(
            "SELECT pp.post_id, u.id, u.name, u.title, pp.chapter_order FROM post_publications pp
             JOIN publications u ON u.id = pp.publication_id WHERE pp.post_id = ANY($1)",
        )
        .bind(ids)
        .fetch_all(db)
        .await?;
        let mut by_post: HashMap<Uuid, (Uuid, String, String, Option<i32>)> =
            rows.into_iter().map(|(p, id, name, title, order)| (p, (id, name, title, order))).collect();
        Ok(ids
            .iter()
            .map(|post| {
                let map = match by_post.remove(post) {
                    Some((id, name, title, order)) => json!({
                        "publication_id": id,
                        "publication": {"id": id, "name": name, "title": title},
                        "chapter_order": order,
                    }),
                    None => json!({"publication_id": null, "publication": null, "chapter_order": null}),
                };
                (*post, map.as_object().cloned().unwrap_or_default())
            })
            .collect())
    }
}
