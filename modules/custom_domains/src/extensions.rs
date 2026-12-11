//! Extensions: status of a user domain not yet verified (private profile) and the active domain of a
//! Space (`custom_domain`, public).

use crate::rules;
use async_trait::async_trait;
use noct_core::{ApiError, Entity, EntityExtension, ExtCtx, JsonMap};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn EntityExtension>> {
    vec![Arc::new(UserDomain), Arc::new(SpaceDomain)]
}

struct UserDomain;

#[async_trait]
impl EntityExtension for UserDomain {
    fn module(&self) -> &'static str {
        "custom_domains"
    }
    fn entity(&self) -> Entity {
        Entity::User
    }
    fn fields(&self) -> &'static [&'static str] {
        &["domain_pending_verification", "domain_status", "domain_verification_instructions"]
    }

    /// The profile is not written here: domains have their own routes.
    async fn apply(&self, _: &mut PgConnection, _: &ExtCtx<'_>, _: &JsonMap) -> Result<(), ApiError> {
        Ok(())
    }

    async fn enrich(&self, db: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        let rows: Vec<(Uuid, String, String, String)> = sqlx::query_as(
            "SELECT user_id, domain, status::text, verification_token FROM custom_domains
             WHERE user_id = ANY($1) AND status <> 'verified'",
        )
        .bind(ids)
        .fetch_all(db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(user, domain, status, token)| {
                let fields = json!({
                    "domain_pending_verification": domain,
                    "domain_status": status,
                    "domain_verification_instructions": {
                        "txt_record_name": rules::txt_record_name(&domain),
                        "txt_record_value": rules::txt_record_value(&token),
                    },
                });
                (user, fields.as_object().cloned().unwrap_or_default())
            })
            .collect())
    }
}

/// `custom_domain` of the Space: its domain when active (verified, public Space), otherwise `null`.
/// Read-only: the domain has its own routes, the field is ignored on input.
struct SpaceDomain;

#[async_trait]
impl EntityExtension for SpaceDomain {
    fn module(&self) -> &'static str {
        "custom_domains"
    }
    fn entity(&self) -> Entity {
        Entity::Blog
    }
    fn fields(&self) -> &'static [&'static str] {
        &["custom_domain"]
    }

    async fn apply(&self, _: &mut PgConnection, _: &ExtCtx<'_>, _: &JsonMap) -> Result<(), ApiError> {
        Ok(())
    }

    async fn enrich(&self, db: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        let rows: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT d.blog_id, d.domain FROM blog_domains d JOIN blogs b ON b.id = d.blog_id
             WHERE d.blog_id = ANY($1) AND d.status = 'verified' AND b.visibility = 'public'
               AND NOT b.is_suspended AND b.deleted_at IS NULL",
        )
        .bind(ids)
        .fetch_all(db)
        .await?;
        let mut by_id: HashMap<Uuid, String> = rows.into_iter().collect();
        Ok(ids
            .iter()
            .map(|id| (*id, json!({"custom_domain": by_id.remove(id)}).as_object().cloned().unwrap_or_default()))
            .collect())
    }
}
