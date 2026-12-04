use crate::{AdminSections, Config, Extensions, LoginGates, ModuleInfo, PersonalDataProviders, RateLimiter, Services};
use noct_manifest::ConfigValue;
use sqlx::PgPool;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Stato condiviso da tutti gli handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    /// La configurazione del solo ambiente, senza le impostazioni salvate dal web: ciò a cui si torna
    /// cancellandole. [`AppState::config`] è quella effettiva.
    pub env_config: Arc<Config>,
    pub services: Services,
    pub limiter: RateLimiter,
    /// Configurazione risolta di ogni modulo attivo: modulo → chiave → valore.
    pub module_config: Arc<BTreeMap<String, BTreeMap<String, ConfigValue>>>,
    /// La configurazione dei moduli del solo ambiente, senza le impostazioni salvate dal web (come
    /// [`AppState::env_config`]).
    pub env_module_config: Arc<BTreeMap<String, BTreeMap<String, ConfigValue>>>,
    /// Estensioni di blog e post dei moduli attivi.
    pub extensions: Extensions,
    /// Gate del login dei moduli attivi (sfida MFA...).
    pub login_gates: LoginGates,
    /// Fornitori di dati personali dei moduli attivi (esportazione e cancellazione dell'account).
    pub personal_data: PersonalDataProviders,
    /// Sezioni di amministrazione dei moduli attivi (panoramica e impostazioni di piattaforma).
    pub admin_sections: AdminSections,
    /// Tutti i moduli compilati nel binario (attivi o no).
    pub catalog: Arc<Vec<ModuleInfo>>,
    /// Svegliato quando lo stato desiderato dei moduli cambia: il supervisore del processo lo legge
    /// subito invece di aspettare il prossimo giro.
    pub modules_changed: Arc<tokio::sync::Notify>,
    /// Nomi dei moduli attivi: un modulo che legge dati di un altro opzionale (conteggi dei
    /// commenti, filtro per categoria) controlla qui che sia attivo.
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

    /// La configurazione dell'ambiente, quando quella passata a [`new`](Self::new) ha già le
    /// impostazioni salvate dal web.
    pub fn with_env_config(mut self, env_config: Config) -> Self {
        self.env_config = Arc::new(env_config);
        self
    }

    /// La configurazione dei moduli dell'ambiente, quando quella passata a [`new`](Self::new) ha già le
    /// impostazioni salvate dal web.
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

    /// Valore testuale della configurazione di un modulo attivo (vuoto = non impostato).
    pub fn module_config_str(&self, module: &str, key: &str) -> Option<&str> {
        match self.module_config.get(module)?.get(key)? {
            ConfigValue::String(s) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    /// Chiave segreta del captcha Turnstile: quella di piattaforma (ambiente o impostazioni web), che vale
    /// anche con il modulo `comments` spento; in mancanza, il valore del modulo (stessa origine).
    pub fn captcha_secret(&self) -> Option<&str> {
        self.config
            .turnstile_secret_key
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.module_config_str("comments", "turnstile_secret_key"))
    }

    /// Endpoint di verifica del captcha (`None` = quello di Cloudflare).
    pub fn captcha_verify_url(&self) -> Option<&str> {
        self.config
            .turnstile_verify_url
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.module_config_str("comments", "turnstile_verify_url"))
    }

    /// Valore booleano della configurazione di un modulo.
    pub fn module_flag(&self, module: &str, key: &str) -> Option<bool> {
        match self.module_config.get(module)?.get(key)? {
            ConfigValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn module_enabled(&self, name: &str) -> bool {
        self.modules.contains(name)
    }

    /// `true` quando l'istanza gira in modalità `solo` (`auth.deployment_mode = "solo"`).
    /// Il default, `platform`, e il valore non impostato danno `false`.
    pub fn is_solo(&self) -> bool {
        self.module_config_str("auth", "deployment_mode") == Some("solo")
    }

    /// Registra le estensioni dei moduli attivi (vedi [`Registry::extensions`](crate::Registry::extensions)).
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

    /// Stato di test: pool pigro (nessuna connessione reale), servizi in memoria.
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
