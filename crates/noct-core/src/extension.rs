//! Extension points of blogs and posts for the optional modules.
//!
//! The core owns the essential columns of `blogs` and `posts`. What belongs to
//! a module (category → `taxonomy`, comment mode → `comments`, footer notes →
//! `notes`, ...) lives in the module tables. To keep the `/api/v1` contract
//! (one `PATCH /posts/{id}` with `category_id`, one `PostOut`), the module
//! registers an [`EntityExtension`] that:
//!
//! * **reads** its own fields from the create/update body and writes them in the
//!   *same transaction* as the core ([`EntityExtension::apply`]);
//! * **adds** its own fields to the responses, in bulk for a set of entities
//!   ([`EntityExtension::enrich`], one query per list and not one per row).
//!
//! A disabled module registers nothing: its fields do not appear and are not
//! accepted. The fields that two extensions of the same entity declare cannot
//! overlap (checked at startup).

use crate::{Actor, ApiError, AppState, BlogRef};
use async_trait::async_trait;
use serde_json::{Map, Value};
use sqlx::{PgConnection, PgPool};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

pub type JsonMap = Map<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entity {
    Blog,
    Post,
    /// User profile: output fields only ([`EntityExtension::enrich`]); `apply` is not called.
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Create,
    Update,
    /// Creation of a post as a translation of another post (`source_id`).
    Translate,
}

/// Context of a write, passed to [`EntityExtension::apply`].
pub struct ExtCtx<'a> {
    /// Application state (module configuration, services).
    pub state: &'a AppState,
    pub op: Op,
    /// Id of the entity just written (already present in the transaction).
    pub entity_id: Uuid,
    /// For [`Op::Translate`], the original post.
    pub source_id: Option<Uuid>,
    pub blog: &'a BlogRef,
    pub actor: &'a Actor,
}

impl ExtCtx<'_> {
    /// String value of the configuration of `module` (empty if not set).
    pub fn config_str(&self, module: &str, key: &str) -> Option<&str> {
        match self.state.module_config.get(module)?.get(key)? {
            noct_manifest::ConfigValue::String(s) if !s.is_empty() => Some(s),
            _ => None,
        }
    }
}

#[async_trait]
pub trait EntityExtension: Send + Sync {
    fn module(&self) -> &'static str;
    fn entity(&self) -> Entity;
    /// JSON keys of the create/update body handled by this extension, and
    /// also keys that it adds to the response.
    fn fields(&self) -> &'static [&'static str];

    /// Writes in the transaction `conn`, after the core has saved. `input` contains
    /// only the keys of [`EntityExtension::fields`] present in the body (it can be empty:
    /// on create it still initializes the defaults). An error cancels the whole
    /// request.
    async fn apply(&self, conn: &mut PgConnection, ctx: &ExtCtx<'_>, input: &JsonMap) -> Result<(), ApiError>;

    /// Extra output fields for `ids`; each id must have an entry (with the module
    /// defaults if it has no data of its own).
    async fn enrich(&self, db: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError>;

    /// Like [`EntityExtension::enrich`], for an extension that needs the application state
    /// (configuration, permalinks). The default calls `enrich` with the pool of the state.
    async fn enrich_state(&self, st: &AppState, ids: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        self.enrich(&st.db, ids).await
    }
}

/// Extensions of the active modules.
#[derive(Clone, Default)]
pub struct Extensions {
    list: Arc<Vec<Arc<dyn EntityExtension>>>,
}

impl Extensions {
    pub fn new(list: Vec<Arc<dyn EntityExtension>>) -> Result<Extensions, String> {
        let mut owner: HashMap<(Entity, &'static str), &'static str> = HashMap::new();
        for ext in &list {
            for field in ext.fields() {
                if let Some(prev) = owner.insert((ext.entity(), field), ext.module()) {
                    return Err(format!(
                        "il campo `{field}` di {:?} è dichiarato sia da `{prev}` sia da `{}`",
                        ext.entity(),
                        ext.module()
                    ));
                }
            }
        }
        Ok(Extensions { list: Arc::new(list) })
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    fn of(&self, entity: Entity) -> impl Iterator<Item = &Arc<dyn EntityExtension>> {
        self.list.iter().filter(move |e| e.entity() == entity)
    }

    /// Extra keys accepted for `entity`.
    pub fn fields(&self, entity: Entity) -> Vec<&'static str> {
        self.of(entity).flat_map(|e| e.fields().iter().copied()).collect()
    }

    /// Passes each extension its own body keys and runs its write.
    pub async fn apply(
        &self,
        conn: &mut PgConnection,
        entity: Entity,
        ctx: &ExtCtx<'_>,
        body: &JsonMap,
    ) -> Result<(), ApiError> {
        for ext in self.of(entity) {
            let input: JsonMap =
                ext.fields().iter().filter_map(|k| body.get(*k).map(|v| ((*k).to_string(), v.clone()))).collect();
            ext.apply(conn, ctx, &input).await?;
        }
        Ok(())
    }

    /// Extra fields for each id, merging the contributions of all extensions.
    pub async fn enrich(
        &self,
        st: &AppState,
        entity: Entity,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
        let mut out: HashMap<Uuid, JsonMap> = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        for ext in self.of(entity) {
            for (id, fields) in ext.enrich_state(st, ids).await? {
                out.entry(id).or_default().extend(fields);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(&'static str, Entity, &'static [&'static str]);

    #[async_trait]
    impl EntityExtension for Fake {
        fn module(&self) -> &'static str {
            self.0
        }
        fn entity(&self) -> Entity {
            self.1
        }
        fn fields(&self) -> &'static [&'static str] {
            self.2
        }
        async fn apply(&self, _: &mut PgConnection, _: &ExtCtx<'_>, _: &JsonMap) -> Result<(), ApiError> {
            Ok(())
        }
        async fn enrich(&self, _: &PgPool, _: &[Uuid]) -> Result<HashMap<Uuid, JsonMap>, ApiError> {
            Ok(HashMap::new())
        }
    }

    #[test]
    fn overlapping_fields_are_rejected_per_entity() {
        let a: Arc<dyn EntityExtension> = Arc::new(Fake("a", Entity::Post, &["category_id"]));
        let b: Arc<dyn EntityExtension> = Arc::new(Fake("b", Entity::Post, &["category_id"]));
        let c: Arc<dyn EntityExtension> = Arc::new(Fake("c", Entity::Blog, &["category_id"]));
        assert!(Extensions::new(vec![a.clone(), c.clone()]).is_ok(), "stessa chiave su entità diverse: ok");
        let err = Extensions::new(vec![a, b]).err().unwrap();
        assert!(err.contains("category_id") && err.contains('a') && err.contains('b'), "{err}");
    }

    #[test]
    fn fields_are_collected_per_entity() {
        let list: Vec<Arc<dyn EntityExtension>> =
            vec![Arc::new(Fake("a", Entity::Post, &["x", "y"])), Arc::new(Fake("b", Entity::Blog, &["z"]))];
        let ext = Extensions::new(list).unwrap();
        assert_eq!(ext.fields(Entity::Post), vec!["x", "y"]);
        assert_eq!(ext.fields(Entity::Blog), vec!["z"]);
    }
}
