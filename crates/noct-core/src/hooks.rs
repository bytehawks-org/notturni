//! Login hook points for the optional modules.
//!
//! After the credentials check (password or external provider), each [`LoginGate`] can
//! stop the access and reply with a challenge to complete (for example `auth_mfa` asks for the
//! two-factor code). Without active gates, the login issues the session at once.
//!
//! [`PersonalData`] is the other hook point: each module that keeps personal data of a user
//! exposes it for export and deletes it when the account is deleted (`gdpr` module).

use crate::{ApiError, AppState, JsonMap};
use async_trait::async_trait;
use serde_json::Value;
use sqlx::PgConnection;
use std::sync::Arc;
use uuid::Uuid;

#[async_trait]
pub trait LoginGate: Send + Sync {
    fn module(&self) -> &'static str;

    /// `Some(body)`: the login stops and the 200 response is `body` (no session issued).
    /// `extra` carries what the caller wants to keep alive through the challenge (for example the
    /// external profile of an SSO link to complete after the check).
    async fn challenge(&self, st: &AppState, user_id: Uuid, extra: Option<Value>) -> Result<Option<Value>, ApiError>;

    /// The challenge was passed and the session is about to be issued: each gate can complete
    /// what it was waiting for (for example `auth_sso` links the external identity after the MFA check).
    /// `extra` is the one passed to [`LoginGate::challenge`].
    async fn completed(&self, _st: &AppState, _user_id: Uuid, _extra: &Value) -> Result<(), ApiError> {
        Ok(())
    }

    /// `true` if the gate checks a second factor with [`LoginGate::second_factor`]: turning off its
    /// module weakens every access.
    fn provides_second_factor(&self) -> bool {
        false
    }

    /// Checks the second factor of an already authenticated user (step-up). An accepted code is
    /// consumed. Without `code` the gate can send one.
    async fn second_factor(
        &self,
        _st: &AppState,
        _user_id: Uuid,
        _code: Option<&str>,
    ) -> Result<SecondFactor, ApiError> {
        Ok(SecondFactor::NotConfigured)
    }
}

/// Result of [`LoginGate::second_factor`]. `NotConfigured` does not say that the user has no MFA: the
/// caller checks `users.mfa_enabled` (the module might be off).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecondFactor {
    NotConfigured,
    CodeRequired { method: String },
    Verified,
    Rejected,
}

/// The gates of the active modules.
#[derive(Clone, Default)]
pub struct LoginGates {
    list: Arc<Vec<Arc<dyn LoginGate>>>,
}

impl LoginGates {
    pub fn new(list: Vec<Arc<dyn LoginGate>>) -> Self {
        Self { list: Arc::new(list) }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The first challenge requested by a gate, if any.
    pub async fn challenge(
        &self,
        st: &AppState,
        user_id: Uuid,
        extra: Option<Value>,
    ) -> Result<Option<Value>, ApiError> {
        for gate in self.list.iter() {
            if let Some(body) = gate.challenge(st, user_id, extra.clone()).await? {
                return Ok(Some(body));
            }
        }
        Ok(None)
    }

    /// The module `name` is active and provides a second factor.
    pub fn is_second_factor_module(&self, name: &str) -> bool {
        self.list.iter().any(|g| g.module() == name && g.provides_second_factor())
    }

    /// The result of the first gate that has a second factor for the user.
    pub async fn second_factor(
        &self,
        st: &AppState,
        user_id: Uuid,
        code: Option<&str>,
    ) -> Result<SecondFactor, ApiError> {
        for gate in self.list.iter() {
            let outcome = gate.second_factor(st, user_id, code).await?;
            if outcome != SecondFactor::NotConfigured {
                return Ok(outcome);
            }
        }
        Ok(SecondFactor::NotConfigured)
    }

    /// Notifies all gates that the challenge was passed.
    pub async fn completed(&self, st: &AppState, user_id: Uuid, extra: &Value) -> Result<(), ApiError> {
        for gate in self.list.iter() {
            gate.completed(st, user_id, extra).await?;
        }
        Ok(())
    }
}

/// An object in storage to delete after the commit (the row is already gone: an orphan must not
/// fail the request).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredObject {
    pub bucket: String,
    pub key: String,
}

/// Personal data of a module: portability (GDPR art. 20) and erasure (art. 17).
#[async_trait]
pub trait PersonalData: Send + Sync {
    fn module(&self) -> &'static str;

    /// JSON sections of the export (key → value). Two modules can contribute to the same
    /// section if both values are objects: they are merged.
    async fn export(&self, st: &AppState, user_id: Uuid) -> Result<JsonMap, ApiError>;

    /// Deletes the purely personal data of the user in the transaction `conn`. Blogs, posts and
    /// comments are not touched (third-party rights, art. 17.3): they stay with the anonymized author.
    /// Returns the objects in storage to delete after the commit.
    async fn erase(&self, conn: &mut PgConnection, st: &AppState, user_id: Uuid)
    -> Result<Vec<StoredObject>, ApiError>;
}

/// The personal data providers of the active modules.
#[derive(Clone, Default)]
pub struct PersonalDataProviders {
    list: Arc<Vec<Arc<dyn PersonalData>>>,
}

impl PersonalDataProviders {
    pub fn new(list: Vec<Arc<dyn PersonalData>>) -> Self {
        Self { list: Arc::new(list) }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The sections of all modules, merged by key.
    pub async fn export(&self, st: &AppState, user_id: Uuid) -> Result<JsonMap, ApiError> {
        let mut out = JsonMap::new();
        for provider in self.list.iter() {
            for (key, value) in provider.export(st, user_id).await? {
                match (out.get_mut(&key), value) {
                    (Some(Value::Object(have)), Value::Object(more)) => have.extend(more),
                    (Some(_), _) => {
                        return Err(ApiError::internal(format!(
                            "la sezione `{key}` dell'esportazione è dichiarata due volte e non è un oggetto (modulo `{}`)",
                            provider.module()
                        )));
                    }
                    (None, value) => {
                        out.insert(key, value);
                    }
                }
            }
        }
        Ok(out)
    }

    /// Deletes the personal data in all modules, in the same transaction.
    pub async fn erase(
        &self,
        conn: &mut PgConnection,
        st: &AppState,
        user_id: Uuid,
    ) -> Result<Vec<StoredObject>, ApiError> {
        let mut objects = Vec::new();
        for provider in self.list.iter() {
            objects.extend(provider.erase(&mut *conn, st, user_id).await?);
        }
        Ok(objects)
    }
}

/// Contribution of a module to the platform administration: overview counters and
/// platform settings that belong to the module (SSO providers, anonymous comments...). The
/// `admin` crate knows no module: it composes what the active modules declare.
#[async_trait]
pub trait AdminSection: Send + Sync {
    fn module(&self) -> &'static str;

    /// Counters for `GET /admin/overview` (name → number).
    async fn overview(&self, _st: &AppState) -> Result<JsonMap, ApiError> {
        Ok(JsonMap::new())
    }

    /// Public values for `GET /config` (for example the enabled login providers).
    async fn public_config(&self, _st: &AppState) -> Result<JsonMap, ApiError> {
        Ok(JsonMap::new())
    }

    /// Files that the module adds to the export of a blog (`GET /blogs/{slug}/export`):
    /// (path in the zip, content).
    async fn blog_export(&self, _st: &AppState, _blog_id: Uuid) -> Result<Vec<(String, Vec<u8>)>, ApiError> {
        Ok(Vec::new())
    }

    /// Keys of `GET|PATCH /admin/config` handled by this section.
    fn settings_keys(&self) -> &'static [&'static str] {
        &[]
    }

    /// Current values of the keys declared in [`AdminSection::settings_keys`].
    async fn settings(&self, _st: &AppState) -> Result<JsonMap, ApiError> {
        Ok(JsonMap::new())
    }

    /// Applies only the keys of the section present in `patch`, in the transaction `conn`. Returns
    /// `{field: {from, to}}` for what really changed (it goes to the audit log).
    async fn apply_settings(
        &self,
        _conn: &mut PgConnection,
        _st: &AppState,
        _patch: &JsonMap,
    ) -> Result<JsonMap, ApiError> {
        Ok(JsonMap::new())
    }
}

/// The administration sections of the active modules.
#[derive(Clone, Default)]
pub struct AdminSections {
    list: Arc<Vec<Arc<dyn AdminSection>>>,
}

impl AdminSections {
    pub fn new(list: Vec<Arc<dyn AdminSection>>) -> Self {
        Self { list: Arc::new(list) }
    }

    pub async fn overview(&self, st: &AppState) -> Result<JsonMap, ApiError> {
        let mut out = JsonMap::new();
        for s in self.list.iter() {
            out.extend(s.overview(st).await?);
        }
        Ok(out)
    }

    pub async fn public_config(&self, st: &AppState) -> Result<JsonMap, ApiError> {
        let mut out = JsonMap::new();
        for s in self.list.iter() {
            out.extend(s.public_config(st).await?);
        }
        Ok(out)
    }

    pub async fn blog_export(&self, st: &AppState, blog_id: Uuid) -> Result<Vec<(String, Vec<u8>)>, ApiError> {
        let mut out = Vec::new();
        for s in self.list.iter() {
            out.extend(s.blog_export(st, blog_id).await?);
        }
        Ok(out)
    }

    pub async fn settings(&self, st: &AppState) -> Result<JsonMap, ApiError> {
        let mut out = JsonMap::new();
        for s in self.list.iter() {
            out.extend(s.settings(st).await?);
        }
        Ok(out)
    }

    /// Passes each section only the keys it declares; merges the changes.
    pub async fn apply_settings(
        &self,
        conn: &mut PgConnection,
        st: &AppState,
        patch: &JsonMap,
    ) -> Result<JsonMap, ApiError> {
        let mut changes = JsonMap::new();
        for s in self.list.iter() {
            let mine: JsonMap = patch
                .iter()
                .filter(|(k, _)| s.settings_keys().contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if !mine.is_empty() {
                changes.extend(s.apply_settings(&mut *conn, st, &mine).await?);
            }
        }
        Ok(changes)
    }
}
