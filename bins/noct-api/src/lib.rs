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

/// Reads the environment. Reused on every rebuild after a module is activated.
pub type EnvFn = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// How often a process checks whether the desired module state has changed (besides the
/// immediate wake-up of the API that received the request).
pub const MODULES_POLL: std::time::Duration = std::time::Duration::from_secs(5);
/// After a change that cannot be applied (for example a failed migration), the retry is less frequent.
const RELOAD_RETRY: std::time::Duration = std::time::Duration::from_secs(30);
/// Maximum time to prepare the storage saved from the web: a silent endpoint must not block the process.
const STORAGE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Everything a process (API or worker) needs to start: validated and active modules,
/// migrated database, connected infrastructure services.
pub struct Runtime {
    pub registry: Arc<Registry>,
    pub enabled: Vec<usize>,
    pub state: AppState,
    env: EnvFn,
    /// The environment-only configuration: the base of every web settings overlay.
    /// The effective one is `state.config`.
    env_config: Config,
    /// The saved SMTP section is not usable, so the process runs without sending email.
    smtp_unusable: bool,
    /// Version of `noct_module_state` applied by this process.
    version: i64,
    /// Version that cannot be applied, and the time before which it is not retried.
    retry: Option<(i64, std::time::Instant)>,
}

/// Environment plus the settings saved from the web.
struct Overlay {
    /// The effective configuration. With an unusable SMTP section, `smtp` is `None` (never the
    /// environment value); with an unusable storage section it must not be used (see `storage_error`).
    config: Config,
    /// The storage comes from the web.
    web_storage: bool,
    smtp_error: Option<String>,
    storage_error: Option<String>,
    /// The sections read, to overlay them on the module configuration (`settings::apply_modules`).
    stored: Stored,
}

async fn overlay(pool: &sqlx::PgPool, env_config: &Config) -> Result<Overlay> {
    let mut conn = pool.acquire().await.context("impostazioni salvate")?;
    let stored = match settings::load_all(&mut conn, env_config).await {
        Ok(stored) => stored,
        // table not created yet (`NOCT_AUTO_MIGRATE=false`): no saved setting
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
            // `apply` and `apply_modules` leave the function disabled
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

/// Prepares the storage of `config`. The storage saved from the web has a time limit, and the error explains
/// how to go back to the environment without exposing credentials (it ends in `last_error`).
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
    // the server text can quote credentials: log it without them, and never store them elsewhere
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

/// Modules to activate for the desired state: the core modules plus the optional ones with `enabled`. On the first
/// installation the table is seeded from `NOCT_MODULES` (or from the manifest defaults).
async fn desired_modules(
    registry: &Registry,
    pool: &sqlx::PgPool,
    seed: Option<&[String]>,
    locked: &std::collections::BTreeMap<String, bool>,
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
    // the modules fixed by the environment (`NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED`) win over the web UI:
    // reapplied at every start-up, and the version changes so that the other replicas follow
    let mut changed = Vec::new();
    for (name, on) in locked {
        let n = sqlx::query(
            "UPDATE noct_modules SET enabled = $2, updated_at = now(), updated_by_id = NULL
             WHERE name = $1 AND enabled <> $2",
        )
        .bind(name)
        .bind(on)
        .execute(pool)
        .await
        .context("stato dei moduli")?
        .rows_affected();
        if n > 0 {
            changed.push(format!("{name}={}", if *on { "on" } else { "off" }));
        }
    }
    if !changed.is_empty() {
        tracing::info!(modules = ?changed, "moduli allineati alla configurazione dell'ambiente");
        sqlx::query("UPDATE noct_module_state SET version = version + 1, last_error = NULL WHERE id = 1")
            .execute(pool)
            .await?;
    }
    let version: i64 = sqlx::query_scalar("SELECT version FROM noct_module_state WHERE id = 1").fetch_one(pool).await?;
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM noct_modules WHERE enabled").fetch_all(pool).await?;
    let known: std::collections::BTreeSet<String> = registry.catalog().into_iter().map(|m| m.name).collect();
    // a module that is no longer compiled into the binary is ignored (and reported), it does not block start-up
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
    // early validation of the operator request (unknown names, dependencies)
    if config.modules.is_some() {
        registry
            .resolve_enabled(config.modules.as_deref())
            .map_err(|e| anyhow::anyhow!("moduli non attivabili:\n{e}"))?;
    }

    let locked = noct_core::locked_modules(&registry.catalog(), &config.modules_enabled, &config.modules_disabled)
        .map_err(|e| anyhow::anyhow!("moduli non attivabili: {e}"))?;

    let pool = PgPoolOptions::new()
        .max_connections(metrics_layer::DB_POOL_MAX)
        .connect(&config.database_url)
        .await
        .context("connessione a Postgres")?;
    let auto_migrate = env("NOCT_AUTO_MIGRATE").as_deref() != Some("false");
    // first the core (it contains the module state table), then the requested modules
    let core = registry.resolve_enabled(Some(&[])).map_err(|e| anyhow::anyhow!("{e}"))?;
    if auto_migrate {
        registry.migrate(&pool, &core).await.context("migrazioni del core")?;
    }
    let (enabled, version) = desired_modules(&registry, &pool, config.modules.as_deref(), &locked).await?;
    if auto_migrate {
        // the migrations of the active modules run at start-up (advisory lock: safe with several replicas)
        for m in registry.migrate(&pool, &enabled).await.context("migrazioni")? {
            tracing::info!(module = %m.module, version = m.version, name = %m.name, "migrazione applicata");
        }
    }
    let module_cfg = registry
        .module_configs(&enabled, &|k| env(k))
        .map_err(|e| anyhow::anyhow!("configurazione dei moduli non valida:\n{e}"))?;
    // the settings saved from the web are read after the migrations and before the services are connected
    let env_config = config;
    let Overlay { config, web_storage, smtp_error, storage_error, stored } = overlay(&pool, &env_config).await?;
    // never a silent fallback to the environment storage: the objects would end up somewhere else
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
    // start-up hooks of the modules (configuration validation, Super Admin provisioning...)
    registry.run_startup(&enabled, &state).await.map_err(anyhow::Error::msg)?;
    let smtp_unusable = smtp_error.is_some();
    Ok(Runtime { registry, enabled, state, env, env_config, smtp_unusable, version, retry: None })
}

impl Runtime {
    /// If the administrator changed the active modules or the saved settings, applies the new
    /// state: migrates the schema, rebuilds only the services that changed (storage, mailer) and returns the
    /// new `AppState`, so the caller can swap the router and the consumers. The cache and the bus stay the same.
    /// `None` if nothing changed or the change cannot be applied: in that case the previous state stays, the error
    /// goes to `noct_module_state.last_error` and to the logs, and the same version is retried after a while
    /// (a new version immediately).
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
                // the error of a superseded version does not cover the outcome of the new one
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

    /// Builds the whole new state before touching `self`: an error leaves the process as it was.
    /// `None` if the modules and the effective settings are the ones already in use.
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
            // already without email since start-up: the known error does not block the other changes
            if !self.smtp_unusable {
                anyhow::bail!(e.clone());
            }
            tracing::error!(error = %e, "invio di posta disattivato");
        }
        let modules_changed = enabled != self.enabled;
        let storage_changed = !same_storage(&self.state.config.storage, &next.config.storage);
        let smtp_changed = !same_smtp(self.state.config.smtp.as_ref(), next.config.smtp.as_ref());

        let site_key_changed = self.state.config.turnstile_site_key != next.config.turnstile_site_key;
        // the module environment is reread only when the list of active modules changes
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
                // the start-up hooks of the new modules only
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

/// Hot-swappable router: the requests in progress end on the old router, the new ones go
/// to the new one, without stopping the listener.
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

    /// The router to mount in the server: delegates to the current router on every request.
    pub fn service(&self) -> Router {
        let live = self.clone();
        Router::new().fallback_service(tower::service_fn(move |req: Request| {
            let router = live.current.read().unwrap_or_else(|e| e.into_inner()).clone();
            async move { tower::ServiceExt::oneshot(router, req).await }
        }))
    }
}

/// Path (relative to the content bucket) of a public media object.
static PUBLIC_MEDIA_PATH: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"^/[a-z0-9-]+/userdata/[0-9a-f-]{36}/[0-9a-f-]{36}/media/[0-9A-Za-z.-]+$").expect("regex valida")
});

async fn public_media_only(req: Request, next: Next) -> Response {
    if PUBLIC_MEDIA_PATH.is_match(req.uri().path()) {
        next.run(req).await
    } else {
        axum::response::IntoResponse::into_response(StatusCode::NOT_FOUND)
    }
}

/// Full router: platform routes (`/health`, `/health/ready`, `/openapi.json`)
/// plus those of the active modules, all under `/api/v1`; with the local storage also
/// `/storage/<bucket>` for the public buckets only.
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
        // the audit bucket stays private: it is never served. Of the content bucket only the media of
        // public spaces (`{site}/userdata/{owner}/{blog}/media/{file}`): not the copies of the posts
        // nor the `privdata` area of non-public spaces, served by `/api/v1/media/private/...`
        let avatars = &storage.bucket_avatars;
        app = app.nest_service(&format!("/storage/{avatars}"), ServeDir::new(storage.local_base_path.join(avatars)));
        let content = &storage.bucket_content;
        app = app.nest_service(
            &format!("/storage/{content}"),
            Router::new()
                .fallback_service(ServeDir::new(storage.local_base_path.join(content)))
                .layer(middleware::from_fn(public_media_only)),
        );
    }
    let cors = cors_layer(&state.config);
    noct_telemetry::install_recorder();
    metrics_layer::set_build_info(if state.is_solo() { "solo" } else { "platform" });
    // route layer: stores the route template (inside routing); `track` reads it and counts the request
    let inner = app
        .route_layer(middleware::from_fn(metrics_layer::record_route))
        .layer(middleware::from_fn(response_hardening))
        .layer(middleware::from_fn_with_state(Arc::new(state.config.trusted_proxy_cidrs.clone()), peer_ip))
        .layer(cors)
        .layer(middleware::from_fn(metrics_layer::track))
        // outermost: the request language and `Vary: Accept-Language` cover every response
        .layer(middleware::from_fn(noct_core::i18n::middleware))
        .with_state(state);
    // `/api/v1/spaces...` is an alias of `/api/v1/blogs...`: the rewrite happens before routing
    Router::new().fallback_service(tower::service_fn(move |mut req: Request| {
        rewrite_spaces_alias(&mut req);
        let router = inner.clone();
        async move { tower::ServiceExt::oneshot(router, req).await }
    }))
}

/// Rewrites the `/api/v1/spaces` prefix to `/api/v1/blogs` (exact path or followed by `/`),
/// keeping the query.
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

/// CORS for the frontend in the browser: exact origins, the optional subdomain regex and the
/// verified personal domains of the Spaces ([`noct_core::origins`]), with credentials (the session cookie travels with the requests). Methods and headers are mirrored from the
/// preflight request: with credentials, `*` is not allowed.
fn cors_layer(cfg: &Config) -> tower_http::cors::CorsLayer {
    use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, CorsLayer};
    let exact = cfg.cors_origins.clone();
    let pattern = cfg.cors_origin_regex.as_ref().and_then(|r| regex::Regex::new(&format!("^(?:{r})$")).ok());
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            let Ok(origin) = origin.to_str() else { return false };
            exact.iter().any(|o| o == origin)
                || pattern.as_ref().is_some_and(|p| p.is_match(origin))
                || noct_core::origins::is_extra(origin)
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

/// Writes the IP of the TCP peer into an internal header, always discarding the one possibly
/// sent by the client: it is the basis of the rate limit and of the audit when there is no trusted proxy.
/// `X-Forwarded-For` is kept only when the peer is in `NOCT_TRUSTED_PROXY_CIDRS`: a client that reaches
/// the API port directly cannot forge its address for the rate limits, the audit or the monitor allowlist.
async fn peer_ip(State(trusted): State<Arc<Vec<noct_core::Cidr>>>, mut req: Request, next: Next) -> Response {
    strip_untrusted_forwarding(&trusted, &mut req);
    next.run(req).await
}

fn strip_untrusted_forwarding(trusted: &[noct_core::Cidr], req: &mut Request) {
    req.headers_mut().remove(noct_core::PEER_IP_HEADER);
    let peer = req.extensions().get::<ConnectInfo<std::net::SocketAddr>>().map(|c| c.0.ip());
    // without connection info (in-process calls in tests) there is no peer to judge: headers stay as they are
    if let Some(peer) = peer {
        if !noct_core::is_trusted_proxy(trusted, peer) {
            req.headers_mut().remove("x-forwarded-for");
        }
        if let Ok(ip) = HeaderValue::from_str(&peer.to_string()) {
            req.headers_mut().insert(noct_core::PEER_IP_HEADER, ip);
        }
    }
}

/// Liveness: the process responds and the database is reachable.
async fn health(State(st): State<AppState>) -> Result<Json<Value>, ApiError> {
    sqlx::query("SELECT 1").execute(&st.db).await?;
    Ok(Json(json!({ "status": "ok" })))
}

/// Readiness: all the services the traffic depends on. 503 if one is down; the
/// error details go to the logs, not to the public response.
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

/// Lifecycle of a process after start-up: keeps the routers and the consumers aligned with the desired state
/// of the modules and settings until `shutdown` fires, then stops the consumers. The API (with a router to
/// swap) and the worker (without one) use it.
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

/// Resolves on SIGINT or SIGTERM (Kubernetes stops the pods with SIGTERM).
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

#[cfg(test)]
mod peer_tests {
    use super::*;

    fn req(peer: &str, xff: &str) -> Request {
        let mut r = Request::builder()
            .header("x-forwarded-for", xff)
            .header(noct_core::PEER_IP_HEADER, "6.6.6.6")
            .body(axum::body::Body::empty())
            .unwrap();
        r.extensions_mut().insert(ConnectInfo::<std::net::SocketAddr>(format!("{peer}:4000").parse().unwrap()));
        r
    }

    #[test]
    fn forwarded_for_is_dropped_unless_the_peer_is_a_trusted_proxy() {
        let trusted = noct_core::default_trusted_proxy_cidrs();
        // a client reaching the port directly: its header is ignored, the peer is the address
        let mut r = req("203.0.113.9", "6.6.6.6");
        strip_untrusted_forwarding(&trusted, &mut r);
        assert!(r.headers().get("x-forwarded-for").is_none());
        assert_eq!(r.headers()[noct_core::PEER_IP_HEADER], "203.0.113.9");
        assert_eq!(noct_core::client_ip(r.headers(), 1).as_deref(), Some("203.0.113.9"));
        // the ingress controller in the cluster network: the header is kept
        let mut r = req("10.42.0.7", "6.6.6.6, 198.51.100.4");
        strip_untrusted_forwarding(&trusted, &mut r);
        assert_eq!(noct_core::client_ip(r.headers(), 1).as_deref(), Some("198.51.100.4"));
        // an empty list trusts no peer
        let mut r = req("10.42.0.7", "198.51.100.4");
        strip_untrusted_forwarding(&[], &mut r);
        assert_eq!(noct_core::client_ip(r.headers(), 1).as_deref(), Some("10.42.0.7"));
    }
}
