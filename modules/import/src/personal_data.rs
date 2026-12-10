//! Personal data of the module: the imports started by the user, and their removal.

use async_trait::async_trait;
use noct_core::{ApiError, AppState, JsonMap, PersonalData, StoredObject, Timestamp};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use std::sync::Arc;
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn PersonalData>> {
    vec![Arc::new(Provider)]
}

struct Provider;

#[derive(FromRow)]
struct Row {
    blog_slug: String,
    format: String,
    filename: String,
    status: String,
    items_total: i32,
    created_count: i32,
    created_at: Timestamp,
    finished_at: Option<Timestamp>,
}

#[async_trait]
impl PersonalData for Provider {
    fn module(&self) -> &'static str {
        "import"
    }

    async fn export(&self, st: &AppState, user: Uuid) -> Result<JsonMap, ApiError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT b.slug AS blog_slug, j.format, j.filename, j.status, j.items_total, j.created_count, j.created_at, j.finished_at
             FROM import_jobs j JOIN blogs b ON b.id = j.blog_id WHERE j.user_id = $1 ORDER BY j.created_at",
        )
        .bind(user)
        .fetch_all(&st.db)
        .await?;
        let list: Vec<_> = rows
            .into_iter()
            .map(|r| {
                json!({"blog_slug": r.blog_slug, "format": r.format, "filename": r.filename, "status": r.status,
                       "items_total": r.items_total, "created_count": r.created_count, "created_at": r.created_at,
                       "finished_at": r.finished_at})
            })
            .collect();
        Ok(json!({"imports": list}).as_object().cloned().unwrap_or_default())
    }

    /// Removes the import history; a source file not yet processed is deleted from the storage.
    /// The imported posts are contents of the Space and follow its own rules.
    async fn erase(&self, conn: &mut PgConnection, st: &AppState, user: Uuid) -> Result<Vec<StoredObject>, ApiError> {
        let keys: Vec<String> = sqlx::query_scalar(
            "DELETE FROM import_jobs WHERE user_id = $1 AND source_key IS NOT NULL RETURNING source_key",
        )
        .bind(user)
        .fetch_all(&mut *conn)
        .await?;
        sqlx::query("DELETE FROM import_jobs WHERE user_id = $1").bind(user).execute(&mut *conn).await?;
        Ok(keys.into_iter().map(|key| StoredObject { bucket: st.config.storage.bucket_audit.clone(), key }).collect())
    }
}
