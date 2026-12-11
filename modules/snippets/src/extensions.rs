//! Extension of `posts`: output field `snippets`, the expanded tags of the text (see
//! [`crate::expand`]). It reads no input. A password-protected post shown locked carries no
//! extension field, so its snippets are not expanded for who cannot read it.

use async_trait::async_trait;
use noct_core::{ApiError, AppState, Entity, EntityExtension, ExtCtx, JsonMap};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn EntityExtension>> {
    vec![Arc::new(PostSnippets)]
}

struct PostSnippets;

#[async_trait]
impl EntityExtension for PostSnippets {
    fn module(&self) -> &'static str {
        "snippets"
    }
    fn entity(&self) -> Entity {
        Entity::Post
    }
    fn fields(&self) -> &'static [&'static str] {
        &["snippets"]
    }

    async fn apply(&self, _: &mut PgConnection, _: &ExtCtx<'_>, _: &JsonMap) -> Result<(), ApiError> {
        Ok(())
    }

    async fn enrich(&self, _: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        Ok(ids.iter().map(|id| (*id, JsonMap::from_iter([("snippets".into(), Value::Array(Vec::new()))]))).collect())
    }

    async fn enrich_state(&self, st: &AppState, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        let mut found = crate::expand::for_posts(st, ids).await?;
        Ok(ids
            .iter()
            .map(|id| {
                let list = found.remove(id).unwrap_or_default().iter().map(|r| r.to_json()).collect();
                (*id, JsonMap::from_iter([("snippets".into(), Value::Array(list))]))
            })
            .collect())
    }
}
