//! Contribution of the module to the full export of a Space: its layouts.

use async_trait::async_trait;
use noct_core::{AdminSection, ApiError, AppState};
use serde_json::{Map, Value};
use std::sync::Arc;
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn AdminSection>> {
    vec![Arc::new(Export)]
}

struct Export;

#[async_trait]
impl AdminSection for Export {
    fn module(&self) -> &'static str {
        "layouts"
    }

    async fn blog_export(&self, st: &AppState, blog_id: Uuid) -> Result<Vec<(String, Vec<u8>)>, ApiError> {
        let rows: Vec<(String, Value)> =
            sqlx::query_as("SELECT page, layout FROM space_layouts WHERE blog_id = $1 ORDER BY page")
                .bind(blog_id)
                .fetch_all(&st.db)
                .await?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let map: Map<String, Value> = rows.into_iter().collect();
        Ok(vec![("layouts.json".into(), serde_json::to_vec_pretty(&Value::Object(map)).map_err(ApiError::internal)?)])
    }
}
