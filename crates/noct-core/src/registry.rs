use crate::{AppState, Background, ConsumerDef, EntityExtension, Extensions, StartupFuture};
use axum::Router;
use noct_manifest::{
    ConfigValue, Issues, Kind, Manifest, Sources, openapi, resolve_config, topological_order, validate_registry,
};
use noct_migrate::{AppliedMigration, Migration, MigrationError, ModuleMigrations};
use serde_json::Value;
use sqlx::PgPool;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// A module compiled into the binary, as `noct-codegen` emits it.
#[derive(Clone, Copy)]
pub struct ModuleDef {
    pub name: &'static str,
    pub module_toml: &'static str,
    pub api_toml: Option<&'static str>,
    pub db_toml: Option<&'static str>,
    pub lock_json: Option<&'static str>,
    pub migrations: &'static [Migration<'static>],
    pub router: fn() -> Router<AppState>,
    /// Event and job consumers declared in `module.toml`, bound to their handlers.
    pub consumers: fn(AppState) -> Vec<ConsumerDef>,
    /// The module `startup::run` (if declared in `[lifecycle]`), otherwise a no-op.
    pub startup: fn(AppState) -> StartupFuture,
    /// Blog/post extensions declared in `[lifecycle] extensions` (otherwise none).
    pub extensions: fn() -> Vec<Arc<dyn EntityExtension>>,
    /// Login gates declared in `[lifecycle] login_gates` (otherwise none).
    pub login_gates: fn() -> Vec<Arc<dyn crate::LoginGate>>,
    /// Personal data providers declared in `[lifecycle] personal_data` (otherwise none).
    pub personal_data: fn() -> Vec<Arc<dyn crate::PersonalData>>,
    /// Administration sections declared in `[lifecycle] admin_sections` (otherwise none).
    pub admin_sections: fn() -> Vec<Arc<dyn crate::AdminSection>>,
    /// Source directory of the module (for development tools only).
    pub source_dir: &'static str,
}

struct Entry {
    def: ModuleDef,
    manifest: Manifest,
}

/// Set of the compiled modules, already validated against each other, in dependency order.
pub struct Registry {
    entries: Vec<Entry>,
}

impl Registry {
    /// Parses and validates each manifest and the relations between modules; it also reports
    /// as an error the drift between `db.toml` and `schema.lock.json`.
    pub fn new(defs: Vec<ModuleDef>) -> Result<Registry, Issues> {
        let mut issues = Issues::default();
        let mut entries = Vec::new();
        for def in defs {
            match Manifest::parse(Sources {
                module: def.module_toml,
                api: def.api_toml,
                db: def.db_toml,
                lock: def.lock_json,
            }) {
                Ok(manifest) => {
                    if let Some(drift) = manifest.drift() {
                        issues.push(
                            manifest.name(),
                            "schema.lock.json",
                            format!("{drift}: eseguire `noct-ctl migrate generate`"),
                        );
                    }
                    entries.push(Entry { def, manifest });
                }
                Err(e) => issues.0.extend(e.0),
            }
        }
        if !issues.is_empty() {
            return Err(issues);
        }
        let refs: Vec<&Manifest> = entries.iter().map(|e| &e.manifest).collect();
        validate_registry(&refs)?;
        let order = topological_order(&refs).expect("cicli già esclusi da validate_registry");
        let mut slots: Vec<Option<Entry>> = entries.into_iter().map(Some).collect();
        let entries = order.into_iter().map(|i| slots[i].take().expect("indice unico")).collect();
        Ok(Registry { entries })
    }

    /// Compiled modules, in dependency order.
    pub fn manifests(&self) -> Vec<&Manifest> {
        self.entries.iter().map(|e| &e.manifest).collect()
    }

    pub fn defs(&self) -> Vec<&ModuleDef> {
        self.entries.iter().map(|e| &e.def).collect()
    }

    /// Indexes of the modules to activate: the core ones, plus `requested` (or, if `None`, the
    /// optional ones with `default_enabled`). Each dependency must be active.
    pub fn resolve_enabled(&self, requested: Option<&[String]>) -> Result<Vec<usize>, Issues> {
        let mut issues = Issues::default();
        let known: BTreeSet<&str> = self.entries.iter().map(|e| e.manifest.name()).collect();
        if let Some(req) = requested {
            for name in req {
                if !known.contains(name.as_str()) {
                    issues.push(
                        name,
                        "NOCT_MODULES",
                        format!(
                            "modulo sconosciuto (disponibili: {})",
                            known.iter().copied().collect::<Vec<_>>().join(", ")
                        ),
                    );
                }
            }
        }
        let enabled: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                let m = &e.manifest.module.module;
                m.kind == Kind::Core
                    || match requested {
                        Some(req) => req.iter().any(|r| r == &m.name),
                        None => m.default_enabled,
                    }
            })
            .map(|(i, _)| i)
            .collect();
        let names: BTreeSet<&str> = enabled.iter().map(|&i| self.entries[i].manifest.name()).collect();
        for &i in &enabled {
            let m = &self.entries[i].manifest;
            for req in &m.module.module.requires {
                if !names.contains(req.as_str()) {
                    issues.push(m.name(), "module.toml", format!("richiede il modulo `{req}`, che non è attivo"));
                }
            }
        }
        issues.into_result(enabled)
    }

    /// Resolved configuration (env → default) of the active modules.
    pub fn module_configs(
        &self,
        enabled: &[usize],
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<BTreeMap<String, BTreeMap<String, ConfigValue>>, Issues> {
        let mut issues = Issues::default();
        let mut out = BTreeMap::new();
        for &i in enabled {
            let m = &self.entries[i].manifest;
            match resolve_config(&m.module, env) {
                Ok(cfg) => {
                    out.insert(m.name().to_string(), cfg);
                }
                Err(e) => issues.0.extend(e.0),
            }
        }
        issues.into_result(out)
    }

    pub fn migration_sets(&self, enabled: &[usize]) -> Vec<ModuleMigrations<'_>> {
        enabled
            .iter()
            .map(|&i| ModuleMigrations { module: self.entries[i].def.name, migrations: self.entries[i].def.migrations })
            .collect()
    }

    pub async fn migrate(&self, pool: &PgPool, enabled: &[usize]) -> Result<Vec<AppliedMigration>, MigrationError> {
        noct_migrate::apply(pool, &self.migration_sets(enabled)).await
    }

    /// Router of the active modules (without the `/api/v1` prefix).
    pub fn router(&self, enabled: &[usize]) -> Router<AppState> {
        enabled.iter().fold(Router::new(), |r, &i| r.merge((self.entries[i].def.router)()))
    }

    /// Runs the startup hooks of the active modules, in dependency order. Call it
    /// after the migrations and only once per API process.
    pub async fn run_startup(&self, enabled: &[usize], state: &AppState) -> Result<(), String> {
        for &i in enabled {
            let def = &self.entries[i].def;
            (def.startup)(state.clone()).await.map_err(|e| format!("avvio del modulo `{}`: {e}", def.name))?;
        }
        Ok(())
    }

    /// Starts the outbox relay and the consumers of the active modules (in the API process or in a worker).
    pub async fn start_background(
        &self,
        enabled: &[usize],
        state: &AppState,
    ) -> Result<Background, noct_bus::BusError> {
        let mut consumers = Vec::new();
        for &i in enabled {
            for def in (self.entries[i].def.consumers)(state.clone()) {
                tracing::info!(module = def.module, consumer = %def.spec.name, subject = %def.spec.subject, "consumer avviato");
                consumers.push(state.services.bus.consume(def.spec, def.handler).await?);
            }
        }
        Ok(Background::start(state, consumers, self.schedules(enabled)))
    }

    /// Periodic jobs of the active modules.
    pub fn schedules(&self, enabled: &[usize]) -> Vec<crate::Schedule> {
        let mut out = Vec::new();
        for &i in enabled {
            let m = &self.entries[i].manifest;
            for (job, spec) in &m.module.jobs {
                if let Some(every) = spec.schedule.as_deref().and_then(noct_manifest::parse_duration) {
                    out.push(crate::Schedule {
                        name: format!("{}.{job}", m.name()),
                        subject: spec.subject.clone(),
                        every_secs: every,
                    });
                }
            }
        }
        out
    }

    /// Login gates of the active modules.
    pub fn login_gates(&self, enabled: &[usize]) -> crate::LoginGates {
        crate::LoginGates::new(enabled.iter().flat_map(|&i| (self.entries[i].def.login_gates)()).collect())
    }

    /// Personal data providers. Those of the active modules always count. Those of the compiled
    /// but disabled modules are wrapped in `IfApplied`: they work only if the module migrations
    /// are applied, because the rows of a disabled module stay in the database (GDPR art. 15, 17, 20).
    pub fn personal_data(&self, enabled: &[usize]) -> crate::PersonalDataProviders {
        let mut list: Vec<Arc<dyn crate::PersonalData>> = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            let providers = (e.def.personal_data)();
            if enabled.contains(&i) {
                list.extend(providers);
            } else if !e.def.migrations.is_empty() {
                let required = e.def.migrations.len() as i64;
                list.extend(
                    providers
                        .into_iter()
                        .map(|inner| Arc::new(IfApplied { inner, required }) as Arc<dyn crate::PersonalData>),
                );
            }
        }
        crate::PersonalDataProviders::new(list)
    }

    /// Administration sections of the active modules.
    pub fn admin_sections(&self, enabled: &[usize]) -> crate::AdminSections {
        crate::AdminSections::new(enabled.iter().flat_map(|&i| (self.entries[i].def.admin_sections)()).collect())
    }

    /// Attaches to the state everything that depends on the active modules (extensions, login gates,
    /// personal data, administration sections, list of names). One single point for the startup, for
    /// tests, and for the rebuild after a hot activation of a module.
    pub fn wire(&self, enabled: &[usize], state: AppState) -> Result<AppState, String> {
        let extensions = self.extensions(enabled)?;
        Ok(state
            .with_extensions(extensions)
            .with_login_gates(self.login_gates(enabled))
            .with_personal_data(self.personal_data(enabled))
            .with_admin_sections(self.admin_sections(enabled))
            .with_catalog(self.catalog())
            .with_modules(self.names(enabled)))
    }

    /// All compiled modules, with type and dependencies.
    pub fn catalog(&self) -> Vec<crate::ModuleInfo> {
        self.entries
            .iter()
            .map(|e| {
                let m = &e.manifest.module.module;
                crate::ModuleInfo {
                    name: m.name.clone(),
                    version: m.version.clone(),
                    kind: if m.kind == Kind::Core { "core" } else { "optional" }.to_string(),
                    description: m.description.clone().unwrap_or_default(),
                    requires: m.requires.clone(),
                    default_enabled: m.default_enabled,
                }
            })
            .collect()
    }

    /// Names of the active modules.
    pub fn names(&self, enabled: &[usize]) -> Vec<String> {
        enabled.iter().map(|&i| self.entries[i].manifest.name().to_string()).collect()
    }

    /// Blog and post extensions of the active modules.
    pub fn extensions(&self, enabled: &[usize]) -> Result<Extensions, String> {
        Extensions::new(enabled.iter().flat_map(|&i| (self.entries[i].def.extensions)()).collect())
    }

    pub fn openapi(&self, enabled: &[usize]) -> Value {
        let manifests: Vec<&Manifest> = enabled.iter().map(|&i| &self.entries[i].manifest).collect();
        openapi(&manifests, "Notturni API", env!("CARGO_PKG_VERSION"))
    }
}

/// Provider of a disabled module: it exports and deletes only if all its migrations are
/// recorded as applied (otherwise the tables do not exist and the query would fail the
/// deletion transaction).
struct IfApplied {
    inner: Arc<dyn crate::PersonalData>,
    required: i64,
}

const APPLIED_SQL: &str = "SELECT count(*) FROM noct_migrations WHERE module = $1";

#[async_trait::async_trait]
impl crate::PersonalData for IfApplied {
    fn module(&self) -> &'static str {
        self.inner.module()
    }

    async fn export(&self, st: &AppState, user_id: uuid::Uuid) -> Result<crate::JsonMap, crate::ApiError> {
        let n: i64 = sqlx::query_scalar(APPLIED_SQL).bind(self.module()).fetch_one(&st.db).await?;
        if n < self.required {
            return Ok(crate::JsonMap::new());
        }
        self.inner.export(st, user_id).await
    }

    async fn erase(
        &self,
        conn: &mut sqlx::PgConnection,
        st: &AppState,
        user_id: uuid::Uuid,
    ) -> Result<Vec<crate::StoredObject>, crate::ApiError> {
        let n: i64 = sqlx::query_scalar(APPLIED_SQL).bind(self.module()).fetch_one(&mut *conn).await?;
        if n < self.required {
            return Ok(Vec::new());
        }
        self.inner.erase(conn, st, user_id).await
    }
}
