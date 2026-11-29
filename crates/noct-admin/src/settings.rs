//! `/admin/settings/*` (SMTP, storage, Turnstile, SSO, destinazione dei backup): le impostazioni globali
//! salvate dal web (`instance_settings`). Nessuna risposta, riga di log o voce di audit contiene un segreto o testo
//! restituito dal server SMTP o dallo storage.

use crate::handlers_impl::{actor_id, audit};
use chrono::{DateTime, Utc};
use noct_core::{
    ApiError, AppState, ConfigValue, JsonMap, RouteCtx, Services, StorageBackend, StorageConfig, body_map,
    mail::{Email, MailError, Mailer, SmtpConfig, SmtpMailer, SmtpSecurity},
    require_step_up, same_smtp, same_storage,
    storage::{Bytes, LocalStorage, S3Config, S3Storage, Storage},
};
use noct_platform::settings::{
    self, BackupS3Secrets, BackupS3Settings, Section, SectionData, SmtpSecrets, SmtpSettings, SsoProvider, SsoSecrets,
    SsoSettings, StorageSecrets, StorageSettings, Stored, TurnstileSecrets, TurnstileSettings,
};
use reqwest::Url;
use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, Transaction};
use std::{future::Future, net::IpAddr, sync::Arc, time::Duration};
use uuid::Uuid;

const MAX_HOST_CHARS: usize = 253;
const MAX_USER_CHARS: usize = 320;
const MAX_FROM_CHARS: usize = 320;
const MAX_PASSWORD_CHARS: usize = 1024;
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(10);

fn security_name(security: SmtpSecurity) -> &'static str {
    match security {
        SmtpSecurity::None => "none",
        SmtpSecurity::StartTls => "starttls",
        SmtpSecurity::Tls => "tls",
    }
}

// ---- lettura --------------------------------------------------------------------------------------------------------

/// Ciò che la risposta mostra di una configurazione, senza segreti.
struct View {
    source: &'static str,
    settings: Option<SmtpSettings>,
    password_set: bool,
    problem: Option<&'static str>,
    updated_at: Option<DateTime<Utc>>,
}

async fn view(st: &AppState, conn: &mut PgConnection) -> Result<Value, ApiError> {
    let v = match settings::load::<SmtpSettings>(conn, &st.config).await? {
        Some(Ok(entry)) => View {
            source: "web",
            password_set: entry.secrets.as_ref().is_ok_and(|s| s.password.is_some()),
            problem: entry.secrets.is_err().then_some("secrets_unreadable"),
            updated_at: Some(entry.updated_at),
            settings: Some(entry.settings),
        },
        Some(Err(_)) => {
            View { source: "web", settings: None, password_set: false, problem: Some("invalid_data"), updated_at: None }
        }
        // senza riga vale l'ambiente, anche subito dopo una cancellazione non ancora ricaricata
        None => {
            let env = st.env_config.smtp.as_ref();
            View {
                source: if env.is_some() { "env" } else { "none" },
                password_set: env.is_some_and(|c| c.password.is_some()),
                problem: None,
                updated_at: None,
                settings: env.map(|c| SmtpSettings {
                    host: c.host.clone(),
                    port: c.port,
                    security: c.security,
                    user: c.user.clone(),
                    from: c.from.clone(),
                }),
            }
        }
    };
    let s = v.settings.as_ref();
    Ok(json!({
        "source": v.source,
        "host": s.map(|s| &s.host),
        "port": s.map(|s| s.port),
        "security": s.map(|s| security_name(s.security)),
        "user": s.and_then(|s| s.user.as_ref()),
        "from": s.map(|s| &s.from),
        "password_set": v.password_set,
        "insecure": s.is_some_and(|s| s.security == SmtpSecurity::None),
        "can_save": st.config.web_settings_key().is_ok(),
        "problem": v.problem,
        "updated_at": v.updated_at,
    }))
}

pub async fn get_smtp_settings(ctx: RouteCtx) -> Result<Value, ApiError> {
    let mut conn = ctx.state.db.acquire().await?;
    view(&ctx.state, &mut conn).await
}

// ---- validazione ----------------------------------------------------------------------------------------------------

/// La password richiesta: stato triplo letto dal JSON grezzo.
enum Password {
    Keep,
    Clear,
    Set(String),
}

fn required<'a>(body: &'a JsonMap, key: &str, max: usize) -> Result<&'a str, ApiError> {
    let value = body.get(key).and_then(Value::as_str).map(str::trim).unwrap_or_default();
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(ApiError::bad_request(format!("`{key}` mancante o non valido.")));
    }
    Ok(value)
}

fn parse(body: &JsonMap) -> Result<(SmtpSettings, Password), ApiError> {
    let host = required(body, "host", MAX_HOST_CHARS)?;
    if !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c)) {
        return Err(ApiError::bad_request("`host` deve essere un nome di dominio o un indirizzo IP."));
    }
    let port = body
        .get("port")
        .and_then(Value::as_u64)
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p != 0)
        .ok_or_else(|| ApiError::bad_request("`port` deve essere tra 1 e 65535."))?;
    let security = match body.get("security").and_then(Value::as_str) {
        Some("none") => SmtpSecurity::None,
        Some("starttls") => SmtpSecurity::StartTls,
        Some("tls") => SmtpSecurity::Tls,
        _ => return Err(ApiError::bad_request("`security` deve essere `none`, `starttls` o `tls`.")),
    };
    let user = match body.get("user") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(_) => Some(required(body, "user", MAX_USER_CHARS)?.to_string()),
    };
    let from = required(body, "from", MAX_FROM_CHARS)?.to_string();
    let password = match body.get("password") {
        None => Password::Keep,
        Some(Value::Null) => Password::Clear,
        Some(Value::String(s)) if !s.is_empty() && s.chars().count() <= MAX_PASSWORD_CHARS => Password::Set(s.clone()),
        // il valore ricevuto non si ripete mai
        Some(_) => return Err(ApiError::bad_request("`password` non valida: indica un testo non vuoto o `null`.")),
    };
    if user.is_none() && matches!(password, Password::Set(_)) {
        return Err(ApiError::bad_request("Una password richiede anche `user`."));
    }
    Ok((SmtpSettings { host: host.to_string(), port, security, user, from }, password))
}

/// La password effettiva. Quella salvata vale solo per lo stesso host, porta e utente: non raggiunge mai
/// una destinazione diversa da quella per cui è stata inserita, né passa da un canale cifrato a uno in chiaro.
async fn resolve_password(
    st: &AppState,
    conn: &mut PgConnection,
    new: &SmtpSettings,
    password: Password,
) -> Result<Option<String>, ApiError> {
    match password {
        Password::Set(p) => return Ok(Some(p)),
        Password::Clear => return Ok(None),
        Password::Keep => {}
    }
    if let Some(Ok(old)) = settings::load::<SmtpSettings>(conn, &st.config).await? {
        let s = &old.settings;
        let downgrade = new.security == SmtpSecurity::None && s.security != SmtpSecurity::None;
        if (&s.host, s.port, &s.user) == (&new.host, new.port, &new.user) && !downgrade {
            return match old.secrets {
                Ok(secrets) => Ok(secrets.password),
                Err(_) => {
                    Err(ApiError::bad_request("La password salvata non è leggibile: inseriscila di nuovo o annullala."))
                }
            };
        }
    }
    if new.user.is_some() {
        return Err(ApiError::bad_request(
            "Inserisci di nuovo la password (o `null` per non usarla): host, porta o utente sono cambiati, \
             oppure la connessione passa in chiaro.",
        ));
    }
    Ok(None)
}

fn config_of(s: &SmtpSettings, password: Option<String>) -> SmtpConfig {
    SmtpConfig {
        host: s.host.clone(),
        port: s.port,
        user: s.user.clone(),
        password,
        security: s.security,
        connect_addr: None,
        from: s.from.clone(),
    }
}

fn link_local(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_unicast_link_local(),
    }
}

/// Gli indirizzi di `host`, `None` se non si risolve. Gli indirizzi privati sono ammessi (relay interno al
/// cluster); quelli link-local, dove stanno i servizi di metadati, no.
async fn destination(host: &str, port: u16) -> Result<Option<IpAddr>, ApiError> {
    let lookup = tokio::time::timeout(RESOLVE_TIMEOUT, tokio::net::lookup_host((host, port))).await;
    let Ok(Ok(addrs)) = lookup else { return Ok(None) };
    let addrs: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
    if addrs.iter().any(|ip| link_local(*ip)) {
        return Err(ApiError::bad_request("L'host SMTP non può usare un indirizzo link-local."));
    }
    Ok(addrs.first().copied())
}

/// Il mailer di `config`; l'errore di costruzione non riporta i valori.
fn build(config: &SmtpConfig) -> Result<SmtpMailer, ApiError> {
    SmtpMailer::new(config).map_err(|e| match e {
        MailError::InvalidAddress(_) => ApiError::bad_request("`from` non è un indirizzo email valido."),
        _ => ApiError::bad_request("Impostazioni SMTP non valide."),
    })
}

fn no_key(error: impl std::fmt::Display) -> ApiError {
    ApiError::conflict(format!("Impossibile salvare le impostazioni: {error}."))
}

// ---- scrittura ------------------------------------------------------------------------------------------------------

pub async fn put_smtp_settings(ctx: RouteCtx, _body: crate::AdminSmtpIn) -> Result<Value, ApiError> {
    require_step_up(&ctx).await?;
    let admin = actor_id(&ctx)?;
    let st = &ctx.state;
    let (new, password) = parse(&body_map(&ctx.body))?;
    st.config.web_settings_key().map_err(no_key)?;
    // un nome che ora non si risolve si può salvare: la prova di invio lo segnala
    destination(&new.host, new.port).await?;

    let mut tx = st.db.begin().await?;
    let password = resolve_password(st, &mut tx, &new, password).await?;
    build(&config_of(&new, password.clone()))?;
    let readable = matches!(
        settings::load::<SmtpSettings>(&mut tx, &st.config).await?,
        Some(Ok(settings::Entry { secrets: Ok(_), .. }))
    );
    let changes = settings::save(&mut tx, &st.config, &new, &SmtpSecrets { password }, Some(admin)).await.map_err(
        |e| match e {
            settings::SaveError::Key(e) => no_key(e),
            settings::SaveError::Db(e) => e.into(),
            e => ApiError::internal(e),
        },
    )?;
    // stessi valori: niente versione nuova né audit (una riga illeggibile invece si riscrive sempre)
    if changes.is_empty() && readable {
        tx.rollback().await?;
    } else {
        audit(&mut tx, &ctx, "platform.smtp_settings_updated", None, changes.audit_payload()).await?;
        tx.commit().await?;
        st.modules_changed.notify_one();
    }
    let mut conn = st.db.acquire().await?;
    view(st, &mut conn).await
}

pub async fn delete_smtp_settings(ctx: RouteCtx) -> Result<(), ApiError> {
    require_step_up(&ctx).await?;
    let st = &ctx.state;
    let mut tx = st.db.begin().await?;
    if settings::delete(&mut tx, Section::Smtp).await? {
        let payload = json!({"section": Section::Smtp.as_str()});
        audit(&mut tx, &ctx, "platform.smtp_settings_deleted", None, payload).await?;
        tx.commit().await?;
        st.modules_changed.notify_one();
    }
    Ok(())
}

// ---- prova di invio -------------------------------------------------------------------------------------------------

/// Un mailer verso un indirizzo appena controllato: la connessione non risolve il nome una seconda volta.
/// `Ok(None)` se il nome non si risolve.
async fn checked_mailer(mut config: SmtpConfig) -> Result<Option<SmtpMailer>, ApiError> {
    build(&config)?;
    let Some(ip) = destination(&config.host, config.port).await? else { return Ok(None) };
    if config.security == SmtpSecurity::None {
        config.host = ip.to_string();
    } else {
        config.connect_addr = Some(ip);
    }
    build(&config).map(Some)
}

pub async fn test_smtp_settings(ctx: RouteCtx, _body: crate::AdminSmtpTestIn) -> Result<Value, ApiError> {
    let admin = actor_id(&ctx)?;
    let st = &ctx.state;
    let raw = body_map(&ctx.body);
    let mut conn = st.db.acquire().await?;
    let submitted = raw.values().any(|v| !v.is_null()) || raw.contains_key("password");
    if submitted {
        require_step_up(&ctx).await?;
    }
    // impostazioni inviate, oppure quelle salvate; `None` = quelle dell'ambiente
    let (source, config) = if submitted {
        let (new, password) = parse(&raw)?;
        let password = resolve_password(st, &mut conn, &new, password).await?;
        ("submitted", Some(config_of(&new, password)))
    } else {
        match settings::load::<SmtpSettings>(&mut conn, &st.config).await? {
            None if st.env_config.smtp.is_some() => ("env", None),
            None => return Err(not_configured()),
            Some(Ok(settings::Entry { settings, secrets: Ok(secrets), .. })) => {
                ("web", Some(config_of(&settings, secrets.password)))
            }
            Some(_) => {
                return Err(ApiError::conflict(
                    "Le impostazioni SMTP salvate non sono utilizzabili: salvale di nuovo.",
                ));
            }
        }
    };
    let to: String =
        sqlx::query_scalar("SELECT email FROM users WHERE id = $1").bind(admin).fetch_one(&mut *conn).await?;
    drop(conn);
    let email =
        Email::text(to, "Notturni: email di prova", "Questa è una email di prova delle impostazioni SMTP di Notturni.");

    let outcome: Result<(), &'static str> = match config {
        // il mailer in uso, salvo che il processo non sia ancora tornato all'ambiente
        None if same_smtp(st.config.smtp.as_ref(), st.env_config.smtp.as_ref()) => {
            send(st.services.mailer.as_ref(), &email).await?
        }
        None => {
            let mailer = Services::build_mailer(st.env_config.smtp.as_ref())
                .map_err(|_| ApiError::conflict("L'SMTP dell'ambiente non è utilizzabile."))?;
            send(mailer.as_ref(), &email).await?
        }
        Some(config) => match checked_mailer(config).await? {
            Some(mailer) => send(&mailer, &email).await?,
            None => Err("dns"),
        },
    };

    let mut tx = st.db.begin().await?;
    let payload = json!({"source": source, "ok": outcome.is_ok(), "error": outcome.err()});
    audit(&mut tx, &ctx, "platform.smtp_settings_tested", None, payload).await?;
    tx.commit().await?;
    Ok(json!({"ok": outcome.is_ok(), "error": outcome.err()}))
}

fn not_configured() -> ApiError {
    ApiError::conflict("Nessun SMTP configurato.")
}

/// L'esito di un invio come sola categoria: il testo del server non esce da qui.
async fn send(mailer: &dyn Mailer, email: &Email) -> Result<Result<(), &'static str>, ApiError> {
    match mailer.send(email).await {
        Ok(()) => Ok(Ok(())),
        Err(MailError::NotConfigured) => Err(not_configured()),
        Err(e) => {
            let category = e.category().as_str();
            tracing::warn!(category, "email di prova non inviata");
            Ok(Err(category))
        }
    }
}

// ---- storage S3 globale ---------------------------------------------------------------------------------------------
//
// Le URL assolute dei media e le chiavi di avatar, favicon e marchio restano nel database: un cambio di
// storage è ammesso, con oggetti presenti, solo se le stesse URL pubbliche portano agli stessi dati.
// Non si copia e non si riscrive niente; nel dubbio si rifiuta.

const MAX_URL_CHARS: usize = 2048;
const MAX_REGION_CHARS: usize = 64;
const MAX_KEY_ID_CHARS: usize = 128;
const MAX_SECRET_CHARS: usize = 1024;
/// Limite di ogni operazione sullo storage: un endpoint muto non tiene aperta la richiesta.
const STORAGE_OP_TIMEOUT: Duration = Duration::from_secs(10);
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
/// Prefisso delle sole chiavi che questo codice scrive e cancella.
const PROBE_PREFIX: &str = "_noct-probe/";
/// Il servizio di metadati di AWS su IPv6, che non è link-local.
const AWS_METADATA_V6: IpAddr = IpAddr::V6(std::net::Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254));

/// Dove il database conserva riferimenti a oggetti: tabella e condizione. Le tabelle dei moduli mai
/// attivati non esistono e si saltano. Gli oggetti senza riferimento (copie dei post del modulo
/// `backup`, copertine sostituite) li trova l'elenco dei bucket.
const REFERENCES: &[(&str, &str)] = &[
    ("media_files", "TRUE"),
    ("post_media", "TRUE"),
    ("posts", "coalesce(cover_image_url, '') <> ''"),
    ("blogs", "coalesce(cover_image_url, '') <> '' OR favicon_object_key IS NOT NULL"),
    ("users", "avatar_object_key IS NOT NULL"),
    ("site_branding", "icon_key IS NOT NULL OR social_image_key IS NOT NULL"),
    ("newsletter_blog_settings", "coalesce(banner_url, '') <> ''"),
    ("newsletter_platform_settings", "coalesce(banner_url, '') <> ''"),
    ("audit_archive_runs", "object_key IS NOT NULL"),
];

fn buckets(c: &StorageConfig) -> [&str; 3] {
    [&c.bucket_avatars, &c.bucket_content, &c.bucket_audit]
}

/// Il client di `c`, senza creare bucket.
async fn storage_of(c: &StorageConfig) -> Arc<dyn Storage> {
    match c.backend {
        StorageBackend::Local => Arc::new(LocalStorage::new(&c.local_base_path, &c.local_public_url)),
        StorageBackend::S3 => Arc::new(S3Storage::new(&c.s3).await),
    }
}

/// La configurazione che risulta dall'ambiente più la sezione indicata.
fn storage_config(env: &noct_core::Config, new: &StorageSettings, secret: String) -> StorageConfig {
    let entry = settings::Entry {
        settings: new.clone(),
        secrets: Ok(StorageSecrets { secret_access_key: Some(secret) }),
        updated_at: Utc::now(),
        updated_by_id: None,
    };
    settings::apply(env, &Stored { storage: Some(Ok(entry)), ..Stored::default() }).storage
}

// ---- inventario -----------------------------------------------------------------------------------------------------

async fn database_references(conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
    for (table, condition) in REFERENCES {
        let exists: bool =
            sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL").bind(table).fetch_one(&mut *conn).await?;
        // solo costanti di `REFERENCES` nel testo della query
        if exists
            && sqlx::query_scalar(&format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE {condition})"))
                .fetch_one(&mut *conn)
                .await?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `true` se esiste un oggetto: un riferimento nel database oppure una chiave in un bucket dello storage
/// in uso. Un elenco che fallisce o non risponde conta come "esiste".
async fn objects_exist(st: &AppState) -> Result<bool, ApiError> {
    if database_references(&mut *st.db.acquire().await?).await? {
        return Ok(true);
    }
    for bucket in buckets(&st.config.storage) {
        match tokio::time::timeout(STORAGE_OP_TIMEOUT, st.services.storage.list(bucket, "")).await {
            Ok(Ok(keys)) if keys.iter().all(|k| k.starts_with(PROBE_PREFIX)) => {}
            Ok(Ok(_)) => return Ok(true),
            _ => {
                tracing::warn!(bucket, "elenco degli oggetti non riuscito: si presume che ne esistano");
                return Ok(true);
            }
        }
    }
    Ok(false)
}

// ---- operazioni di prova --------------------------------------------------------------------------------------------

/// Esegue un'operazione con un limite di tempo. Il testo dell'errore si scarta: può citare le credenziali.
async fn op<T, E>(step: &'static str, f: impl Future<Output = Result<T, E>>) -> Result<T, &'static str> {
    match tokio::time::timeout(STORAGE_OP_TIMEOUT, f).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(_)) => Err(step),
        Err(_) => Err("timeout"),
    }
}

/// Chiave e contenuto casuali: nessuna copia vecchia dei dati può contenerli.
fn probe_object() -> (String, Bytes) {
    let key = format!("{PROBE_PREFIX}{}", Uuid::new_v4().simple());
    (key, Bytes::from(format!("noct-probe {}", Uuid::new_v4())))
}

async fn remove_probe(storage: &dyn Storage, bucket: &str, key: &str) -> Result<(), &'static str> {
    let outcome = op("delete", storage.delete(bucket, key)).await;
    if outcome.is_err() {
        tracing::warn!(bucket, key, "oggetto di prova non cancellato");
    }
    outcome
}

/// Scrive un oggetto con `writer` e lo rilegge con `reader`; l'oggetto si cancella in ogni caso.
async fn shared_marker(writer: &dyn Storage, reader: &dyn Storage, bucket: &str) -> bool {
    let (key, data) = probe_object();
    let written = op("write", writer.put(bucket, &key, data.clone(), "text/plain")).await.is_ok();
    let same = written && matches!(op("read", reader.get(bucket, &key)).await, Ok(Some(o)) if o.data == data);
    // anche se la scrittura è fallita: un tempo scaduto non dice se l'oggetto esiste
    let _ = remove_probe(writer, bucket, &key).await;
    same
}

/// La guardia, con oggetti presenti: (a) stesso backend, bucket e URL pubbliche; (b) un segno scritto
/// con lo storage attuale si legge con il nuovo, e viceversa, in ogni bucket. `Err` = codice del motivo.
async fn same_data(
    current: (&StorageConfig, &dyn Storage),
    new: (&StorageConfig, &dyn Storage),
) -> Result<(), &'static str> {
    if current.0.backend != StorageBackend::S3 || new.0.backend != StorageBackend::S3 {
        return Err("backend_changed");
    }
    let pairs = || buckets(current.0).into_iter().zip(buckets(new.0));
    if pairs().any(|(a, b)| a != b) {
        return Err("buckets_changed");
    }
    if pairs().any(|(a, b)| current.1.public_url(a, "x") != new.1.public_url(b, "x")) {
        return Err("public_url_changed");
    }
    for bucket in buckets(new.0) {
        if !shared_marker(current.1, new.1, bucket).await || !shared_marker(new.1, current.1, bucket).await {
            return Err("different_data");
        }
    }
    Ok(())
}

fn refusal(reason: &str) -> ApiError {
    let why = match reason {
        "backend_changed" => "il cambio passa tra storage locale e S3",
        "buckets_changed" => "i nomi dei bucket cambiano",
        "public_url_changed" => "l'URL pubblico cambia",
        _ => "i nuovi parametri non raggiungono gli stessi dati di quelli attuali",
    };
    ApiError::conflict(format!(
        "Cambio rifiutato ({reason}): esistono già oggetti salvati e {why}. Le URL salvate smetterebbero di \
         funzionare o i file non sarebbero più raggiungibili. Spostare i dati è un'operazione manuale."
    ))
}

/// `true` se una richiesta senza credenziali ottiene il contenuto atteso. L'indirizzo è quello
/// controllato ora e i reindirizzamenti non si seguono.
async fn anonymous_read(url: &str, expected: &[u8]) -> bool {
    let Ok(url) = Url::parse(url) else { return false };
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else { return false };
    let host = host.trim_start_matches('[').trim_end_matches(']').to_string();
    let Ok(Some(ip)) = storage_destination(&host, port).await else { return false };
    let client = reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .resolve(&host, std::net::SocketAddr::new(ip, port))
        .build();
    let Ok(client) = client else { return false };
    let Ok(mut response) = client.get(url).send().await else { return false };
    if !response.status().is_success() {
        return false;
    }
    let mut body = Vec::new();
    while body.len() <= expected.len() {
        match response.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            Ok(None) => return body == expected,
            Err(_) => return false,
        }
    }
    false
}

#[derive(Default)]
struct Probe {
    /// Passo fallito e bucket.
    failure: Option<(&'static str, String)>,
    warnings: Vec<Value>,
}

/// Crea i bucket mancanti, poi in ognuno scrive, rilegge e cancella un oggetto casuale. Con S3 controlla
/// anche la lettura anonima: attesa sui bucket pubblici, da evitare su quello dell'audit.
async fn probe(config: &StorageConfig, storage: &dyn Storage) -> Probe {
    let mut out = Probe::default();
    for (index, bucket) in buckets(config).into_iter().enumerate() {
        let (key, data) = probe_object();
        let outcome = async {
            op("bucket", storage.ensure_bucket(bucket)).await?;
            let checked = async {
                op("write", storage.put(bucket, &key, data.clone(), "text/plain")).await?;
                match op("read", storage.get(bucket, &key)).await? {
                    Some(o) if o.data == data => {}
                    _ => return Err("read"),
                }
                if config.backend == StorageBackend::S3 {
                    let public = anonymous_read(&storage.public_url(bucket, &key), &data).await;
                    let audit = index == 2;
                    if public == audit {
                        let code = if audit { "audit_publicly_readable" } else { "public_read_unavailable" };
                        out.warnings.push(json!({"code": code, "bucket": bucket}));
                    }
                }
                Ok(())
            }
            .await;
            let removed = remove_probe(storage, bucket, &key).await;
            checked.and(removed)
        }
        .await;
        if let Err(step) = outcome {
            tracing::warn!(step, bucket, "prova dello storage non riuscita");
            out.failure = Some((step, bucket.to_string()));
            break;
        }
    }
    out
}

// ---- validazione ----------------------------------------------------------------------------------------------------

/// L'indirizzo di `host`, `None` se non si risolve. Come per l'SMTP, gli indirizzi privati sono ammessi
/// e quelli dei servizi di metadati no.
async fn storage_destination(host: &str, port: u16) -> Result<Option<IpAddr>, ApiError> {
    let lookup = tokio::time::timeout(RESOLVE_TIMEOUT, tokio::net::lookup_host((host, port))).await;
    let Ok(Ok(addrs)) = lookup else { return Ok(None) };
    let addrs: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
    if addrs.iter().any(|ip| link_local(*ip) || ip.to_canonical() == AWS_METADATA_V6) {
        return Err(ApiError::bad_request("Lo storage non può usare un indirizzo link-local o di metadati."));
    }
    Ok(addrs.first().copied())
}

fn is_localhost(url: &Url) -> bool {
    let Some(host) = url.host_str() else { return false };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.to_canonical().is_loopback())
}

/// Un URL `https`, oppure `http` verso localhost, senza credenziali, query o frammento. `env_endpoint` è
/// l'endpoint del solo ambiente, da passare per un `endpoint_url`: la sua origine è ammessa anche in `http`.
fn storage_url(key: &str, value: &str, env_endpoint: Option<&str>) -> Result<Url, ApiError> {
    let invalid = || {
        ApiError::bad_request(format!(
            "`{key}` deve essere un URL `https` (`http` solo per localhost o, per `endpoint_url`, con l'origine \
             di `NOCT_S3_ENDPOINT_URL`) senza credenziali, query o frammento."
        ))
    };
    let url = Url::parse(value).map_err(|_| invalid())?;
    let env_origin = || env_endpoint.and_then(|u| Url::parse(u).ok()).is_some_and(|env| env.origin() == url.origin());
    let scheme = url.scheme() == "https" || (url.scheme() == "http" && (is_localhost(&url) || env_origin()));
    let plain = url.username().is_empty() && url.password().is_none();
    if !scheme || !plain || url.query().is_some() || url.fragment().is_some() || url.host_str().is_none() {
        return Err(invalid());
    }
    Ok(url)
}

/// Le regole S3 per i nomi dei bucket.
fn bucket_name(body: &JsonMap, key: &str) -> Result<String, ApiError> {
    let name = body.get(key).and_then(Value::as_str).unwrap_or_default();
    let edge = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    let valid = (3..=63).contains(&name.len())
        && name.chars().all(|c| edge(c) || c == '-' || c == '.')
        && name.starts_with(edge)
        && name.ends_with(edge)
        && !name.contains("..")
        && name.parse::<std::net::Ipv4Addr>().is_err();
    if valid {
        Ok(name.to_string())
    } else {
        Err(ApiError::bad_request(format!("`{key}` non è un nome di bucket valido.")))
    }
}

fn optional(body: &JsonMap, key: &str, max: usize) -> Result<Option<String>, ApiError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(_) => Ok(Some(required(body, key, max)?.to_string())),
    }
}

/// Le impostazioni inviate e il segreto, se presente (mai ripetuto negli errori).
fn parse_storage(body: &JsonMap, env: &StorageConfig) -> Result<(StorageSettings, Option<String>), ApiError> {
    let url = |key, env_endpoint| -> Result<Option<String>, ApiError> {
        let Some(value) = optional(body, key, MAX_URL_CHARS)? else { return Ok(None) };
        storage_url(key, &value, env_endpoint)?;
        Ok(Some(value.trim_end_matches('/').to_string()))
    };
    let region = optional(body, "region", MAX_REGION_CHARS)?;
    if region.as_ref().is_some_and(|r| !r.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))) {
        return Err(ApiError::bad_request("`region` non valida."));
    }
    let new = StorageSettings {
        endpoint_url: url("endpoint_url", env.s3.endpoint_url.as_deref())?,
        region,
        access_key_id: Some(required(body, "access_key_id", MAX_KEY_ID_CHARS)?.to_string()),
        public_url: url("public_url", None)?,
        bucket_avatars: bucket_name(body, "bucket_avatars")?,
        bucket_content: bucket_name(body, "bucket_content")?,
        bucket_audit: bucket_name(body, "bucket_audit")?,
    };
    if new.endpoint_url.is_none() && new.public_url.is_none() {
        return Err(ApiError::bad_request("Senza `endpoint_url` serve `public_url`."));
    }
    if new.bucket_audit == new.bucket_avatars || new.bucket_audit == new.bucket_content {
        return Err(ApiError::bad_request("`bucket_audit` è privato: deve essere diverso dagli altri bucket."));
    }
    let secret = match body.get("secret_access_key") {
        None => None,
        Some(Value::String(s)) if !s.is_empty() && s.chars().count() <= MAX_SECRET_CHARS => Some(s.clone()),
        Some(_) => return Err(ApiError::bad_request("`secret_access_key` non valida: indica un testo non vuoto.")),
    };
    Ok((new, secret))
}

/// L'URL pubblico effettivo (quello dato, altrimenti l'endpoint). Il frontend ammette un'origine `http`
/// solo se è quella dell'ambiente (CSP in `frontend/src/proxy.ts`).
fn check_public_origin(env: &StorageConfig, new: &StorageSettings) -> Result<(), ApiError> {
    let Some(public) = new.public_url.as_deref().or(new.endpoint_url.as_deref()) else { return Ok(()) };
    // senza `public_url` vale l'endpoint, con la sua regola; poi decide comunque quella dell'URL pubblico
    let env_endpoint = env.s3.endpoint_url.as_deref().filter(|_| new.public_url.is_none());
    let url = storage_url("public_url", public, env_endpoint)?;
    let allowed = env.s3.public_url.as_deref().and_then(|u| Url::parse(u).ok()).map(|u| u.origin());
    if url.scheme() == "http" && allowed != Some(url.origin()) {
        return Err(ApiError::bad_request(
            "Un URL pubblico `http` funziona solo con la stessa origine di `NOCT_S3_PUBLIC_URL`: usa `https`.",
        ));
    }
    Ok(())
}

/// Controlla gli indirizzi di endpoint e URL pubblico. `Ok(false)` se l'endpoint non si risolve; un URL
/// pubblico che non si risolve da qui si segnala solo con la lettura anonima.
async fn check_destinations(env: &StorageConfig, new: &StorageSettings) -> Result<bool, ApiError> {
    let mut resolved = true;
    let env_endpoint = env.s3.endpoint_url.as_deref();
    for (key, value, allowed) in
        [("endpoint_url", &new.endpoint_url, env_endpoint), ("public_url", &new.public_url, None)]
    {
        let Some(value) = value else { continue };
        let url = storage_url(key, value, allowed)?;
        let host = url.host_str().unwrap_or_default().trim_start_matches('[').trim_end_matches(']');
        let found = storage_destination(host, url.port_or_known_default().unwrap_or(443)).await?.is_some();
        resolved &= found || key == "public_url";
    }
    Ok(resolved)
}

/// Il segreto effettivo. Quello salvato vale solo per lo stesso endpoint e identificativo; quello
/// dell'ambiente non si copia mai.
fn resolve_secret(stored: &Stored, new: &StorageSettings, given: Option<String>) -> Result<String, ApiError> {
    if let Some(secret) = given {
        return Ok(secret);
    }
    if let Some(Ok(old)) = &stored.storage
        && (&old.settings.endpoint_url, &old.settings.access_key_id) == (&new.endpoint_url, &new.access_key_id)
        && let Ok(StorageSecrets { secret_access_key: Some(secret) }) = &old.secrets
    {
        return Ok(secret.clone());
    }
    Err(ApiError::bad_request(
        "Inserisci `secret_access_key`: non ce n'è una salvata per questo endpoint e identificativo.",
    ))
}

// ---- lettura --------------------------------------------------------------------------------------------------------

/// Le impostazioni salvate e la versione a cui sono state lette.
async fn snapshot(st: &AppState) -> Result<(Stored, i64), ApiError> {
    let mut conn = st.db.acquire().await?;
    sqlx::query("INSERT INTO noct_module_state (id) VALUES (1) ON CONFLICT (id) DO NOTHING")
        .execute(&mut *conn)
        .await?;
    let version =
        sqlx::query_scalar("SELECT version FROM noct_module_state WHERE id = 1").fetch_one(&mut *conn).await?;
    Ok((settings::load_all(&mut conn, &st.env_config).await?, version))
}

/// Lo storage in uso in questo processo è quello descritto da ambiente e database.
fn in_sync(st: &AppState, stored: &Stored) -> bool {
    same_storage(&st.config.storage, &settings::apply(&st.env_config, stored).storage)
}

fn not_applied() -> ApiError {
    ApiError::conflict(
        "Lo storage in uso non corrisponde a quello salvato: attendi qualche secondo e riprova. Se persiste, \
         usa `noct-ctl settings reset storage`.",
    )
}

async fn storage_view(st: &AppState, warnings: Vec<Value>) -> Result<Value, ApiError> {
    let (stored, _) = snapshot(st).await?;
    let env = &st.env_config.storage;
    let (source, settings, secret_set, problem, updated_at) = match &stored.storage {
        Some(Ok(entry)) => (
            "web",
            Some(entry.settings.clone()),
            entry.secrets.as_ref().is_ok_and(|s| s.secret_access_key.is_some()),
            entry.secrets.is_err().then_some("secrets_unreadable"),
            Some(entry.updated_at),
        ),
        Some(Err(_)) => ("web", None, false, Some("invalid_data"), None),
        None => (
            "env",
            Some(StorageSettings {
                endpoint_url: env.s3.endpoint_url.clone(),
                region: env.s3.region.clone(),
                access_key_id: env.s3.access_key_id.clone(),
                public_url: env.s3.public_url.clone(),
                bucket_avatars: env.bucket_avatars.clone(),
                bucket_content: env.bucket_content.clone(),
                bucket_audit: env.bucket_audit.clone(),
            }),
            env.s3.secret_access_key.is_some(),
            None,
            None,
        ),
    };
    let local = source == "env" && env.backend == StorageBackend::Local;
    let s = settings.as_ref();
    let s3 = s.filter(|_| !local);
    Ok(json!({
        "source": source,
        "backend": if local { "localstorage" } else { "s3" },
        "endpoint_url": s3.and_then(|s| s.endpoint_url.as_ref()),
        "region": s3.and_then(|s| s.region.as_ref()),
        "access_key_id": s3.and_then(|s| s.access_key_id.as_ref()),
        "public_url": if local { Some(&env.local_public_url) } else { s.and_then(|s| s.public_url.as_ref()) },
        "bucket_avatars": s.map(|s| &s.bucket_avatars),
        "bucket_content": s.map(|s| &s.bucket_content),
        "bucket_audit": s.map(|s| &s.bucket_audit),
        "secret_set": !local && secret_set,
        "can_save": st.config.web_settings_key().is_ok(),
        "applied": in_sync(st, &stored),
        "objects_present": objects_exist(st).await?,
        "problem": problem,
        "updated_at": updated_at,
        "warnings": warnings,
    }))
}

pub async fn get_storage_settings(ctx: RouteCtx) -> Result<Value, ApiError> {
    storage_view(&ctx.state, Vec::new()).await
}

// ---- scrittura ------------------------------------------------------------------------------------------------------

/// Registra un rifiuto della guardia e restituisce l'errore.
async fn refuse(ctx: &RouteCtx, operation: &str, reason: &str) -> Result<ApiError, ApiError> {
    let mut tx = ctx.state.db.begin().await?;
    let payload = json!({"operation": operation, "reason": reason});
    audit(&mut tx, ctx, "platform.storage_settings_refused", None, payload).await?;
    tx.commit().await?;
    Ok(refusal(reason))
}

/// Apre la transazione di scrittura: blocca la versione (come `settings::save`) e ricontrolla ciò che
/// può essere cambiato durante le prove di rete.
async fn locked(st: &AppState, version: i64, unguarded: bool) -> Result<Transaction<'_, Postgres>, ApiError> {
    let mut tx = st.db.begin().await?;
    let now: i64 =
        sqlx::query_scalar("SELECT version FROM noct_module_state WHERE id = 1 FOR UPDATE").fetch_one(&mut *tx).await?;
    if now != version {
        return Err(ApiError::conflict("Le impostazioni sono cambiate nel frattempo: riprova."));
    }
    if unguarded && database_references(&mut tx).await? {
        return Err(ApiError::conflict("Nel frattempo è stato salvato un file: riprova."));
    }
    Ok(tx)
}

pub async fn put_storage_settings(ctx: RouteCtx, _body: crate::AdminStorageIn) -> Result<Value, ApiError> {
    require_step_up(&ctx).await?;
    let admin = actor_id(&ctx)?;
    let st = &ctx.state;
    let (new, secret) = parse_storage(&body_map(&ctx.body), &st.env_config.storage)?;
    st.config.web_settings_key().map_err(no_key)?;
    check_public_origin(&st.env_config.storage, &new)?;
    if !check_destinations(&st.env_config.storage, &new).await? {
        return Err(ApiError::bad_request("`endpoint_url` non si risolve."));
    }
    let (stored, version) = snapshot(st).await?;
    if !in_sync(st, &stored) {
        return Err(not_applied());
    }
    let secret = resolve_secret(&stored, &new, secret)?;
    let config = storage_config(&st.env_config, &new, secret.clone());
    let backup = match &stored.backup_s3 {
        Some(Ok(entry)) => Some(entry.settings.bucket.clone()),
        _ => env_str(st, "backup", "s3_bucket").map(|b| b.to_string()),
    };
    if backup.is_some_and(|b| buckets(&config).contains(&b.as_str())) {
        return Err(ApiError::bad_request("Un bucket coincide con il bucket dei backup: scegli nomi diversi."));
    }
    let storage = storage_of(&config).await;

    // la guardia viene prima della prova, che crea i bucket mancanti
    let guarded = objects_exist(st).await?;
    if guarded {
        let current = (&st.config.storage, st.services.storage.as_ref());
        if let Err(reason) = same_data(current, (&config, storage.as_ref())).await {
            return Err(refuse(&ctx, "save", reason).await?);
        }
    }
    let outcome = probe(&config, storage.as_ref()).await;
    if let Some((step, bucket)) = outcome.failure {
        return Err(ApiError::bad_request(format!(
            "La prova dello storage è fallita ({step}, bucket `{bucket}`): niente è stato salvato."
        )));
    }

    let mut tx = locked(st, version, !guarded).await?;
    let secrets = StorageSecrets { secret_access_key: Some(secret) };
    let readable = matches!(&stored.storage, Some(Ok(settings::Entry { secrets: Ok(_), .. })));
    let changes = settings::save(&mut tx, &st.config, &new, &secrets, Some(admin)).await.map_err(|e| match e {
        settings::SaveError::Key(e) => no_key(e),
        settings::SaveError::Db(e) => e.into(),
        e => ApiError::internal(e),
    })?;
    if changes.is_empty() && readable {
        tx.rollback().await?;
    } else {
        let mut payload = changes.audit_payload();
        payload["objects_present"] = json!(guarded);
        audit(&mut tx, &ctx, "platform.storage_settings_updated", None, payload).await?;
        tx.commit().await?;
        st.modules_changed.notify_one();
    }
    storage_view(st, outcome.warnings).await
}

pub async fn delete_storage_settings(ctx: RouteCtx) -> Result<(), ApiError> {
    require_step_up(&ctx).await?;
    let st = &ctx.state;
    let (stored, version) = snapshot(st).await?;
    if stored.storage.is_none() {
        return Ok(());
    }
    if !in_sync(st, &stored) {
        return Err(not_applied());
    }
    let target = &st.env_config.storage;
    let guarded = objects_exist(st).await?;
    if guarded {
        let storage = storage_of(target).await;
        let current = (&st.config.storage, st.services.storage.as_ref());
        if let Err(reason) = same_data(current, (target, storage.as_ref())).await {
            return Err(refuse(&ctx, "delete", reason).await?);
        }
    }
    let mut tx = locked(st, version, !guarded).await?;
    if settings::delete(&mut tx, Section::Storage).await? {
        let payload = json!({"section": Section::Storage.as_str(), "objects_present": guarded});
        audit(&mut tx, &ctx, "platform.storage_settings_deleted", None, payload).await?;
        tx.commit().await?;
        st.modules_changed.notify_one();
    }
    Ok(())
}

pub async fn test_storage_settings(ctx: RouteCtx, _body: crate::AdminStorageTestIn) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let raw = body_map(&ctx.body);
    let submitted = raw.values().any(|v| !v.is_null()) || raw.contains_key("secret_access_key");
    if submitted {
        require_step_up(&ctx).await?;
    }
    let (stored, _) = snapshot(st).await?;
    // impostazioni inviate, oppure quelle salvate, oppure quelle dell'ambiente
    let (source, config, resolved) = if submitted {
        let (new, secret) = parse_storage(&raw, &st.env_config.storage)?;
        check_public_origin(&st.env_config.storage, &new)?;
        let resolved = check_destinations(&st.env_config.storage, &new).await?;
        let secret = resolve_secret(&stored, &new, secret)?;
        ("submitted", storage_config(&st.env_config, &new, secret), resolved)
    } else {
        let source = match &stored.storage {
            None => "env",
            Some(Ok(settings::Entry { secrets: Ok(_), .. })) => "web",
            Some(_) => {
                return Err(ApiError::conflict(
                    "Le impostazioni dello storage salvate non sono utilizzabili: salvale di nuovo.",
                ));
            }
        };
        (source, settings::apply(&st.env_config, &stored).storage, true)
    };
    let outcome = if resolved {
        probe(&config, storage_of(&config).await.as_ref()).await
    } else {
        Probe { failure: Some(("dns", String::new())), warnings: Vec::new() }
    };
    let error = outcome.failure.as_ref().map(|(step, _)| *step);
    let bucket = outcome.failure.as_ref().map(|(_, b)| b.as_str()).filter(|b| !b.is_empty());
    let mut tx = st.db.begin().await?;
    let payload = json!({"source": source, "ok": error.is_none(), "error": error});
    audit(&mut tx, &ctx, "platform.storage_settings_tested", None, payload).await?;
    tx.commit().await?;
    Ok(json!({"ok": error.is_none(), "error": error, "bucket": bucket, "warnings": outcome.warnings}))
}

// ---- Turnstile, SSO e destinazione dei backup -----------------------------------------------------------------------
//
// Sezioni che il processo sovrappone anche alla configurazione dei moduli. Ogni salvataggio sostituisce
// l'intera riga; il segreto salvato vale solo finché l'identità a cui appartiene non cambia, e quello
// dell'ambiente non si copia mai.

const MAX_SITE_KEY_CHARS: usize = 128;
const MAX_CLIENT_ID_CHARS: usize = 512;
/// Mostrato con la destinazione dei backup.
const BACKUP_NOTICE: &str = "I dump del database contengono tutti i dati personali dell'istanza: la destinazione \
va protetta come il database.";

/// Il segreto inviato: assente = conserva quello salvato. Il valore ricevuto non si ripete mai.
fn given_secret(body: &JsonMap, key: &str) -> Result<Option<String>, ApiError> {
    match body.get(key) {
        None => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() && s.chars().count() <= MAX_SECRET_CHARS => Ok(Some(s.clone())),
        Some(_) => Err(ApiError::bad_request(format!("`{key}` non valido: indica un testo non vuoto."))),
    }
}

/// Il segreto effettivo: quello inviato, altrimenti quello della riga salvata se `same` conferma che
/// l'identità non è cambiata.
fn keep_secret<S: SectionData>(
    saved: Option<&Result<settings::Entry<S>, settings::SectionError>>,
    same: impl FnOnce(&S) -> bool,
    secret_of: impl FnOnce(&S::Secrets) -> Option<&String>,
    given: Option<String>,
    key: &str,
) -> Result<String, ApiError> {
    if let Some(secret) = given {
        return Ok(secret);
    }
    if let Some(Ok(old)) = saved
        && same(&old.settings)
        && let Ok(secrets) = &old.secrets
        && let Some(secret) = secret_of(secrets)
    {
        return Ok(secret.clone());
    }
    Err(ApiError::bad_request(format!("Inserisci `{key}`: non ce n'è uno salvato per questi valori.")))
}

/// Ciò che le risposte dicono di una riga salvata: segreto presente, problema, data.
fn row_state<S: SectionData>(
    entry: &Result<settings::Entry<S>, settings::SectionError>,
    has_secret: impl FnOnce(&S::Secrets) -> bool,
) -> (Option<&S>, bool, Option<&'static str>, Option<DateTime<Utc>>) {
    match entry {
        Ok(e) => (
            Some(&e.settings),
            e.secrets.as_ref().is_ok_and(has_secret),
            e.secrets.is_err().then_some("secrets_unreadable"),
            Some(e.updated_at),
        ),
        Err(_) => (None, false, Some("invalid_data"), None),
    }
}

/// Il valore testuale del solo ambiente per un modulo attivo.
fn env_str(st: &AppState, module: &str, key: &str) -> Option<String> {
    match st.env_module_config.get(module)?.get(key)? {
        ConfigValue::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn env_source(present: bool) -> &'static str {
    if present { "env" } else { "none" }
}

/// Salva una riga se la versione è ancora quella letta con `saved`. Senza cambi non scrive né versione né
/// audit (una riga illeggibile si riscrive sempre). `extra` si aggiunge al payload di audit.
#[allow(clippy::too_many_arguments)] // ogni argomento è un dato diverso della stessa scrittura
async fn write_section<S: SectionData>(
    ctx: &RouteCtx,
    section: Section,
    version: i64,
    readable: bool,
    new: &S,
    secrets: &S::Secrets,
    action: &str,
    extra: Option<(&str, Value)>,
) -> Result<(), ApiError> {
    let st = &ctx.state;
    let admin = actor_id(ctx)?;
    let mut tx = locked(st, version, false).await?;
    let changes =
        settings::save_at(&mut tx, &st.config, section, new, secrets, Some(admin)).await.map_err(|e| match e {
            settings::SaveError::Key(e) => no_key(e),
            settings::SaveError::Db(e) => e.into(),
            e => ApiError::internal(e),
        })?;
    if changes.is_empty() && readable {
        tx.rollback().await?;
        return Ok(());
    }
    let mut payload = changes.audit_payload();
    if let Some((key, value)) = extra {
        payload[key] = value;
    }
    audit(&mut tx, ctx, action, None, payload).await?;
    tx.commit().await?;
    st.modules_changed.notify_one();
    Ok(())
}

/// Cancella una riga (si torna all'ambiente), con audit solo se c'era.
async fn remove_section(ctx: &RouteCtx, section: Section, action: &str) -> Result<(), ApiError> {
    let st = &ctx.state;
    let mut tx = st.db.begin().await?;
    if settings::delete(&mut tx, section).await? {
        audit(&mut tx, ctx, action, None, json!({"section": section.as_str()})).await?;
        tx.commit().await?;
        st.modules_changed.notify_one();
    }
    Ok(())
}

// ---- Turnstile ------------------------------------------------------------------------------------------------------

async fn turnstile_view(st: &AppState) -> Result<Value, ApiError> {
    let (stored, _) = snapshot(st).await?;
    let (source, site_key, secret_set, problem, updated_at) = match &stored.turnstile {
        Some(entry) => {
            let (s, set, problem, at) = row_state(entry, |s| s.secret_key.is_some());
            ("web", s.map(|s| s.site_key.clone()), set, problem, at)
        }
        None => {
            let site = st.env_config.turnstile_site_key.clone().filter(|s| !s.is_empty());
            let set = env_str(st, "comments", "turnstile_secret_key").is_some();
            (env_source(set || site.is_some()), site, set, None, None)
        }
    };
    Ok(json!({
        "source": source,
        "site_key": site_key,
        "secret_set": secret_set,
        "can_save": st.config.web_settings_key().is_ok(),
        "module_enabled": st.module_enabled("comments"),
        "problem": problem,
        "updated_at": updated_at,
    }))
}

pub async fn get_turnstile_settings(ctx: RouteCtx) -> Result<Value, ApiError> {
    turnstile_view(&ctx.state).await
}

pub async fn put_turnstile_settings(ctx: RouteCtx, _body: crate::AdminTurnstileIn) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let body = body_map(&ctx.body);
    let site_key = required(&body, "site_key", MAX_SITE_KEY_CHARS)?;
    if !site_key.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) {
        return Err(ApiError::bad_request("`site_key` non valida."));
    }
    let new = TurnstileSettings { site_key: site_key.to_string() };
    let given = given_secret(&body, "secret_key")?;
    st.config.web_settings_key().map_err(no_key)?;
    let (stored, version) = snapshot(st).await?;
    let saved = stored.turnstile.as_ref();
    let secret =
        keep_secret(saved, |old| old.site_key == new.site_key, |s| s.secret_key.as_ref(), given, "secret_key")?;
    let readable = matches!(saved, Some(Ok(settings::Entry { secrets: Ok(_), .. })));
    let secrets = TurnstileSecrets { secret_key: Some(secret) };
    let action = "platform.turnstile_settings_updated";
    write_section(&ctx, Section::Turnstile, version, readable, &new, &secrets, action, None).await?;
    turnstile_view(st).await
}

pub async fn delete_turnstile_settings(ctx: RouteCtx) -> Result<(), ApiError> {
    remove_section(&ctx, Section::Turnstile, "platform.turnstile_settings_deleted").await
}

// ---- SSO ------------------------------------------------------------------------------------------------------------

async fn sso_view(st: &AppState) -> Result<Value, ApiError> {
    let (stored, _) = snapshot(st).await?;
    let providers: Vec<Value> = SsoProvider::ALL
        .into_iter()
        .map(|p| {
            let (source, client_id, secret_set, problem, updated_at) = match stored.sso.get(&p) {
                Some(entry) => {
                    let (s, set, problem, at) = row_state(entry, |s| s.client_secret.is_some());
                    ("web", s.map(|s| s.client_id.clone()), set, problem, at)
                }
                None => {
                    let id = env_str(st, "auth_sso", &format!("{}_client_id", p.name()));
                    let set = env_str(st, "auth_sso", &format!("{}_client_secret", p.name())).is_some();
                    (env_source(set || id.is_some()), id, set, None, None)
                }
            };
            json!({"provider": p.name(), "source": source, "client_id": client_id, "secret_set": secret_set,
                   "problem": problem, "updated_at": updated_at})
        })
        .collect();
    Ok(json!({
        "providers": providers,
        "can_save": st.config.web_settings_key().is_ok(),
        "module_enabled": st.module_enabled("auth_sso"),
    }))
}

fn sso_provider(ctx: &RouteCtx) -> Result<SsoProvider, ApiError> {
    ctx.path
        .get("provider")
        .and_then(|p| SsoProvider::parse(p))
        .ok_or_else(|| ApiError::not_found("Provider sconosciuto."))
}

pub async fn get_sso_settings(ctx: RouteCtx) -> Result<Value, ApiError> {
    sso_view(&ctx.state).await
}

pub async fn put_sso_settings(ctx: RouteCtx, _body: crate::AdminSsoProviderIn) -> Result<Value, ApiError> {
    require_step_up(&ctx).await?;
    let st = &ctx.state;
    let provider = sso_provider(&ctx)?;
    let body = body_map(&ctx.body);
    let new = SsoSettings { client_id: required(&body, "client_id", MAX_CLIENT_ID_CHARS)?.to_string() };
    let given = given_secret(&body, "client_secret")?;
    st.config.web_settings_key().map_err(no_key)?;
    let (stored, version) = snapshot(st).await?;
    let saved = stored.sso.get(&provider);
    let secret =
        keep_secret(saved, |old| old.client_id == new.client_id, |s| s.client_secret.as_ref(), given, "client_secret")?;
    let readable = matches!(saved, Some(Ok(settings::Entry { secrets: Ok(_), .. })));
    let secrets = SsoSecrets { client_secret: Some(secret) };
    let action = "platform.sso_settings_updated";
    write_section(&ctx, Section::Sso(provider), version, readable, &new, &secrets, action, None).await?;
    sso_view(st).await
}

pub async fn delete_sso_settings(ctx: RouteCtx) -> Result<(), ApiError> {
    require_step_up(&ctx).await?;
    let provider = sso_provider(&ctx)?;
    remove_section(&ctx, Section::Sso(provider), "platform.sso_settings_deleted").await
}

// ---- destinazione S3 dei backup -------------------------------------------------------------------------------------

/// La destinazione inviata e il segreto, se presente.
fn parse_backup(body: &JsonMap, env: &StorageConfig) -> Result<(BackupS3Settings, Option<String>), ApiError> {
    let endpoint_url = match optional(body, "endpoint_url", MAX_URL_CHARS)? {
        None => None,
        Some(value) => {
            storage_url("endpoint_url", &value, env.s3.endpoint_url.as_deref())?;
            Some(value.trim_end_matches('/').to_string())
        }
    };
    let region = optional(body, "region", MAX_REGION_CHARS)?;
    if region.as_ref().is_some_and(|r| !r.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))) {
        return Err(ApiError::bad_request("`region` non valida."));
    }
    let new = BackupS3Settings {
        bucket: bucket_name(body, "bucket")?,
        endpoint_url,
        region,
        access_key_id: required(body, "access_key_id", MAX_KEY_ID_CHARS)?.to_string(),
    };
    Ok((new, given_secret(body, "secret_access_key")?))
}

/// Il segreto salvato vale solo per la stessa destinazione e lo stesso identificativo.
fn backup_secret(stored: &Stored, new: &BackupS3Settings, given: Option<String>) -> Result<String, ApiError> {
    keep_secret(
        stored.backup_s3.as_ref(),
        |old| old == new,
        |s| s.secret_access_key.as_ref(),
        given,
        "secret_access_key",
    )
}

/// I dump stanno fuori dai bucket dell'applicazione: due di questi sono leggibili da chiunque. Si
/// confronta solo il nome, perché lo stesso storage può avere più indirizzi.
fn separate_backup_bucket(st: &AppState, bucket: &str) -> Result<(), ApiError> {
    if [&st.config.storage, &st.env_config.storage].into_iter().any(|c| buckets(c).contains(&bucket)) {
        return Err(ApiError::bad_request(
            "`bucket` non può essere un bucket dell'applicazione: i dump potrebbero diventare pubblici.",
        ));
    }
    Ok(())
}

/// `Ok(false)` se l'endpoint non si risolve; gli indirizzi di metadati sono un errore.
async fn backup_destination(env: &StorageConfig, endpoint: Option<&str>) -> Result<bool, ApiError> {
    let Some(endpoint) = endpoint else { return Ok(true) };
    let url = storage_url("endpoint_url", endpoint, env.s3.endpoint_url.as_deref())?;
    let host = url.host_str().unwrap_or_default().trim_start_matches('[').trim_end_matches(']');
    Ok(storage_destination(host, url.port_or_known_default().unwrap_or(443)).await?.is_some())
}

fn backup_s3_config(s: &BackupS3Settings, secret: String) -> S3Config {
    S3Config {
        endpoint_url: s.endpoint_url.clone(),
        region: s.region.clone(),
        access_key_id: Some(s.access_key_id.clone()),
        secret_access_key: Some(secret),
        public_url: None,
    }
}

async fn backup_view(st: &AppState) -> Result<Value, ApiError> {
    let (stored, _) = snapshot(st).await?;
    let env = |key: &str| env_str(st, "backup", key);
    let (source, bucket, endpoint_url, region, access_key_id, secret_set, problem, updated_at) = match &stored.backup_s3
    {
        Some(entry) => {
            let (s, set, problem, at) = row_state(entry, |s| s.secret_access_key.is_some());
            (
                "web",
                s.map(|s| s.bucket.clone()),
                s.and_then(|s| s.endpoint_url.clone()),
                s.and_then(|s| s.region.clone()),
                s.map(|s| s.access_key_id.clone()),
                set,
                problem,
                at,
            )
        }
        // senza bucket il backup è disattivato
        None => (
            env_source(env("s3_bucket").is_some()),
            env("s3_bucket"),
            env("s3_endpoint_url"),
            env("s3_region"),
            env("s3_access_key_id"),
            env("s3_secret_access_key").is_some(),
            None,
            None,
        ),
    };
    Ok(json!({
        "source": source,
        "bucket": bucket,
        // un URL dell'ambiente può contenere credenziali: non si mostrano
        "endpoint_url": endpoint_url.map(|u| without_userinfo(&u)),
        "region": region,
        "access_key_id": access_key_id,
        "secret_set": secret_set,
        "can_save": st.config.web_settings_key().is_ok(),
        "module_enabled": st.module_enabled("backup"),
        "problem": problem,
        "updated_at": updated_at,
        "contains_personal_data": true,
        "notice": BACKUP_NOTICE,
    }))
}

/// `value` senza utente e password; un testo che non è un URL non si mostra.
fn without_userinfo(value: &str) -> Option<String> {
    let mut url = Url::parse(value).ok()?;
    if url.username().is_empty() && url.password().is_none() {
        return Some(value.to_string());
    }
    url.set_username("").ok()?;
    url.set_password(None).ok()?;
    Some(url.to_string())
}

pub async fn get_backup_s3_settings(ctx: RouteCtx) -> Result<Value, ApiError> {
    backup_view(&ctx.state).await
}

pub async fn put_backup_s3_settings(ctx: RouteCtx, _body: crate::AdminBackupS3In) -> Result<Value, ApiError> {
    require_step_up(&ctx).await?;
    let st = &ctx.state;
    let (new, given) = parse_backup(&body_map(&ctx.body), &st.env_config.storage)?;
    st.config.web_settings_key().map_err(no_key)?;
    separate_backup_bucket(st, &new.bucket)?;
    if !backup_destination(&st.env_config.storage, new.endpoint_url.as_deref()).await? {
        return Err(ApiError::bad_request("`endpoint_url` non si risolve."));
    }
    let (stored, version) = snapshot(st).await?;
    let secret = backup_secret(&stored, &new, given)?;
    let readable = matches!(&stored.backup_s3, Some(Ok(settings::Entry { secrets: Ok(_), .. })));
    let secrets = BackupS3Secrets { secret_access_key: Some(secret) };
    // l'audit dice dove vanno i dump da questo momento
    let destination = json!({"endpoint_url": new.endpoint_url, "region": new.region, "bucket": new.bucket});
    let action = "platform.backup_settings_updated";
    let extra = Some(("destination", destination));
    write_section(&ctx, Section::BackupS3, version, readable, &new, &secrets, action, extra).await?;
    backup_view(st).await
}

pub async fn delete_backup_s3_settings(ctx: RouteCtx) -> Result<(), ApiError> {
    require_step_up(&ctx).await?;
    remove_section(&ctx, Section::BackupS3, "platform.backup_settings_deleted").await
}

/// Scrive e cancella un oggetto casuale. Il bucket non viene creato.
async fn backup_probe(config: &S3Config, bucket: &str) -> Result<(), &'static str> {
    let storage = S3Storage::new(config).await;
    let (key, data) = probe_object();
    let written = op("write", storage.put(bucket, &key, data, "text/plain")).await;
    // anche se la scrittura è fallita: un tempo scaduto non dice se l'oggetto esiste
    let removed = remove_probe(&storage, bucket, &key).await;
    written.and(removed)
}

pub async fn test_backup_s3_settings(ctx: RouteCtx, _body: crate::AdminBackupS3TestIn) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let raw = body_map(&ctx.body);
    let submitted = raw.values().any(|v| !v.is_null()) || raw.contains_key("secret_access_key");
    if submitted {
        require_step_up(&ctx).await?;
    }
    let (stored, _) = snapshot(st).await?;
    // destinazione inviata, oppure quella salvata, oppure quella dell'ambiente
    let (source, bucket, config, resolved) = if submitted {
        let (new, given) = parse_backup(&raw, &st.env_config.storage)?;
        separate_backup_bucket(st, &new.bucket)?;
        let resolved = backup_destination(&st.env_config.storage, new.endpoint_url.as_deref()).await?;
        let secret = backup_secret(&stored, &new, given)?;
        ("submitted", new.bucket.clone(), backup_s3_config(&new, secret), resolved)
    } else {
        match &stored.backup_s3 {
            Some(Ok(settings::Entry {
                settings: s,
                secrets: Ok(BackupS3Secrets { secret_access_key: Some(secret) }),
                ..
            })) => {
                let resolved = backup_destination(&st.env_config.storage, s.endpoint_url.as_deref()).await?;
                ("web", s.bucket.clone(), backup_s3_config(s, secret.clone()), resolved)
            }
            Some(_) => {
                return Err(ApiError::conflict(
                    "La destinazione dei backup salvata non è utilizzabile: salvala di nuovo.",
                ));
            }
            None => {
                let env = |key: &str| env_str(st, "backup", key);
                let Some(bucket) = env("s3_bucket") else {
                    return Err(ApiError::conflict("Nessuna destinazione dei backup configurata."));
                };
                let config = S3Config {
                    endpoint_url: env("s3_endpoint_url"),
                    region: env("s3_region"),
                    access_key_id: env("s3_access_key_id"),
                    secret_access_key: env("s3_secret_access_key"),
                    public_url: None,
                };
                ("env", bucket, config, true)
            }
        }
    };
    let outcome = if resolved { backup_probe(&config, &bucket).await } else { Err("dns") };
    let error = outcome.err();
    let mut tx = st.db.begin().await?;
    let payload = json!({"source": source, "ok": error.is_none(), "error": error,
        "destination": {"endpoint_url": config.endpoint_url.as_deref().and_then(without_userinfo),
                        "region": config.region, "bucket": bucket}});
    audit(&mut tx, &ctx, "platform.backup_settings_tested", None, payload).await?;
    tx.commit().await?;
    Ok(json!({"ok": error.is_none(), "error": error, "contains_personal_data": true, "notice": BACKUP_NOTICE}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_link_local_destinations_are_blocked() {
        for ip in ["169.254.169.254", "169.254.0.1", "fe80::1", "::ffff:169.254.169.254"] {
            assert!(link_local(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["127.0.0.1", "10.0.0.1", "192.168.1.1", "::1", "fd00::1", "192.0.2.1"] {
            assert!(!link_local(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn storage_urls_are_https_or_local_http() {
        for ok in ["https://s3.example.com", "http://localhost:9000", "http://127.0.0.1:9000/p", "http://[::1]:9000"] {
            assert!(storage_url("u", ok, None).is_ok(), "{ok}");
        }
        for bad in [
            "http://garage:3900",
            "http://10.0.0.1",
            "ftp://localhost",
            "s3.example.com",
            "https://id:secret@s3.example.com",
            "https://s3.example.com?x=1",
            "https://s3.example.com#x",
        ] {
            assert!(storage_url("u", bad, None).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_environment_s3_origin_is_accepted_over_http_for_the_endpoint_only() {
        let env = Some("http://garage:3900");
        for ok in ["http://garage:3900", "http://GARAGE:3900/", "http://garage:3900/path", "https://s3.example.com"] {
            assert!(storage_url("endpoint_url", ok, env).is_ok(), "{ok}");
        }
        for bad in [
            "http://garage",
            "http://garage:3901",
            "http://garage.example.com:3900",
            "ftp://garage:3900",
            "http://id:secret@garage:3900",
            "http://garage:3900?x=1",
        ] {
            assert!(storage_url("endpoint_url", bad, env).is_err(), "{bad}");
        }
        // un ambiente in `https` non apre l'`http` sullo stesso host
        assert!(storage_url("endpoint_url", "http://garage:3900", Some("https://garage:3900")).is_err());

        let mut config = noct_core::Config::minimal("unused").storage;
        config.s3.endpoint_url = Some("http://garage:3900".into());
        let body = |endpoint: &str, public: Option<&str>| {
            let body = serde_json::json!({"endpoint_url": endpoint, "public_url": public, "access_key_id": "id",
                "bucket_avatars": "avatars", "bucket_content": "content", "bucket_audit": "audit"});
            body.as_object().unwrap().clone()
        };
        let (new, _) = parse_storage(&body("http://garage:3900", Some("https://files.example.com")), &config).unwrap();
        assert!(check_public_origin(&config, &new).is_ok());
        assert!(parse_storage(&body("https://s3.example.com", Some("http://garage:3900")), &config).is_err());
        // l'endpoint come URL pubblico resta soggetto alla regola dell'URL pubblico
        let (new, _) = parse_storage(&body("http://garage:3900", None), &config).unwrap();
        assert!(check_public_origin(&config, &new).is_err());
        config.s3.public_url = Some("http://garage:3900".into());
        assert!(check_public_origin(&config, &new).is_ok());

        let backup =
            serde_json::json!({"bucket": "dumps", "endpoint_url": "http://garage:3900", "access_key_id": "id"});
        let backup = backup.as_object().unwrap();
        assert!(parse_backup(backup, &config).is_ok());
        config.s3.endpoint_url = None;
        assert!(parse_backup(backup, &config).is_err());
    }

    /// Due directory al posto di due storage S3: la guardia confronta configurazioni e dati.
    #[tokio::test]
    async fn the_guard_accepts_only_the_same_data_at_the_same_urls() {
        let base = std::env::temp_dir().join(format!("noct-guard-{}", Uuid::new_v4().simple()));
        let mut config = noct_core::Config::minimal("unused").storage;
        config.backend = StorageBackend::S3;
        let at = |dir: &str, url: &str| LocalStorage::new(base.join(dir), url);
        let current = at("one", "https://files.example.com");
        for b in buckets(&config) {
            current.ensure_bucket(b).await.unwrap();
        }
        current.put(&config.bucket_content, "keep.txt", Bytes::from_static(b"keep"), "text/plain").await.unwrap();
        let check = |new_config: StorageConfig, new: LocalStorage| {
            let (config, current) = (&config, &current);
            async move { same_data((config, current), (&new_config, &new)).await }
        };

        assert_eq!(check(config.clone(), at("one", "https://files.example.com")).await, Ok(()));
        assert_eq!(
            check(config.clone(), at("two", "https://files.example.com")).await,
            Err("different_data"),
            "stessi nomi, altri dati"
        );
        assert_eq!(check(config.clone(), at("one", "https://other.example.com")).await, Err("public_url_changed"));
        for index in 0..3 {
            let mut moved = config.clone();
            *[&mut moved.bucket_avatars, &mut moved.bucket_content, &mut moved.bucket_audit][index] = "other".into();
            assert_eq!(check(moved, at("one", "https://files.example.com")).await, Err("buckets_changed"));
        }
        let local = StorageConfig { backend: StorageBackend::Local, ..config.clone() };
        assert_eq!(check(local, at("one", "https://files.example.com")).await, Err("backend_changed"));

        // i segni di prova non restano e gli oggetti esistenti non si toccano
        let mut left = Vec::new();
        for b in buckets(&config) {
            left.extend(current.list(b, "").await.unwrap());
        }
        assert_eq!(left, ["keep.txt"]);
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[tokio::test]
    async fn anonymous_read_compares_the_content_and_follows_no_redirect() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let serve = |response: &'static str| async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/o", listener.local_addr().unwrap());
            tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let _ = socket.read(&mut [0; 2048]).await.unwrap();
                socket.write_all(response.as_bytes()).await.unwrap();
            });
            url
        };
        let ok = "HTTP/1.1 200 OK\r\ncontent-length: 5\r\nconnection: close\r\n\r\nprobe";
        assert!(anonymous_read(&serve(ok).await, b"probe").await);
        assert!(!anonymous_read(&serve(ok).await, b"other").await);
        let denied = "HTTP/1.1 403 Forbidden\r\ncontent-length: 5\r\nconnection: close\r\n\r\nprobe";
        assert!(!anonymous_read(&serve(denied).await, b"probe").await);
        let moved = "HTTP/1.1 302 Found\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: 0\r\n\r\n";
        assert!(!anonymous_read(&serve(moved).await, b"").await);
    }

    #[tokio::test]
    async fn metadata_addresses_are_never_a_storage() {
        for host in ["169.254.169.254", "::ffff:169.254.169.254", "fe80::1", "fd00:ec2::254"] {
            assert!(storage_destination(host, 443).await.is_err(), "{host}");
        }
        assert!(storage_destination("10.0.0.1", 443).await.is_ok());
    }
}
