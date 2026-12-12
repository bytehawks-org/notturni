//! Contribution of the module to the full export of a Space: the field definitions.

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
        "custom_fields"
    }

    async fn blog_export(&self, st: &AppState, blog_id: Uuid) -> Result<Vec<(String, Vec<u8>)>, ApiError> {
        let mut conn = st.db.acquire().await?;
        let rows = crate::handlers_impl::fields_of(&mut conn, blog_id).await?;
        let list = Value::Array(rows.iter().map(|f| f.render()).collect());
        Ok(vec![("custom_fields.json".into(), serde_json::to_vec_pretty(&list).map_err(ApiError::internal)?)])
    }
}
