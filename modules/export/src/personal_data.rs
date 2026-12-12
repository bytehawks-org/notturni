//! Personal data of the module: the exports started by the user, and their removal.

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
    status: String,
    items_count: i32,
    created_at: Timestamp,
    expires_at: Option<Timestamp>,
}

#[async_trait]
impl PersonalData for Provider {
    fn module(&self) -> &'static str {
        "export"
    }

    async fn export(&self, st: &AppState, user: Uuid) -> Result<JsonMap, ApiError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT b.slug AS blog_slug, j.format, j.status, j.items_count, j.created_at, j.expires_at
             FROM export_jobs j JOIN blogs b ON b.id = j.blog_id WHERE j.user_id = $1 ORDER BY j.created_at",
        )
        .bind(user)
        .fetch_all(&st.db)
        .await?;
        let list: Vec<_> = rows
            .into_iter()
            .map(|r| {
                json!({"blog_slug": r.blog_slug, "format": r.format, "status": r.status, "items_count": r.items_count,
                       "created_at": r.created_at, "expires_at": r.expires_at})
            })
            .collect();
        Ok(json!({"exports": list}).as_object().cloned().unwrap_or_default())
    }

    /// Removes the export history and the archives still stored.
    async fn erase(&self, conn: &mut PgConnection, st: &AppState, user: Uuid) -> Result<Vec<StoredObject>, ApiError> {
        let keys: Vec<Option<String>> =
            sqlx::query_scalar("DELETE FROM export_jobs WHERE user_id = $1 RETURNING file_key")
                .bind(user)
                .fetch_all(&mut *conn)
                .await?;
        Ok(keys
            .into_iter()
            .flatten()
            .map(|key| StoredObject { bucket: st.config.storage.bucket_audit.clone(), key })
            .collect())
    }
}
