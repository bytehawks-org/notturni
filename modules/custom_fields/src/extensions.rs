//! Extension of `posts`: `custom_fields` on input (object key → value; a missing key leaves the
//! value, `null` or `""` clears it; `custom_fields: null` clears all) and on output (the public
//! fields with a value, in display order). The response has no viewer: the fields that are not
//! public are read with `GET /posts/{post_id}/custom-fields`.

use crate::{
    handlers_impl::{FieldRow, fields_of},
    model::{FieldType, Normalized, normalize, to_json},
};
use async_trait::async_trait;
use noct_core::{ApiError, Entity, EntityExtension, ExtCtx, JsonMap, Op};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn EntityExtension>> {
    vec![Arc::new(PostCustomFields)]
}

struct PostCustomFields;

#[async_trait]
impl EntityExtension for PostCustomFields {
    fn module(&self) -> &'static str {
        "custom_fields"
    }
    fn entity(&self) -> Entity {
        Entity::Post
    }
    fn fields(&self) -> &'static [&'static str] {
        &["custom_fields"]
    }

    async fn apply(&self, conn: &mut PgConnection, ctx: &ExtCtx<'_>, input: &JsonMap) -> Result<(), ApiError> {
        // A translation inherits the values of the original, then applies its own
        if ctx.op == Op::Translate
            && let Some(source) = ctx.source_id
        {
            sqlx::query(
                "INSERT INTO post_custom_values (post_id, field_id, value)
                 SELECT $1, field_id, value FROM post_custom_values WHERE post_id = $2",
            )
            .bind(ctx.entity_id)
            .bind(source)
            .execute(&mut *conn)
            .await?;
        }
        let map = match input.get("custom_fields") {
            None => return Ok(()),
            Some(Value::Null) => {
                sqlx::query("DELETE FROM post_custom_values WHERE post_id = $1")
                    .bind(ctx.entity_id)
                    .execute(conn)
                    .await?;
                return Ok(());
            }
            Some(Value::Object(map)) => map,
            Some(_) => return Err(ApiError::bad_request(noct_core::tr!("custom_fields.input_invalid"))),
        };
        if map.is_empty() {
            return Ok(());
        }
        let fields: HashMap<String, FieldRow> =
            fields_of(&mut *conn, ctx.blog.id).await?.into_iter().map(|f| (f.key.clone(), f)).collect();
        // validate everything before writing anything
        let mut writes = Vec::with_capacity(map.len());
        for (key, value) in map {
            let field = fields
                .get(key)
                .ok_or_else(|| ApiError::bad_request(noct_core::tr!("custom_fields.unknown_key", key = key)))?;
            let ty = field.ty();
            let normalized = normalize(ty, &field.options, value).map_err(|_| {
                ApiError::bad_request(noct_core::tr!("custom_fields.value_invalid", key = key, kind = ty.as_str()))
            })?;
            writes.push((field.id, normalized));
        }
        for (field_id, normalized) in writes {
            match normalized {
                Normalized::Clear => {
                    sqlx::query("DELETE FROM post_custom_values WHERE post_id = $1 AND field_id = $2")
                        .bind(ctx.entity_id)
                        .bind(field_id)
                        .execute(&mut *conn)
                        .await?;
                }
                Normalized::Store(value) => {
                    sqlx::query(
                        "INSERT INTO post_custom_values (post_id, field_id, value) VALUES ($1, $2, $3)
                         ON CONFLICT (post_id, field_id) DO UPDATE SET value = EXCLUDED.value",
                    )
                    .bind(ctx.entity_id)
                    .bind(field_id)
                    .bind(value)
                    .execute(&mut *conn)
                    .await?;
                }
            }
        }
        Ok(())
    }

    async fn enrich(&self, db: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        let rows: Vec<(Uuid, String, String, String, String)> = sqlx::query_as(
            "SELECT v.post_id, f.key, f.label, f.field_type, v.value FROM post_custom_values v
             JOIN space_custom_fields f ON f.id = v.field_id
             WHERE v.post_id = ANY($1) AND f.public
             ORDER BY f.position, f.created_at",
        )
        .bind(ids)
        .fetch_all(db)
        .await?;
        let mut by_post: HashMap<Uuid, Vec<Value>> = HashMap::new();
        for (post, key, label, field_type, value) in rows {
            let ty = FieldType::parse(&field_type).unwrap_or(FieldType::Text);
            by_post.entry(post).or_default().push(json!({
                "key": key, "label": label, "field_type": field_type, "value": to_json(ty, &value),
            }));
        }
        Ok(ids
            .iter()
            .map(|post| {
                let list = by_post.remove(post).unwrap_or_default();
                let mut map = JsonMap::new();
                map.insert("custom_fields".into(), Value::Array(list));
                (*post, map)
            })
            .collect())
    }
}
