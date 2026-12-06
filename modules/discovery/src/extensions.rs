//! Extension of the private profile: the `follow_lists_private` setting (written by `PATCH /users/me/follow-lists`).

use async_trait::async_trait;
use noct_core::{ApiError, Entity, EntityExtension, ExtCtx, JsonMap};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn EntityExtension>> {
    vec![Arc::new(UserFollowLists)]
}

struct UserFollowLists;

#[async_trait]
impl EntityExtension for UserFollowLists {
    fn module(&self) -> &'static str {
        "discovery"
    }
    fn entity(&self) -> Entity {
        Entity::User
    }
    fn fields(&self) -> &'static [&'static str] {
        &["follow_lists_private"]
    }

    /// Not called for users: the setting has its own route.
    async fn apply(&self, _: &mut PgConnection, _: &ExtCtx<'_>, _: &JsonMap) -> Result<(), ApiError> {
        Ok(())
    }

    async fn enrich(&self, db: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        let rows: Vec<(Uuid, bool)> =
            sqlx::query_as("SELECT user_id, follow_lists_private FROM discovery_user_settings WHERE user_id = ANY($1)")
                .bind(ids)
                .fetch_all(db)
                .await?;
        let mut by_id: HashMap<Uuid, bool> = rows.into_iter().collect();
        Ok(ids
            .iter()
            .map(|id| {
                let private = by_id.remove(id).unwrap_or(false);
                (*id, json!({"follow_lists_private": private}).as_object().cloned().unwrap_or_default())
            })
            .collect())
    }
}
