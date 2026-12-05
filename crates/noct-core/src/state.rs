use crate::{AdminSections, Config, Extensions, LoginGates, ModuleInfo, PersonalDataProviders, RateLimiter, Services};
use noct_manifest::ConfigValue;
use sqlx::PgPool;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// State shared by all handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    /// The environment-only configuration, without the settings saved from the web: what the
    /// app returns to when they are deleted. [`AppState::config`] is the effective one.
    pub env_config: Arc<Config>,
    pub services: Services,
    pub limiter: RateLimiter,
    /// Resolved configuration of each active module: module → key → value.
    pub module_config: Arc<BTreeMap<String, BTreeMap<String, ConfigValue>>>,
    /// The module configuration of the environment only, without the settings saved from the web (as
    /// [`AppState::env_config`]).
    pub env_module_config: Arc<BTreeMap<String, BTreeMap<String, ConfigValue>>>,
    /// Blog and post extensions of the active modules.
    pub extensions: Extensions,
    /// Login gates of the active modules (MFA challenge...).
    pub login_gates: LoginGates,
    /// Personal data providers of the active modules (account export and deletion).
    pub personal_data: PersonalDataProviders,
    /// Administration sections of the active modules (overview and platform settings).
    pub admin_sections: AdminSections,
    /// All modules compiled into the binary (active or not).
    pub catalog: Arc<Vec<ModuleInfo>>,
    /// Woken up when the desired state of the modules changes: the process supervisor reads it
    /// at once instead of waiting for the next cycle.
    pub modules_changed: Arc<tokio::sync::Notify>,
    /// Names of the active modules: a module that reads data of another optional module (comment
    /// counts, category filter) checks here that it is active.
    pub modules: Arc<BTreeSet<String>>,
}

impl AppState {
    pub fn new(
        db: PgPool,
        config: Config,
        services: Services,
        module_config: BTreeMap<String, BTreeMap<String, ConfigValue>>,
    ) -> Self {
        let limiter = RateLimiter::new(services.cache.clone());
        let config = Arc::new(config);
        let module_config = Arc::new(module_config);
        Self {
            db,
            env_config: config.clone(),
            config,
            services,
            limiter,
            env_module_config: module_config.clone(),
            module_config,
            extensions: Extensions::default(),
            login_gates: LoginGates::default(),
            personal_data: PersonalDataProviders::default(),
            admin_sections: AdminSections::default(),
            catalog: Arc::new(Vec::new()),
            modules_changed: Arc::new(tokio::sync::Notify::new()),
            modules: Arc::new(BTreeSet::new()),
        }
    }

    /// The environment configuration, when the one passed to [`new`](Self::new) already has the
    /// settings saved from the web.
    pub fn with_env_config(mut self, env_config: Config) -> Self {
        self.env_config = Arc::new(env_config);
        self
    }

    /// The module configuration of the environment, when the one passed to [`new`](Self::new) already has the
    /// settings saved from the web.
    pub fn with_env_module_config(mut self, env: BTreeMap<String, BTreeMap<String, ConfigValue>>) -> Self {
        self.env_module_config = Arc::new(env);
        self
    }

    pub fn with_login_gates(mut self, gates: LoginGates) -> Self {
        self.login_gates = gates;
        self
    }

    pub fn with_personal_data(mut self, providers: PersonalDataProviders) -> Self {
        self.personal_data = providers;
        self
    }

    pub fn with_admin_sections(mut self, sections: AdminSections) -> Self {
        self.admin_sections = sections;
        self
    }

    pub fn with_catalog(mut self, catalog: Vec<ModuleInfo>) -> Self {
        self.catalog = Arc::new(catalog);
        self
    }

    pub fn with_modules(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.modules = Arc::new(names.into_iter().collect());
        self
    }

    /// Text value of the configuration of an active module (empty = not set).
    pub fn module_config_str(&self, module: &str, key: &str) -> Option<&str> {
        match self.module_config.get(module)?.get(key)? {
            ConfigValue::String(s) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    /// Turnstile captcha secret key: the platform one (environment or web settings), which applies
    /// even with the `comments` module off; if missing, the module value (same origin).
    pub fn captcha_secret(&self) -> Option<&str> {
        self.config
            .turnstile_secret_key
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.module_config_str("comments", "turnstile_secret_key"))
    }

    /// Captcha verification endpoint (`None` = the Cloudflare one).
    pub fn captcha_verify_url(&self) -> Option<&str> {
        self.config
            .turnstile_verify_url
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.module_config_str("comments", "turnstile_verify_url"))
    }

    /// Boolean value of the configuration of a module.
    pub fn module_flag(&self, module: &str, key: &str) -> Option<bool> {
        match self.module_config.get(module)?.get(key)? {
            ConfigValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn module_enabled(&self, name: &str) -> bool {
        self.modules.contains(name)
    }

    /// `true` when the instance runs in `solo` mode (`auth.deployment_mode = "solo"`).
    /// The default, `platform`, and an unset value give `false`.
    pub fn is_solo(&self) -> bool {
        self.module_config_str("auth", "deployment_mode") == Some("solo")
    }

    /// Registers the extensions of the active modules (see [`Registry::extensions`](crate::Registry::extensions)).
    pub fn with_extensions(mut self, extensions: Extensions) -> Self {
        self.extensions = extensions;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Services};
    use noct_bus::MemoryBus;
    use noct_cache::MemoryCache;
    use noct_http::{Moderation, Revalidator};
    use noct_mail::NotConfiguredMailer;
    use noct_storage::LocalStorage;

    /// Test state: lazy pool (no real connection), in-memory services.
    fn state_with_deployment_mode(mode: Option<&str>) -> AppState {
        let cfg = Config::minimal("postgres://x@127.0.0.1:1/x");
        let services = Services {
            storage: Arc::new(LocalStorage::new(std::env::temp_dir(), "http://localhost.invalid")),
            cache: Arc::new(MemoryCache::default()),
            bus: Arc::new(MemoryBus::default()),
            mailer: Arc::new(NotConfiguredMailer),
            revalidate: Revalidator::new(cfg.frontend_revalidate_url.clone(), cfg.revalidate_secret.clone()),
            moderation: Moderation::new(cfg.moderation_service_url.clone()),
        };
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect_lazy("postgres://x@127.0.0.1:1/x")
            .expect("pool pigro");
        let mut module_cfg = BTreeMap::new();
        if let Some(mode) = mode {
            let auth = BTreeMap::from([("deployment_mode".to_string(), ConfigValue::String(mode.to_string()))]);
            module_cfg.insert("auth".to_string(), auth);
        }
        AppState::new(pool, cfg, services, module_cfg)
    }

    #[tokio::test]
    async fn is_solo_only_for_solo_deployment_mode() {
        assert!(state_with_deployment_mode(Some("solo")).is_solo());
        assert!(!state_with_deployment_mode(Some("platform")).is_solo());
        assert!(!state_with_deployment_mode(Some("")).is_solo());
        assert!(!state_with_deployment_mode(None).is_solo(), "non impostato = platform");
    }
}
