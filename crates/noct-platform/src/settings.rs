//! Global settings saved from the web (table `instance_settings`) and their overlay on the
//! configuration read from the environment.
//!
//! One row per section: `data` holds the non-sensitive values as JSON, `secrets` the sensitive ones,
//! encrypted in a single `enc:v2:` value with the dedicated key ([`Config::web_settings_key`]) and bound to
//! the section name and to the values of `data`: editing the row by hand makes them unreadable. A stored
//! section replaces the whole matching group of the environment (no merge per field, so a saved password
//! never goes to a server set by another source); deleting the row falls back to the environment values.
//!
//! Turnstile, SSO and the backup destination also flow into the module configuration
//! ([`apply_modules`]). For these sections an unusable row disables the feature: the environment
//! values are never used as a fallback.
//!
//! [`save`] and [`delete`] work inside the caller's transaction, which adds the audit row
//! (`noct-audit` depends on this crate, not the other way around), commits, and finally wakes the process
//! with `modules_changed.notify_one()`. No error of this module contains saved values or keys.

use chrono::{DateTime, Utc};
use noct_core::{
    Config, ConfigValue, SecretsKeyError, StorageBackend,
    mail::{SmtpConfig, SmtpSecurity},
    security::secrets::{self, SecretError},
    storage::S3Config,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use sqlx::{FromRow, PgConnection, Postgres, Transaction, types::Json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};
use uuid::Uuid;

/// Settings section: the primary key of `instance_settings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Smtp,
    Storage,
    Turnstile,
    /// The credentials of an SSO provider: one row per provider.
    Sso(SsoProvider),
    /// S3 destination of the infrastructure backup.
    BackupS3,
}

impl Section {
    pub const ALL: [Section; 8] = [
        Self::Smtp,
        Self::Storage,
        Self::Turnstile,
        Self::Sso(SsoProvider::Google),
        Self::Sso(SsoProvider::Microsoft),
        Self::Sso(SsoProvider::Github),
        Self::Sso(SsoProvider::Linkedin),
        Self::BackupS3,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Smtp => "smtp",
            Self::Storage => "storage",
            Self::Turnstile => "turnstile",
            Self::Sso(SsoProvider::Google) => "sso_google",
            Self::Sso(SsoProvider::Microsoft) => "sso_microsoft",
            Self::Sso(SsoProvider::Github) => "sso_github",
            Self::Sso(SsoProvider::Linkedin) => "sso_linkedin",
            Self::BackupS3 => "backup_s3",
        }
    }

    pub fn parse(name: &str) -> Option<Section> {
        Self::ALL.into_iter().find(|s| s.as_str() == name)
    }
}

/// The providers of the `auth_sso` module, on which this crate cannot depend: the names are those of its
/// configuration keys (`<name>_client_id`, `<name>_client_secret`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SsoProvider {
    Google,
    Microsoft,
    Github,
    Linkedin,
}

impl SsoProvider {
    pub const ALL: [SsoProvider; 4] = [Self::Google, Self::Microsoft, Self::Github, Self::Linkedin];

    pub fn name(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Microsoft => "microsoft",
            Self::Github => "github",
            Self::Linkedin => "linkedin",
        }
    }

    pub fn parse(name: &str) -> Option<SsoProvider> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// The non-sensitive values of a row, with the type of its secrets.
pub trait SectionData: Serialize + DeserializeOwned {
    /// Structure with optional fields only; a missing field is not saved.
    type Secrets: Serialize + DeserializeOwned + Default;
}

/// The data of a section with a fixed name (all except SSO, which has one per provider).
pub trait SettingsSection: SectionData {
    const SECTION: Section;
}

/// A structure with a single secret, never printed.
macro_rules! secrets {
    ($name:ident, $field:ident) => {
        #[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            #[serde(skip_serializing_if = "Option::is_none")]
            pub $field: Option<String>,
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($name), "([redacted])"))
            }
        }
    };
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    #[serde(with = "SecurityName")]
    pub security: SmtpSecurity,
    pub user: Option<String>,
    /// Sender address.
    pub from: String,
}

/// Stable names of [`SmtpSecurity`] in the saved JSON.
#[derive(Serialize, Deserialize)]
#[serde(remote = "SmtpSecurity", rename_all = "lowercase")]
enum SecurityName {
    None,
    StartTls,
    Tls,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmtpSecrets {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

impl fmt::Debug for SmtpSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SmtpSecrets([redacted])")
    }
}

impl SectionData for SmtpSettings {
    type Secrets = SmtpSecrets;
}

impl SettingsSection for SmtpSettings {
    const SECTION: Section = Section::Smtp;
}

/// S3-compatible storage. The local storage paths stay only in the environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageSettings {
    pub endpoint_url: Option<String>,
    pub region: Option<String>,
    /// Key identifier; without it, the SDK default credential chain applies.
    pub access_key_id: Option<String>,
    pub public_url: Option<String>,
    pub bucket_avatars: String,
    pub bucket_content: String,
    pub bucket_audit: String,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageSecrets {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_access_key: Option<String>,
}

impl fmt::Debug for StorageSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StorageSecrets([redacted])")
    }
}

impl SectionData for StorageSettings {
    type Secrets = StorageSecrets;
}

impl SettingsSection for StorageSettings {
    const SECTION: Section = Section::Storage;
}

/// Cloudflare Turnstile: site public key and secret key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnstileSettings {
    pub site_key: String,
}

secrets!(TurnstileSecrets, secret_key);

impl SectionData for TurnstileSettings {
    type Secrets = TurnstileSecrets;
}

impl SettingsSection for TurnstileSettings {
    const SECTION: Section = Section::Turnstile;
}

/// The credentials of an SSO provider (section [`Section::Sso`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SsoSettings {
    pub client_id: String,
}

secrets!(SsoSecrets, client_secret);

impl SectionData for SsoSettings {
    type Secrets = SsoSecrets;
}

/// S3 destination of the infrastructure backup. The keys are always explicit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupS3Settings {
    pub bucket: String,
    pub endpoint_url: Option<String>,
    pub region: Option<String>,
    pub access_key_id: String,
}

secrets!(BackupS3Secrets, secret_access_key);

impl SectionData for BackupS3Settings {
    type Secrets = BackupS3Secrets;
}

impl SettingsSection for BackupS3Settings {
    const SECTION: Section = Section::BackupS3;
}

/// Why a saved section is not usable.
#[derive(Debug, thiserror::Error)]
pub enum SectionError {
    /// `data` does not have the expected shape.
    #[error("impostazioni salvate non valide")]
    InvalidData,
    /// Secrets are saved but the key to read them is not available.
    #[error(transparent)]
    Key(#[from] SecretsKeyError),
    /// Key different from the one used to encrypt, or a value that was altered or not encrypted.
    #[error(transparent)]
    Secrets(#[from] SecretError),
}

/// One row of `instance_settings`.
#[derive(Debug)]
pub struct Entry<S: SectionData> {
    pub settings: S,
    /// The error concerns the secrets only: `settings` stays readable (to show it and re-enter them).
    pub secrets: Result<S::Secrets, SectionError>,
    pub updated_at: DateTime<Utc>,
    pub updated_by_id: Option<Uuid>,
}

/// `None` = no row (the environment applies); `Err` = row with invalid `data`.
pub type Loaded<S> = Option<Result<Entry<S>, SectionError>>;

/// All saved sections.
#[derive(Debug, Default)]
pub struct Stored {
    pub smtp: Loaded<SmtpSettings>,
    pub storage: Loaded<StorageSettings>,
    pub turnstile: Loaded<TurnstileSettings>,
    /// Only the providers with a saved row.
    pub sso: BTreeMap<SsoProvider, Result<Entry<SsoSettings>, SectionError>>,
    pub backup_s3: Loaded<BackupS3Settings>,
}

impl Stored {
    /// The sections that are present but unusable, which [`apply`] and [`apply_modules`] do not use: the
    /// caller decides what to do.
    pub fn errors(&self) -> Vec<(Section, &SectionError)> {
        fn error<S: SectionData>(entry: &Result<Entry<S>, SectionError>) -> Option<&SectionError> {
            match entry {
                Ok(entry) => entry.secrets.as_ref().err(),
                Err(error) => Some(error),
            }
        }
        let tag = |section, e: Option<_>| e.map(|e| (section, e));
        let mut out: Vec<(Section, &SectionError)> = Vec::new();
        out.extend(tag(Section::Smtp, self.smtp.as_ref().and_then(error)));
        out.extend(tag(Section::Storage, self.storage.as_ref().and_then(error)));
        out.extend(tag(Section::Turnstile, self.turnstile.as_ref().and_then(error)));
        out.extend(self.sso.iter().filter_map(|(p, e)| tag(Section::Sso(*p), error(e))));
        out.extend(tag(Section::BackupS3, self.backup_s3.as_ref().and_then(error)));
        out
    }
}

#[derive(FromRow)]
struct Row {
    section: String,
    data: Json<Value>,
    secrets: Option<String>,
    updated_at: DateTime<Utc>,
    updated_by_id: Option<Uuid>,
}

const SELECT: &str = "SELECT section, data, secrets, updated_at, updated_by_id FROM instance_settings";

/// The data the secrets of a section are bound to.
fn aad(section: Section, data: &Map<String, Value>) -> Vec<u8> {
    secrets::binding("noct:web-settings", &[section.as_str()], data)
}

/// The saved secrets. Only the format bound to the section and `data` is accepted: neither plain text
/// nor unbound values.
fn open_secrets<T: DeserializeOwned + Default>(
    config: &Config,
    section: Section,
    data: &Value,
    stored: Option<&str>,
) -> Result<T, SectionError> {
    let Some(stored) = stored else { return Ok(T::default()) };
    let data = data.as_object().ok_or(SectionError::InvalidData)?;
    // a value in the wrong format is rejected even without a key
    if !secrets::is_sealed(stored) {
        return Err(SecretError::Malformed.into());
    }
    let plain = secrets::open_bound(&config.web_settings_open_keys()?, &aad(section, data), stored)?;
    // the serde error is not propagated: it may quote the content
    serde_json::from_str(&plain).map_err(|_| SecretError::Malformed.into())
}

fn decode<S: SectionData>(config: &Config, section: Section, row: Row) -> Result<Entry<S>, SectionError> {
    let settings = S::deserialize(&row.data.0).map_err(|_| SectionError::InvalidData)?;
    Ok(Entry {
        settings,
        secrets: open_secrets(config, section, &row.data.0, row.secrets.as_deref()),
        updated_at: row.updated_at,
        updated_by_id: row.updated_by_id,
    })
}

async fn row(conn: &mut PgConnection, section: Section) -> Result<Option<Row>, sqlx::Error> {
    sqlx::query_as(&format!("{SELECT} WHERE section = $1")).bind(section.as_str()).fetch_optional(conn).await
}

/// A single section.
pub async fn load<S: SettingsSection>(conn: &mut PgConnection, config: &Config) -> Result<Loaded<S>, sqlx::Error> {
    load_at(conn, config, S::SECTION).await
}

/// Like [`load`], for a section whose name does not depend on the type ([`Section::Sso`]).
pub async fn load_at<S: SectionData>(
    conn: &mut PgConnection,
    config: &Config,
    section: Section,
) -> Result<Loaded<S>, sqlx::Error> {
    Ok(row(conn, section).await?.map(|r| decode(config, section, r)))
}

/// All sections, read with a single query. Rows of unknown sections are ignored. `Err` only
/// for a database error: the errors of a section are in the result.
pub async fn load_all(conn: &mut PgConnection, config: &Config) -> Result<Stored, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(SELECT).fetch_all(conn).await?;
    let mut stored = Stored::default();
    for r in rows {
        let Some(section) = Section::parse(&r.section) else { continue };
        match section {
            Section::Smtp => stored.smtp = Some(decode(config, section, r)),
            Section::Storage => stored.storage = Some(decode(config, section, r)),
            Section::Turnstile => stored.turnstile = Some(decode(config, section, r)),
            Section::Sso(provider) => {
                stored.sso.insert(provider, decode(config, section, r));
            }
            Section::BackupS3 => stored.backup_s3 = Some(decode(config, section, r)),
        }
    }
    Ok(stored)
}

/// The effective configuration: `env` with every usable section in place of the matching group.
/// A section that is missing or in error (see [`Stored::errors`]) keeps the values of `env`; the exception is
/// Turnstile, which in error has no site key. `env` must be
/// the environment configuration, not the result of a previous overlay.
pub fn apply(env: &Config, stored: &Stored) -> Config {
    let mut config = env.clone();
    if let Some(Ok(Entry { settings, secrets: Ok(secrets), .. })) = &stored.smtp {
        config.smtp = Some(SmtpConfig {
            host: settings.host.clone(),
            port: settings.port,
            user: settings.user.clone(),
            password: secrets.password.clone(),
            security: settings.security,
            connect_addr: None,
            from: settings.from.clone(),
        });
    }
    if let Some(Ok(Entry { settings, secrets: Ok(secrets), .. })) = &stored.storage {
        let storage = &mut config.storage;
        storage.backend = StorageBackend::S3;
        storage.s3 = S3Config {
            endpoint_url: settings.endpoint_url.clone(),
            region: settings.region.clone(),
            access_key_id: settings.access_key_id.clone(),
            secret_access_key: secrets.secret_access_key.clone(),
            public_url: settings.public_url.clone(),
        };
        storage.bucket_avatars = settings.bucket_avatars.clone();
        storage.bucket_content = settings.bucket_content.clone();
        storage.bucket_audit = settings.bucket_audit.clone();
    }
    if let Some(entry) = &stored.turnstile {
        // the secret lives at platform level: the reader sign-up needs it also when `comments` is off
        (config.turnstile_site_key, config.turnstile_secret_key) = match entry {
            Ok(Entry { settings, secrets: Ok(TurnstileSecrets { secret_key: Some(secret) }), .. }) => {
                (Some(settings.site_key.clone()), Some(secret.clone()))
            }
            _ => (None, None),
        };
    }
    config
}

/// Module configuration: module → key → value.
pub type ModuleConfig = BTreeMap<String, BTreeMap<String, ConfigValue>>;

/// Replaces in the module configuration each key group with a saved section: all the
/// keys of the group are removed, then those of the row are written. An unusable row leaves the
/// group empty. Missing (inactive) modules are not added. `env` must be the environment-only
/// configuration.
pub fn apply_modules(env: &ModuleConfig, stored: &Stored) -> ModuleConfig {
    let mut config = env.clone();
    let mut replace = |module: &str, keys: &[String], values: Vec<(String, Option<String>)>| {
        let Some(map) = config.get_mut(module) else { return };
        for key in keys {
            map.remove(key);
        }
        map.extend(values.into_iter().filter_map(|(k, v)| Some((k, ConfigValue::String(v?)))));
    };
    if let Some(entry) = &stored.turnstile {
        let key = "turnstile_secret_key".to_string();
        let secret = match entry {
            Ok(Entry { secrets: Ok(s), .. }) => s.secret_key.clone(),
            _ => None,
        };
        replace("comments", std::slice::from_ref(&key), vec![(key.clone(), secret)]);
    }
    for (provider, entry) in &stored.sso {
        let keys = ["client_id", "client_secret"].map(|k| format!("{}_{k}", provider.name()));
        let values = match entry {
            Ok(Entry { settings, secrets: Ok(SsoSecrets { client_secret: Some(secret) }), .. }) => {
                keys.iter().cloned().zip([Some(settings.client_id.clone()), Some(secret.clone())]).collect()
            }
            _ => Vec::new(),
        };
        replace("auth_sso", &keys, values);
    }
    if let Some(entry) = &stored.backup_s3 {
        let keys = ["s3_bucket", "s3_endpoint_url", "s3_region", "s3_access_key_id", "s3_secret_access_key"]
            .map(str::to_string);
        let values = match entry {
            Ok(Entry { settings: s, secrets: Ok(BackupS3Secrets { secret_access_key: Some(secret) }), .. }) => keys
                .iter()
                .cloned()
                .zip([
                    Some(s.bucket.clone()),
                    s.endpoint_url.clone(),
                    s.region.clone(),
                    Some(s.access_key_id.clone()),
                    Some(secret.clone()),
                ])
                .collect(),
            _ => Vec::new(),
        };
        replace("backup", &keys, values);
    }
    config
}

/// The names of the fields changed by [`save`], without values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changes {
    pub section: Section,
    pub fields: Vec<String>,
    pub secrets: Vec<String>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.secrets.is_empty()
    }

    /// Payload for the audit log.
    pub fn audit_payload(&self) -> Value {
        let secrets: Map<String, Value> = self.secrets.iter().map(|name| (name.clone(), json!("changed"))).collect();
        json!({"section": self.section.as_str(), "fields": self.fields, "secrets": secrets})
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error(transparent)]
    Key(#[from] SecretsKeyError),
    #[error("impostazioni non serializzabili")]
    Serialize,
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

fn object<T: Serialize>(value: &T) -> Result<Map<String, Value>, SaveError> {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(SaveError::Serialize),
    }
}

/// The fields whose value differs between `old` and `new`; missing and `null` are equivalent.
fn changed(old: &Map<String, Value>, new: &Map<String, Value>) -> Vec<String> {
    let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    names
        .into_iter()
        .filter(|n| old.get(*n).unwrap_or(&Value::Null) != new.get(*n).unwrap_or(&Value::Null))
        .cloned()
        .collect()
}

/// Locks the version row until the end of the transaction: it serializes the writers, even when
/// the section row does not exist yet, always in the same lock order.
async fn lock_version(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO noct_module_state (id) VALUES (1) ON CONFLICT (id) DO NOTHING")
        .execute(&mut *conn)
        .await?;
    sqlx::query("SELECT version FROM noct_module_state WHERE id = 1 FOR UPDATE").execute(conn).await?;
    Ok(())
}

/// Makes every replica reload the configuration. As for the modules, a new change overrides the error
/// del precedente.
async fn bump_version(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE noct_module_state SET version = version + 1, last_error = NULL WHERE id = 1")
        .execute(conn)
        .await?;
    Ok(())
}

/// Creates or replaces a section and raises the version. `secrets` is the complete state: a `None` field
/// deletes the saved secret. It requires the dedicated key even without secrets. The validation of the
/// valori spetta al chiamante.
pub async fn save<S: SettingsSection>(
    tx: &mut Transaction<'_, Postgres>,
    config: &Config,
    settings: &S,
    secrets: &S::Secrets,
    updated_by: Option<Uuid>,
) -> Result<Changes, SaveError> {
    save_at(tx, config, S::SECTION, settings, secrets, updated_by).await
}

/// Like [`save`], for a section whose name does not depend on the type ([`Section::Sso`]).
pub async fn save_at<S: SectionData>(
    tx: &mut Transaction<'_, Postgres>,
    config: &Config,
    section: Section,
    settings: &S,
    secrets: &S::Secrets,
    updated_by: Option<Uuid>,
) -> Result<Changes, SaveError> {
    let key = config.web_settings_key()?;
    let data = object(settings)?;
    let plain = object(secrets)?;
    let sealed = (!plain.is_empty())
        .then(|| secrets::seal_bound(&key, &aad(section, &data), &Value::Object(plain.clone()).to_string()));

    lock_version(tx).await?;
    let (old_data, old_plain) = match row(tx, section).await? {
        None => (Map::new(), Some(Map::new())),
        Some(old) => {
            let old_plain = match open_secrets::<S::Secrets>(config, section, &old.data.0, old.secrets.as_deref()) {
                Ok(s) => Some(object(&s)?),
                Err(_) => None,
            };
            (old.data.0.as_object().cloned().unwrap_or_default(), old_plain)
        }
    };
    let changes = Changes {
        section,
        fields: changed(&old_data, &data),
        // previous secrets unreadable: everything saved counts as changed
        secrets: match old_plain {
            Some(old) => changed(&old, &plain),
            None => plain.keys().cloned().collect(),
        },
    };
    sqlx::query(
        "INSERT INTO instance_settings (section, data, secrets, updated_by_id) VALUES ($1, $2, $3, $4)
         ON CONFLICT (section) DO UPDATE SET data = EXCLUDED.data, secrets = EXCLUDED.secrets,
             updated_at = now(), updated_by_id = EXCLUDED.updated_by_id",
    )
    .bind(section.as_str())
    .bind(Json(Value::Object(data)))
    .bind(sealed)
    .bind(updated_by)
    .execute(&mut **tx)
    .await?;
    bump_version(tx).await?;
    Ok(changes)
}

/// Deletes a section (falls back to the environment) and raises the version. `false` if it was not there: in that case
/// the version does not change. It does not require the key.
pub async fn delete(tx: &mut Transaction<'_, Postgres>, section: Section) -> Result<bool, sqlx::Error> {
    lock_version(tx).await?;
    let deleted = sqlx::query("DELETE FROM instance_settings WHERE section = $1")
        .bind(section.as_str())
        .execute(&mut **tx)
        .await?
        .rows_affected()
        > 0;
    if deleted {
        bump_version(tx).await?;
    }
    Ok(deleted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn env() -> Config {
        let mut c = Config::minimal("postgres://x/y");
        c.smtp = Some(SmtpConfig {
            host: "env.example.com".into(),
            port: 25,
            user: Some("env-user".into()),
            password: Some("env-password".into()),
            security: SmtpSecurity::None,
            connect_addr: None,
            from: "env@example.com".into(),
        });
        c.storage.s3.endpoint_url = Some("http://env.example.com:3900".into());
        c.storage.s3.region = Some("env-region".into());
        c.storage.s3.secret_access_key = Some("env-secret".into());
        c.storage.local_base_path = PathBuf::from("/env/path");
        c
    }

    fn entry<S: SectionData>(settings: S, secrets: Result<S::Secrets, SectionError>) -> Loaded<S> {
        Some(Ok(Entry { settings, secrets, updated_at: Utc::now(), updated_by_id: None }))
    }

    fn smtp() -> SmtpSettings {
        SmtpSettings {
            host: "web.example.com".into(),
            port: 465,
            security: SmtpSecurity::Tls,
            user: None,
            from: "web@example.com".into(),
        }
    }

    fn storage() -> StorageSettings {
        StorageSettings {
            endpoint_url: Some("https://s3.example.com".into()),
            region: None,
            access_key_id: Some("web-id".into()),
            public_url: None,
            bucket_avatars: "a".into(),
            bucket_content: "c".into(),
            bucket_audit: "l".into(),
        }
    }

    #[test]
    fn no_rows_leave_the_environment_untouched() {
        let env = env();
        assert_eq!(format!("{:?}", apply(&env, &Stored::default())), format!("{env:?}"));
        let c = apply(&env, &Stored::default());
        assert_eq!(c.smtp.unwrap().password.as_deref(), Some("env-password"));
        assert_eq!(c.storage.s3.secret_access_key.as_deref(), Some("env-secret"));
    }

    #[test]
    fn a_present_section_replaces_the_whole_group_and_removal_reverts_it() {
        let env = env();
        let mut stored = Stored { smtp: entry(smtp(), Ok(SmtpSecrets::default())), ..Stored::default() };
        let c = apply(&env, &stored);
        let m = c.smtp.unwrap();
        assert_eq!((m.host.as_str(), m.port, m.security), ("web.example.com", 465, SmtpSecurity::Tls));
        assert_eq!((m.user, m.password), (None, None), "nessun campo ereditato dall'ambiente");
        assert_eq!(c.storage.backend, StorageBackend::Local, "l'altra sezione resta quella dell'ambiente");

        stored.smtp = None;
        stored.storage = entry(storage(), Ok(StorageSecrets { secret_access_key: Some("web-secret".into()) }));
        let c = apply(&env, &stored);
        assert_eq!(c.smtp.unwrap().host, "env.example.com");
        let st = c.storage;
        assert_eq!(st.backend, StorageBackend::S3);
        assert_eq!(st.s3.endpoint_url.as_deref(), Some("https://s3.example.com"));
        assert_eq!((st.s3.region, st.s3.public_url), (None, None));
        assert_eq!(st.s3.secret_access_key.as_deref(), Some("web-secret"));
        assert_eq!((st.bucket_avatars, st.bucket_content, st.bucket_audit), ("a".into(), "c".into(), "l".into()));
        assert_eq!(st.local_base_path, PathBuf::from("/env/path"));
        assert_eq!(st.local_public_url, env.storage.local_public_url);
    }

    #[test]
    fn smtp_applies_without_environment_smtp() {
        let stored = Stored { smtp: entry(smtp(), Ok(SmtpSecrets::default())), ..Stored::default() };
        assert_eq!(apply(&Config::minimal("x"), &stored).smtp.unwrap().host, "web.example.com");
    }

    #[test]
    fn broken_sections_are_reported_and_not_applied() {
        let stored = Stored {
            smtp: entry(smtp(), Err(SecretError::Decrypt.into())),
            storage: Some(Err(SectionError::InvalidData)),
            ..Stored::default()
        };
        let c = apply(&env(), &stored);
        assert_eq!(c.smtp.unwrap().host, "env.example.com");
        assert_eq!(c.storage.backend, StorageBackend::Local);
        let errors = stored.errors();
        assert!(matches!(errors[0], (Section::Smtp, SectionError::Secrets(SecretError::Decrypt))));
        assert!(matches!(errors[1], (Section::Storage, SectionError::InvalidData)));
    }

    #[test]
    fn stored_names_are_stable_and_secrets_are_never_printed() {
        assert_eq!(serde_json::to_value(smtp()).unwrap()["security"], "tls");
        for (security, name) in [(SmtpSecurity::None, "none"), (SmtpSecurity::StartTls, "starttls")] {
            assert_eq!(serde_json::to_value(SmtpSettings { security, ..smtp() }).unwrap()["security"], name);
        }
        let a = SmtpSecrets { password: Some("synthetic-password".into()) };
        let b = StorageSecrets { secret_access_key: Some("synthetic-secret".into()) };
        let printed = format!("{a:?} {b:#?} {:?}", entry(smtp(), Ok(a.clone())));
        assert!(!printed.contains("synthetic-"), "{printed}");
        // the secrets of a section are not read like those of another one
        assert!(serde_json::from_value::<StorageSecrets>(serde_json::to_value(&a).unwrap()).is_err());
    }

    fn module_env() -> ModuleConfig {
        let group = |pairs: &[(&str, &str)]| {
            pairs.iter().map(|(k, v)| (k.to_string(), ConfigValue::String(v.to_string()))).collect()
        };
        BTreeMap::from([
            ("comments".into(), group(&[("turnstile_secret_key", "env-t"), ("turnstile_verify_url", "env-url")])),
            (
                "auth_sso".into(),
                group(&[("google_client_id", "env-g"), ("google_client_secret", "env-gs"), ("github_client_id", "e")]),
            ),
            ("backup".into(), group(&[("s3_bucket", "env-b"), ("s3_endpoint_url", "env-e"), ("s3_region", "r")])),
        ])
    }

    fn text<'a>(c: &'a ModuleConfig, module: &str, key: &str) -> Option<&'a str> {
        match c.get(module)?.get(key)? {
            ConfigValue::String(s) => Some(s),
            _ => None,
        }
    }

    #[test]
    fn module_sections_replace_their_group_only_and_removal_reverts() {
        let env = module_env();
        assert_eq!(apply_modules(&env, &Stored::default()), env);
        let secret = |s: &str| Some(s.to_string());
        let mut stored = Stored {
            turnstile: entry(
                TurnstileSettings { site_key: "web-site".into() },
                Ok(TurnstileSecrets { secret_key: secret("web-t") }),
            ),
            ..Stored::default()
        };
        let c = apply_modules(&env, &stored);
        assert_eq!(text(&c, "comments", "turnstile_secret_key"), Some("web-t"));
        assert_eq!(text(&c, "comments", "turnstile_verify_url"), Some("env-url"));
        assert_eq!((&c["auth_sso"], &c["backup"]), (&env["auth_sso"], &env["backup"]));
        assert_eq!(apply(&Config::minimal("x"), &stored).turnstile_site_key.as_deref(), Some("web-site"));

        stored.turnstile = None;
        stored.sso.insert(
            SsoProvider::Github,
            entry(SsoSettings { client_id: "web-id".into() }, Ok(SsoSecrets { client_secret: secret("web-s") }))
                .unwrap(),
        );
        stored.backup_s3 = entry(
            BackupS3Settings {
                bucket: "web-b".into(),
                endpoint_url: None,
                region: None,
                access_key_id: "web-k".into(),
            },
            Ok(BackupS3Secrets { secret_access_key: secret("web-s3") }),
        );
        let c = apply_modules(&env, &stored);
        assert_eq!(c["comments"], env["comments"], "la sezione tolta torna all'ambiente");
        assert_eq!(text(&c, "auth_sso", "github_client_id"), Some("web-id"));
        assert_eq!(text(&c, "auth_sso", "github_client_secret"), Some("web-s"));
        assert_eq!(text(&c, "auth_sso", "google_client_id"), Some("env-g"), "gli altri provider restano");
        assert_eq!(text(&c, "backup", "s3_bucket"), Some("web-b"));
        assert_eq!((text(&c, "backup", "s3_endpoint_url"), text(&c, "backup", "s3_region")), (None, None));
        assert!(apply_modules(&ModuleConfig::new(), &stored).is_empty(), "nessun modulo inattivo aggiunto");
    }

    #[test]
    fn unusable_module_sections_disable_the_feature_instead_of_using_the_environment() {
        let env = module_env();
        let mut stored = Stored {
            turnstile: Some(Err(SectionError::InvalidData)),
            backup_s3: Some(Err(SectionError::InvalidData)),
            ..Stored::default()
        };
        stored.sso.insert(SsoProvider::Google, Err(SectionError::InvalidData));
        let c = apply_modules(&env, &stored);
        assert_eq!(text(&c, "comments", "turnstile_secret_key"), None);
        assert_eq!(text(&c, "auth_sso", "google_client_id"), None);
        assert_eq!(text(&c, "auth_sso", "google_client_secret"), None);
        assert_eq!(text(&c, "backup", "s3_bucket"), None);
        let mut base = Config::minimal("x");
        base.turnstile_site_key = Some("env-site".into());
        assert_eq!(apply(&base, &stored).turnstile_site_key, None);
        let sections: Vec<&str> = stored.errors().iter().map(|(s, _)| s.as_str()).collect();
        assert_eq!(sections, ["turnstile", "sso_google", "backup_s3"]);
    }

    #[test]
    fn section_names_round_trip_and_new_secrets_are_never_printed() {
        for section in Section::ALL {
            assert_eq!(Section::parse(section.as_str()), Some(section));
            assert!(section.as_str().len() <= 32, "colonna varchar(32)");
        }
        let printed = format!(
            "{:?} {:?} {:?}",
            TurnstileSecrets { secret_key: Some("synthetic-a".into()) },
            SsoSecrets { client_secret: Some("synthetic-b".into()) },
            BackupS3Secrets { secret_access_key: Some("synthetic-c".into()) },
        );
        assert!(!printed.contains("synthetic-"), "{printed}");
    }
}
