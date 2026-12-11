//! Contribution of the module to the full export of a Space: its snippets.

use crate::{expand::COLUMNS, expand::SnippetRow, model::Scope};
use async_trait::async_trait;
use noct_core::{AdminSection, ApiError, AppState};
use serde_json::Value;
use std::sync::Arc;
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn AdminSection>> {
    vec![Arc::new(Export)]
}

struct Export;

#[async_trait]
impl AdminSection for Export {
    fn module(&self) -> &'static str {
        "snippets"
    }

    async fn blog_export(&self, st: &AppState, blog_id: Uuid) -> Result<Vec<(String, Vec<u8>)>, ApiError> {
        let rows: Vec<SnippetRow> =
            sqlx::query_as(&format!("SELECT {COLUMNS} FROM space_snippets WHERE blog_id = $1 ORDER BY name"))
                .bind(blog_id)
                .fetch_all(&st.db)
                .await?;
        let list = Value::Array(rows.into_iter().map(|r| r.into_def(Scope::Space).render()).collect());
        Ok(vec![("snippets.json".into(), serde_json::to_vec_pretty(&list).map_err(ApiError::internal)?)])
    }
}
