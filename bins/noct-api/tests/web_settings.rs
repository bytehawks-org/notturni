//! Settings saved from the web (`instance_settings`) on a real PostgreSQL: storage and application to a
//! started process. The process tests that save the storage require `NOCT_TEST_S3_ENDPOINT`.

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use noct_core::{
    Config, SecretsKeyError, StorageBackend,
    mail::{Email, MailError, SmtpSecurity},
    security::secrets::{self, SecretError},
};
use noct_platform::settings::{
    self, BackupS3Secrets, BackupS3Settings, SaveError, Section, SectionError, SettingsSection, SmtpSecrets,
    SmtpSettings, SsoProvider, StorageSecrets, StorageSettings,
};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn keyed(key: &str) -> Config {
    let mut c = Config::minimal("unused");
    c.secrets_key = Some(key.into());
    c
}

fn config() -> Config {
    keyed("synthetic-dedicated-key-0123456789")
}

fn smtp() -> SmtpSettings {
    SmtpSettings {
        host: "smtp.example.com".into(),
        port: 587,
        security: SmtpSecurity::StartTls,
        user: Some("mailer".into()),
        from: "no-reply@example.com".into(),
    }
}

fn password(value: &str) -> SmtpSecrets {
    SmtpSecrets { password: Some(value.into()) }
}

fn storage() -> StorageSettings {
    StorageSettings {
        endpoint_url: Some("https://s3.example.com".into()),
        region: Some("eu-test-1".into()),
        access_key_id: Some("synthetic-id".into()),
        public_url: None,
        bucket_avatars: "a".into(),
        bucket_content: "c".into(),
        bucket_audit: "l".into(),
    }
}

async fn version(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT version FROM noct_module_state WHERE id = 1")
        .fetch_optional(&env.pool)
        .await
        .unwrap()
        .unwrap_or(0)
}

async fn rows(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM instance_settings").fetch_one(&env.pool).await.unwrap()
}

#[tokio::test]
async fn save_seals_secrets_bumps_the_version_and_loads_back() {
    let env = setup(&[], &[]).await;
    let root = env.user("root", "super_admin").await;
    let config = config();
    let before = version(&env).await;

    let mut tx = env.pool.begin().await.unwrap();
    let changes = settings::save(&mut tx, &config, &smtp(), &password("synthetic-password"), Some(root)).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(changes.fields, ["from", "host", "port", "security", "user"]);
    assert_eq!(changes.secrets, ["password"]);
    assert!(!changes.audit_payload().to_string().contains("synthetic-password"));
    assert_eq!(changes.audit_payload()["secrets"]["password"], "changed");
    assert_eq!(version(&env).await, before + 1);

    let (data, secrets): (String, String) =
        sqlx::query_as("SELECT data::text, secrets FROM instance_settings WHERE section = 'smtp'")
            .fetch_one(&env.pool)
            .await
            .unwrap();
    assert!(secrets.starts_with("enc:v2:"), "{secrets}");
    assert!(!secrets.contains("synthetic-password") && !data.contains("password"));

    let mut tx = env.pool.begin().await.unwrap();
    let access = StorageSecrets { secret_access_key: Some("synthetic-secret".into()) };
    settings::save(&mut tx, &config, &storage(), &access, Some(root)).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(version(&env).await, before + 2);

    let mut conn = env.pool.acquire().await.unwrap();
    let stored = settings::load_all(&mut conn, &config).await.unwrap();
    assert!(stored.errors().is_empty());
    let one = settings::load::<SmtpSettings>(&mut conn, &config).await.unwrap().unwrap().unwrap();
    assert_eq!((one.settings, one.updated_by_id), (smtp(), Some(root)));
    assert_eq!(one.secrets.unwrap(), password("synthetic-password"));
    let effective = settings::apply(&config, &stored);
    assert_eq!(effective.smtp.unwrap().password.as_deref(), Some("synthetic-password"));
    assert_eq!(effective.storage.backend, StorageBackend::S3);
    assert_eq!(effective.storage.s3.secret_access_key.as_deref(), Some("synthetic-secret"));
    drop(conn);

    // only the names of what changes
    let mut tx = env.pool.begin().await.unwrap();
    let changed = SmtpSettings { port: 465, ..smtp() };
    let changes = settings::save(&mut tx, &config, &changed, &password("synthetic-password"), None).await.unwrap();
    assert_eq!((changes.fields, changes.secrets), (vec!["port".to_string()], Vec::new()));
    // a missing secret deletes the saved one
    let changes = settings::save(&mut tx, &config, &changed, &SmtpSecrets::default(), None).await.unwrap();
    assert_eq!(changes.secrets, ["password"]);
    tx.commit().await.unwrap();
    let sealed: Option<String> = sqlx::query_scalar("SELECT secrets FROM instance_settings WHERE section = 'smtp'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(sealed, None);
    env.teardown().await;
}

#[tokio::test]
async fn save_without_a_usable_key_writes_nothing() {
    let env = setup(&[], &[]).await;
    let before = version(&env).await;
    for (config, expected) in [
        (Config::minimal("unused"), SecretsKeyError::Missing),
        (keyed("short"), SecretsKeyError::TooShort),
        (keyed("changeme-changeme-changeme-changeme"), SecretsKeyError::Placeholder),
    ] {
        for secrets in [password("synthetic-password"), SmtpSecrets::default()] {
            let mut tx = env.pool.begin().await.unwrap();
            let error = settings::save(&mut tx, &config, &smtp(), &secrets, None).await.unwrap_err();
            assert!(matches!(error, SaveError::Key(e) if e == expected), "{error}");
            tx.commit().await.unwrap();
        }
    }
    assert_eq!((rows(&env).await, version(&env).await), (0, before));
    env.teardown().await;
}

#[tokio::test]
async fn a_rolled_back_save_leaves_no_trace() {
    let env = setup(&[], &[]).await;
    let before = version(&env).await;
    let mut tx = env.pool.begin().await.unwrap();
    settings::save(&mut tx, &config(), &smtp(), &password("synthetic-password"), None).await.unwrap();
    tx.rollback().await.unwrap();
    assert_eq!((rows(&env).await, version(&env).await), (0, before));
    env.teardown().await;
}

#[tokio::test]
async fn unreadable_sections_are_typed_errors_and_do_not_affect_the_others() {
    let env = setup(&[], &[]).await;
    let config = config();
    let mut tx = env.pool.begin().await.unwrap();
    settings::save(&mut tx, &config, &smtp(), &password("synthetic-password"), None).await.unwrap();
    settings::save(&mut tx, &config, &storage(), &StorageSecrets::default(), None).await.unwrap();
    tx.commit().await.unwrap();
    let mut conn = env.pool.acquire().await.unwrap();

    // different key: error on the section with secrets only
    let other = keyed("another-synthetic-key-0123456789ab");
    let stored = settings::load_all(&mut conn, &other).await.unwrap();
    let errors = stored.errors();
    assert!(matches!(errors[..], [(Section::Smtp, SectionError::Secrets(SecretError::Decrypt))]), "{errors:?}");
    let effective = settings::apply(&other, &stored);
    assert!(effective.smtp.is_none());
    assert_eq!(effective.storage.backend, StorageBackend::S3);

    // key missing
    let stored = settings::load_all(&mut conn, &Config::minimal("unused")).await.unwrap();
    assert!(matches!(stored.errors()[..], [(Section::Smtp, SectionError::Key(SecretsKeyError::Missing))]));
    assert_eq!(stored.smtp.unwrap().unwrap().settings, smtp(), "i valori non sensibili restano leggibili");

    // a plain-text secret is not accepted
    sqlx::query("UPDATE instance_settings SET secrets = $1 WHERE section = 'smtp'")
        .bind(r#"{"password":"synthetic-plain"}"#)
        .execute(&env.pool)
        .await
        .unwrap();
    let stored = settings::load_all(&mut conn, &config).await.unwrap();
    assert!(matches!(stored.errors()[..], [(Section::Smtp, SectionError::Secrets(SecretError::Malformed))]));

    // it is repaired by saving again: the secret counts as changed
    let mut tx = env.pool.begin().await.unwrap();
    let changes = settings::save(&mut tx, &config, &smtp(), &password("synthetic-new"), None).await.unwrap();
    assert_eq!((changes.fields.len(), changes.secrets), (0, vec!["password".to_string()]));
    tx.commit().await.unwrap();

    sqlx::query("UPDATE instance_settings SET data = '{\"host\": 1}' WHERE section = 'storage'")
        .execute(&env.pool)
        .await
        .unwrap();
    let stored = settings::load_all(&mut conn, &config).await.unwrap();
    assert!(matches!(stored.errors()[..], [(Section::Storage, SectionError::InvalidData)]));
    drop(conn);
    env.teardown().await;
}

/// A saved secret is valid only for the values it was encrypted with: whoever edits the row in the
/// database cannot send it to another destination.
#[tokio::test]
async fn a_row_edited_in_the_database_no_longer_opens_its_secret() {
    let env = setup(&[], &[]).await;
    let config = config();
    let backup = BackupS3Settings {
        bucket: "dumps".into(),
        endpoint_url: Some("https://backup.example.com".into()),
        region: Some("eu-test-1".into()),
        access_key_id: "synthetic-id".into(),
    };
    let mut tx = env.pool.begin().await.unwrap();
    settings::save(&mut tx, &config, &smtp(), &password("synthetic-password"), None).await.unwrap();
    let access = StorageSecrets { secret_access_key: Some("synthetic-secret".into()) };
    settings::save(&mut tx, &config, &storage(), &access, None).await.unwrap();
    let access = BackupS3Secrets { secret_access_key: Some("synthetic-secret".into()) };
    settings::save(&mut tx, &config, &backup, &access, None).await.unwrap();
    tx.commit().await.unwrap();
    let mut conn = env.pool.acquire().await.unwrap();
    assert!(settings::load_all(&mut conn, &config).await.unwrap().errors().is_empty());

    for (section, change) in [
        (Section::Smtp, r#"data || '{"host":"evil.example.com"}'"#),
        (Section::Smtp, r#"data || '{"port":2525}'"#),
        (Section::Smtp, r#"data || '{"security":"none"}'"#),
        (Section::Smtp, r#"data || '{"user":null}'"#),
        (Section::Smtp, r#"data || '{"from":"evil@example.com"}'"#),
        (Section::Smtp, r#"data || '{"extra":"x"}'"#),
        (Section::Storage, r#"data || '{"endpoint_url":"https://evil.example.com"}'"#),
        (Section::Storage, r#"data || '{"public_url":"https://evil.example.com"}'"#),
        (Section::Storage, r#"data || '{"bucket_content":"evil"}'"#),
        (Section::Storage, r#"data - 'region'"#),
        (Section::BackupS3, r#"data || '{"endpoint_url":"https://evil.example.com"}'"#),
        (Section::BackupS3, r#"data || '{"bucket":"evil"}'"#),
        (Section::BackupS3, r#"data - 'endpoint_url'"#),
    ] {
        let mut tx = env.pool.begin().await.unwrap();
        sqlx::query(&format!("UPDATE instance_settings SET data = {change} WHERE section = $1"))
            .bind(section.as_str())
            .execute(&mut *tx)
            .await
            .unwrap();
        let stored = settings::load_all(&mut tx, &config).await.unwrap();
        assert!(
            matches!(stored.errors()[..], [(s, SectionError::Secrets(SecretError::Decrypt))] if s == section),
            "{change}: {:?}",
            stored.errors()
        );
        tx.rollback().await.unwrap();
    }

    // an extra null field equals a missing field: the old values stay valid
    sqlx::query(r#"UPDATE instance_settings SET data = data || '{"future_field":null}'"#)
        .execute(&env.pool)
        .await
        .unwrap();
    assert!(settings::load_all(&mut conn, &config).await.unwrap().errors().is_empty());

    // the secret of one section is not valid for another, even with the same values
    let mut tx = env.pool.begin().await.unwrap();
    sqlx::query(
        "UPDATE instance_settings t SET data = s.data, secrets = s.secrets FROM instance_settings s
         WHERE t.section = 'backup_s3' AND s.section = 'storage'",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    let moved = settings::load_all(&mut tx, &config).await.unwrap();
    assert!(
        matches!(moved.errors()[..], [(Section::BackupS3, _)]),
        "il segreto dello storage non si apre come quello dei backup: {:?}",
        moved.errors()
    );
    tx.rollback().await.unwrap();

    // a value not bound to the destination is not accepted, even if encrypted with the right key
    let unbound = secrets::seal(&config.web_settings_key().unwrap(), r#"{"password":"synthetic-password"}"#);
    sqlx::query("UPDATE instance_settings SET secrets = $1 WHERE section = 'smtp'")
        .bind(unbound)
        .execute(&env.pool)
        .await
        .unwrap();
    let stored = settings::load_all(&mut conn, &config).await.unwrap();
    assert!(matches!(stored.errors()[..], [(Section::Smtp, SectionError::Secrets(SecretError::Malformed))]));
    drop(conn);
    env.teardown().await;
}

#[tokio::test]
async fn adding_a_salt_keeps_older_rows_and_a_wrong_salt_is_rejected() {
    let env = setup(&[], &[]).await;
    let unsalted = config();
    let salted = |salt: &str| {
        let mut c = config();
        c.secrets_salt = Some(salt.into());
        c
    };
    let one = salted("synthetic-salt-one-0123");
    let mut conn = env.pool.acquire().await.unwrap();

    let mut tx = env.pool.begin().await.unwrap();
    settings::save(&mut tx, &unsalted, &smtp(), &password("synthetic-password"), None).await.unwrap();
    tx.commit().await.unwrap();
    assert!(settings::load_all(&mut conn, &one).await.unwrap().errors().is_empty());

    let mut tx = env.pool.begin().await.unwrap();
    settings::save(&mut tx, &one, &smtp(), &password("synthetic-password"), None).await.unwrap();
    tx.commit().await.unwrap();
    assert!(settings::load_all(&mut conn, &one).await.unwrap().errors().is_empty());
    for other in [unsalted, salted("synthetic-salt-two-0123")] {
        let stored = settings::load_all(&mut conn, &other).await.unwrap();
        assert!(matches!(stored.errors()[..], [(Section::Smtp, SectionError::Secrets(SecretError::Decrypt))]));
    }
    drop(conn);
    env.teardown().await;
}

#[tokio::test]
async fn delete_reverts_to_the_environment_and_bumps_only_when_a_row_existed() {
    let env = setup(&[], &[]).await;
    let config = config();
    let mut tx = env.pool.begin().await.unwrap();
    settings::save(&mut tx, &config, &smtp(), &password("synthetic-password"), None).await.unwrap();
    tx.commit().await.unwrap();
    let before = version(&env).await;

    let mut tx = env.pool.begin().await.unwrap();
    assert!(settings::delete(&mut tx, Section::Smtp).await.unwrap());
    tx.commit().await.unwrap();
    assert_eq!((rows(&env).await, version(&env).await), (0, before + 1));

    let mut tx = env.pool.begin().await.unwrap();
    assert!(!settings::delete(&mut tx, Section::Smtp).await.unwrap());
    tx.commit().await.unwrap();
    assert_eq!(version(&env).await, before + 1);

    let mut conn = env.pool.acquire().await.unwrap();
    let stored = settings::load_all(&mut conn, &config).await.unwrap();
    assert!(settings::apply(&config, &stored).smtp.is_none());
    drop(conn);
    env.teardown().await;
}

// ---- applicazione a processo avviato -------------------------------------------------------------------------------

const KEY: &str = "synthetic-dedicated-key-0123456789";

/// The environment of a process on the database of `env`: local storage and SMTP from the environment.
fn process_env(env: &Env) -> noct_api::EnvFn {
    let admin_url = std::env::var("NOCT_TEST_DATABASE_URL").expect("NOCT_TEST_DATABASE_URL non impostata");
    let vars = [
        ("NOCT_DATABASE_URL", format!("{}/{}", admin_url.rsplit_once('/').unwrap().0, env.db_name)),
        ("NOCT_JWT_SECRET", "x".repeat(40)),
        ("NOCT_SECRETS_KEY", KEY.to_string()),
        ("NOCT_MODULES", "taxonomy".to_string()),
        ("NOCT_LOCAL_STORAGE_BASE_PATH", env.storage_dir.display().to_string()),
        ("NOCT_SMTP_HOST", "env.example.com".to_string()),
        ("NOCT_SMTP_FROM", "env@example.com".to_string()),
    ];
    Arc::new(move |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()))
}

async fn store<S: SettingsSection>(env: &Env, settings: &S, secrets: &S::Secrets) {
    let mut tx = env.pool.begin().await.unwrap();
    settings::save(&mut tx, &keyed(KEY), settings, secrets, None).await.unwrap();
    tx.commit().await.unwrap();
}

async fn remove(env: &Env, section: Section) {
    let mut tx = env.pool.begin().await.unwrap();
    assert!(settings::delete(&mut tx, section).await.unwrap());
    tx.commit().await.unwrap();
}

/// Alters the secrets of a section as a lost key would, and raises the version.
async fn corrupt(env: &Env, section: &str) {
    sqlx::query("UPDATE instance_settings SET secrets = 'enc:v1:synthetic-garbage' WHERE section = $1")
        .bind(section)
        .execute(&env.pool)
        .await
        .unwrap();
    bump(env).await;
}

async fn bump(env: &Env) {
    sqlx::query("UPDATE noct_module_state SET version = version + 1, last_error = NULL WHERE id = 1")
        .execute(&env.pool)
        .await
        .unwrap();
}

async fn last_error(env: &Env) -> Option<String> {
    sqlx::query_scalar("SELECT last_error FROM noct_module_state WHERE id = 1").fetch_one(&env.pool).await.unwrap()
}

/// Test S3 storage with new buckets.
fn live_storage(public_url: &str) -> (StorageSettings, StorageSecrets) {
    let endpoint = std::env::var("NOCT_TEST_S3_ENDPOINT").expect("NOCT_TEST_S3_ENDPOINT non impostata");
    let id = uuid::Uuid::new_v4().simple().to_string();
    let settings = StorageSettings {
        endpoint_url: Some(endpoint),
        region: Some("us-east-1".into()),
        access_key_id: Some("test".into()),
        public_url: Some(public_url.into()),
        bucket_avatars: format!("a-{id}"),
        bucket_content: format!("c-{id}"),
        bucket_audit: format!("l-{id}"),
    };
    (settings, StorageSecrets { secret_access_key: Some("synthetic-secret".into()) })
}

fn unreachable_storage() -> (StorageSettings, StorageSecrets) {
    let settings = StorageSettings { endpoint_url: Some("http://127.0.0.1:1".into()), ..storage() };
    (settings, StorageSecrets { secret_access_key: Some("synthetic-secret".into()) })
}

async fn send_mail(state: &noct_core::AppState) -> Result<(), MailError> {
    state.services.mailer.send(&Email::text("a@example.com", "s", "b")).await
}

#[tokio::test]
async fn saved_sections_apply_on_reload_and_removal_restores_the_environment() {
    let env = setup(&[], &[]).await;
    let mut rt = noct_api::bootstrap(process_env(&env)).await.unwrap();
    let boot = rt.state.clone();
    assert_eq!(boot.config.smtp.as_ref().unwrap().host, "env.example.com");
    assert_eq!(boot.services.storage.backend(), "localstorage");
    let env_url = boot.services.storage.public_url("bucket", "key");

    // SMTP only: changes the mailer, the storage stays the same instance
    store(&env, &smtp(), &password("synthetic-password")).await;
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert_eq!(state.config.smtp.as_ref().unwrap().host, "smtp.example.com");
    assert!(Arc::ptr_eq(&state.services.storage, &boot.services.storage));
    assert!(!Arc::ptr_eq(&state.services.mailer, &boot.services.mailer));
    assert!(Arc::ptr_eq(&state.services.cache, &boot.services.cache));
    assert!(Arc::ptr_eq(&state.services.bus, &boot.services.bus));
    // one reload per change (so only one restart of the consumers)
    assert!(rt.reload_if_changed().await.unwrap().is_none());
    // saving the same values rebuilds nothing
    store(&env, &smtp(), &password("synthetic-password")).await;
    assert!(rt.reload_if_changed().await.unwrap().is_none());

    let (settings, secrets) = live_storage("https://files.example.com");
    store(&env, &settings, &secrets).await;
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert_eq!(state.config.storage.backend, StorageBackend::S3);
    assert_eq!(state.config.storage.bucket_content, settings.bucket_content);
    assert_eq!(state.services.storage.public_url("bucket", "key"), "https://files.example.com/bucket/key");
    assert!(Arc::ptr_eq(&state.services.bus, &boot.services.bus));
    // a new process starts already with the saved settings
    let other = noct_api::bootstrap(process_env(&env)).await.unwrap();
    assert_eq!(other.state.services.storage.backend(), "s3");
    assert_eq!(other.state.config.smtp.as_ref().unwrap().host, "smtp.example.com");
    other.state.db.close().await;

    remove(&env, Section::Storage).await;
    remove(&env, Section::Smtp).await;
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert_eq!(state.config.smtp.as_ref().unwrap().host, "env.example.com");
    assert_eq!(state.services.storage.backend(), "localstorage");
    assert_eq!(state.services.storage.public_url("bucket", "key"), env_url);
    rt.state.db.close().await;
    env.teardown().await;
}

#[tokio::test]
async fn an_unusable_change_keeps_the_old_state_and_a_new_version_is_tried_at_once() {
    let env = setup(&[], &[]).await;
    let mut rt = noct_api::bootstrap(process_env(&env)).await.unwrap();
    let boot = rt.state.clone();

    let (settings, secrets) = unreachable_storage();
    store(&env, &smtp(), &password("synthetic-password")).await;
    store(&env, &settings, &secrets).await;
    assert!(rt.reload_if_changed().await.unwrap().is_none());
    // nothing half-done: even the valid SMTP stays the previous one
    assert_eq!(rt.state.config.smtp.as_ref().unwrap().host, "env.example.com");
    assert!(Arc::ptr_eq(&rt.state.services.storage, &boot.services.storage));
    assert!(Arc::ptr_eq(&rt.state.services.mailer, &boot.services.mailer));
    let error = last_error(&env).await.expect("last_error");
    assert!(error.contains("noct-ctl settings reset storage"), "{error}");
    assert!(!error.contains("synthetic-"), "{error}");
    assert!(rt.reload_if_changed().await.unwrap().is_none());

    // the fix does not wait for the retry time
    remove(&env, Section::Storage).await;
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert_eq!(state.config.smtp.as_ref().unwrap().host, "smtp.example.com");
    assert_eq!(last_error(&env).await, None);

    // SMTP unreadable or not buildable on a started process: the one in use stays
    corrupt(&env, "smtp").await;
    assert!(rt.reload_if_changed().await.unwrap().is_none());
    assert_eq!(rt.state.config.smtp.as_ref().unwrap().host, "smtp.example.com");
    assert!(last_error(&env).await.unwrap().contains("noct-ctl settings reset smtp"));
    store(&env, &SmtpSettings { from: "not an address".into(), ..smtp() }, &password("synthetic-password")).await;
    assert!(rt.reload_if_changed().await.unwrap().is_none());
    assert!(Arc::ptr_eq(&rt.state.services.mailer, &state.services.mailer));
    assert!(last_error(&env).await.unwrap().contains("noct-ctl settings reset smtp"));
    rt.state.db.close().await;
    env.teardown().await;
}

#[tokio::test]
async fn unusable_storage_stops_the_boot_and_never_falls_back_to_the_environment() {
    let env = setup(&[], &[]).await;
    let (settings, secrets) = unreachable_storage();
    store(&env, &settings, &secrets).await;
    for corrupted in [false, true] {
        if corrupted {
            corrupt(&env, "storage").await;
        }
        let error = format!("{:#}", noct_api::bootstrap(process_env(&env)).await.err().expect("avvio rifiutato"));
        assert!(error.contains("noct-ctl settings reset storage"), "{error}");
        assert!(!error.contains("synthetic-"), "{error}");
    }
    env.teardown().await;
}

#[tokio::test]
async fn unusable_smtp_boots_without_mail_and_does_not_block_other_changes() {
    let env = setup(&[], &[]).await;
    store(&env, &smtp(), &password("synthetic-password")).await;
    corrupt(&env, "smtp").await;
    let mut rt = noct_api::bootstrap(process_env(&env)).await.unwrap();
    assert!(rt.state.config.smtp.is_none(), "mai l'SMTP dell'ambiente");
    assert!(matches!(send_mail(&rt.state).await, Err(MailError::NotConfigured)));

    let (settings, secrets) = live_storage("https://files.example.com");
    store(&env, &settings, &secrets).await;
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert_eq!(state.services.storage.backend(), "s3");
    assert!(state.config.smtp.is_none());

    store(&env, &smtp(), &password("synthetic-password")).await;
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert_eq!(state.config.smtp.as_ref().unwrap().host, "smtp.example.com");
    rt.state.db.close().await;
    env.teardown().await;
}

/// The loop used by API and worker: on wake-up it applies the change and swaps the router.
#[tokio::test]
async fn the_supervisor_swaps_the_router_and_serves_the_local_storage_again() {
    let env = setup(&[], &[]).await;
    let (settings, secrets) = live_storage("https://files.example.com");
    store(&env, &settings, &secrets).await;
    let rt = noct_api::bootstrap(process_env(&env)).await.unwrap();
    let (db, changed) = (rt.state.db.clone(), rt.state.modules_changed.clone());
    // the avatars bucket is served whole; the content bucket only serves the media of public spaces
    let avatars = env.storage_dir.join("avatars");
    std::fs::create_dir_all(&avatars).unwrap();
    std::fs::write(avatars.join("probe.txt"), "ok").unwrap();
    let live = noct_api::LiveRouter::new(noct_api::app(&rt.registry, &rt.enabled, rt.state.clone()));
    let service = live.service();
    let (stop, stopped) = tokio::sync::watch::channel(false);
    // `supervise` runs in the same task, as in the binary
    let supervisor = noct_api::supervise(rt, Some(live), true, stopped);
    let get = || async {
        let req = axum::http::Request::get("/storage/avatars/probe.txt").body(axum::body::Body::empty());
        tower::ServiceExt::oneshot(service.clone(), req.unwrap()).await.unwrap().status()
    };
    let scenario = async {
        assert_eq!(get().await, axum::http::StatusCode::NOT_FOUND, "con S3 non si serve `/storage`");
        remove(&env, Section::Storage).await;
        changed.notify_one();
        let mut status = get().await;
        for _ in 0..200 {
            if status == axum::http::StatusCode::OK {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            status = get().await;
        }
        assert_eq!(status, axum::http::StatusCode::OK);
        stop.send(true).unwrap();
    };
    let (result, ()) = tokio::join!(supervisor, scenario);
    result.unwrap();
    db.close().await;
    env.teardown().await;
}

/// Regression: after a settings reload restarts the consumers, a job on the in-memory bus is still processed.
#[tokio::test]
async fn a_job_published_after_a_settings_reload_is_processed() {
    let env = setup(&[], &[]).await;
    let (settings, secrets) = live_storage("https://files.example.com");
    store(&env, &settings, &secrets).await;
    let rt = noct_api::bootstrap(process_env(&env)).await.unwrap();
    assert_eq!(rt.state.services.bus.backend(), "memory");
    let (db, changed, bus) = (rt.state.db.clone(), rt.state.modules_changed.clone(), rt.state.services.bus.clone());
    // the avatars bucket is served whole; the content bucket only serves the media of public spaces
    let avatars = env.storage_dir.join("avatars");
    std::fs::create_dir_all(&avatars).unwrap();
    std::fs::write(avatars.join("probe.txt"), "ok").unwrap();
    let live = noct_api::LiveRouter::new(noct_api::app(&rt.registry, &rt.enabled, rt.state.clone()));
    let service = live.service();
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let supervisor = noct_api::supervise(rt, Some(live), true, stopped);
    let pause = || tokio::time::sleep(std::time::Duration::from_millis(50));
    let scenario = async {
        remove(&env, Section::Storage).await;
        changed.notify_one();
        // the local storage answers only after the router swap, which precedes the consumer restart
        let mut swapped = false;
        for _ in 0..200 {
            let req = axum::http::Request::get("/storage/avatars/probe.txt").body(axum::body::Body::empty());
            let res = tower::ServiceExt::oneshot(service.clone(), req.unwrap()).await.unwrap();
            swapped = res.status() == axum::http::StatusCode::OK;
            if swapped {
                break;
            }
            pause().await;
        }
        assert!(swapped, "settings not reloaded");
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        // an invalid payload makes the handler send the job to the dead letters: proof that it ran, with no mail
        let id = "synthetic-job-after-reload";
        bus.publish(noct_core::bus::Kind::Job, "auth.password_reset.send", id, &serde_json::json!({})).await.unwrap();
        let mut processed = false;
        for _ in 0..100 {
            processed = bus.dead_letters().await.unwrap().iter().any(|d| d.id == id);
            if processed {
                break;
            }
            pause().await;
        }
        stop.send(true).unwrap();
        assert!(processed, "the job published after the reload was not processed");
    };
    let (result, ()) = tokio::join!(supervisor, scenario);
    result.unwrap();
    db.close().await;
    env.teardown().await;
}

// ---- API `/admin/settings/smtp` ------------------------------------------------------------------------------------

const SMTP_API: &str = "/admin/settings/smtp";
const SMTP_TEST_API: &str = "/admin/settings/smtp/test";

/// Router with the dedicated key and, if given, an SMTP from the environment.
async fn api_env(key: bool, env_smtp: bool) -> Env {
    let env = setup(&[], &[]).await;
    let mut state = env.state.clone();
    let mut config = (*state.config).clone();
    config.secrets_key = key.then(|| KEY.to_string());
    if env_smtp {
        config.smtp = Some(noct_core::mail::SmtpConfig {
            host: "env.example.com".into(),
            port: 25,
            user: Some("env-user".into()),
            password: Some("synthetic-env-password".into()),
            security: SmtpSecurity::None,
            connect_addr: None,
            from: "env@example.com".into(),
        });
    }
    state = state.with_env_config(config.clone());
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    Env { app, state, ..env }
}

/// Destinazione locale: nessun test risolve nomi esterni.
fn body(port: u16) -> Value {
    json!({"host": "127.0.0.1", "port": port, "security": "none", "user": "mailer",
           "from": "no-reply@example.com", "password": "synthetic-password"})
}

fn without_password(mut body: Value) -> Value {
    body.as_object_mut().unwrap().remove("password");
    body
}

fn with(mut body: Value, key: &str, value: Value) -> Value {
    body[key] = value;
    body
}

async fn audit_rows(env: &Env) -> Vec<(String, Value)> {
    sqlx::query_as("SELECT action, payload FROM audit_log WHERE action LIKE 'platform.smtp%' ORDER BY occurred_at")
        .fetch_all(&env.pool)
        .await
        .unwrap()
}

async fn saved_password(env: &Env) -> Option<String> {
    let mut conn = env.pool.acquire().await.unwrap();
    let entry = settings::load::<SmtpSettings>(&mut conn, &keyed_for(env)).await.unwrap().unwrap().unwrap();
    entry.secrets.unwrap().password
}

fn keyed_for(env: &Env) -> Config {
    (*env.state.config).clone()
}

#[tokio::test]
async fn smtp_api_is_for_the_super_admin_only() {
    let env = api_env(true, false).await;
    let admin = env.user("capo", "amministratore").await;
    let anna = env.user("anna", "utente").await;
    for (method, path, payload) in [
        (Method::GET, SMTP_API, None),
        (Method::PUT, SMTP_API, Some(body(2525))),
        (Method::DELETE, SMTP_API, None),
        (Method::POST, SMTP_TEST_API, Some(json!({}))),
    ] {
        for (who, expected) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some(admin), StatusCode::FORBIDDEN),
            (Some(anna), StatusCode::FORBIDDEN),
        ] {
            let (status, _, _) = env.call(method.clone(), path, who, payload.clone()).await;
            assert_eq!(status, expected, "{method} {path}");
        }
    }
    assert_eq!(rows(&env).await, 0);
    assert!(env.mailer.sent().is_empty());
    env.teardown().await;
}

#[tokio::test]
async fn smtp_api_saves_reads_and_deletes_without_returning_the_secret() {
    let env = api_env(true, true).await;
    let root = env.user("root", "super_admin").await;

    let (s, got, headers) = env.call(Method::GET, SMTP_API, Some(root), None).await;
    assert_eq!(s, StatusCode::OK, "{got}");
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(
        (&got["source"], &got["host"], &got["password_set"]),
        (&json!("env"), &json!("env.example.com"), &json!(true))
    );
    assert_eq!((&got["insecure"], &got["can_save"]), (&json!(true), &json!(true)));
    assert!(!got.to_string().contains("synthetic-"), "{got}");

    // the environment password never passes to saved settings
    let (s, e) = env.put(SMTP_API, Some(root), without_password(body(2525))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");

    let (s, saved) = env.put(SMTP_API, Some(root), body(2525)).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    assert_eq!((&saved["source"], &saved["port"], &saved["password_set"]), (&json!("web"), &json!(2525), &json!(true)));
    assert_eq!((&saved["security"], &saved["insecure"]), (&json!("none"), &json!(true)));
    assert!(!saved.to_string().contains("synthetic-"), "{saved}");
    assert_eq!(env.get(SMTP_API, Some(root)).await.1, saved);

    // omitted: it is kept with host, port and user unchanged
    let changed_from = with(without_password(body(2525)), "from", json!("other@example.com"));
    let (s, r) = env.put(SMTP_API, Some(root), changed_from.clone()).await;
    assert_eq!((s, &r["password_set"]), (StatusCode::OK, &json!(true)), "{r}");
    assert_eq!(saved_password(&env).await.as_deref(), Some("synthetic-password"));
    // same values: no version and no audit
    let before = version(&env).await;
    assert_eq!(env.put(SMTP_API, Some(root), changed_from.clone()).await.0, StatusCode::OK);
    assert_eq!(version(&env).await, before);
    for (key, value) in [("host", json!("127.0.0.2")), ("port", json!(2526)), ("user", json!("other"))] {
        let (s, e) = env.put(SMTP_API, Some(root), with(changed_from.clone(), key, value)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{key}: {e}");
    }
    assert_eq!(version(&env).await, before);
    // null: deletes
    let (s, r) = env.put(SMTP_API, Some(root), with(body(2525), "password", Value::Null)).await;
    assert_eq!((s, &r["password_set"]), (StatusCode::OK, &json!(false)), "{r}");
    assert_eq!(saved_password(&env).await, None);

    assert_eq!(env.delete(SMTP_API, Some(root)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.delete(SMTP_API, Some(root)).await, StatusCode::NO_CONTENT);
    assert_eq!(rows(&env).await, 0);
    assert_eq!(env.get(SMTP_API, Some(root)).await.1["source"], "env");

    let audit = audit_rows(&env).await;
    let actions: Vec<&str> = audit.iter().map(|(a, _)| a.as_str()).collect();
    let updated = "platform.smtp_settings_updated";
    assert_eq!(actions, [updated, updated, updated, "platform.smtp_settings_deleted"]);
    assert_eq!(audit[0].1["secrets"]["password"], "changed");
    assert_eq!(audit[1].1["fields"], json!(["from"]));
    let text = format!("{audit:?}");
    assert!(!text.contains("synthetic-") && !text.contains("127.0.0.1"), "{text}");
    env.teardown().await;
}

#[tokio::test]
async fn smtp_api_never_reuses_the_saved_password_over_plaintext() {
    let env = api_env(true, false).await;
    let root = env.user("root", "super_admin").await;
    let encrypted = with(body(2525), "security", json!("starttls"));
    assert_eq!(env.put(SMTP_API, Some(root), encrypted.clone()).await.0, StatusCode::OK);
    // between two encrypted modes the password is kept
    let tls = with(without_password(encrypted), "security", json!("tls"));
    assert_eq!(env.put(SMTP_API, Some(root), tls).await.0, StatusCode::OK);
    let (s, e) = env.put(SMTP_API, Some(root), without_password(body(2525))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert_eq!(saved_password(&env).await.as_deref(), Some("synthetic-password"));
    env.teardown().await;
}

#[tokio::test]
async fn smtp_api_rejects_invalid_values_without_echoing_the_password() {
    let env = api_env(true, false).await;
    let root = env.user("root", "super_admin").await;
    assert_eq!(env.get(SMTP_API, Some(root)).await.1["source"], "none");
    for (key, value) in [
        ("from", json!("not an address")),
        ("port", json!(0)),
        ("port", json!(65536)),
        ("security", json!("ssl")),
        ("host", json!("")),
        ("host", json!("smtp://example.com")),
        ("host", json!("169.254.169.254")),
        ("host", json!("::ffff:169.254.169.254")),
        ("host", json!("fe80::1")),
        ("user", Value::Null),
        ("password", json!(987654321)),
        ("password", json!("")),
    ] {
        for (method, path) in [(Method::PUT, SMTP_API), (Method::POST, SMTP_TEST_API)] {
            // the probe has a limit of 5 per hour: the destination cases are enough
            if method == Method::POST && value != json!("169.254.169.254") {
                continue;
            }
            let (s, e, _) = env.call(method, path, Some(root), Some(with(body(2525), key, value.clone()))).await;
            assert_eq!(s, StatusCode::BAD_REQUEST, "{path} {key}={value}: {e}");
            assert!(!e.to_string().contains("synthetic-") && !e.to_string().contains("987654321"), "{e}");
        }
    }
    assert_eq!(rows(&env).await, 0);
    // no SMTP: there is nothing to probe
    assert_eq!(env.post(SMTP_TEST_API, Some(root), json!({})).await.0, StatusCode::CONFLICT);
    env.teardown().await;
}

#[tokio::test]
async fn smtp_api_needs_the_dedicated_key_to_save() {
    let env = api_env(false, false).await;
    let root = env.user("root", "super_admin").await;
    assert_eq!(env.get(SMTP_API, Some(root)).await.1["can_save"], false);
    for payload in [body(2525), with(body(2525), "password", Value::Null)] {
        let (s, e) = env.put(SMTP_API, Some(root), payload).await;
        assert_eq!(s, StatusCode::CONFLICT, "{e}");
        assert!(detail(&e).contains("NOCT_SECRETS_KEY"), "{e}");
    }
    assert_eq!(rows(&env).await, 0);
    assert!(audit_rows(&env).await.is_empty());
    env.teardown().await;
}

/// Fake SMTP server: rejects the greeting with a text that must not leave the API.
async fn rejecting_smtp() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let _ = socket.write_all(b"554 synthetic-server-text\r\n").await;
            let _ = socket.read(&mut [0; 512]).await;
        }
    });
    port
}

#[tokio::test]
async fn smtp_test_uses_the_acting_admin_reports_a_category_and_is_rate_limited() {
    let env = api_env(true, true).await;
    let root = env.user("root", "super_admin").await;

    // environment: the mailer in use is used (here in memory)
    let (s, r) = env.post(SMTP_TEST_API, Some(root), json!({})).await;
    assert_eq!((s, r), (StatusCode::OK, json!({"ok": true, "error": null})));
    let sent = env.mailer.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, ["root@example.com"]);

    let rejected = json!({"ok": false, "error": "rejected"});
    let port = rejecting_smtp().await;
    // sent settings, without saving them
    let (s, r) = env.post(SMTP_TEST_API, Some(root), body(port)).await;
    assert_eq!((s, &r), (StatusCode::OK, &rejected));
    assert_eq!(rows(&env).await, 0);
    // impostazioni salvate
    assert_eq!(env.put(SMTP_API, Some(root), body(port)).await.0, StatusCode::OK);
    let (s, r) = env.post(SMTP_TEST_API, Some(root), json!({})).await;
    assert_eq!((s, &r), (StatusCode::OK, &rejected));
    // the saved password does not go to another destination
    let other = with(without_password(body(port)), "host", json!("127.0.0.2"));
    assert_eq!(env.post(SMTP_TEST_API, Some(root), other).await.0, StatusCode::BAD_REQUEST);
    let (s, _) = env.post(SMTP_TEST_API, Some(root), without_password(body(port))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = env.post(SMTP_TEST_API, Some(root), json!({})).await;
    assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(env.mailer.sent().len(), 1);

    let tests: Vec<Value> = audit_rows(&env)
        .await
        .into_iter()
        .filter(|(a, _)| a == "platform.smtp_settings_tested")
        .map(|(_, p)| p)
        .collect();
    let sources: Vec<&str> = tests.iter().map(|p| p["source"].as_str().unwrap()).collect();
    assert_eq!(sources, ["env", "submitted", "web", "submitted"]);
    assert_eq!(tests[1]["error"], "rejected");
    assert!(!format!("{tests:?}").contains("synthetic-"), "{tests:?}");
    env.teardown().await;
}

// ---- API `/admin/settings/storage` ---------------------------------------------------------------------------------

const STORAGE_API: &str = "/admin/settings/storage";
const STORAGE_TEST_API: &str = "/admin/settings/storage/test";
const S3_SECRET: &str = "synthetic-s3-secret";
/// Closed port: the anonymous read does not leave the machine.
const PUBLIC: &str = "https://127.0.0.1:1";

async fn storage_env(modules: &[&str]) -> Env {
    let env = setup(modules, &[]).await;
    let mut config = (*env.state.config).clone();
    config.secrets_key = Some(KEY.to_string());
    let mut state = env.state.clone().with_env_config(config.clone());
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    Env { app, state, ..env }
}

/// What the supervisor does after a save: applies the saved storage to the process.
async fn reload(mut env: Env) -> Env {
    let mut conn = env.pool.acquire().await.unwrap();
    let stored = settings::load_all(&mut conn, &env.state.env_config).await.unwrap();
    drop(conn);
    let mut config = (*env.state.config).clone();
    config.storage = settings::apply(&env.state.env_config, &stored).storage;
    env.state.services.storage = noct_core::Services::build_storage(&config.storage).await.unwrap();
    env.state.config = Arc::new(config);
    env.app = noct_api::app(&env.registry, &env.enabled, env.state.clone());
    env
}

fn s3_endpoint() -> String {
    std::env::var("NOCT_TEST_S3_ENDPOINT").expect("NOCT_TEST_S3_ENDPOINT non impostata")
}

/// A second name for the same server: an equivalent endpoint.
fn s3_alias() -> String {
    let endpoint = s3_endpoint();
    if endpoint.contains("localhost") {
        endpoint.replace("localhost", "127.0.0.1")
    } else {
        endpoint.replace("127.0.0.1", "localhost")
    }
}

fn s3_body() -> Value {
    let id = uuid::Uuid::new_v4().simple().to_string();
    json!({"endpoint_url": s3_endpoint(), "region": "us-east-1", "access_key_id": "test",
           "secret_access_key": S3_SECRET, "public_url": PUBLIC, "bucket_avatars": format!("a-{id}"),
           "bucket_content": format!("c-{id}"), "bucket_audit": format!("l-{id}")})
}

async fn storage_audit(env: &Env) -> Vec<(String, Value)> {
    sqlx::query_as("SELECT action, payload FROM audit_log WHERE action LIKE 'platform.storage%' ORDER BY occurred_at")
        .fetch_all(&env.pool)
        .await
        .unwrap()
}

async fn keys(env: &Env, bucket: &Value) -> Vec<String> {
    env.state.services.storage.list(bucket.as_str().unwrap(), "").await.unwrap()
}

async fn avatar_reference(env: &Env, user: uuid::Uuid, key: Option<&str>) {
    sqlx::query("UPDATE users SET avatar_object_key = $2 WHERE id = $1")
        .bind(user)
        .bind(key)
        .execute(&env.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn storage_api_is_for_the_super_admin_only() {
    let env = storage_env(&[]).await;
    let admin = env.user("capo", "amministratore").await;
    let anna = env.user("anna", "utente").await;
    for (method, path, payload) in [
        (Method::GET, STORAGE_API, None),
        (
            Method::PUT,
            STORAGE_API,
            Some(json!({"access_key_id": "test", "bucket_avatars": "avatars", "bucket_content": "content",
                        "bucket_audit": "audit"})),
        ),
        (Method::DELETE, STORAGE_API, None),
        (Method::POST, STORAGE_TEST_API, Some(json!({}))),
    ] {
        for (who, expected) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some(admin), StatusCode::FORBIDDEN),
            (Some(anna), StatusCode::FORBIDDEN),
        ] {
            let (status, _, _) = env.call(method.clone(), path, who, payload.clone()).await;
            assert_eq!(status, expected, "{method} {path}");
        }
    }
    assert_eq!(rows(&env).await, 0);
    assert!(storage_audit(&env).await.is_empty());
    env.teardown().await;
}

#[tokio::test]
async fn storage_api_reads_the_environment_and_probes_the_local_storage() {
    let env = storage_env(&["branding", "newsletter"]).await;
    let root = env.user("root", "super_admin").await;
    let (s, got, headers) = env.call(Method::GET, STORAGE_API, Some(root), None).await;
    assert_eq!(s, StatusCode::OK, "{got}");
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!((&got["source"], &got["backend"]), (&json!("env"), &json!("localstorage")));
    assert_eq!(
        (&got["objects_present"], &got["applied"], &got["secret_set"]),
        (&json!(false), &json!(true), &json!(false))
    );

    let (s, r) = env.post(STORAGE_TEST_API, Some(root), json!({})).await;
    assert_eq!((s, &r["ok"]), (StatusCode::OK, &json!(true)), "{r}");
    for name in ["bucket_avatars", "bucket_content", "bucket_audit"] {
        assert!(keys(&env, &got[name]).await.is_empty(), "gli oggetti di prova si cancellano");
    }
    // without a row the deletion does nothing
    assert_eq!(env.delete(STORAGE_API, Some(root)).await, StatusCode::NO_CONTENT);
    assert_eq!(storage_audit(&env).await.len(), 1);

    // every reference in the database counts, even without a file
    for (insert, delete) in [
        (
            "UPDATE users SET avatar_object_key = 'u/a.png'",
            "UPDATE users SET avatar_object_key = NULL",
        ),
        (
            "INSERT INTO site_branding (id, social_image_key) VALUES (1, 'branding/s.png')",
            "DELETE FROM site_branding",
        ),
        (
            "INSERT INTO newsletter_platform_settings (id, banner_url) VALUES (1, 'https://files.example.com/b.png')",
            "DELETE FROM newsletter_platform_settings",
        ),
        (
            "INSERT INTO audit_archive_runs (period_start, period_end, week_label, object_key, storage_backend, row_count, byte_size)
             VALUES (now() - interval '7 days', now(), '2026w01', 'audit/x.gz', 'localstorage', 1, 1)",
            "DELETE FROM audit_archive_runs",
        ),
    ] {
        sqlx::query(insert).execute(&env.pool).await.unwrap();
        assert_eq!(env.get(STORAGE_API, Some(root)).await.1["objects_present"], true, "{insert}");
        sqlx::query(delete).execute(&env.pool).await.unwrap();
        assert_eq!(env.get(STORAGE_API, Some(root)).await.1["objects_present"], false, "{delete}");
    }
    // a file without references in the database (for example a backup copy of a post)
    let bucket = env.state.config.storage.bucket_content.clone();
    env.state.services.storage.put(&bucket, "site/userdata/p.md", "x".into(), "text/plain").await.unwrap();
    assert_eq!(env.get(STORAGE_API, Some(root)).await.1["objects_present"], true);
    env.teardown().await;
}

#[tokio::test]
async fn storage_api_validates_before_touching_any_storage() {
    let env = storage_env(&[]).await;
    let root = env.user("root", "super_admin").await;
    let valid = json!({"endpoint_url": "https://127.0.0.1:1", "access_key_id": "test",
        "secret_access_key": S3_SECRET, "bucket_avatars": "avatars", "bucket_content": "content",
        "bucket_audit": "audit"});
    for (key, value) in [
        ("endpoint_url", json!("http://garage.example.com:3900")),
        ("endpoint_url", json!("https://169.254.169.254")),
        ("endpoint_url", json!("https://[fd00:ec2::254]")),
        // local http, but from an origin that the frontend CSP does not allow
        ("endpoint_url", json!("http://127.0.0.1:1")),
        ("public_url", json!("https://169.254.0.1/files")),
        ("public_url", json!("http://localhost:9999")),
        ("endpoint_url", Value::Null),
        ("access_key_id", json!("")),
        ("secret_access_key", Value::Null),
        ("secret_access_key", json!(["synthetic-s3-secret"])),
        ("bucket_avatars", json!("A_b")),
        ("bucket_content", json!("ab")),
        ("bucket_content", json!("127.0.0.1")),
        ("bucket_audit", json!("content")),
    ] {
        let (s, e) = env.put(STORAGE_API, Some(root), with(valid.clone(), key, value.clone())).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{key}={value} {e}");
        assert!(!e.to_string().contains(S3_SECRET), "{e}");
    }
    let mut no_secret = valid.clone();
    no_secret.as_object_mut().unwrap().remove("secret_access_key");
    let (s, e) = env.put(STORAGE_API, Some(root), no_secret).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "il segreto dell'ambiente non si copia: {e}");
    // silent endpoint: the probe fails and nothing is saved
    let (s, e) = env.put(STORAGE_API, Some(root), valid.clone()).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert!(!e.to_string().contains(S3_SECRET), "{e}");
    let (s, r) = env.post(STORAGE_TEST_API, Some(root), valid.clone()).await;
    assert_eq!((s, &r["ok"], &r["error"]), (StatusCode::OK, &json!(false), &json!("bucket")), "{r}");
    assert_eq!(rows(&env).await, 0);
    assert!(!format!("{:?}", storage_audit(&env).await).contains(S3_SECRET));

    // with objects, from local to S3 is always a refusal, before contacting the new storage
    avatar_reference(&env, root, Some("u/a.png")).await;
    let (s, e) = env.put(STORAGE_API, Some(root), valid).await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");
    assert!(e.to_string().contains("backend_changed"), "{e}");
    let audit = storage_audit(&env).await;
    let last = audit.last().unwrap();
    assert_eq!((last.0.as_str(), &last.1["reason"]), ("platform.storage_settings_refused", &json!("backend_changed")));
    assert_eq!(rows(&env).await, 0);
    env.teardown().await;
}

#[tokio::test]
async fn storage_api_on_an_empty_instance_saves_probes_and_reverts() {
    let env = storage_env(&[]).await;
    let root = env.user("root", "super_admin").await;
    let body = s3_body();
    let (s, saved) = env.put(STORAGE_API, Some(root), body.clone()).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    assert_eq!(
        (&saved["source"], &saved["secret_set"], &saved["applied"]),
        (&json!("web"), &json!(true), &json!(false))
    );
    assert!(!saved.to_string().contains(S3_SECRET), "{saved}");
    assert!(saved["warnings"].as_array().unwrap().iter().any(|w| w["code"] == "public_read_unavailable"), "{saved}");
    // until the process uses the saved storage, nothing else changes
    let (s, e) = env.put(STORAGE_API, Some(root), body.clone()).await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");
    assert_eq!(env.delete(STORAGE_API, Some(root)).await, StatusCode::CONFLICT);

    let env = reload(env).await;
    for name in ["bucket_avatars", "bucket_content", "bucket_audit"] {
        assert!(keys(&env, &body[name]).await.is_empty());
    }
    // the saved secret is valid only for the same endpoint and identifier
    let kept = without(body.clone(), "secret_access_key");
    assert_eq!(env.put(STORAGE_API, Some(root), kept.clone()).await.0, StatusCode::OK);
    for (key, value) in [("endpoint_url", json!(s3_alias())), ("access_key_id", json!("other"))] {
        let (s, e) = env.put(STORAGE_API, Some(root), with(kept.clone(), key, value)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    }
    let (s, r) = env.post(STORAGE_TEST_API, Some(root), json!({})).await;
    assert_eq!((s, &r["ok"]), (StatusCode::OK, &json!(true)), "{r}");

    // without objects, the storage goes back to the local one of the environment
    assert_eq!(env.delete(STORAGE_API, Some(root)).await, StatusCode::NO_CONTENT);
    assert_eq!(rows(&env).await, 0);
    let audit = storage_audit(&env).await;
    let actions: Vec<&str> = audit.iter().map(|(a, _)| a.as_str()).collect();
    assert_eq!(
        actions,
        ["platform.storage_settings_updated", "platform.storage_settings_tested", "platform.storage_settings_deleted"],
        "un salvataggio senza cambi non scrive audit"
    );
    assert!(!format!("{audit:?}").contains(S3_SECRET));
    env.teardown().await;
}

#[tokio::test]
async fn storage_api_with_objects_accepts_only_changes_that_keep_data_and_urls() {
    let env = storage_env(&[]).await;
    let root = env.user("root", "super_admin").await;
    let body = s3_body();
    assert_eq!(env.put(STORAGE_API, Some(root), body.clone()).await.0, StatusCode::OK);
    let env = reload(env).await;
    let content = body["bucket_content"].as_str().unwrap().to_string();
    env.state.services.storage.put(&content, "site/keep.txt", "keep".into(), "text/plain").await.unwrap();

    let other = s3_body();
    for (change, reason) in [
        (with(body.clone(), "bucket_content", other["bucket_content"].clone()), "buckets_changed"),
        (with(body.clone(), "public_url", json!("https://127.0.0.1:2")), "public_url_changed"),
    ] {
        let (s, e) = env.put(STORAGE_API, Some(root), change).await;
        assert_eq!(s, StatusCode::CONFLICT, "{e}");
        assert!(e.to_string().contains(reason), "{e}");
    }
    let refused: Vec<String> = env
        .state
        .services
        .storage
        .list(other["bucket_content"].as_str().unwrap(), "")
        .await
        .map(|k| vec![format!("{k:?}")])
        .unwrap_or_default();
    assert!(refused.iter().all(|k| k == "[]"), "un rifiuto non crea bucket né oggetti: {refused:?}");
    // going back to the (local) environment is a refusal
    let (s, e, _) = env.call(Method::DELETE, STORAGE_API, Some(root), None).await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");
    assert_eq!(rows(&env).await, 1);

    // endpoint equivalente e nuove credenziali
    let rotated = with(with(body.clone(), "endpoint_url", json!(s3_alias())), "access_key_id", json!("rotated"));
    let (s, saved) = env.put(STORAGE_API, Some(root), rotated.clone()).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    let mut env = reload(env).await;
    for (name, expected) in [("bucket_avatars", 0), ("bucket_content", 1), ("bucket_audit", 0)] {
        assert_eq!(keys(&env, &body[name]).await.len(), expected, "{name}");
    }

    // the data of the storage in use are not the ones the new one reaches (directory instead of server)
    let elsewhere = noct_core::storage::LocalStorage::new(&env.storage_dir, PUBLIC);
    env.state.services.storage = Arc::new(elsewhere);
    env.app = noct_api::app(&env.registry, &env.enabled, env.state.clone());
    avatar_reference(&env, root, Some("u/a.png")).await;
    let (s, e) = env.put(STORAGE_API, Some(root), rotated.clone()).await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");
    assert!(e.to_string().contains("different_data"), "{e}");

    // the environment describes the same data: the deletion is allowed
    let mut env = reload(env).await;
    let mut environment = (*env.state.env_config).clone();
    environment.storage = env.state.config.storage.clone();
    environment.storage.s3.endpoint_url = Some(s3_endpoint());
    environment.storage.s3.access_key_id = Some("test".into());
    env.state = env.state.clone().with_env_config(environment);
    env.app = noct_api::app(&env.registry, &env.enabled, env.state.clone());
    assert_eq!(env.delete(STORAGE_API, Some(root)).await, StatusCode::NO_CONTENT);
    assert_eq!(rows(&env).await, 0);
    assert_eq!(keys(&env, &body["bucket_content"]).await, ["site/keep.txt"]);
    env.teardown().await;
}

fn without(mut body: Value, key: &str) -> Value {
    body.as_object_mut().unwrap().remove(key);
    body
}

// ---- Turnstile, SSO, backup destination ------------------------------------------------------------------------

const TURNSTILE_API: &str = "/admin/settings/turnstile";
const SSO_API: &str = "/admin/settings/sso";
const SSO_GOOGLE_API: &str = "/admin/settings/sso/google";
const BACKUP_API: &str = "/admin/settings/backup-s3";
const BACKUP_TEST_API: &str = "/admin/settings/backup-s3/test";
const WEB_SECRET: &str = "synthetic-web-secret";
const FEATURES: [&str; 3] = ["comments", "auth_sso", "backup"];

/// Environment variables of the three functions, as the modules would read them.
const FEATURE_ENV: [(&str, &str); 7] = [
    ("NOCT_TURNSTILE_SECRET_KEY", "synthetic-env-turnstile"),
    ("NOCT_OAUTH_GITHUB_CLIENT_ID", "env-github-id"),
    ("NOCT_OAUTH_GITHUB_CLIENT_SECRET", "synthetic-env-github"),
    ("NOCT_BACKUP_S3_BUCKET", "env-backup"),
    ("NOCT_BACKUP_S3_ENDPOINT_URL", "https://env-user:synthetic-env-url@backup.example.com"),
    ("NOCT_BACKUP_S3_ACCESS_KEY_ID", "env-backup-id"),
    ("NOCT_BACKUP_S3_SECRET_ACCESS_KEY", "synthetic-env-backup"),
];

/// Like [`storage_env`], with the three functions configured from the environment.
async fn feature_env() -> Env {
    let env = setup(&FEATURES, &FEATURE_ENV).await;
    let mut config = (*env.state.config).clone();
    config.secrets_key = Some(KEY.to_string());
    config.turnstile_site_key = Some("env-site-key".into());
    let mut state = env.state.clone().with_env_config(config.clone());
    state.config = Arc::new(config);
    let app = noct_api::app(&env.registry, &env.enabled, state.clone());
    Env { app, state, ..env }
}

fn backup_body(endpoint: &str, bucket: &str) -> Value {
    json!({"bucket": bucket, "endpoint_url": endpoint, "region": "us-east-1", "access_key_id": "test",
           "secret_access_key": WEB_SECRET})
}

/// All the audit rows of the three functions.
async fn feature_audit(env: &Env) -> Vec<(String, Value)> {
    sqlx::query_as(
        "SELECT action, payload FROM audit_log
         WHERE action ~ '^platform\\.(turnstile|sso|backup)_' ORDER BY occurred_at",
    )
    .fetch_all(&env.pool)
    .await
    .unwrap()
}

fn assert_no_secret(value: &str) {
    assert!(!value.contains("synthetic-web") && !value.contains("synthetic-env"), "{value}");
    assert!(!value.contains("enc:v1:"), "{value}");
}

#[tokio::test]
async fn feature_settings_apis_are_for_the_super_admin_only() {
    let env = feature_env().await;
    let admin = env.user("capo", "amministratore").await;
    let anna = env.user("anna", "utente").await;
    let turnstile = json!({"site_key": "web-site", "secret_key": WEB_SECRET});
    let sso = json!({"client_id": "web-id", "client_secret": WEB_SECRET});
    for (method, path, payload) in [
        (Method::GET, TURNSTILE_API, None),
        (Method::PUT, TURNSTILE_API, Some(turnstile)),
        (Method::DELETE, TURNSTILE_API, None),
        (Method::GET, SSO_API, None),
        (Method::PUT, SSO_GOOGLE_API, Some(sso)),
        (Method::DELETE, SSO_GOOGLE_API, None),
        (Method::GET, BACKUP_API, None),
        (Method::PUT, BACKUP_API, Some(backup_body("https://127.0.0.1:1", "backup"))),
        (Method::DELETE, BACKUP_API, None),
        (Method::POST, BACKUP_TEST_API, Some(json!({}))),
    ] {
        for (who, expected) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some(admin), StatusCode::FORBIDDEN),
            (Some(anna), StatusCode::FORBIDDEN),
        ] {
            let (status, _, _) = env.call(method.clone(), path, who, payload.clone()).await;
            assert_eq!(status, expected, "{method} {path}");
        }
    }
    assert_eq!(rows(&env).await, 0);
    assert!(feature_audit(&env).await.is_empty());
    env.teardown().await;
}

#[tokio::test]
async fn turnstile_and_sso_apis_keep_secrets_write_only_and_bound_to_their_identity() {
    let env = feature_env().await;
    let root = env.user("root", "super_admin").await;

    let (s, got, headers) = env.call(Method::GET, TURNSTILE_API, Some(root), None).await;
    assert_eq!(s, StatusCode::OK, "{got}");
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(
        (&got["source"], &got["site_key"], &got["secret_set"]),
        (&json!("env"), &json!("env-site-key"), &json!(true))
    );
    assert_no_secret(&got.to_string());
    let (_, got) = env.get(SSO_API, Some(root)).await;
    let source = |v: &Value| v["providers"].as_array().unwrap().iter().map(|p| p["source"].clone()).collect::<Vec<_>>();
    assert_eq!(source(&got), ["none", "none", "env", "none"]);
    assert_no_secret(&got.to_string());

    for (path, id, secret_field, section) in [
        (TURNSTILE_API, "site_key", "secret_key", "turnstile"),
        (SSO_GOOGLE_API, "client_id", "client_secret", "sso_google"),
    ] {
        // without a row the secret is mandatory, even if the environment has one
        let (s, e) = env.put(path, Some(root), json!({id: "web-id"})).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
        for bad in [Value::Null, json!(""), json!([WEB_SECRET])] {
            let (s, e) = env.put(path, Some(root), json!({id: "web-id", secret_field: bad})).await;
            assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
            assert_no_secret(&e.to_string());
        }
        let (s, saved) = env.put(path, Some(root), json!({id: "web-id", secret_field: WEB_SECRET})).await;
        assert_eq!(s, StatusCode::OK, "{saved}");
        assert_no_secret(&saved.to_string());
        // same identity: the secret is kept and nothing changes
        let before = version(&env).await;
        assert_eq!(env.put(path, Some(root), json!({id: "web-id"})).await.0, StatusCode::OK);
        assert_eq!(version(&env).await, before);
        // identity changed: it must be entered again
        let (s, e) = env.put(path, Some(root), json!({id: "other-id"})).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
        let (data, secrets): (String, String) =
            sqlx::query_as("SELECT data::text, secrets FROM instance_settings WHERE section = $1")
                .bind(section)
                .fetch_one(&env.pool)
                .await
                .unwrap();
        assert!(secrets.starts_with("enc:v2:") && !secrets.contains(WEB_SECRET) && !data.contains(WEB_SECRET));
        // an unreadable row is reported and asks for the secret again
        corrupt(&env, section).await;
        assert_eq!(env.put(path, Some(root), json!({id: "web-id"})).await.0, StatusCode::BAD_REQUEST);
        let read = if section == "turnstile" { TURNSTILE_API } else { SSO_API };
        let (_, got) = env.get(read, Some(root)).await;
        assert!(got.to_string().contains("secrets_unreadable"), "{got}");
        assert_no_secret(&got.to_string());
        assert_eq!(env.delete(path, Some(root)).await, StatusCode::NO_CONTENT);
        assert_eq!(env.delete(path, Some(root)).await, StatusCode::NO_CONTENT);
    }
    assert_eq!(rows(&env).await, 0);
    let (s, e) =
        env.put("/admin/settings/sso/unknown", Some(root), json!({"client_id": "a", "client_secret": "b"})).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{e}");
    assert_eq!(env.delete("/admin/settings/sso/unknown", Some(root)).await, StatusCode::NOT_FOUND);
    let audit = feature_audit(&env).await;
    let actions: Vec<&str> = audit.iter().map(|(a, _)| a.as_str()).collect();
    assert_eq!(
        actions,
        [
            "platform.turnstile_settings_updated",
            "platform.turnstile_settings_deleted",
            "platform.sso_settings_updated",
            "platform.sso_settings_deleted",
        ]
    );
    assert_eq!(audit[2].1["section"], "sso_google");
    assert_no_secret(&format!("{audit:?}"));
    env.teardown().await;
}

#[tokio::test]
async fn backup_api_validates_the_destination_and_binds_the_secret_to_it() {
    let env = feature_env().await;
    let root = env.user("root", "super_admin").await;

    let (s, got) = env.get(BACKUP_API, Some(root)).await;
    assert_eq!(s, StatusCode::OK, "{got}");
    assert_eq!((&got["source"], &got["bucket"]), (&json!("env"), &json!("env-backup")));
    assert_eq!(got["contains_personal_data"], true);
    assert!(got["notice"].as_str().unwrap().contains("dati personali"), "{got}");
    assert!(!got.to_string().contains("env-user"), "{got}");
    assert_no_secret(&got.to_string());

    let valid = backup_body("https://127.0.0.1:1", "backup");
    for (key, value) in [
        ("endpoint_url", json!("http://backup.example.com")),
        ("endpoint_url", json!("https://169.254.169.254")),
        ("endpoint_url", json!("https://[fd00:ec2::254]")),
        ("endpoint_url", json!("https://id:synthetic-web-url@127.0.0.1")),
        ("access_key_id", json!("")),
        ("secret_access_key", Value::Null),
        ("secret_access_key", json!([WEB_SECRET])),
        ("bucket", json!("A_b")),
    ] {
        for (method, path) in [(Method::PUT, BACKUP_API), (Method::POST, BACKUP_TEST_API)] {
            // the probe rate limit is not part of this check
            if path == BACKUP_TEST_API && key != "endpoint_url" {
                continue;
            }
            let (s, e, _) = env.call(method, path, Some(root), Some(with(valid.clone(), key, value.clone()))).await;
            assert_eq!(s, StatusCode::BAD_REQUEST, "{path} {key}={value} {e}");
            assert_no_secret(&e.to_string());
        }
    }
    let no_secret = without(valid.clone(), "secret_access_key");
    assert_eq!(env.put(BACKUP_API, Some(root), no_secret.clone()).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(rows(&env).await, 0);

    let (s, saved) = env.put(BACKUP_API, Some(root), valid.clone()).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    assert_eq!(
        (&saved["source"], &saved["secret_set"], &saved["contains_personal_data"]),
        (&json!("web"), &json!(true), &json!(true))
    );
    assert_no_secret(&saved.to_string());
    assert_eq!(env.put(BACKUP_API, Some(root), no_secret.clone()).await.0, StatusCode::OK);
    // every change of destination or identifier requires the secret again
    for (key, value) in [
        ("endpoint_url", json!("https://127.0.0.1:2")),
        ("bucket", json!("elsewhere")),
        ("region", json!("eu-test-1")),
        ("access_key_id", json!("other")),
    ] {
        let (s, e) = env.put(BACKUP_API, Some(root), with(no_secret.clone(), key, value)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{key} {e}");
    }
    assert_eq!(env.delete(BACKUP_API, Some(root)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.get(BACKUP_API, Some(root)).await.1["source"], "env");
    let audit = feature_audit(&env).await;
    let actions: Vec<&str> = audit.iter().map(|(a, _)| a.as_str()).collect();
    assert_eq!(actions, ["platform.backup_settings_updated", "platform.backup_settings_deleted"]);
    assert_eq!(audit[0].1["destination"]["bucket"], "backup");
    assert_no_secret(&format!("{audit:?}"));
    env.teardown().await;
}

#[tokio::test]
async fn backup_test_writes_and_deletes_a_probe_object_and_is_rate_limited() {
    let env = feature_env().await;
    let root = env.user("root", "super_admin").await;
    let bucket = format!("b-{}", uuid::Uuid::new_v4().simple());
    let target = noct_core::storage::S3Storage::new(&noct_core::storage::S3Config {
        endpoint_url: Some(s3_endpoint()),
        region: Some("us-east-1".into()),
        access_key_id: Some("test".into()),
        secret_access_key: Some(WEB_SECRET.into()),
        public_url: None,
    })
    .await;
    use noct_core::storage::Storage as _;

    // the bucket is not created by the probe
    let body = backup_body(&s3_endpoint(), &bucket);
    let (s, r) = env.post(BACKUP_TEST_API, Some(root), body.clone()).await;
    assert_eq!((s, &r["ok"], &r["error"]), (StatusCode::OK, &json!(false), &json!("write")), "{r}");
    assert_eq!(r["contains_personal_data"], true);
    assert_no_secret(&r.to_string());

    target.ensure_bucket(&bucket).await.unwrap();
    let (_, r) = env.post(BACKUP_TEST_API, Some(root), body.clone()).await;
    assert_eq!((&r["ok"], &r["error"]), (&json!(true), &Value::Null), "{r}");
    assert!(target.list(&bucket, "").await.unwrap().is_empty(), "l'oggetto di prova si cancella");
    assert_eq!(rows(&env).await, 0, "la prova non salva");

    // the saved settings, with an empty body
    assert_eq!(env.put(BACKUP_API, Some(root), body.clone()).await.0, StatusCode::OK);
    let (_, r) = env.post(BACKUP_TEST_API, Some(root), json!({})).await;
    assert_eq!(r["ok"], true, "{r}");
    let audit = feature_audit(&env).await;
    assert_eq!(audit.last().unwrap().1["source"], "web");
    assert_no_secret(&format!("{audit:?}"));

    let mut last = StatusCode::OK;
    for _ in 0..8 {
        last = env.post(BACKUP_TEST_API, Some(root), json!({})).await.0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    env.teardown().await;
}

#[tokio::test]
async fn module_sections_apply_without_module_changes_and_removal_restores_the_environment() {
    let env = setup(&FEATURES, &[]).await;
    let base = process_env(&env);
    let process: noct_api::EnvFn = Arc::new(move |k| match k {
        "NOCT_MODULES" => Some(FEATURES.join(",")),
        "NOCT_TURNSTILE_SITE_KEY" => Some("env-site-key".into()),
        _ => FEATURE_ENV.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()).or_else(|| base(k)),
    });
    sqlx::query("DELETE FROM noct_modules").execute(&env.pool).await.unwrap();
    let mut rt = noct_api::bootstrap(process.clone()).await.unwrap();
    let boot = rt.state.clone();
    let public = |rt: &noct_api::Runtime| {
        let app = noct_api::app(&rt.registry, &rt.enabled, rt.state.clone());
        async move {
            let request = axum::http::Request::get("/api/v1/config").body(axum::body::Body::empty()).unwrap();
            let response = tower::ServiceExt::oneshot(app, request).await.unwrap();
            let bytes = http_body_util::BodyExt::collect(response.into_body()).await.unwrap().to_bytes();
            serde_json::from_slice::<Value>(&bytes).unwrap()
        }
    };
    let before = public(&rt).await;
    assert_eq!((&before["turnstile_site_key"], &before["sso_providers"]), (&json!("env-site-key"), &json!(["github"])));

    // save from the API: the process updates on the next cycle
    let root = env.user("root", "super_admin").await;
    let api = Env { app: noct_api::app(&rt.registry, &rt.enabled, rt.state.clone()), state: rt.state.clone(), ..env };
    for (path, body) in [
        (TURNSTILE_API, json!({"site_key": "web-site-key", "secret_key": WEB_SECRET})),
        (SSO_GOOGLE_API, json!({"client_id": "web-google-id", "client_secret": WEB_SECRET})),
        (BACKUP_API, backup_body("https://127.0.0.1:1", "web-backup")),
    ] {
        let (s, r) = api.put(path, Some(root), body).await;
        assert_eq!(s, StatusCode::OK, "{r}");
    }
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert!(Arc::ptr_eq(&state.services.storage, &boot.services.storage));
    assert!(Arc::ptr_eq(&state.services.mailer, &boot.services.mailer));
    for (module, key, expected) in [
        ("comments", "turnstile_secret_key", WEB_SECRET),
        ("auth_sso", "google_client_secret", WEB_SECRET),
        ("auth_sso", "github_client_id", "env-github-id"),
        ("backup", "s3_bucket", "web-backup"),
        ("backup", "s3_secret_access_key", WEB_SECRET),
    ] {
        assert_eq!(state.module_config_str(module, key), Some(expected), "{module}.{key}");
    }
    // the platform-level secret (used by the reader sign-up even without `comments`) follows the saved row
    assert_eq!(state.config.turnstile_secret_key.as_deref(), Some(WEB_SECRET));
    assert_eq!(state.captcha_secret(), Some(WEB_SECRET));
    let after = public(&rt).await;
    assert_eq!(
        (&after["turnstile_site_key"], &after["sso_providers"]),
        (&json!("web-site-key"), &json!(["github", "google"]))
    );
    assert_no_secret(&after.to_string());
    // a new process starts already with the saved sections
    let other = noct_api::bootstrap(process).await.unwrap();
    assert_eq!(other.state.module_config, state.module_config);
    other.state.db.close().await;

    // an unreadable row disables the function, without a fallback to the environment
    corrupt(&api, "backup_s3").await;
    corrupt(&api, "turnstile").await;
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert_eq!(state.module_config_str("backup", "s3_bucket"), None);
    assert_eq!(state.module_config_str("comments", "turnstile_secret_key"), None);
    assert_eq!(state.config.turnstile_site_key, None);
    assert_eq!((state.config.turnstile_secret_key.as_deref(), state.captcha_secret()), (None, None));

    for section in [Section::Turnstile, Section::Sso(SsoProvider::Google), Section::BackupS3] {
        remove(&api, section).await;
    }
    let state = rt.reload_if_changed().await.unwrap().expect("ricaricamento");
    assert_eq!(state.module_config, boot.module_config);
    assert_eq!(public(&rt).await, before);
    rt.state.db.close().await;
    api.teardown().await;
}

/// A dump in an application bucket (even a public one) would be readable by anyone.
#[tokio::test]
async fn backup_destination_never_shares_a_bucket_with_the_application() {
    let env = feature_env().await;
    let root = env.user("root", "super_admin").await;
    let storage = env.state.config.storage.clone();
    for bucket in [storage.bucket_content, storage.bucket_avatars, storage.bucket_audit] {
        let body = backup_body("https://127.0.0.1:1", &bucket);
        for (method, path) in [(Method::PUT, BACKUP_API), (Method::POST, BACKUP_TEST_API)] {
            let (s, e, _) = env.call(method, path, Some(root), Some(body.clone())).await;
            assert_eq!(s, StatusCode::BAD_REQUEST, "{path} {bucket} {e}");
            assert!(e.to_string().contains("bucket dell'applicazione"), "{path} {bucket} {e}");
        }
    }
    // and the application storage cannot take the backup bucket
    let body = json!({"endpoint_url": "https://127.0.0.1:1", "access_key_id": "test",
                      "secret_access_key": WEB_SECRET, "bucket_avatars": "avatars",
                      "bucket_content": "env-backup", "bucket_audit": "audit"});
    let (s, e) = env.put("/admin/settings/storage", Some(root), body).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert!(e.to_string().contains("bucket dei backup"), "{e}");
    assert_eq!(rows(&env).await, 0);
    env.teardown().await;
}
