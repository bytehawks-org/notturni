use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleFile {
    pub module: ModuleMeta,
    #[serde(default)]
    pub config: BTreeMap<String, ConfigField>,
    #[serde(default)]
    pub events: Events,
    #[serde(default)]
    pub jobs: BTreeMap<String, JobSpec>,
    #[serde(default)]
    pub lifecycle: Lifecycle,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lifecycle {
    /// The module defines `startup::run(AppState)`, run at startup after the migrations.
    #[serde(default)]
    pub startup: bool,
    /// The module defines `extensions::all()` with the `EntityExtension` of blog/post.
    #[serde(default)]
    pub extensions: bool,
    #[serde(default)]
    /// The module defines `gates::all()` with the `LoginGate` that can stop a login
    /// riuscito (es. sfida MFA).
    pub login_gates: bool,
    #[serde(default)]
    /// The module defines `personal_data::all()` with the `PersonalData` that expose and delete
    /// the personal data of the user (`gdpr` module).
    pub personal_data: bool,
    #[serde(default)]
    /// The module defines `admin_sections::all()` with the `AdminSection` that add counters
    /// to the overview and platform settings to `/admin/config`.
    pub admin_sections: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleMeta {
    pub name: String,
    pub version: String,
    pub kind: Kind,
    #[serde(default)]
    pub default_enabled: bool,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Always active, cannot be disabled; it cannot depend on optional modules.
    Core,
    Optional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfigType {
    String,
    Int,
    Bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigField {
    #[serde(rename = "type")]
    pub ty: ConfigType,
    pub env: String,
    #[serde(default)]
    pub default: Option<toml::Value>,
    /// Never logged nor exposed.
    #[serde(default)]
    pub secret: bool,
    /// Without variable or default the value is simply absent.
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Events {
    #[serde(default)]
    pub subscribes: Vec<String>,
    #[serde(default)]
    pub publishes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobSpec {
    pub subject: String,
    #[serde(default = "default_max_deliver")]
    pub max_deliver: u32,
    #[serde(default)]
    pub backoff: Vec<String>,
    /// Interval (`1m`, `1h`, `1d`) at which the scheduler enqueues the job. Only one replica per
    /// interval enqueues it (see `noct_schedules`); the consumer is the normal one of the job.
    #[serde(default)]
    pub schedule: Option<String>,
}

fn default_max_deliver() -> u32 {
    5
}
