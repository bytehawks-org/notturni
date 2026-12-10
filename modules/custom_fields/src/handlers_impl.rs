//! API of the module: definitions of the custom fields of a Space (owner) and the values of a post
//! (owner and members).

use crate::{
    CustomFieldCreate, CustomFieldUpdate, MAX_FIELDS,
    model::{FieldType, normalize_options, to_json},
};
use noct_audit::{Entry as AuditEntry, user_actor};
use noct_core::{
    Actor, ApiError, BlogRef, RouteCtx, Timestamp, load_blog_by_id, map_db_error, membership_role, parse_uuid,
};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

fn actor(ctx: &RouteCtx) -> Result<Actor, ApiError> {
    ctx.actor.clone().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("custom_fields.not_authenticated")))
}

fn scope(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope `blog` assente"))
}

fn owned_space<'a>(ctx: &'a RouteCtx, actor: &Actor) -> Result<&'a BlogRef, ApiError> {
    let blog = scope(ctx)?;
    if blog.owner_id != actor.user_id {
        return Err(ApiError::forbidden(noct_core::tr!("custom_fields.owner_only")));
    }
    Ok(blog)
}

/// The owner and the members (any role) of the Space.
async fn require_member(ctx: &RouteCtx, actor: &Actor, blog: &BlogRef) -> Result<(), ApiError> {
    if blog.owner_id == actor.user_id || membership_role(&ctx.state, actor.user_id, blog.id).await?.is_some() {
        return Ok(());
    }
    Err(ApiError::forbidden(noct_core::tr!("custom_fields.members_only")))
}

pub(crate) const SELECT: &str =
    "SELECT id, key, label, field_type, options, help, public, position, created_at, updated_at
     FROM space_custom_fields";

#[derive(FromRow, Clone)]
pub(crate) struct FieldRow {
    pub id: Uuid,
    pub key: String,
    pub label: String,
    pub field_type: String,
    pub options: Vec<String>,
    pub help: String,
    pub public: bool,
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl FieldRow {
    pub fn ty(&self) -> FieldType {
        FieldType::parse(&self.field_type).unwrap_or(FieldType::Text)
    }

    pub fn render(&self) -> Value {
        json!({
            "id": self.id, "key": self.key, "label": self.label, "field_type": self.field_type,
            "options": self.options, "help": self.help, "public": self.public, "position": self.position,
            "created_at": self.created_at, "updated_at": self.updated_at,
        })
    }
}

/// Fields of a Space in display order.
pub(crate) async fn fields_of(conn: &mut PgConnection, blog_id: Uuid) -> Result<Vec<FieldRow>, ApiError> {
    Ok(sqlx::query_as(&format!("{SELECT} WHERE blog_id = $1 ORDER BY position, created_at"))
        .bind(blog_id)
        .fetch_all(conn)
        .await?)
}

async fn audit(
    tx: &mut PgConnection,
    ctx: &RouteCtx,
    actor: &Actor,
    blog: &BlogRef,
    action: &str,
    payload: Value,
) -> Result<(), ApiError> {
    let who = user_actor(&mut *tx, actor.user_id).await.map_err(ApiError::internal)?;
    noct_audit::record(
        tx,
        AuditEntry {
            action,
            actor: who,
            target: Some(("blog", blog.id)),
            blog_id: Some(blog.id),
            meta: &ctx.meta,
            payload,
        },
    )
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

fn options_for(ty: FieldType, raw: Option<&Vec<String>>) -> Result<Vec<String>, ApiError> {
    match (ty, raw) {
        (FieldType::Select, Some(list)) => normalize_options(list)
            .ok_or_else(|| ApiError::bad_request(noct_core::tr!("custom_fields.options_invalid"))),
        (FieldType::Select, None) => Err(ApiError::bad_request(noct_core::tr!("custom_fields.options_invalid"))),
        _ => Ok(Vec::new()),
    }
}

fn field_id(ctx: &RouteCtx) -> Result<Uuid, ApiError> {
    parse_uuid(ctx.path.get("field_id").map(String::as_str).unwrap_or_default())
}

async fn load_field(conn: &mut PgConnection, blog: &BlogRef, id: Uuid) -> Result<FieldRow, ApiError> {
    sqlx::query_as(&format!("{SELECT} WHERE id = $1 AND blog_id = $2 FOR UPDATE"))
        .bind(id)
        .bind(blog.id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("custom_fields.field_not_found")))
}

pub async fn list_custom_fields(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = scope(&ctx)?;
    require_member(&ctx, &actor, blog).await?;
    let mut conn = ctx.state.db.acquire().await?;
    let rows = fields_of(&mut conn, blog.id).await?;
    Ok(Value::Array(rows.iter().map(FieldRow::render).collect()))
}

pub async fn create_custom_field(ctx: RouteCtx, body: CustomFieldCreate) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    let ty = FieldType::parse(&body.field_type)
        .ok_or_else(|| ApiError::bad_request(noct_core::tr!("custom_fields.type_invalid")))?;
    let options = options_for(ty, body.options.as_ref())?;
    let mut tx = ctx.state.db.begin().await?;
    // serializes the creations of one Space (limit and next position)
    sqlx::query("SELECT id FROM blogs WHERE id = $1 FOR UPDATE").bind(blog.id).execute(&mut *tx).await?;
    let (count, next): (i64, i32) =
        sqlx::query_as("SELECT count(*), COALESCE(max(position) + 1, 0) FROM space_custom_fields WHERE blog_id = $1")
            .bind(blog.id)
            .fetch_one(&mut *tx)
            .await?;
    if count >= MAX_FIELDS {
        return Err(ApiError::bad_request(noct_core::tr!("custom_fields.too_many")));
    }
    let taken = noct_core::tr!("custom_fields.key_taken");
    let row: FieldRow = sqlx::query_as(
        "INSERT INTO space_custom_fields (blog_id, key, label, field_type, options, help, public, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, key, label, field_type, options, help, public, position, created_at, updated_at",
    )
    .bind(blog.id)
    .bind(&body.key)
    .bind(body.label.trim())
    .bind(ty.as_str())
    .bind(&options)
    .bind(body.help.as_deref().map(str::trim).unwrap_or_default())
    .bind(body.public.unwrap_or(true))
    .bind(body.position.map(|p| p as i32).unwrap_or(next))
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| map_db_error(e, &[("uq_custom_field_blog_key", 409, taken.as_str())]))?;
    audit(
        &mut tx,
        &ctx,
        &actor,
        blog,
        "custom_field.created",
        json!({"field_id": row.id, "key": row.key, "field_type": row.field_type}),
    )
    .await?;
    tx.commit().await?;
    Ok(row.render())
}

pub async fn update_custom_field(ctx: RouteCtx, body: CustomFieldUpdate) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    let id = field_id(&ctx)?;
    let mut tx = ctx.state.db.begin().await?;
    let mut field = load_field(&mut tx, blog, id).await?;
    if let Some(label) = &body.label {
        field.label = label.trim().to_string();
    }
    if let Some(help) = &body.help {
        field.help = help.trim().to_string();
    }
    if let Some(public) = body.public {
        field.public = public;
    }
    if let Some(position) = body.position {
        field.position = position as i32;
    }
    if body.options.is_some() {
        if field.ty() != FieldType::Select {
            return Err(ApiError::bad_request(noct_core::tr!("custom_fields.options_invalid")));
        }
        field.options = options_for(FieldType::Select, body.options.as_ref())?;
        // values no longer among the choices are dropped
        sqlx::query("DELETE FROM post_custom_values WHERE field_id = $1 AND NOT (value = ANY($2))")
            .bind(id)
            .bind(&field.options)
            .execute(&mut *tx)
            .await?;
    }
    let row: FieldRow = sqlx::query_as(
        "UPDATE space_custom_fields SET label = $2, help = $3, public = $4, position = $5, options = $6,
             updated_at = now()
         WHERE id = $1
         RETURNING id, key, label, field_type, options, help, public, position, created_at, updated_at",
    )
    .bind(id)
    .bind(&field.label)
    .bind(&field.help)
    .bind(field.public)
    .bind(field.position)
    .bind(&field.options)
    .fetch_one(&mut *tx)
    .await?;
    audit(&mut tx, &ctx, &actor, blog, "custom_field.updated", json!({"field_id": row.id, "key": row.key})).await?;
    tx.commit().await?;
    Ok(row.render())
}

pub async fn delete_custom_field(ctx: RouteCtx) -> Result<(), ApiError> {
    let actor = actor(&ctx)?;
    let blog = owned_space(&ctx, &actor)?;
    let id = field_id(&ctx)?;
    let mut tx = ctx.state.db.begin().await?;
    let field = load_field(&mut tx, blog, id).await?;
    // the values go with the field (cascade)
    sqlx::query("DELETE FROM space_custom_fields WHERE id = $1").bind(id).execute(&mut *tx).await?;
    audit(&mut tx, &ctx, &actor, blog, "custom_field.deleted", json!({"field_id": id, "key": field.key})).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn post_custom_values(ctx: RouteCtx) -> Result<Value, ApiError> {
    let actor = actor(&ctx)?;
    let not_found = || ApiError::not_found(noct_core::tr!("custom_fields.post_not_found"));
    let post_id = parse_uuid(ctx.path.get("post_id").map(String::as_str).unwrap_or_default())?;
    let blog_id: Uuid = sqlx::query_scalar("SELECT blog_id FROM posts WHERE id = $1")
        .bind(post_id)
        .fetch_optional(&ctx.state.db)
        .await?
        .ok_or_else(not_found)?;
    let blog = load_blog_by_id(&ctx.state, blog_id).await?.ok_or_else(not_found)?;
    require_member(&ctx, &actor, &blog).await?;
    let mut conn = ctx.state.db.acquire().await?;
    let fields = fields_of(&mut conn, blog.id).await?;
    let stored: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT field_id, value FROM post_custom_values WHERE post_id = $1")
            .bind(post_id)
            .fetch_all(&mut *conn)
            .await?;
    let mut values = serde_json::Map::new();
    for f in &fields {
        if let Some((_, v)) = stored.iter().find(|(id, _)| *id == f.id) {
            values.insert(f.key.clone(), to_json(f.ty(), v));
        }
    }
    Ok(json!({
        "fields": fields.iter().map(FieldRow::render).collect::<Vec<_>>(),
        "values": values,
    }))
}
