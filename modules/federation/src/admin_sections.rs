//! The federation setting in the platform settings (`GET|PATCH /admin/config`).

use crate::store;
use async_trait::async_trait;
use noct_core::{AdminSection, ApiError, AppState, JsonMap};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::sync::Arc;

const KEY: &str = "federation_accept_solo_joins";

pub fn all() -> Vec<Arc<dyn AdminSection>> {
    vec![Arc::new(FederationAdmin)]
}

struct FederationAdmin;

#[async_trait]
impl AdminSection for FederationAdmin {
    fn module(&self) -> &'static str {
        "federation"
    }

    fn settings_keys(&self) -> &'static [&'static str] {
        &[KEY]
    }

    async fn settings(&self, st: &AppState) -> Result<JsonMap, ApiError> {
        let value = store::accept_solo_joins(&mut *st.db.acquire().await?).await?;
        Ok(JsonMap::from_iter([(KEY.to_string(), json!(value))]))
    }

    async fn apply_settings(
        &self,
        conn: &mut PgConnection,
        _st: &AppState,
        patch: &JsonMap,
    ) -> Result<JsonMap, ApiError> {
        let Some(Value::Bool(new)) = patch.get(KEY) else {
            return Err(ApiError::bad_request(noct_core::tr!("federation.bool_required", key = KEY)));
        };
        let old = store::save_accept_solo_joins(conn, *new).await?;
        let mut changes = JsonMap::new();
        if old != *new {
            changes.insert(KEY.into(), json!({"from": old, "to": new}));
        }
        Ok(changes)
    }
}
