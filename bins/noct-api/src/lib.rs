mod metrics_layer;
pub mod monitor;

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{ConnectInfo, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::get,
};
use noct_core::{ApiError, AppState, Config, Registry, Services, StorageBackend, same_smtp, same_storage};
use noct_platform::settings::{self, Section, Stored};
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use tower_http::services::ServeDir;

/// Lettura dell'ambiente, riusata a ogni ricostruzione dopo l'attivazione di un modulo.
pub type EnvFn = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Ogni quanto un processo controlla se lo stato desiderato dei moduli è cambiato (oltre al risveglio
/// immediato dell'API che ha ricevuto la richiesta).
pub const MODULES_POLL: std::time::Duration = std::time::Duration::from_secs(5);
/// Dopo un cambio non applicabile (es. migrazione fallita) si riprova più di rado.
const RELOAD_RETRY: std::time::Duration = std::time::Duration::from_secs(30);
/// Tempo massimo per preparare lo storage salvato dal web: un endpoint muto non deve fermare il processo.
const STORAGE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Tutto ciò che serve a un processo (API o worker) per partire: moduli validati
/// e attivi, database migrato, servizi di infrastruttura connessi.
pub struct Runtime {
    pub registry: Arc<Registry>,
    pub enabled: Vec<usize>,
    pub state: AppState,
    env: EnvFn,
    /// La configurazione del solo ambiente: base di ogni sovrapposizione delle impostazioni web.
    /// Quella effettiva è `state.config`.
    env_config: Config,
    /// La sezione SMTP salvata non è utilizzabile e il processo gira senza invio di posta.
    smtp_unusable: bool,
    /// Versione di `noct_module_state` applicata da questo processo.
    version: i64,
    /// Versione non applicabile e momento prima del quale non la si riprova.
    retry: Option<(i64, std::time::Instant)>,
}

/// Ambiente più impostazioni salvate dal web.
struct Overlay {
    /// La configurazione effettiva. Con una sezione SMTP inutilizzabile `smtp` è `None` (mai il valore
    /// dell'ambiente); con una sezione storage inutilizzabile non va usata (vedi `storage_error`).
    config: Config,
    /// Lo storage viene dal web.
    web_storage: bool,
    smtp_error: Option<String>,
    storage_error: Option<String>,
    /// Le sezioni lette, per sovrapporle alla configurazione dei moduli (`settings::apply_modules`).
    stored: Stored,
}

async fn overlay(pool: &sqlx::PgPool, env_config: &Config) -> Result<Overlay> {
    let mut conn = pool.acquire().await.context("impostazioni salvate")?;
    let stored = match settings::load_all(&mut conn, env_config).await {
        Ok(stored) => stored,
        // tabella non ancora creata (`NOCT_AUTO_MIGRATE=false`): nessuna impostazione salvata
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("42P01") => Stored::default(),
        Err(e) => return Err(e).context("lettura delle impostazioni salvate"),
    };
    let mut config = settings::apply(env_config, &stored);
    let (mut smtp_error, mut storage_error) = (None, None);
    for (section, error) in stored.errors() {
        let name = section.as_str();
        let message = format!(
            "impostazioni `{name}` salvate non utilizzabili: {error}; \
             `noct-ctl settings reset {name}` torna a quelle dell'ambiente"
        );
        match section {
            Section::Smtp => smtp_error = Some(message),
            Section::Storage => storage_error = Some(message),
            // `apply` e `apply_modules` lasciano la funzione disattivata
            Section::Turnstile | Section::Sso(_) | Section::BackupS3 => {
                tracing::error!(error = %message, "funzione disattivata");
            }
        }
    }
    if smtp_error.is_none()
        && stored.smtp.is_some()
        && let Err(e) = Services::build_mailer(config.smtp.as_ref())
    {
        smtp_error = Some(format!(
            "impostazioni `smtp` salvate non utilizzabili: {e}; \
             `noct-ctl settings reset smtp` torna a quelle dell'ambiente"
        ));
    }
    if smtp_error.is_some() {
        config.smtp = None;
    }
    Ok(Overlay { config, web_storage: stored.storage.is_some(), smtp_error, storage_error, stored })
}

/// Prepara lo storage di `config`. Per quello salvato dal web c'è un limite di tempo, e l'errore indica
/// come tornare all'ambiente senza contenere le credenziali (finisce in `last_error`).
async fn storage_service(config: &Config, web: bool) -> Result<Arc<dyn noct_core::storage::Storage>> {
    let build = Services::build_storage(&config.storage);
    if !web {
        return build.await.map_err(anyhow::Error::msg);
    }
    let detail = match tokio::time::timeout(STORAGE_TIMEOUT, build).await {
        Ok(Ok(storage)) => return Ok(storage),
        Ok(Err(e)) => e,
        Err(_) => "tempo scaduto".to_string(),
    };
    // il testo del server può citare le credenziali: nei log senza, altrove per niente
    let s3 = &config.storage.s3;
    let detail = [&s3.secret_access_key, &s3.access_key_id]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
        .fold(detail, |d, v| d.replace(v.as_str(), "[redacted]"));
    tracing::error!(error = %detail, "storage salvato dal web non utilizzabile");
    Err(anyhow::anyhow!(
        "impostazioni `storage` salvate non utilizzabili (endpoint, credenziali o bucket: dettagli nei log); \
         `noct-ctl settings reset storage` torna a quelle dell'ambiente"
    ))
}

/// Moduli da attivare secondo lo stato desiderato: i core più gli opzionali con `enabled`. Alla prima
/// installazione la tabella si semina da `NOCT_MODULES` (o dai default dei manifest).
async fn desired_modules(
    registry: &Registry,
    pool: &sqlx::PgPool,
    seed: Option<&[String]>,
) -> Result<(Vec<usize>, i64)> {
    for m in registry.catalog().iter().filter(|m| !m.is_core()) {
        let on = seed.map_or(m.default_enabled, |s| s.iter().any(|n| n == &m.name));
        sqlx::query("INSERT INTO noct_modules (name, enabled) VALUES ($1, $2) ON CONFLICT (name) DO NOTHING")
            .bind(&m.name)
            .bind(on)
            .execute(pool)
            .await
            .context("stato dei moduli")?;
    }
    sqlx::query("INSERT INTO noct_module_state (id) VALUES (1) ON CONFLICT (id) DO NOTHING").execute(pool).await?;
    let version: i64 = sqlx::query_scalar("SELECT version FROM noct_module_state WHERE id = 1").fetch_one(pool).await?;
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM noct_modules WHERE enabled").fetch_all(pool).await?;
    let known: std::collections::BTreeSet<String> = registry.catalog().into_iter().map(|m| m.name).collect();
    // un modulo che non è più compilato nel binario viene ignorato (e segnalato), non blocca l'avvio
    let (names, unknown): (Vec<_>, Vec<_>) = names.into_iter().partition(|n| known.contains(n));
    if !unknown.is_empty() {
        tracing::warn!(modules = ?unknown, "moduli attivi nel database ma non compilati in questo binario: ignorati");
    }
    let enabled = registry.resolve_enabled(Some(&names)).map_err(|e| anyhow::anyhow!("moduli non attivabili:\n{e}"))?;
    Ok((enabled, version))
}

pub async fn bootstrap(env: EnvFn) -> Result<Runtime> {
    let config = Config::from_env(&|k| env(k)).map_err(anyhow::Error::msg)?;
    let registry =
        Arc::new(Registry::new(noct_bundle::all()).map_err(|e| anyhow::anyhow!("manifest non validi:\n{e}"))?);
    // validazione anticipata della richiesta dell'operatore (nomi sconosciuti, dipendenze)
    if config.modules.is_some() {
        registry
            .resolve_enabled(config.modules.as_deref())
            .map_err(|e| anyhow::anyhow!("moduli non attivabili:\n{e}"))?;
    }

    let pool = PgPoolOptions::new()
        .max_connections(metrics_layer::DB_POOL_MAX)
        .connect(&config.database_url)
        .await
        .context("connessione a Postgres")?;
    let auto_migrate = env("NOCT_AUTO_MIGRATE").as_deref() != Some("false");
    // prima il core (contiene la tabella dello stato dei moduli), poi quanto è voluto
    let core = registry.resolve_enabled(Some(&[])).map_err(|e| anyhow::anyhow!("{e}"))?;
    if auto_migrate {
        registry.migrate(&pool, &core).await.context("migrazioni del core")?;
    }
    let (enabled, version) = desired_modules(&registry, &pool, config.modules.as_deref()).await?;
    if auto_migrate {
        // le migrazioni dei moduli attivi si applicano all'avvio (advisory lock: sicuro con più repliche)
        for m in registry.migrate(&pool, &enabled).await.context("migrazioni")? {
            tracing::info!(module = %m.module, version = m.version, name = %m.name, "migrazione applicata");
        }
    }
    let module_cfg = registry
        .module_configs(&enabled, &|k| env(k))
        .map_err(|e| anyhow::anyhow!("configurazione dei moduli non valida:\n{e}"))?;
    // le impostazioni salvate dal web si leggono dopo le migrazioni e prima di connettere i servizi
    let env_config = config;
    let Overlay { config, web_storage, smtp_error, storage_error, stored } = overlay(&pool, &env_config).await?;
    // mai un ripiego silenzioso sullo storage dell'ambiente: gli oggetti finirebbero altrove
    if let Some(e) = storage_error {
        anyhow::bail!(e);
    }
    if let Some(e) = &smtp_error {
        tracing::error!(error = %e, "invio di posta disattivato");
    }
    let storage = storage_service(&config, web_storage).await.context("servizi di infrastruttura")?;
    let services = Services::connect_with_storage(&config, storage)
        .await
        .map_err(anyhow::Error::msg)
        .context("servizi di infrastruttura")?;
    tracing::info!(
        storage = services.storage.backend(),
        cache = services.cache.backend(),
        bus = services.bus.backend(),
        "servizi connessi"
    );
    tracing::info!(modules = ?registry.names(&enabled), "moduli attivi");
    let state = registry
        .wire(
            &enabled,
            AppState::new(pool, config, services, settings::apply_modules(&module_cfg, &stored))
                .with_env_config(env_config.clone())
                .with_env_module_config(module_cfg),
        )
        .map_err(anyhow::Error::msg)
        .context("collegamento dei moduli")?;
    // hook di avvio dei moduli (validazione della configurazione, provisioning del Super Admin...)
    registry.run_startup(&enabled, &state).await.map_err(anyhow::Error::msg)?;
    let smtp_unusable = smtp_error.is_some();
    Ok(Runtime { registry, enabled, state, env, env_config, smtp_unusable, version, retry: None })
}

impl Runtime {
    /// Se l'amministratore ha cambiato i moduli attivi o le impostazioni salvate, applica il nuovo
    /// stato: migra lo schema, ricostruisce i soli servizi cambiati (storage, mailer) e restituisce il
    /// nuovo `AppState` perché il chiamante scambi router e consumer. Cache e bus restano gli stessi.
    /// `None` se non è cambiato niente o il cambio non è applicabile: in quel caso resta lo stato
    /// precedente, l'errore finisce in `noct_module_state.last_error` e nei log, e la stessa versione
    /// si riprova dopo un po' (una versione nuova subito).
    pub async fn reload_if_changed(&mut self) -> Result<Option<AppState>> {
        let db = self.state.db.clone();
        let version: i64 =
            sqlx::query_scalar("SELECT version FROM noct_module_state WHERE id = 1").fetch_one(&db).await?;
        if version == self.version
            || self.retry.is_some_and(|(failed, until)| failed == version && until > std::time::Instant::now())
        {
            return Ok(None);
        }
        match self.apply(&db).await {
            Ok(state) => {
                self.version = version;
                self.retry = None;
                Ok(state)
            }
            Err(e) => {
                tracing::error!(error = %format!("{e:#}"), "nuova configurazione non applicata");
                // l'errore di una versione superata non copre l'esito di quella nuova
                let _ = sqlx::query("UPDATE noct_module_state SET last_error = $1 WHERE id = 1 AND version = $2")
                    .bind(format!("{e:#}"))
                    .bind(version)
                    .execute(&db)
                    .await;
                self.retry = Some((version, std::time::Instant::now() + RELOAD_RETRY));
                Ok(None)
            }
        }
    }

    /// Costruisce tutto il nuovo stato prima di toccare `self`: un errore lascia il processo com'era.
    /// `None` se moduli e impostazioni effettive sono quelli già in uso.
    async fn apply(&mut self, db: &sqlx::PgPool) -> Result<Option<AppState>> {
        let names: Vec<String> =
            sqlx::query_scalar("SELECT name FROM noct_modules WHERE enabled").fetch_all(db).await?;
        let known: std::collections::BTreeSet<String> = self.registry.catalog().into_iter().map(|m| m.name).collect();
        let names: Vec<String> = names.into_iter().filter(|n| known.contains(n)).collect();
        let enabled =
            self.registry.resolve_enabled(Some(&names)).map_err(|e| anyhow::anyhow!("moduli non attivabili:\n{e}"))?;
        let next = overlay(db, &self.env_config).await?;
        if let Some(e) = next.storage_error {
            anyhow::bail!(e);
        }
        if let Some(e) = &next.smtp_error {
            // già senza posta dall'avvio: l'errore noto non blocca gli altri cambi
            if !self.smtp_unusable {
                anyhow::bail!(e.clone());
            }
            tracing::error!(error = %e, "invio di posta disattivato");
        }
        let modules_changed = enabled != self.enabled;
        let storage_changed = !same_storage(&self.state.config.storage, &next.config.storage);
        let smtp_changed = !same_smtp(self.state.config.smtp.as_ref(), next.config.smtp.as_ref());

        let site_key_changed = self.state.config.turnstile_site_key != next.config.turnstile_site_key;
        // l'ambiente dei moduli si rilegge solo quando cambia l'elenco dei moduli attivi
        let env_module_config = if modules_changed {
            let env = self.env.clone();
            Arc::new(
                self.registry
                    .module_configs(&enabled, &|k| env(k))
                    .map_err(|e| anyhow::anyhow!("configurazione dei moduli non valida:\n{e}"))?,
            )
        } else {
            self.state.env_module_config.clone()
        };
        let module_config = settings::apply_modules(&env_module_config, &next.stored);
        let module_config_changed = *self.state.module_config != module_config;

        let mut applied = None;
        if modules_changed || storage_changed || smtp_changed || site_key_changed || module_config_changed {
            let mut state = self.state.clone();
            if modules_changed {
                self.registry.migrate(db, &enabled).await.context("migrazioni")?;
            }
            state.env_module_config = env_module_config;
            state.module_config = Arc::new(module_config);
            if storage_changed {
                state.services.storage = storage_service(&next.config, next.web_storage).await?;
            }
            if smtp_changed {
                state.services.mailer =
                    Services::build_mailer(next.config.smtp.as_ref()).map_err(anyhow::Error::msg)?;
            }
            state.config = Arc::new(next.config);
            if modules_changed {
                state = self.registry.wire(&enabled, state).map_err(anyhow::Error::msg)?;
                // gli hook di avvio dei soli moduli nuovi
                let added: Vec<usize> = enabled.iter().copied().filter(|i| !self.enabled.contains(i)).collect();
                self.registry.run_startup(&added, &state).await.map_err(anyhow::Error::msg)?;
                tracing::info!(modules = ?self.registry.names(&enabled), "moduli attivi aggiornati");
                self.enabled = enabled;
            }
            if storage_changed || smtp_changed || site_key_changed || module_config_changed {
                tracing::info!(
                    storage = storage_changed,
                    smtp = smtp_changed,
                    turnstile_site_key = site_key_changed,
                    modules_config = module_config_changed,
                    "impostazioni aggiornate"
                );
            }
            self.state = state;
            applied = Some(self.state.clone());
        }
        self.smtp_unusable = next.smtp_error.is_some();
        sqlx::query("UPDATE noct_module_state SET last_error = NULL WHERE id = 1 AND last_error IS NOT NULL")
            .execute(db)
            .await?;
        Ok(applied)
    }
}

/// Router sostituibile a caldo: le richieste in corso terminano sul router vecchio, le nuove vanno
/// sul nuovo, senza fermare il listener.
#[derive(Clone)]
pub struct LiveRouter {
    current: Arc<std::sync::RwLock<Router>>,
}

impl LiveRouter {
    pub fn new(router: Router) -> Self {
        Self { current: Arc::new(std::sync::RwLock::new(router)) }
    }

    pub fn swap(&self, router: Router) {
        *self.current.write().unwrap_or_else(|e| e.into_inner()) = router;
    }

    /// Il router da montare nel server: delega al router corrente a ogni richiesta.
    pub fn service(&self) -> Router {
        let live = self.clone();
        Router::new().fallback_service(tower::service_fn(move |req: Request| {
            let router = live.current.read().unwrap_or_else(|e| e.into_inner()).clone();
            async move { tower::ServiceExt::oneshot(router, req).await }
        }))
    }
}

/// Router completo: rotte di piattaforma (`/health`, `/health/ready`, `/openapi.json`)
/// più quelle dei moduli attivi, tutte sotto `/api/v1`; con lo storage locale anche
/// `/storage/<bucket>` per i soli bucket pubblici.
pub fn app(registry: &Registry, enabled: &[usize], state: AppState) -> Router {
    let openapi = Arc::new(registry.openapi(enabled));
    let platform = Router::new()
        .route("/health", get(health))
        .route("/health/ready", get(ready))
        .route("/openapi.json", get(move || async move { Json(Value::clone(&openapi)) }))
        // token-protected monitoring: kept outside the module routers so it works with the database down
        .nest("/monitor", monitor::router(&state));
    let mut app = Router::new().nest("/api/v1", platform.merge(registry.router(enabled)));
    let storage = &state.config.storage;
    if storage.backend == StorageBackend::Local {
        // il bucket di audit resta privato: non viene mai servito
        for bucket in [&storage.bucket_avatars, &storage.bucket_content] {
            app = app.nest_service(&format!("/storage/{bucket}"), ServeDir::new(storage.local_base_path.join(bucket)));
        }
    }
    let cors = cors_layer(&state.config);
    noct_telemetry::install_recorder();
    metrics_layer::set_build_info(if state.is_solo() { "solo" } else { "platform" });
    // route layer: stores the route template (inside routing); `track` reads it and counts the request
    let inner = app
        .route_layer(middleware::from_fn(metrics_layer::record_route))
        .layer(middleware::from_fn(response_hardening))
        .layer(middleware::from_fn(peer_ip))
        .layer(cors)
        .layer(middleware::from_fn(metrics_layer::track))
        .with_state(state);
    // `/api/v1/spaces...` è l'alias di `/api/v1/blogs...`: la riscrittura avviene prima del routing
    Router::new().fallback_service(tower::service_fn(move |mut req: Request| {
        rewrite_spaces_alias(&mut req);
        let router = inner.clone();
        async move { tower::ServiceExt::oneshot(router, req).await }
    }))
}

/// Riscrive il prefisso `/api/v1/spaces` in `/api/v1/blogs` (path esatto o seguito da `/`),
/// conservando la query.
fn rewrite_spaces_alias(req: &mut Request) {
    const FROM: &str = "/api/v1/spaces";
    const TO: &str = "/api/v1/blogs";
    let uri = req.uri();
    let Some(rest) = uri.path().strip_prefix(FROM).filter(|r| r.is_empty() || r.starts_with('/')) else {
        return;
    };
    let mut pq = format!("{TO}{rest}");
    if let Some(q) = uri.query() {
        pq.push('?');
        pq.push_str(q);
    }
    let mut parts = uri.clone().into_parts();
    if let Ok(pq) = pq.parse() {
        parts.path_and_query = Some(pq);
        if let Ok(new) = axum::http::Uri::from_parts(parts) {
            *req.uri_mut() = new;
        }
    }
}

/// CORS per il frontend nel browser: origini esatte più l'eventuale regex dei sottodomini, con
/// credenziali (il cookie di sessione viaggia con le richieste). Metodi e header si specchiano dalla
/// richiesta di preflight: con le credenziali il `*` non è ammesso.
fn cors_layer(cfg: &Config) -> tower_http::cors::CorsLayer {
    use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, CorsLayer};
    let exact = cfg.cors_origins.clone();
    let pattern = cfg.cors_origin_regex.as_ref().and_then(|r| regex::Regex::new(&format!("^(?:{r})$")).ok());
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            let Ok(origin) = origin.to_str() else { return false };
            exact.iter().any(|o| o == origin) || pattern.as_ref().is_some_and(|p| p.is_match(origin))
        }))
        .allow_credentials(true)
        .allow_methods(AllowMethods::mirror_request())
        .allow_headers(AllowHeaders::mirror_request())
}

/// Responses under `/api/v1/admin/` and `/api/v1/auth/` can carry secrets (generated passwords,
/// tokens): they must never be cached. Files served from `/storage/` (local backend) get
/// `X-Content-Type-Options: nosniff`. Their object keys contain a fresh UUID and are never
/// overwritten, so successful (2xx) and not-modified (304) responses get a one-year immutable
/// cache. Other statuses (404, 416, 5xx) get no `Cache-Control`, so a missing file is never cached.
async fn response_hardening(req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let sensitive = path.starts_with("/api/v1/admin/") || path.starts_with("/api/v1/auth/");
    let storage = path.starts_with("/storage/");
    let mut res = next.run(req).await;
    let status = res.status();
    let headers = res.headers_mut();
    if sensitive {
        headers.insert(axum::http::header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    if storage {
        headers.insert(axum::http::header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        if status.is_success() || status == StatusCode::NOT_MODIFIED {
            headers.insert(
                axum::http::header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
        }
    }
    res
}

/// Scrive l'IP del peer TCP in un header interno, scartando sempre quello eventualmente
/// inviato dal client: è la base del rate limit e dell'audit quando non c'è un proxy fidato.
async fn peer_ip(mut req: Request, next: Next) -> Response {
    req.headers_mut().remove(noct_core::PEER_IP_HEADER);
    let peer = req.extensions().get::<ConnectInfo<std::net::SocketAddr>>().map(|c| c.0.ip().to_string());
    if let Some(ip) = peer.and_then(|ip| HeaderValue::from_str(&ip).ok()) {
        req.headers_mut().insert(noct_core::PEER_IP_HEADER, ip);
    }
    next.run(req).await
}

/// Liveness: il processo risponde e il database è raggiungibile.
async fn health(State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    sqlx::query("SELECT 1").execute(&st.db).await?;
    Ok(Json(json!({ "status": "ok" })))
}

/// Readiness: tutti i servizi da cui dipende il traffico. 503 se uno è giù; i
/// dettagli dell'errore vanno nei log, non nella risposta pubblica.
async fn ready(State(st): State<AppState>) -> (StatusCode, Json<Value>) {
    let mut services = serde_json::Map::new();
    let mut all_ok = true;
    let mut record = |name: &str, backend: &str, result: Result<(), String>| {
        if let Err(e) = &result {
            tracing::warn!(service = name, error = %e, "readiness: servizio non disponibile");
            all_ok = false;
        }
        services.insert(
            name.to_string(),
            json!({ "backend": backend, "status": if result.is_ok() { "ok" } else { "error" } }),
        );
    };
    record(
        "database",
        "postgres",
        sqlx::query("SELECT 1").execute(&st.db).await.map(|_| ()).map_err(|e| e.to_string()),
    );
    for (name, backend, result) in st.services.check().await {
        record(name, backend, result);
    }
    let status = if all_ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
    (status, Json(json!({ "status": if all_ok { "ok" } else { "degraded" }, "services": services })))
}

/// Ciclo di vita di un processo dopo l'avvio: tiene allineati router e consumer allo stato desiderato
/// dei moduli e delle impostazioni finché `shutdown` non scatta, poi ferma i consumer. Lo usano l'API (con un router da
/// scambiare) e il worker (senza).
pub async fn supervise(
    mut rt: Runtime,
    router: Option<LiveRouter>,
    run_background: bool,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let mut background = if run_background {
        Some(rt.registry.start_background(&rt.enabled, &rt.state).await.context("avvio dei consumer")?)
    } else {
        None
    };
    let mut last_sample: Option<std::time::Instant> = None;
    if router.is_some() {
        // started at boot: the API process owns the pool gauges (the worker has its own, T004)
        metrics_layer::start_pool_sampler(rt.state.db.clone());
    }
    loop {
        let changed = rt.state.modules_changed.clone();
        tokio::select! {
            _ = shutdown.changed() => break,
            _ = changed.notified() => {}
            _ = tokio::time::sleep(MODULES_POLL) => {}
        }
        match rt.reload_if_changed().await {
            Ok(Some(state)) => {
                if let Some(r) = &router {
                    r.swap(app(&rt.registry, &rt.enabled, state.clone()));
                }
                if let Some(old) = background.take() {
                    old.stop().await;
                    background =
                        Some(rt.registry.start_background(&rt.enabled, &state).await.context("riavvio dei consumer")?);
                }
            }
            Ok(None) => {}
            Err(e) => tracing::warn!(error = %format!("{e:#}"), "controllo di moduli e impostazioni"),
        }
        // the API process refreshes the monitoring gauges, only when the monitoring endpoint is on
        if router.is_some()
            && rt.state.config.telemetry.monitoring_token.is_some()
            && last_sample.is_none_or(|t| t.elapsed() >= monitor::SAMPLE_EVERY)
        {
            last_sample = Some(std::time::Instant::now());
            let state = rt.state.clone();
            tokio::spawn(async move { monitor::sample(&state).await });
        }
    }
    if let Some(b) = background {
        b.stop().await;
    }
    Ok(())
}

/// Si risolve su SIGINT o SIGTERM (Kubernetes ferma i pod con SIGTERM).
pub async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    tracing::info!("arresto");
}
