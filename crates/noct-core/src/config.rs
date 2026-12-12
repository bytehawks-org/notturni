use noct_mail::{SmtpConfig, SmtpSecurity};
use noct_security::secrets;
use noct_storage::S3Config;
use std::{fmt, path::PathBuf};

/// Minimum length, in characters, of the dedicated key used to store secrets from the web settings.
pub const MIN_SECRETS_KEY_CHARS: usize = 32;

/// Minimum length, in characters, of the optional salt `NOCT_SECRETS_SALT`.
pub const MIN_SECRETS_SALT_CHARS: usize = 16;
/// Minimum length of `NOCT_MONITORING_TOKEN` (`openssl rand -hex 32` gives 64).
pub const MIN_MONITORING_TOKEN_CHARS: usize = 32;

/// Why the web settings cannot store secrets. The messages never contain the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SecretsKeyError {
    #[error("NOCT_SECRETS_KEY non impostata")]
    Missing,
    #[error("NOCT_SECRETS_KEY troppo corta: servono almeno {MIN_SECRETS_KEY_CHARS} caratteri")]
    TooShort,
    #[error("NOCT_SECRETS_KEY è un valore d'esempio: generane uno con `openssl rand -base64 32`")]
    Placeholder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageBackend {
    S3,
    Local,
}

#[derive(Clone)]
pub struct StorageConfig {
    pub backend: StorageBackend,
    pub s3: S3Config,
    pub local_base_path: PathBuf,
    /// Prefix that the browser uses to reach the files of the local backend.
    pub local_public_url: String,
    pub bucket_avatars: String,
    pub bucket_content: String,
    pub bucket_audit: String,
}

/// Replaces a sensitive value in `Debug` output: it only says whether one is set.
fn redacted<T>(value: &Option<T>) -> Option<&'static str> {
    value.as_ref().map(|_| REDACTED)
}

const REDACTED: &str = "[redacted]";

/// Written by hand so that the S3 credentials are not printed.
impl fmt::Debug for StorageConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { backend, s3, local_base_path, local_public_url, bucket_avatars, bucket_content, bucket_audit } =
            self;
        let S3Config { endpoint_url, region, access_key_id, secret_access_key, public_url } = s3;
        f.debug_struct("StorageConfig")
            .field("backend", backend)
            .field("s3.endpoint_url", endpoint_url)
            .field("s3.region", region)
            .field("s3.access_key_id", &redacted(access_key_id))
            .field("s3.secret_access_key", &redacted(secret_access_key))
            .field("s3.public_url", public_url)
            .field("local_base_path", local_base_path)
            .field("local_public_url", local_public_url)
            .field("bucket_avatars", bucket_avatars)
            .field("bucket_content", bucket_content)
            .field("bucket_audit", bucket_audit)
            .finish()
    }
}

/// Like the `Debug` of `SmtpConfig`, without user and password.
struct RedactedSmtp<'a>(&'a SmtpConfig);

impl fmt::Debug for RedactedSmtp<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let SmtpConfig { host, port, user, password, security, connect_addr, from } = self.0;
        f.debug_struct("SmtpConfig")
            .field("host", host)
            .field("port", port)
            .field("user", &redacted(user))
            .field("password", &redacted(password))
            .field("security", security)
            .field("connect_addr", connect_addr)
            .field("from", from)
            .finish()
    }
}

/// Caps on open federation links. A link counts whatever its direction; zero allows none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FederationLimits {
    /// All links of a platform (`NOCT_FEDERATION_MAX_LINKS`).
    pub max_links: u32,
    /// Links of a platform with platforms (`NOCT_FEDERATION_MAX_PLATFORM_LINKS`).
    pub max_platform_links: u32,
    /// Links of a platform with solo installations (`NOCT_FEDERATION_MAX_SOLO_LINKS`).
    pub max_solo_links: u32,
    /// Platforms that a solo installation joins (`NOCT_FEDERATION_MAX_JOINS`).
    pub max_joins: u32,
}

impl Default for FederationLimits {
    fn default() -> Self {
        Self { max_links: 10, max_platform_links: 5, max_solo_links: 5, max_joins: 5 }
    }
}

/// Log output format (`NOCT_LOG_FORMAT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogFormat {
    #[default]
    Text,
    Json,
}

/// An IP network in CIDR notation (`192.168.0.0/16`, `fd00::/8`). A bare address means a single host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    network: std::net::IpAddr,
    prefix: u8,
}

impl Cidr {
    /// Parses `addr` or `addr/prefix`; the host bits are masked off.
    pub fn parse(raw: &str) -> Result<Cidr, String> {
        let raw = raw.trim();
        let (addr, prefix) = match raw.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (raw, None),
        };
        let ip: std::net::IpAddr = addr.parse().map_err(|_| format!("invalid CIDR `{raw}`"))?;
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => max,
            Some(p) => p.parse::<u8>().ok().filter(|p| *p <= max).ok_or_else(|| format!("invalid CIDR `{raw}`"))?,
        };
        Ok(Cidr { network: mask(ip, prefix), prefix })
    }

    /// True when `ip` falls inside the network (an IPv4-mapped IPv6 address counts as IPv4).
    pub fn contains(&self, ip: std::net::IpAddr) -> bool {
        let ip = match ip {
            std::net::IpAddr::V6(v6) => v6.to_ipv4_mapped().map(std::net::IpAddr::V4).unwrap_or(ip),
            v4 => v4,
        };
        ip.is_ipv4() == self.network.is_ipv4() && mask(ip, self.prefix) == self.network
    }
}

/// Comma-separated CIDRs; blanks are skipped, so an empty value is an empty list.
pub fn parse_cidr_list(raw: &str) -> Result<Vec<Cidr>, String> {
    raw.split(',').map(str::trim).filter(|s| !s.is_empty()).map(Cidr::parse).collect()
}

/// Loopback, RFC 1918, CGNAT (RFC 6598) and IPv6 ULA/loopback: the networks where an ingress
/// controller or a sidecar proxy normally lives.
pub fn default_trusted_proxy_cidrs() -> Vec<Cidr> {
    parse_cidr_list("127.0.0.0/8,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,100.64.0.0/10,::1/128,fc00::/7")
        .expect("static CIDR list")
}

/// True when the TCP peer may send `X-Forwarded-For`.
pub fn is_trusted_proxy(cidrs: &[Cidr], peer: std::net::IpAddr) -> bool {
    cidrs.iter().any(|c| c.contains(peer))
}

fn mask(ip: std::net::IpAddr, prefix: u8) -> std::net::IpAddr {
    use std::net::IpAddr;
    let keep = |bits: u32, total: u32| if bits == 0 { 0u128 } else { (!0u128 >> (128 - total)) << (total - bits) };
    match ip {
        IpAddr::V4(v4) => IpAddr::V4(std::net::Ipv4Addr::from(u32::from(v4) & (keep(prefix as u32, 32) as u32))),
        IpAddr::V6(v6) => IpAddr::V6(std::net::Ipv6Addr::from(u128::from(v6) & keep(prefix as u32, 128))),
    }
}

/// Monitoring and telemetry settings (`NOCT_LOG_FORMAT`, the monitoring and OpenTelemetry variables,
/// `NOCT_WORKER_METRICS_ADDR`). The token is a secret and `Debug` never prints it.
#[derive(Clone, PartialEq)]
pub struct TelemetryConfig {
    pub log_format: LogFormat,
    /// Bearer token for the metrics endpoint; `None` = no token configured.
    pub monitoring_token: Option<String>,
    /// Networks allowed to read the metrics endpoint; empty = no network restriction.
    pub monitoring_allowed_cidrs: Vec<Cidr>,
    /// OTLP endpoint; `None` = trace export off.
    pub otel_endpoint: Option<String>,
    /// Service name override; `None` = the binary's own default.
    pub otel_service_name: Option<String>,
    /// Share of traces sampled, 0.0..=1.0.
    pub otel_sample_ratio: f64,
    /// Listen address of the worker metrics endpoint; `None` = off.
    pub worker_metrics_addr: Option<String>,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            log_format: LogFormat::Text,
            monitoring_token: None,
            monitoring_allowed_cidrs: Vec::new(),
            otel_endpoint: None,
            otel_service_name: None,
            otel_sample_ratio: 0.1,
            worker_metrics_addr: None,
        }
    }
}

impl fmt::Debug for TelemetryConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            log_format,
            monitoring_token,
            monitoring_allowed_cidrs,
            otel_endpoint,
            otel_service_name,
            otel_sample_ratio,
            worker_metrics_addr,
        } = self;
        f.debug_struct("TelemetryConfig")
            .field("log_format", log_format)
            .field("monitoring_token", &redacted(monitoring_token))
            .field("monitoring_allowed_cidrs", monitoring_allowed_cidrs)
            .field("otel_endpoint", otel_endpoint)
            .field("otel_service_name", otel_service_name)
            .field("otel_sample_ratio", otel_sample_ratio)
            .field("worker_metrics_addr", worker_metrics_addr)
            .finish()
    }
}

#[allow(clippy::field_reassign_with_default)]
impl TelemetryConfig {
    /// Reads the monitoring variables; an empty value counts as unset.
    pub fn from_env(env: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let get = |k: &str| env(k).filter(|v| !v.trim().is_empty());
        let mut t = Self::default();
        t.log_format = match get("NOCT_LOG_FORMAT").map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            None | Some("text") => LogFormat::Text,
            Some("json") => LogFormat::Json,
            Some(other) => return Err(format!("NOCT_LOG_FORMAT non valido: `{other}` (text | json)")),
        };
        // the value is trimmed: a trailing newline from a secret file must not become part of the token
        t.monitoring_token = get("NOCT_MONITORING_TOKEN").map(|v| v.trim().to_string());
        if let Some(tok) = &t.monitoring_token {
            if is_placeholder_secret(tok) {
                return Err("NOCT_MONITORING_TOKEN is an example placeholder: set a random value".into());
            }
            if tok.chars().count() < MIN_MONITORING_TOKEN_CHARS {
                return Err(format!(
                    "NOCT_MONITORING_TOKEN too short: at least {MIN_MONITORING_TOKEN_CHARS} characters required"
                ));
            }
        }
        if let Some(v) = get("NOCT_MONITORING_ALLOWED_CIDRS") {
            t.monitoring_allowed_cidrs = v
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| Cidr::parse(s).map_err(|e| format!("NOCT_MONITORING_ALLOWED_CIDRS: {e}")))
                .collect::<Result<_, _>>()?;
        }
        t.otel_endpoint = get("NOCT_OTEL_ENDPOINT");
        t.otel_service_name = get("NOCT_OTEL_SERVICE_NAME");
        if let Some(v) = get("NOCT_OTEL_SAMPLE_RATIO") {
            t.otel_sample_ratio = v
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|r| (0.0..=1.0).contains(r))
                .ok_or_else(|| format!("NOCT_OTEL_SAMPLE_RATIO non valido: `{v}` (0.0..=1.0)"))?;
        }
        t.worker_metrics_addr = get("NOCT_WORKER_METRICS_ADDR");
        if let Some(a) = &t.worker_metrics_addr {
            a.parse::<std::net::SocketAddr>()
                .map_err(|_| format!("NOCT_WORKER_METRICS_ADDR non valido: `{a}` (ip:porta)"))?;
        }
        Ok(t)
    }
}

/// Platform configuration read from the environment (prefix `NOCT_`).
/// The configuration of each module is declared in its `module.toml`.
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    /// `None` = the modules with `default_enabled = true`; `Some` = explicit list.
    pub modules: Option<Vec<String>>,
    /// Optional modules always on (`NOCT_MODULES_ENABLED`): reapplied at every start-up, locked in the web UI.
    pub modules_enabled: Vec<String>,
    /// Optional modules always off (`NOCT_MODULES_DISABLED`): reapplied at every start-up, locked in the web UI.
    pub modules_disabled: Vec<String>,
    /// HMAC secret of the JWTs (the OTPs derive from it too): at least 32 bytes, never an example value.
    pub jwt_secret: String,
    pub jwt_access_ttl_minutes: i64,
    /// Dedicated key of the secrets at rest (`NOCT_SECRETS_KEY`). `None` = the secrets are encrypted with a
    /// key derived from the JWT secret. Never printed by `Debug`.
    pub secrets_key: Option<String>,
    /// Optional salt of the dedicated key (`NOCT_SECRETS_SALT`): it applies only together with `secrets_key`.
    /// Changing or removing it makes the secrets encrypted with it unreadable. Never printed by `Debug`.
    pub secrets_salt: Option<String>,
    /// How many trusted proxies sit in front of the API (Traefik = 1). The client IP is read
    /// from the N-th value *from the right* of `X-Forwarded-For`; 0 ignores the header and uses the IP of the peer.
    pub trusted_proxies: usize,
    /// Networks whose TCP peers may send `X-Forwarded-For` (`NOCT_TRUSTED_PROXY_CIDRS`). A request from
    /// any other peer has the header removed, so a client that reaches the API port directly cannot
    /// forge its address. Default: loopback and private networks (where an ingress controller runs).
    pub trusted_proxy_cidrs: Vec<Cidr>,
    pub storage: StorageConfig,
    /// Without Redis the counters and locks live in memory (one process only).
    pub redis_url: Option<String>,
    /// Without NATS the bus is in memory (one process only, no persistence).
    pub nats_url: Option<String>,
    pub nats_prefix: String,
    /// Without SMTP the sends fail explicitly.
    pub smtp: Option<SmtpConfig>,
    /// Runs the outbox relay and the consumers inside the API process (default: yes
    /// if there is no NATS, because otherwise nobody would run them).
    pub worker_inline: bool,
    /// Per-blog subdomains enabled (`NOCT_SUBDOMAINS_ENABLED`, default yes). It informs only the frontend and
    /// the admin panel: the backend does not change behavior.
    pub subdomains_enabled: bool,
    /// First component of the path of the objects in storage (`{site_slug}/userdata/...`).
    pub site_slug: String,
    /// Public origin of the API (`NOCT_API_PUBLIC_URL`, fallback `NOCT_SITE_URL`): base of the URLs of
    /// the private media. Empty = relative URLs (`/api/v1/...`), valid when the Ingress serves the API
    /// on the same origin as the site.
    pub api_public_url: String,
    /// Frontend cache invalidation (both values are required, otherwise it is off).
    pub frontend_revalidate_url: Option<String>,
    pub revalidate_secret: Option<String>,
    /// Image moderation service; absent = no classification.
    pub moderation_service_url: Option<String>,
    /// Public domain of the instance (`NOCT_INSTANCE_FQDN`): base of the links in emails, of the
    /// federation identifiers, and the email domain of the verification seal.
    pub instance_fqdn: String,
    /// DNS server (`NOCT_DNS_SERVER`, `ip` or `ip:port`; unset = system resolver) of the federation TXT
    /// lookups. The `custom_domains` module reads the same variable through its own configuration.
    pub dns_server: Option<String>,
    /// Caps on federation links (see [`FederationLimits`]).
    pub federation_limits: FederationLimits,
    /// Origins allowed for browser calls (CORS, `NOCT_CORS_ORIGINS`, comma separated).
    pub cors_origins: Vec<String>,
    /// Extra wildcard origins (`NOCT_CORS_ORIGIN_REGEX`), for the per-blog subdomains that cannot be
    /// listed in advance; the match is on the whole origin.
    pub cors_origin_regex: Option<String>,
    /// Public site key of Cloudflare Turnstile (`NOCT_TURNSTILE_SITE_KEY`): the frontend uses it to
    /// show the captcha on comments open to everyone and in the reader registration.
    pub turnstile_site_key: Option<String>,
    /// Turnstile secret key (`NOCT_TURNSTILE_SECRET_KEY`, or the one saved from the web). It lives at the
    /// platform level: reader registration uses it even with the `comments` module off.
    pub turnstile_secret_key: Option<String>,
    /// Turnstile verification endpoint (`NOCT_TURNSTILE_VERIFY_URL`); empty = the Cloudflare one.
    pub turnstile_verify_url: Option<String>,
    /// Experimental features active on this instance (`NOCT_EXPERIMENTAL_FEATURES`, values from
    /// [`EXPERIMENTAL_FEATURES`]). Normally empty: whoever installs the platform chooses to enable them.
    pub experimental_features: Vec<String>,
    /// Log format, metrics access and trace export.
    pub telemetry: TelemetryConfig,
}

/// Written by hand so that secrets and credentials are not printed (including those inside the service URLs). The
/// destructuring is exhaustive: a new field does not compile until it is added here.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            database_url: _,
            bind_addr,
            modules,
            modules_enabled,
            modules_disabled,
            jwt_secret: _,
            jwt_access_ttl_minutes,
            secrets_key,
            secrets_salt,
            trusted_proxies,
            trusted_proxy_cidrs,
            storage,
            redis_url,
            nats_url,
            nats_prefix,
            smtp,
            worker_inline,
            subdomains_enabled,
            site_slug,
            api_public_url,
            frontend_revalidate_url,
            revalidate_secret,
            moderation_service_url,
            instance_fqdn,
            dns_server,
            federation_limits,
            cors_origins,
            cors_origin_regex,
            turnstile_site_key,
            turnstile_secret_key,
            turnstile_verify_url,
            experimental_features,
            telemetry,
        } = self;
        f.debug_struct("Config")
            .field("database_url", &REDACTED)
            .field("bind_addr", bind_addr)
            .field("modules", modules)
            .field("modules_enabled", modules_enabled)
            .field("modules_disabled", modules_disabled)
            .field("jwt_secret", &REDACTED)
            .field("jwt_access_ttl_minutes", jwt_access_ttl_minutes)
            .field("secrets_key", &redacted(secrets_key))
            .field("secrets_salt", &redacted(secrets_salt))
            .field("trusted_proxies", trusted_proxies)
            .field("trusted_proxy_cidrs", trusted_proxy_cidrs)
            .field("storage", storage)
            .field("redis_url", &redacted(redis_url))
            .field("nats_url", &redacted(nats_url))
            .field("nats_prefix", nats_prefix)
            .field("smtp", &smtp.as_ref().map(RedactedSmtp))
            .field("worker_inline", worker_inline)
            .field("subdomains_enabled", subdomains_enabled)
            .field("site_slug", site_slug)
            .field("api_public_url", api_public_url)
            .field("frontend_revalidate_url", frontend_revalidate_url)
            .field("revalidate_secret", &redacted(revalidate_secret))
            .field("moderation_service_url", moderation_service_url)
            .field("instance_fqdn", instance_fqdn)
            .field("dns_server", dns_server)
            .field("federation_limits", federation_limits)
            .field("cors_origins", cors_origins)
            .field("cors_origin_regex", cors_origin_regex)
            .field("turnstile_site_key", turnstile_site_key)
            .field("turnstile_secret_key", &redacted(turnstile_secret_key))
            .field("turnstile_verify_url", turnstile_verify_url)
            .field("experimental_features", experimental_features)
            .field("telemetry", telemetry)
            .finish()
    }
}

/// Known experimental features: `wiki` and `docs` enable the creation of Spaces of that type
/// (and the choice of the related display mode).
pub const EXPERIMENTAL_FEATURES: &[&str] = &["wiki", "docs"];

/// Parses the comma separated list of `NOCT_EXPERIMENTAL_FEATURES`; an unknown name is an
/// error (a typo must not leave the feature off silently).
pub fn parse_experimental_features(raw: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for name in raw.split(',').map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()) {
        if !EXPERIMENTAL_FEATURES.contains(&name.as_str()) {
            return Err(format!(
                "NOCT_EXPERIMENTAL_FEATURES: funzione sconosciuta `{name}` (ammesse: {})",
                EXPERIMENTAL_FEATURES.join(", ")
            ));
        }
        if !out.contains(&name) {
            out.push(name);
        }
    }
    Ok(out)
}

impl Config {
    /// The key with which the web settings encrypt the secrets: only the dedicated one, at least
    /// [`MIN_SECRETS_KEY_CHARS`] characters long and different from the placeholders of the example files. It never falls back
    /// to the JWT secret.
    pub fn web_settings_key(&self) -> Result<[u8; 32], SecretsKeyError> {
        let key = self.secrets_key.as_deref().filter(|k| !k.is_empty()).ok_or(SecretsKeyError::Missing)?;
        if is_placeholder_secret(key) {
            return Err(SecretsKeyError::Placeholder);
        }
        if key.chars().count() < MIN_SECRETS_KEY_CHARS {
            return Err(SecretsKeyError::TooShort);
        }
        Ok(self.dedicated_key(key))
    }

    /// The keys used to read the secrets saved from the web: the one of [`Self::web_settings_key`] and, with
    /// a salt, the one without salt for the rows saved before. Never the one derived from the JWT.
    pub fn web_settings_open_keys(&self) -> Result<Vec<[u8; 32]>, SecretsKeyError> {
        let mut keys = vec![self.web_settings_key()?];
        if self.secrets_salt.is_some() {
            keys.push(secrets::derive_key(self.secrets_key.as_deref(), &self.jwt_secret));
        }
        Ok(keys)
    }

    /// The keys of the secrets at rest that allow the fallback to the JWT (TOTP, Git credentials), in
    /// order of preference: the first one encrypts, the others read the previous values. `module_key` is the
    /// dedicated key declared by a module, used if `secrets_key` is missing.
    pub fn at_rest_keys(&self, module_key: Option<&str>) -> Vec<[u8; 32]> {
        let dedicated = self.secrets_key.as_deref().or(module_key).filter(|k| !k.is_empty());
        let mut keys = Vec::new();
        if let Some(key) = dedicated {
            keys.push(self.dedicated_key(key));
            if self.secrets_salt.is_some() {
                keys.push(secrets::derive_key(Some(key), &self.jwt_secret));
            }
        }
        keys.push(secrets::derive_key(None, &self.jwt_secret));
        keys
    }

    /// The key of the new values encrypted with the dedicated key `key`.
    fn dedicated_key(&self, key: &str) -> [u8; 32] {
        match self.secrets_salt.as_deref() {
            Some(salt) => secrets::derive_salted_key(key, salt),
            None => secrets::derive_key(Some(key), &self.jwt_secret),
        }
    }

    pub fn feature_enabled(&self, name: &str) -> bool {
        self.experimental_features.iter().any(|f| f == name)
    }

    /// Minimal configuration, all local and in memory: for tests and first trials.
    pub fn minimal(database_url: impl Into<String>) -> Config {
        Config {
            database_url: database_url.into(),
            bind_addr: "127.0.0.1:8000".into(),
            modules: None,
            modules_enabled: Vec::new(),
            modules_disabled: Vec::new(),
            // for tests and local trials only: `from_env` always requires NOCT_JWT_SECRET
            jwt_secret: "segreto-di-test-NON-usare-in-produzione-0123456789".into(),
            jwt_access_ttl_minutes: 15,
            secrets_key: None,
            secrets_salt: None,
            trusted_proxies: 1,
            trusted_proxy_cidrs: default_trusted_proxy_cidrs(),
            storage: StorageConfig {
                backend: StorageBackend::Local,
                s3: S3Config::default(),
                local_base_path: PathBuf::from("./data/storage"),
                local_public_url: "http://localhost:8000/storage".into(),
                bucket_avatars: "avatars".into(),
                bucket_content: "notturni-content".into(),
                bucket_audit: "notturni-audit".into(),
            },
            redis_url: None,
            nats_url: None,
            nats_prefix: "noct".into(),
            smtp: None,
            worker_inline: true,
            subdomains_enabled: true,
            site_slug: "notturni".into(),
            api_public_url: String::new(),
            frontend_revalidate_url: None,
            revalidate_secret: None,
            moderation_service_url: None,
            instance_fqdn: "notturni.eu".into(),
            dns_server: None,
            federation_limits: FederationLimits::default(),
            cors_origins: vec!["http://localhost:3000".into()],
            cors_origin_regex: None,
            turnstile_site_key: None,
            turnstile_secret_key: None,
            turnstile_verify_url: None,
            experimental_features: Vec::new(),
            telemetry: TelemetryConfig::default(),
        }
    }

    /// Only the database URL (`NOCT_DATABASE_URL` or `NOCT_POSTGRES_*`): for the
    /// tools that need neither secrets nor other services.
    pub fn database_url_from_env(env: &dyn Fn(&str) -> Option<String>) -> Result<String, String> {
        let get = |k: &str| env(k).filter(|v| !v.is_empty());
        if let Some(url) = get("NOCT_DATABASE_URL") {
            return Ok(url);
        }
        // same names as the current stack (compose.yaml / .env)
        let user =
            get("NOCT_POSTGRES_USER").ok_or("manca NOCT_DATABASE_URL (oppure NOCT_POSTGRES_USER/PASSWORD/DB)")?;
        let password = get("NOCT_POSTGRES_PASSWORD").unwrap_or_default();
        let host = get("NOCT_POSTGRES_HOST").unwrap_or_else(|| "localhost".into());
        let port = get("NOCT_POSTGRES_PORT").unwrap_or_else(|| "5432".into());
        let db = get("NOCT_POSTGRES_DB").ok_or("manca NOCT_POSTGRES_DB")?;
        Ok(format!("postgres://{user}:{password}@{host}:{port}/{db}"))
    }

    pub fn from_env(env: &dyn Fn(&str) -> Option<String>) -> Result<Config, String> {
        let get = |k: &str| env(k).filter(|v| !v.is_empty());
        let flag = |k: &str| get(k).map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"));
        let database_url = Self::database_url_from_env(env)?;
        let mut cfg = Config::minimal(database_url);
        cfg.bind_addr = get("NOCT_BIND_ADDR").unwrap_or_else(|| "0.0.0.0:8000".into());
        let list = |k: &str| -> Vec<String> {
            get(k)
                .map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
                .unwrap_or_default()
        };
        cfg.modules = get("NOCT_MODULES").map(|_| list("NOCT_MODULES"));
        cfg.modules_enabled = list("NOCT_MODULES_ENABLED");
        cfg.modules_disabled = list("NOCT_MODULES_DISABLED");
        if let Some(both) = cfg.modules_enabled.iter().find(|m| cfg.modules_disabled.contains(m)) {
            return Err(format!("modulo `{both}` presente sia in NOCT_MODULES_ENABLED sia in NOCT_MODULES_DISABLED"));
        }
        cfg.jwt_secret = get("NOCT_JWT_SECRET").ok_or("manca NOCT_JWT_SECRET (almeno 32 byte casuali)")?;
        if cfg.jwt_secret.len() < 32 {
            return Err("NOCT_JWT_SECRET troppo corto: servono almeno 32 byte".into());
        }
        if is_placeholder_secret(&cfg.jwt_secret) {
            return Err(
                "NOCT_JWT_SECRET è il valore d'esempio di .env.example: generane uno con `openssl rand -base64 48`"
                    .into(),
            );
        }
        if let Some(v) = get("NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES") {
            cfg.jwt_access_ttl_minutes =
                v.parse().ok().filter(|n| *n > 0).ok_or("NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES non valido")?;
        }
        cfg.secrets_key = get("NOCT_SECRETS_KEY");
        cfg.secrets_salt = get("NOCT_SECRETS_SALT");
        // the messages never repeat the value
        if let Some(salt) = &cfg.secrets_salt {
            if cfg.secrets_key.is_none() {
                return Err("NOCT_SECRETS_SALT richiede anche NOCT_SECRETS_KEY".into());
            }
            if is_placeholder_secret(salt) {
                return Err(
                    "NOCT_SECRETS_SALT è un valore d'esempio: generane uno con `openssl rand -base64 24`".into()
                );
            }
            if salt.chars().count() < MIN_SECRETS_SALT_CHARS {
                return Err(format!(
                    "NOCT_SECRETS_SALT troppo corto: servono almeno {MIN_SECRETS_SALT_CHARS} caratteri"
                ));
            }
        }
        if let Some(v) = get("NOCT_TRUSTED_PROXIES") {
            cfg.trusted_proxies = v.parse().map_err(|_| format!("NOCT_TRUSTED_PROXIES non valido: `{v}`"))?;
        }
        if let Some(v) = get("NOCT_TRUSTED_PROXY_CIDRS") {
            cfg.trusted_proxy_cidrs = parse_cidr_list(&v).map_err(|e| format!("NOCT_TRUSTED_PROXY_CIDRS: {e}"))?;
        }

        let st = &mut cfg.storage;
        st.backend = match get("NOCT_STORAGE_BACKEND").as_deref() {
            None | Some("localstorage") => StorageBackend::Local,
            Some("s3") => StorageBackend::S3,
            Some(other) => return Err(format!("NOCT_STORAGE_BACKEND non valido: `{other}` (s3 | localstorage)")),
        };
        st.s3 = S3Config {
            endpoint_url: get("NOCT_S3_ENDPOINT_URL"),
            region: get("NOCT_S3_REGION"),
            access_key_id: get("NOCT_S3_ACCESS_KEY_ID"),
            secret_access_key: get("NOCT_S3_SECRET_ACCESS_KEY"),
            public_url: get("NOCT_S3_PUBLIC_URL"),
        };
        if let Some(v) = get("NOCT_LOCAL_STORAGE_BASE_PATH") {
            st.local_base_path = PathBuf::from(v);
        }
        if let Some(v) = get("NOCT_LOCAL_STORAGE_PUBLIC_URL") {
            st.local_public_url = v;
        }
        if let Some(v) = get("NOCT_S3_BUCKET_AVATARS") {
            st.bucket_avatars = v;
        }
        if let Some(v) = get("NOCT_S3_BUCKET_CONTENT") {
            st.bucket_content = v;
        }
        if let Some(v) = get("NOCT_S3_BUCKET_AUDIT") {
            st.bucket_audit = v;
        }

        cfg.redis_url = match (get("NOCT_REDIS_URL"), get("NOCT_REDIS_HOST")) {
            (Some(url), _) => Some(url),
            (None, Some(host)) => {
                let port = get("NOCT_REDIS_PORT").unwrap_or_else(|| "6379".into());
                let db = get("NOCT_REDIS_DB").unwrap_or_else(|| "0".into());
                Some(format!("redis://{host}:{port}/{db}"))
            }
            (None, None) => None,
        };
        cfg.nats_url = get("NOCT_NATS_URL");
        if let Some(p) = get("NOCT_NATS_PREFIX") {
            cfg.nats_prefix = p;
        }
        cfg.smtp = match get("NOCT_SMTP_HOST") {
            None => None,
            Some(host) => {
                let port = get("NOCT_SMTP_PORT")
                    .map(|p| p.parse().map_err(|_| format!("NOCT_SMTP_PORT non valida: `{p}`")))
                    .transpose()?
                    .unwrap_or(587);
                Some(SmtpConfig {
                    host,
                    port,
                    user: get("NOCT_SMTP_USER"),
                    password: get("NOCT_SMTP_PASSWORD"),
                    security: smtp_security(flag("NOCT_SMTP_USE_TLS").unwrap_or(true), port),
                    connect_addr: None,
                    from: get("NOCT_SMTP_FROM_EMAIL").unwrap_or_else(|| "no-reply@notturni.eu".into()),
                })
            }
        };
        cfg.worker_inline = flag("NOCT_WORKER_INLINE").unwrap_or(cfg.nats_url.is_none());
        cfg.subdomains_enabled = flag("NOCT_SUBDOMAINS_ENABLED").unwrap_or(true);
        if let Some(v) = get("NOCT_SITE_SLUG") {
            if !v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
                return Err(format!("NOCT_SITE_SLUG non valido: `{v}` (minuscole, cifre, `-`)"));
            }
            cfg.site_slug = v;
        }
        cfg.api_public_url = get("NOCT_API_PUBLIC_URL")
            .or_else(|| get("NOCT_SITE_URL"))
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .unwrap_or_default();
        if !cfg.api_public_url.is_empty()
            && !cfg.api_public_url.starts_with("http://")
            && !cfg.api_public_url.starts_with("https://")
        {
            return Err(format!("NOCT_API_PUBLIC_URL non valido: `{}` (http:// o https://)", cfg.api_public_url));
        }
        cfg.frontend_revalidate_url = get("NOCT_FRONTEND_REVALIDATE_URL");
        cfg.revalidate_secret = get("NOCT_REVALIDATE_SECRET");
        cfg.moderation_service_url = get("NOCT_MODERATION_SERVICE_URL");
        if let Some(v) = get("NOCT_INSTANCE_FQDN") {
            cfg.instance_fqdn = v.trim().trim_end_matches('.').to_lowercase();
        }
        cfg.dns_server = get("NOCT_DNS_SERVER");
        for (name, slot) in [
            ("NOCT_FEDERATION_MAX_LINKS", &mut cfg.federation_limits.max_links),
            ("NOCT_FEDERATION_MAX_PLATFORM_LINKS", &mut cfg.federation_limits.max_platform_links),
            ("NOCT_FEDERATION_MAX_SOLO_LINKS", &mut cfg.federation_limits.max_solo_links),
            ("NOCT_FEDERATION_MAX_JOINS", &mut cfg.federation_limits.max_joins),
        ] {
            if let Some(v) = get(name) {
                *slot = v.trim().parse().map_err(|_| format!("{name} non valido: `{v}` (intero non negativo)"))?;
            }
        }
        cfg.turnstile_site_key = get("NOCT_TURNSTILE_SITE_KEY");
        cfg.turnstile_secret_key = get("NOCT_TURNSTILE_SECRET_KEY").filter(|v| !v.is_empty());
        cfg.turnstile_verify_url = get("NOCT_TURNSTILE_VERIFY_URL").filter(|v| !v.is_empty());
        if let Some(v) = get("NOCT_EXPERIMENTAL_FEATURES") {
            cfg.experimental_features = parse_experimental_features(&v)?;
        }
        if let Some(v) = get("NOCT_CORS_ORIGINS") {
            cfg.cors_origins =
                v.split(',').map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty()).collect();
        }
        if let Some(v) = get("NOCT_CORS_ORIGIN_REGEX") {
            regex::Regex::new(&format!("^(?:{v})$")).map_err(|e| format!("NOCT_CORS_ORIGIN_REGEX non valida: {e}"))?;
            cfg.cors_origin_regex = Some(v);
        }
        cfg.telemetry = TelemetryConfig::from_env(env)?;
        Ok(cfg)
    }
}

/// `NOCT_SMTP_USE_TLS=true` means implicit TLS on port 465 and STARTTLS on the others.
fn smtp_security(use_tls: bool, port: u16) -> SmtpSecurity {
    match (use_tls, port) {
        (false, _) => SmtpSecurity::None,
        (true, 465) => SmtpSecurity::Tls,
        (true, _) => SmtpSecurity::StartTls,
    }
}

/// Placeholders of the example files (`.env.example`, `k8s/secret.example.yaml`): signing the tokens with a
/// public value is the same as not signing them, so the startup is refused.
pub fn is_placeholder_secret(value: &str) -> bool {
    let v = value.to_ascii_lowercase();
    v.contains("cambia-questo") || v.contains("changeme")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    fn cfg(vars: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_env(&|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()))
    }

    #[test]
    fn federation_limits_have_defaults_and_reject_invalid_values() {
        let base = [("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET)];
        assert_eq!(cfg(&base).unwrap().federation_limits, FederationLimits::default());
        let set = [base[0], base[1], ("NOCT_FEDERATION_MAX_LINKS", "3"), ("NOCT_FEDERATION_MAX_JOINS", "0")];
        let limits = cfg(&set).unwrap().federation_limits;
        assert_eq!((limits.max_links, limits.max_joins, limits.max_solo_links), (3, 0, 5));
        for bad in ["-1", "many", "1.5"] {
            let vars = [base[0], base[1], ("NOCT_FEDERATION_MAX_SOLO_LINKS", bad)];
            assert!(cfg(&vars).is_err(), "{bad}");
        }
    }

    #[test]
    fn monitoring_token_strength_and_trim() {
        let base = [("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET)];
        let with = |v: &str| cfg(&[base[0], base[1], ("NOCT_MONITORING_TOKEN", v)]);
        assert!(with(&"a".repeat(MIN_MONITORING_TOKEN_CHARS - 1)).is_err());
        assert!(with("changeme-changeme-changeme-changeme-0000").is_err());
        assert!(with("cambia-questo-valore-cambia-questo-valore").is_err());
        // trailing newline and spaces are trimmed, and the trimmed length counts
        let tok = "a".repeat(MIN_MONITORING_TOKEN_CHARS);
        let c = with(&format!("  {tok}\n")).unwrap();
        assert_eq!(c.telemetry.monitoring_token.as_deref(), Some(tok.as_str()));
        assert!(with(&format!("{}\n", "a".repeat(MIN_MONITORING_TOKEN_CHARS - 1))).is_err());
        // unset or blank stays valid: the endpoints are off
        assert_eq!(cfg(&base).unwrap().telemetry.monitoring_token, None);
        assert_eq!(with("  \n").unwrap().telemetry.monitoring_token, None);
    }

    #[test]
    fn telemetry_defaults_and_parsing() {
        let base = [("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET)];
        assert_eq!(cfg(&base).unwrap().telemetry, TelemetryConfig::default());
        let set = [
            base[0],
            base[1],
            ("NOCT_LOG_FORMAT", "JSON"),
            ("NOCT_MONITORING_TOKEN", "s3cret-token-0123456789abcdef-0123456789"),
            ("NOCT_MONITORING_ALLOWED_CIDRS", "192.168.0.0/16, fd00::/8,10.1.2.3"),
            ("NOCT_OTEL_ENDPOINT", "http://otel.example.com:4317"),
            ("NOCT_OTEL_SAMPLE_RATIO", "0.5"),
            ("NOCT_WORKER_METRICS_ADDR", "0.0.0.0:9464"),
        ];
        let c = cfg(&set).unwrap();
        let t = &c.telemetry;
        assert_eq!(t.log_format, LogFormat::Json);
        assert_eq!(t.monitoring_allowed_cidrs.len(), 3);
        assert_eq!(t.otel_sample_ratio, 0.5);
        assert!(!format!("{c:?}").contains("s3cret-token"), "token redacted");
        assert_eq!(t.monitoring_token.as_deref(), Some("s3cret-token-0123456789abcdef-0123456789"));
        for (k, bad) in [
            ("NOCT_LOG_FORMAT", "xml"),
            ("NOCT_MONITORING_ALLOWED_CIDRS", "10.0.0.0/33"),
            ("NOCT_OTEL_SAMPLE_RATIO", "1.5"),
            ("NOCT_WORKER_METRICS_ADDR", "nope"),
        ] {
            assert!(cfg(&[base[0], base[1], (k, bad)]).is_err(), "{k}={bad}");
        }
        // empty = unset
        assert_eq!(cfg(&[base[0], base[1], ("NOCT_LOG_FORMAT", "")]).unwrap().telemetry.log_format, LogFormat::Text);
    }

    #[test]
    fn cidr_matches_networks() {
        let ip = |s: &str| s.parse::<std::net::IpAddr>().unwrap();
        let net = Cidr::parse("192.168.0.0/16").unwrap();
        assert!(net.contains(ip("192.168.7.9")));
        assert!(!net.contains(ip("192.169.0.1")));
        assert!(net.contains(ip("::ffff:192.168.1.1")));
        assert!(!net.contains(ip("fd00::1")));
        assert!(Cidr::parse("fd00::/8").unwrap().contains(ip("fd12::1")));
        assert!(Cidr::parse("10.0.0.5").unwrap().contains(ip("10.0.0.5")));
        assert!(!Cidr::parse("10.0.0.5").unwrap().contains(ip("10.0.0.6")));
        assert!(Cidr::parse("0.0.0.0/0").unwrap().contains(ip("8.8.8.8")));
        assert!(Cidr::parse("garbage").is_err());
        assert!(parse_cidr_list(" ").unwrap().is_empty());
        assert_eq!(parse_cidr_list("10.0.0.0/8, ::1").unwrap().len(), 2);
        assert!(parse_cidr_list("10.0.0.0/8,nope").is_err());
        let d = default_trusted_proxy_cidrs();
        assert!(is_trusted_proxy(&d, ip("10.42.1.2")) && is_trusted_proxy(&d, ip("::ffff:192.168.1.1")));
        assert!(!is_trusted_proxy(&d, ip("8.8.8.8")) && !is_trusted_proxy(&d, ip("2001:db8::1")));
    }

    #[test]
    fn experimental_features_are_opt_in_and_validated() {
        let base = [("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET)];
        assert!(cfg(&base).unwrap().experimental_features.is_empty(), "spente di default");
        let on = |v: &'static str| cfg(&[base[0], base[1], ("NOCT_EXPERIMENTAL_FEATURES", v)]);
        let c = on(" Wiki , docs,wiki ").unwrap();
        assert_eq!(c.experimental_features, ["wiki", "docs"]);
        assert!(c.feature_enabled("wiki") && c.feature_enabled("docs"));
        assert!(!on("docs").unwrap().feature_enabled("wiki"));
        assert!(on("wiki,wikii").unwrap_err().contains("wikii"));
    }

    #[test]
    fn defaults_are_local_and_in_memory() {
        let c = cfg(&[("NOCT_DATABASE_URL", "postgres://x/y"), ("NOCT_JWT_SECRET", SECRET)]).unwrap();
        assert_eq!(c.storage.backend, StorageBackend::Local);
        assert!(c.redis_url.is_none() && c.nats_url.is_none() && c.smtp.is_none());
        assert!(c.worker_inline, "senza NATS i worker girano nel processo API");
    }

    #[test]
    fn subdomains_flag_defaults_to_true() {
        let base = [("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET)];
        assert!(cfg(&base).unwrap().subdomains_enabled, "unset = platform behavior");
        let with = |v: &'static str| cfg(&[base[0], base[1], ("NOCT_SUBDOMAINS_ENABLED", v)]).unwrap();
        assert!(with("true").subdomains_enabled);
        assert!(!with("false").subdomains_enabled);
        assert!(!with("0").subdomains_enabled);
        // same semantics as every other flag: an unknown word is false
        assert!(!with("boh").subdomains_enabled);
        assert!(with("").subdomains_enabled, "empty = unset");
    }

    #[test]
    fn legacy_variable_names_are_understood() {
        let c = cfg(&[
            ("NOCT_POSTGRES_USER", "u"),
            ("NOCT_POSTGRES_PASSWORD", "p"),
            ("NOCT_POSTGRES_HOST", "postgres"),
            ("NOCT_POSTGRES_DB", "d"),
            ("NOCT_JWT_SECRET", SECRET),
            ("NOCT_REDIS_HOST", "redis"),
            ("NOCT_REDIS_DB", "2"),
            ("NOCT_STORAGE_BACKEND", "s3"),
            ("NOCT_S3_ENDPOINT_URL", "http://garage:3900"),
            ("NOCT_NATS_URL", "nats://nats:4222"),
            ("NOCT_SMTP_HOST", "mailhog"),
            ("NOCT_SMTP_PORT", "1025"),
            ("NOCT_SMTP_USE_TLS", "false"),
        ])
        .unwrap();
        assert_eq!(c.database_url, "postgres://u:p@postgres:5432/d");
        assert_eq!(c.redis_url.as_deref(), Some("redis://redis:6379/2"));
        assert_eq!(c.storage.backend, StorageBackend::S3);
        assert_eq!(c.storage.s3.endpoint_url.as_deref(), Some("http://garage:3900"));
        let smtp = c.smtp.unwrap();
        assert_eq!((smtp.port, smtp.security, smtp.connect_addr), (1025, SmtpSecurity::None, None));
        assert!(!c.worker_inline, "con NATS i worker sono processi a parte");
    }

    #[test]
    fn smtp_security_follows_the_flag_and_the_port() {
        let security = |extra: &[(&str, &str)]| {
            let mut vars =
                vec![("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET), ("NOCT_SMTP_HOST", "smtp.example.com")];
            vars.extend_from_slice(extra);
            cfg(&vars).unwrap().smtp.unwrap().security
        };
        assert_eq!(security(&[]), SmtpSecurity::StartTls);
        assert_eq!(security(&[("NOCT_SMTP_PORT", "465")]), SmtpSecurity::Tls);
        assert_eq!(security(&[("NOCT_SMTP_PORT", "465"), ("NOCT_SMTP_USE_TLS", "true")]), SmtpSecurity::Tls);
        assert_eq!(security(&[("NOCT_SMTP_PORT", "2525"), ("NOCT_SMTP_USE_TLS", "true")]), SmtpSecurity::StartTls);
        assert_eq!(security(&[("NOCT_SMTP_PORT", "465"), ("NOCT_SMTP_USE_TLS", "false")]), SmtpSecurity::None);
    }

    #[test]
    fn the_secrets_key_is_optional_and_never_printed() {
        let base = [("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET)];
        let with = |v: &'static str| cfg(&[base[0], base[1], ("NOCT_SECRETS_KEY", v)]).unwrap();
        assert_eq!(cfg(&base).unwrap().secrets_key, None);
        assert_eq!(with("").secrets_key, None, "empty = unset");
        let c = with("synthetic-dedicated-key-0123456789");
        assert_eq!(c.secrets_key.as_deref(), Some("synthetic-dedicated-key-0123456789"));
        let printed = format!("{c:?} {c:#?}");
        assert!(!printed.contains("synthetic-dedicated-key"));
        assert!(printed.contains("[redacted]"));
    }

    #[test]
    fn the_secrets_salt_is_optional_validated_and_never_printed() {
        const KEY: (&str, &str) = ("NOCT_SECRETS_KEY", "synthetic-dedicated-key-0123456789");
        let base = [("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET)];
        let with = |extra: &[(&str, &str)]| cfg(&[&base[..], extra].concat());
        assert_eq!(with(&[KEY]).unwrap().secrets_salt, None);
        assert_eq!(with(&[("NOCT_SECRETS_SALT", "")]).unwrap().secrets_salt, None, "empty = unset");
        let c = with(&[KEY, ("NOCT_SECRETS_SALT", "synthetic-salt-0123")]).unwrap();
        assert_eq!(c.secrets_salt.as_deref(), Some("synthetic-salt-0123"));
        let printed = format!("{c:?} {c:#?}");
        assert!(!printed.contains("synthetic-salt"), "{printed}");

        for (extra, expected) in [
            (vec![("NOCT_SECRETS_SALT", "synthetic-salt-0123")], "richiede anche NOCT_SECRETS_KEY"),
            (vec![KEY, ("NOCT_SECRETS_SALT", "synthetic-short")], "troppo corto"),
            (vec![KEY, ("NOCT_SECRETS_SALT", "changeme-synthetic-salt")], "esempio"),
        ] {
            let error = with(&extra).unwrap_err();
            assert!(error.contains("NOCT_SECRETS_SALT") && error.contains(expected), "{error}");
            assert!(!error.contains("synthetic-"), "{error}");
        }
    }

    #[test]
    fn the_key_chain_seals_with_the_salt_and_still_reads_older_values() {
        let mut c = Config::minimal("x");
        let jwt = secrets::derive_key(None, &c.jwt_secret);
        assert_eq!(c.at_rest_keys(None), [jwt]);
        let key = "k".repeat(MIN_SECRETS_KEY_CHARS);
        let unsalted = secrets::derive_key(Some(&key), &c.jwt_secret);
        assert_eq!(c.at_rest_keys(Some(&key)), [unsalted, jwt]);
        c.secrets_key = Some(key.clone());
        assert_eq!(c.web_settings_open_keys(), Ok(vec![unsalted]));
        c.secrets_salt = Some("synthetic-salt-0123".into());
        let salted = secrets::derive_salted_key(&key, "synthetic-salt-0123");
        assert_eq!(c.at_rest_keys(None), [salted, unsalted, jwt]);
        assert_eq!(c.web_settings_key(), Ok(salted));
        assert_eq!(c.web_settings_open_keys(), Ok(vec![salted, unsalted]));
    }

    #[test]
    fn debug_never_prints_credentials() {
        let c = cfg(&[
            ("NOCT_DATABASE_URL", "postgres://u:hidden-db@db.example.com/d"),
            ("NOCT_JWT_SECRET", "hidden-jwt-0123456789abcdef0123456789"),
            ("NOCT_SMTP_HOST", "smtp.example.com"),
            ("NOCT_SMTP_USER", "hidden-smtp-user"),
            ("NOCT_SMTP_PASSWORD", "hidden-smtp-password"),
            ("NOCT_S3_ACCESS_KEY_ID", "hidden-s3-id"),
            ("NOCT_S3_SECRET_ACCESS_KEY", "hidden-s3-secret"),
            ("NOCT_REDIS_URL", "redis://:hidden-redis@redis.example.com"),
            ("NOCT_NATS_URL", "nats://u:hidden-nats@nats.example.com"),
            ("NOCT_REVALIDATE_SECRET", "hidden-revalidate"),
        ])
        .unwrap();
        let printed = format!("{c:?} {c:#?} {:?}", c.storage);
        assert!(!printed.contains("hidden-"), "{printed}");
        assert!(printed.contains("smtp.example.com"));
    }

    #[test]
    fn web_settings_reject_example_placeholders() {
        let mut c = Config::minimal("x");
        for value in ["cambia-questo-valore-con-uno-casuale-lungo", "CHANGEME-CHANGEME-CHANGEME-CHANGEME"] {
            c.secrets_key = Some(value.into());
            assert_eq!(c.web_settings_key(), Err(SecretsKeyError::Placeholder));
        }
    }

    #[test]
    fn web_settings_need_a_long_enough_dedicated_key() {
        let mut c = Config::minimal("x");
        assert_eq!(c.web_settings_key(), Err(SecretsKeyError::Missing));
        c.secrets_key = Some(String::new());
        assert_eq!(c.web_settings_key(), Err(SecretsKeyError::Missing));
        c.secrets_key = Some("k".repeat(MIN_SECRETS_KEY_CHARS - 1));
        assert_eq!(c.web_settings_key(), Err(SecretsKeyError::TooShort));
        // characters, not bytes
        c.secrets_key = Some("è".repeat(MIN_SECRETS_KEY_CHARS - 1));
        assert_eq!(c.web_settings_key(), Err(SecretsKeyError::TooShort));
        let long = "k".repeat(MIN_SECRETS_KEY_CHARS);
        c.secrets_key = Some(long.clone());
        assert_eq!(c.web_settings_key(), Ok(secrets::derive_key(Some(&long), &c.jwt_secret)));
    }

    #[test]
    fn site_slug_and_auxiliary_services() {
        let base = [("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET)];
        let c = cfg(&base).unwrap();
        assert_eq!(c.site_slug, "notturni");
        assert!(c.frontend_revalidate_url.is_none() && c.moderation_service_url.is_none());
        let mut vars = base.to_vec();
        vars.extend([
            ("NOCT_SITE_SLUG", "demo-1"),
            ("NOCT_FRONTEND_REVALIDATE_URL", "http://frontend:3000/api/revalidate"),
            ("NOCT_REVALIDATE_SECRET", "s"),
            ("NOCT_MODERATION_SERVICE_URL", "http://moderation:8080"),
        ]);
        let c = cfg(&vars).unwrap();
        assert_eq!(c.site_slug, "demo-1");
        assert_eq!(c.moderation_service_url.as_deref(), Some("http://moderation:8080"));
        // the slug becomes part of a storage key: no strange characters
        let mut bad = base.to_vec();
        bad.push(("NOCT_SITE_SLUG", "../x"));
        assert!(cfg(&bad).unwrap_err().contains("NOCT_SITE_SLUG"));
    }

    #[test]
    fn invalid_values_are_reported() {
        assert!(cfg(&[]).unwrap_err().contains("NOCT_DATABASE_URL"));
        assert!(
            cfg(&[("NOCT_DATABASE_URL", "x"), ("NOCT_JWT_SECRET", SECRET), ("NOCT_STORAGE_BACKEND", "ftp")])
                .unwrap_err()
                .contains("NOCT_STORAGE_BACKEND")
        );
        assert!(
            cfg(&[
                ("NOCT_DATABASE_URL", "x"),
                ("NOCT_JWT_SECRET", SECRET),
                ("NOCT_SMTP_HOST", "h"),
                ("NOCT_SMTP_PORT", "abc")
            ])
            .unwrap_err()
            .contains("NOCT_SMTP_PORT")
        );
    }
}
