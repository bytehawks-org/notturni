//! Punti di aggancio del login per i moduli opzionali.
//!
//! Dopo la verifica delle credenziali (password o provider esterno) ogni [`LoginGate`] può
//! fermare l'accesso e rispondere con una sfida da completare (es. `auth_mfa` chiede il codice
//! a due fattori). Senza gate attivi il login emette subito la sessione.
//!
//! [`PersonalData`] è l'altro punto di aggancio: ogni modulo che tiene dati personali di un utente
//! li espone per l'esportazione e li cancella quando l'account viene eliminato (modulo `gdpr`).

use crate::{ApiError, AppState, JsonMap};
use async_trait::async_trait;
use serde_json::Value;
use sqlx::PgConnection;
use std::sync::Arc;
use uuid::Uuid;

#[async_trait]
pub trait LoginGate: Send + Sync {
    fn module(&self) -> &'static str;

    /// `Some(corpo)`: il login si ferma e la risposta 200 è `corpo` (nessuna sessione emessa).
    /// `extra` porta ciò che il chiamante vuole far sopravvivere alla sfida (es. il profilo
    /// esterno di un collegamento SSO da completare dopo la verifica).
    async fn challenge(&self, st: &AppState, user_id: Uuid, extra: Option<Value>) -> Result<Option<Value>, ApiError>;

    /// La sfida è stata superata e la sessione sta per essere emessa: ogni gate può completare
    /// ciò che aspettava (es. `auth_sso` collega l'identità esterna dopo la verifica MFA).
    /// `extra` è quello passato a [`LoginGate::challenge`].
    async fn completed(&self, _st: &AppState, _user_id: Uuid, _extra: &Value) -> Result<(), ApiError> {
        Ok(())
    }

    /// `true` se il gate verifica un secondo fattore con [`LoginGate::second_factor`]: spegnere il suo
    /// modulo indebolisce ogni accesso.
    fn provides_second_factor(&self) -> bool {
        false
    }

    /// Verifica il secondo fattore di un utente già autenticato (step-up). Un codice accettato è
    /// consumato. Senza `code` il gate può spedirne uno.
    async fn second_factor(
        &self,
        _st: &AppState,
        _user_id: Uuid,
        _code: Option<&str>,
    ) -> Result<SecondFactor, ApiError> {
        Ok(SecondFactor::NotConfigured)
    }
}

/// Esito di [`LoginGate::second_factor`]. `NotConfigured` non dice che l'utente è senza MFA: il
/// chiamante controlla `users.mfa_enabled` (il modulo potrebbe essere spento).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecondFactor {
    NotConfigured,
    CodeRequired { method: String },
    Verified,
    Rejected,
}

/// I gate dei moduli attivi.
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

    /// La prima sfida richiesta da un gate, se c'è.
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

    /// Il modulo `name` è attivo e fornisce un secondo fattore.
    pub fn is_second_factor_module(&self, name: &str) -> bool {
        self.list.iter().any(|g| g.module() == name && g.provides_second_factor())
    }

    /// L'esito del primo gate che ha un secondo fattore per l'utente.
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

    /// Notifica a tutti i gate che la sfida è stata superata.
    pub async fn completed(&self, st: &AppState, user_id: Uuid, extra: &Value) -> Result<(), ApiError> {
        for gate in self.list.iter() {
            gate.completed(st, user_id, extra).await?;
        }
        Ok(())
    }
}

/// Un oggetto su storage da cancellare dopo il commit (la riga è già andata: un orfano non deve far
/// fallire la richiesta).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredObject {
    pub bucket: String,
    pub key: String,
}

/// Dati personali di un modulo: portabilità (GDPR art. 20) e cancellazione (art. 17).
#[async_trait]
pub trait PersonalData: Send + Sync {
    fn module(&self) -> &'static str;

    /// Sezioni JSON dell'esportazione (chiave → valore). Due moduli possono contribuire alla stessa
    /// sezione se entrambi i valori sono oggetti: vengono uniti.
    async fn export(&self, st: &AppState, user_id: Uuid) -> Result<JsonMap, ApiError>;

    /// Cancella i dati puramente personali dell'utente nella transazione `conn`. Blog, post e
    /// commenti non si toccano (diritti di terzi, art. 17.3): restano con l'autore anonimizzato.
    /// Restituisce gli oggetti su storage da eliminare dopo il commit.
    async fn erase(&self, conn: &mut PgConnection, st: &AppState, user_id: Uuid)
    -> Result<Vec<StoredObject>, ApiError>;
}

/// I fornitori di dati personali dei moduli attivi.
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

    /// Le sezioni di tutti i moduli, unite per chiave.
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

    /// Cancella i dati personali in tutti i moduli, nella stessa transazione.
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

/// Contributo di un modulo all'amministrazione di piattaforma: contatori della panoramica e
/// impostazioni di piattaforma che appartengono al modulo (provider SSO, commenti anonimi…). Il
/// crate `admin` non conosce nessun modulo: compone ciò che i moduli attivi dichiarano.
#[async_trait]
pub trait AdminSection: Send + Sync {
    fn module(&self) -> &'static str;

    /// Contatori per `GET /admin/overview` (nome → numero).
    async fn overview(&self, _st: &AppState) -> Result<JsonMap, ApiError> {
        Ok(JsonMap::new())
    }

    /// Valori pubblici per `GET /config` (es. i provider di accesso abilitati).
    async fn public_config(&self, _st: &AppState) -> Result<JsonMap, ApiError> {
        Ok(JsonMap::new())
    }

    /// File che il modulo aggiunge all'esportazione di un blog (`GET /blogs/{slug}/export`):
    /// (percorso nello zip, contenuto).
    async fn blog_export(&self, _st: &AppState, _blog_id: Uuid) -> Result<Vec<(String, Vec<u8>)>, ApiError> {
        Ok(Vec::new())
    }

    /// Chiavi di `GET|PATCH /admin/config` gestite da questa sezione.
    fn settings_keys(&self) -> &'static [&'static str] {
        &[]
    }

    /// Valori correnti delle chiavi dichiarate in [`AdminSection::settings_keys`].
    async fn settings(&self, _st: &AppState) -> Result<JsonMap, ApiError> {
        Ok(JsonMap::new())
    }

    /// Applica le sole chiavi della sezione presenti in `patch`, nella transazione `conn`. Ritorna
    /// `{campo: {from, to}}` per ciò che è davvero cambiato (finisce nel registro di audit).
    async fn apply_settings(
        &self,
        _conn: &mut PgConnection,
        _st: &AppState,
        _patch: &JsonMap,
    ) -> Result<JsonMap, ApiError> {
        Ok(JsonMap::new())
    }
}

/// Le sezioni di amministrazione dei moduli attivi.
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

    /// Passa a ogni sezione le sole chiavi che dichiara; unisce i cambiamenti.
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
