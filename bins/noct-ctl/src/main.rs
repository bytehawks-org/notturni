//! Administration and development tool: manifest validation, migration lifecycle,
//! OpenAPI.

use anyhow::{Context, Result, anyhow, bail};
use chrono::{DateTime, Utc};
use clap::{Parser, Subcommand};
use noct_core::{Config, ModuleDef, Registry};
use noct_manifest::{Manifest, Schema, Sources, topological_order};
use noct_migrate::{Migration, ModuleMigrations, Status, diff, parse_file_name, render_file};
use noct_platform::settings::{self, Section};
use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{fs, path::Path};

#[derive(Parser)]
#[command(name = "noct-ctl", about = "Strumenti di sviluppo e amministrazione di Notturni")]
struct Cli {
    /// Active modules (comma-separated); default: NOCT_MODULES or the defaults of the manifests.
    #[arg(long, global = true, env = "NOCT_MODULES")]
    modules: Option<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Validates all manifests and the relations between modules (drift included). For CI.
    Validate,
    /// Lists the compiled modules and their state.
    Modules,
    /// Prints the OpenAPI document of the active modules.
    Openapi,
    /// Manages the schema migrations.
    #[command(subcommand)]
    Migrate(Migrate),
    /// State of the transactional outbox (events and jobs waiting to be published).
    Outbox,
    /// Messages that ended in the dead letter on the bus.
    DeadLetters,
    /// API token del motore core (machine-to-machine).
    #[command(subcommand)]
    Token(TokenCmd),
    /// Maintenance of the audit log.
    #[command(subcommand)]
    Audit(AuditCmd),
    /// User account without SMTP or registration (the password is read from stdin, never from an argument).
    #[command(subcommand)]
    User(UserCmd),
    /// Brings Garage to the expected state (node layout, application key, buckets); idempotent.
    GarageBootstrap,
    /// Settings saved from the web.
    #[command(subcommand)]
    Settings(SettingsCmd),
}

#[derive(Subcommand)]
enum SettingsCmd {
    /// Lists the sections: modification date and presence of the secrets. Never shows the values.
    Show,
    /// Deletes a saved section: the values return to the environment. Does not require NOCT_SECRETS_KEY.
    Reset {
        /// Name of the section, as shown by `settings show`.
        section: String,
    },
}

#[derive(Subcommand)]
enum AuditCmd {
    /// One maintenance run now: archives the completed weeks and deletes those beyond retention.
    Maintain,
    /// Restores to the database the events of an archived week (`2026w36`).
    Restore { week: String },
}

#[derive(Subcommand)]
enum UserCmd {
    /// Creates an active account with role `utente`; prints only the id. Password from stdin.
    Create {
        #[arg(long)]
        email: String,
        #[arg(long)]
        username: String,
    },
    /// Sets a new password (stdin), revokes the sessions and writes the audit. Recovery without SMTP.
    ResetPassword {
        #[arg(long)]
        email: String,
    },
}

#[derive(Subcommand)]
enum TokenCmd {
    /// Issues a core token and prints it **only once** (only the hash stays in the DB).
    Create {
        #[arg(long)]
        name: String,
    },
}

#[derive(Subcommand)]
enum Migrate {
    /// Shows what `generate` would produce, without writing anything.
    Plan {
        #[arg(long)]
        module: Option<String>,
    },
    /// Writes the next SQL migration and updates schema.lock.json.
    Generate {
        #[arg(long)]
        module: Option<String>,
        /// File suffix (default: `init` for the first migration, then `schema_update`).
        #[arg(long)]
        name: Option<String>,
    },
    /// Updates only schema.lock.json (after writing a migration by hand).
    Lock {
        #[arg(long)]
        module: Option<String>,
    },
    /// Applies to the database the embedded migrations of the binary that are missing.
    Apply,
    /// State of each migration (applied / to apply / modified).
    Status,
    /// Compares the manifests with the real database.
    Verify,
    /// Development: `generate` for all modules, then applies the files read from disk
    /// (no recompilation needed to test the migration).
    Dev,
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match &cli.cmd {
        // The commands that repair the drift cannot depend on a valid registry
        Cmd::Migrate(Migrate::Plan { module }) => plan(module.as_deref()),
        Cmd::Migrate(Migrate::Generate { module, name }) => generate(module.as_deref(), name.as_deref()),
        Cmd::Migrate(Migrate::Lock { module }) => lock(module.as_deref()),
        Cmd::Migrate(Migrate::Dev) => {
            generate(None, None)?;
            apply_from_disk().await
        }
        _ => {
            let registry = Registry::new(noct_bundle::all()).map_err(|e| anyhow!("manifest non validi:\n{e}"))?;
            let requested: Option<Vec<String>> = cli
                .modules
                .as_deref()
                .map(|m| m.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect());
            let enabled =
                registry.resolve_enabled(requested.as_deref()).map_err(|e| anyhow!("moduli non attivabili:\n{e}"))?;
            match cli.cmd {
                Cmd::Token(TokenCmd::Create { name }) => create_core_token(&name).await,
                Cmd::Audit(cmd) => audit(cmd).await,
                Cmd::User(cmd) => user(cmd).await,
                Cmd::GarageBootstrap => garage_bootstrap().await,
                Cmd::Settings(cmd) => settings_cmd(cmd).await,
                Cmd::Outbox => outbox().await,
                Cmd::DeadLetters => dead_letters().await,
                Cmd::Validate => validate(&registry, &enabled),
                Cmd::Modules => modules(&registry, &enabled),
                Cmd::Openapi => {
                    println!("{}", serde_json::to_string_pretty(&registry.openapi(&enabled))?);
                    Ok(())
                }
                Cmd::Migrate(Migrate::Apply) => {
                    let pool = connect().await?;
                    let done = registry.migrate(&pool, &enabled).await?;
                    if done.is_empty() {
                        println!("nessuna migrazione da applicare");
                    }
                    for m in done {
                        println!("applicata: {} {:04}_{}", m.module, m.version, m.name);
                    }
                    Ok(())
                }
                Cmd::Migrate(Migrate::Status) => {
                    let pool = connect().await?;
                    for row in noct_migrate::status(&pool, &registry.migration_sets(&enabled)).await? {
                        let st = match row.status {
                            Status::Applied => "applicata",
                            Status::Pending => "DA APPLICARE",
                            Status::Drifted => "MODIFICATA DOPO L'APPLICAZIONE",
                        };
                        println!("{:<12} {:04}_{:<24} {st}", row.module, row.version, row.name);
                    }
                    Ok(())
                }
                Cmd::Migrate(Migrate::Verify) => {
                    let pool = connect().await?;
                    let mut bad = 0;
                    for (i, m) in registry.manifests().into_iter().enumerate() {
                        if !enabled.contains(&i) {
                            continue;
                        }
                        for p in noct_migrate::verify_live(&pool, &m.schema).await? {
                            println!("{}: {p}", m.name());
                            bad += 1;
                        }
                    }
                    if bad > 0 {
                        bail!("{bad} differenze tra manifest e database");
                    }
                    println!("database allineato ai manifest");
                    Ok(())
                }
                _ => unreachable!(),
            }
        }
    }
}

// ---- settings ------------------------------------------------------------------------------------------------------

/// Converts the command-line name into the section. Only the stable names of [`Section`].
fn parse_section(name: &str) -> Result<Section> {
    Section::parse(name).ok_or_else(|| {
        let names: Vec<&str> = Section::ALL.iter().map(|s| s.as_str()).collect();
        anyhow!("sezione sconosciuta `{name}`: usare una tra `{}`", names.join("`, `"))
    })
}

/// A row of `instance_settings` for `settings show`. It contains no values, neither encrypted nor in plain text.
#[derive(Debug, PartialEq, Eq)]
struct SettingRow {
    section: String,
    updated_at: DateTime<Utc>,
    has_secrets: bool,
}

/// The saved rows. Reads only the non-sensitive columns and the presence of the secret: the
/// key is not needed and a broken row does not prevent listing the others.
async fn setting_rows(pool: &PgPool) -> Result<Vec<SettingRow>> {
    let rows: Vec<(String, DateTime<Utc>, bool)> =
        sqlx::query_as("SELECT section, updated_at, secrets IS NOT NULL FROM instance_settings ORDER BY section")
            .fetch_all(pool)
            .await
            .context("lettura di instance_settings (migrazioni applicate?)")?;
    Ok(rows
        .into_iter()
        .map(|(section, updated_at, has_secrets)| SettingRow { section, updated_at, has_secrets })
        .collect())
}

/// Table of `settings show`: one row per section, also for those not saved (the environment applies).
fn format_settings(rows: &[SettingRow]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let _ = writeln!(out, "{:<14} {:<26} segreti", "sezione", "aggiornata");
    for section in Section::ALL {
        let name = section.as_str();
        match rows.iter().find(|r| r.section == name) {
            Some(r) => {
                let updated = r.updated_at.format("%Y-%m-%d %H:%M:%S UTC");
                let secrets = if r.has_secrets { "sì" } else { "no" };
                let _ = writeln!(out, "{name:<14} {updated:<26} {secrets}");
            }
            None => {
                let _ = writeln!(out, "{name:<14} {:<26} -", "non impostata (vale l'ambiente)");
            }
        }
    }
    out
}

/// Deletes the section and raises the version; the audit is in the same transaction. `false` if the section
/// was not saved: in that case nothing changes. It does not decrypt the row and does not require the key, so
/// it also works with a broken row.
async fn reset_section(pool: &PgPool, section: Section) -> Result<bool> {
    let mut tx = pool.begin().await?;
    if !settings::delete(&mut tx, section).await.context("cancellazione della sezione")? {
        return Ok(false);
    }
    noct_audit::record(
        &mut tx,
        noct_audit::Entry {
            action: "platform.settings_reset",
            actor: noct_audit::AuditActor::System,
            target: None,
            blog_id: None,
            meta: &noct_core::RequestMeta::default(),
            payload: json!({ "section": section.as_str(), "via": "noct-ctl" }),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

async fn settings_cmd(cmd: SettingsCmd) -> Result<()> {
    match cmd {
        SettingsCmd::Show => {
            let rows = setting_rows(&connect().await?).await?;
            print!("{}", format_settings(&rows));
        }
        SettingsCmd::Reset { section } => {
            let section = parse_section(&section)?;
            if reset_section(&connect().await?, section).await? {
                println!("sezione `{}` cancellata: valgono i valori dell'ambiente", section.as_str());
            } else {
                println!("sezione `{}` non salvata: nulla da cancellare", section.as_str());
            }
        }
    }
    Ok(())
}

async fn connect() -> Result<PgPool> {
    let url = Config::database_url_from_env(&env).map_err(anyhow::Error::msg)?;
    PgPoolOptions::new().max_connections(2).connect(&url).await.context("connessione a Postgres")
}

fn validate(registry: &Registry, enabled: &[usize]) -> Result<()> {
    let routes: usize = registry.manifests().iter().map(|m| m.api.routes.len()).sum();
    let tables: usize = registry.manifests().iter().map(|m| m.schema.tables.len()).sum();
    println!(
        "OK: {} moduli ({} attivi), {routes} rotte, {tables} tabelle; nessun drift di schema",
        registry.manifests().len(),
        enabled.len()
    );
    Ok(())
}

fn modules(registry: &Registry, enabled: &[usize]) -> Result<()> {
    println!("{:<10} {:<9} {:<8} {:<7} {:<7} {:<7} requires", "modulo", "kind", "attivo", "rotte", "tabelle", "migr.");
    for (i, (m, def)) in registry.manifests().into_iter().zip(registry.defs()).enumerate() {
        println!(
            "{:<10} {:<9} {:<8} {:<7} {:<7} {:<7} {}",
            m.name(),
            format!("{:?}", m.kind()).to_lowercase(),
            if enabled.contains(&i) { "sì" } else { "no" },
            m.api.routes.len(),
            m.schema.tables.len(),
            def.migrations.len(),
            m.module.module.requires.join(", ")
        );
    }
    Ok(())
}

// ---- migrations, read from disk ------------------------------------------------------

fn read_opt(dir: &Path, file: &str) -> Result<Option<String>> {
    match fs::read_to_string(dir.join(file)) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("lettura di {file}")),
    }
}

/// Manifests of a module read from the sources (not from the copy embedded in the binary).
fn disk_manifest(def: &ModuleDef) -> Result<Manifest> {
    let dir = Path::new(def.source_dir);
    let module = read_opt(dir, "module.toml")?.context("manca module.toml")?;
    let api = read_opt(dir, "api.toml")?;
    let db = read_opt(dir, "db.toml")?;
    let lock = read_opt(dir, "schema.lock.json")?;
    Manifest::parse(Sources { module: &module, api: api.as_deref(), db: db.as_deref(), lock: lock.as_deref() })
        .map_err(|e| anyhow!("{}:\n{e}", def.name))
}

fn selected(module: Option<&str>) -> Result<Vec<ModuleDef>> {
    let all = noct_bundle::all();
    match module {
        None => Ok(all),
        Some(name) => {
            let found: Vec<_> = all.into_iter().filter(|d| d.name == name).collect();
            if found.is_empty() {
                bail!("modulo sconosciuto: {name}");
            }
            Ok(found)
        }
    }
}

fn next_version(dir: &Path) -> u32 {
    fs::read_dir(dir.join("migrations"))
        .map(|rd| rd.flatten().filter(|e| parse_file_name(&e.file_name().to_string_lossy()).is_some()).count() as u32)
        .unwrap_or(0)
        + 1
}

fn write_lock(dir: &Path, schema: &Schema) -> Result<()> {
    let json = serde_json::to_string_pretty(&schema.canonical())? + "\n";
    fs::write(dir.join("schema.lock.json"), json).context("scrittura di schema.lock.json")
}

fn plan(module: Option<&str>) -> Result<()> {
    for def in selected(module)? {
        let m = disk_manifest(&def)?;
        let p = diff(&m.lock.clone().unwrap_or_default(), &m.schema);
        println!("== {} ==", def.name);
        if p.is_empty() {
            println!("  nessuna modifica di schema");
        }
        for s in &p.steps {
            println!("  + {}", s.description);
        }
        for w in &p.warnings {
            println!("  ! {w}");
        }
        for b in &p.blocked {
            println!("  ✗ BLOCCATO: {b}");
        }
    }
    Ok(())
}

fn generate(module: Option<&str>, name: Option<&str>) -> Result<()> {
    let mut failed = false;
    for def in selected(module)? {
        let dir = Path::new(def.source_dir);
        let m = disk_manifest(&def)?;
        let old = m.lock.clone().unwrap_or_default();
        let p = diff(&old, &m.schema);
        if !p.blocked.is_empty() {
            failed = true;
            eprintln!("{}: modifiche che richiedono una migrazione scritta a mano:", def.name);
            for b in &p.blocked {
                eprintln!("  ✗ {b}");
            }
            eprintln!("  → scrivere migrations/NNNN_nome.sql, poi `noct-ctl migrate lock --module {}`", def.name);
            continue;
        }
        if p.steps.is_empty() {
            if m.lock.is_none() || m.drift().is_some() {
                write_lock(dir, &m.schema)?;
                println!("{}: nessuna modifica SQL, schema.lock.json aggiornato", def.name);
            } else {
                println!("{}: già allineato", def.name);
            }
            continue;
        }
        let version = next_version(dir);
        let suffix = name.unwrap_or(if version == 1 { "init" } else { "schema_update" });
        let file = format!("{version:04}_{suffix}.sql");
        if parse_file_name(&file).is_none() {
            bail!("nome migrazione non valido: {file} (minuscole, cifre, `_`)");
        }
        fs::create_dir_all(dir.join("migrations"))?;
        fs::write(dir.join("migrations").join(&file), render_file(def.name, version, &p))?;
        write_lock(dir, &m.schema)?;
        println!("{}: scritta migrations/{file}", def.name);
        for w in &p.warnings {
            println!("  ! {w}");
        }
    }
    if failed {
        bail!("generazione interrotta");
    }
    Ok(())
}

fn lock(module: Option<&str>) -> Result<()> {
    for def in selected(module)? {
        let m = disk_manifest(&def)?;
        write_lock(Path::new(def.source_dir), &m.schema)?;
        println!("{}: schema.lock.json aggiornato", def.name);
    }
    Ok(())
}

async fn apply_from_disk() -> Result<()> {
    let defs = noct_bundle::all();
    let manifests: Vec<Manifest> = defs.iter().map(disk_manifest).collect::<Result<_>>()?;
    let refs: Vec<&Manifest> = manifests.iter().collect();
    let order = topological_order(&refs).map_err(|c| anyhow!("ciclo di dipendenze: {}", c.join(", ")))?;

    // Content of the files, kept alive for the whole application
    type ModuleFiles = (String, Vec<(u32, String, String)>);
    let mut files: Vec<ModuleFiles> = Vec::new();
    for &i in &order {
        let dir = Path::new(defs[i].source_dir).join("migrations");
        let mut list = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let fname = e.file_name().to_string_lossy().to_string();
                if let Some((v, n)) = parse_file_name(&fname) {
                    list.push((v, n, fs::read_to_string(e.path())?));
                }
            }
        }
        list.sort();
        files.push((defs[i].name.to_string(), list));
    }
    let migrations: Vec<Vec<Migration<'_>>> = files
        .iter()
        .map(|(_, l)| l.iter().map(|(v, n, sql)| Migration { version: *v, name: n, sql }).collect())
        .collect();
    let sets: Vec<ModuleMigrations<'_>> =
        files.iter().zip(&migrations).map(|((name, _), m)| ModuleMigrations { module: name, migrations: m }).collect();

    let pool = connect().await?;
    let done = noct_migrate::apply(&pool, &sets).await?;
    if done.is_empty() {
        println!("nessuna migrazione da applicare");
    }
    for m in done {
        println!("applicata: {} {:04}_{}", m.module, m.version, m.name);
    }
    Ok(())
}

async fn outbox() -> Result<()> {
    let pool = connect().await?;
    let rows = sqlx::query_as::<_, (String, String, i64, i64)>(
        "SELECT kind::text, subject, count(*) FILTER (WHERE published_at IS NULL), count(*) FILTER (WHERE published_at IS NOT NULL)
         FROM noct_outbox GROUP BY 1, 2 ORDER BY 1, 2",
    )
    .fetch_all(&pool)
    .await
    .context("lettura di noct_outbox (migrazioni applicate?)")?;
    println!("{:<6} {:<40} {:>10} {:>10}", "tipo", "subject", "in attesa", "pubblicati");
    for (kind, subject, pending, published) in rows {
        println!("{kind:<6} {subject:<40} {pending:>10} {published:>10}");
    }
    let stuck: Option<(String, String)> = sqlx::query_as(
        "SELECT subject, last_error FROM noct_outbox WHERE published_at IS NULL AND last_error IS NOT NULL ORDER BY created_at LIMIT 1",
    )
    .fetch_optional(&pool)
    .await?;
    if let Some((subject, error)) = stuck {
        println!("\nbloccato su `{subject}`: {error}");
    }
    Ok(())
}

/// The environment plus the settings saved from the web, as in API and worker. An unusable saved storage
/// stops the command; an unusable SMTP only disables the mail.
async fn effective_config(pool: &PgPool, env_config: &Config) -> Result<Config> {
    use noct_platform::settings::{self, Section, Stored};
    let mut conn = pool.acquire().await?;
    let stored = match settings::load_all(&mut conn, env_config).await {
        Ok(stored) => stored,
        // Migrations not yet applied: no saved setting
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("42P01") => Stored::default(),
        Err(e) => return Err(e).context("lettura delle impostazioni salvate"),
    };
    let mut config = settings::apply(env_config, &stored);
    for (section, error) in stored.errors() {
        let name = section.as_str();
        let message = format!(
            "impostazioni `{name}` salvate non utilizzabili: {error}; \
             `noct-ctl settings reset {name}` torna a quelle dell'ambiente"
        );
        match section {
            Section::Storage => bail!(message),
            Section::Smtp => {
                eprintln!("attenzione: {message}");
                config.smtp = None;
            }
            // No `noct-ctl` command uses these sections
            Section::Turnstile | Section::Sso(_) | Section::BackupS3 => eprintln!("attenzione: {message}"),
        }
    }
    if stored.smtp.is_some()
        && let Err(e) = noct_core::Services::build_mailer(config.smtp.as_ref())
    {
        eprintln!("attenzione: impostazioni `smtp` salvate non utilizzabili: {e}");
        config.smtp = None;
    }
    Ok(config)
}

async fn dead_letters() -> Result<()> {
    let config = Config::from_env(&env).map_err(anyhow::Error::msg)?;
    let config = effective_config(&connect().await?, &config).await?;
    let services = noct_core::Services::connect(&config).await.map_err(anyhow::Error::msg)?;
    let dead = services.bus.dead_letters().await?;
    if dead.is_empty() {
        println!("nessuna dead letter");
    }
    for d in dead {
        println!(
            "{} {} id={} consumer={} consegne={}\n  motivo: {}\n  payload: {}",
            d.kind.as_str(),
            d.subject,
            d.id,
            d.consumer,
            d.delivered,
            d.reason,
            d.payload
        );
    }
    Ok(())
}

async fn create_core_token(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.len() > 255 {
        bail!("il nome deve essere non vuoto (max 255 caratteri)");
    }
    let pool = connect().await?;
    let (plaintext, prefix, hash) = noct_core::security::token::generate_api_token();
    let mut tx = pool.begin().await?;
    let id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO api_tokens (name, owner_type, token_prefix, token_hash) VALUES ($1, 'core', $2, $3) RETURNING id",
    )
    .bind(name)
    .bind(&prefix)
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await
    .context("scrittura di api_tokens (migrazioni applicate?)")?;
    noct_audit::record(
        &mut tx,
        noct_audit::Entry {
            action: "api_token.created",
            actor: noct_audit::AuditActor::System,
            target: Some(("api_token", id)),
            blog_id: None,
            meta: &noct_core::RequestMeta::default(),
            payload: serde_json::json!({ "name": name, "owner_type": "core", "via": "noct-ctl" }),
        },
    )
    .await?;
    tx.commit().await?;
    println!("{plaintext}");
    eprintln!("Token core `{name}` creato (id {id}). Conservalo ora: non sarà più mostrato.");
    Ok(())
}

// ---- utenti ---------------------------------------------------------------------------------------------------------

/// Reads the password from the first line of stdin. With a terminal it disables the echo (`stty`, as `passwd` does);
/// with a pipe it prints nothing. Never from a command-line argument: it would end up in the history and in `ps`.
fn read_password() -> Result<String> {
    read_password_opt()?.ok_or_else(|| anyhow!("password vuota su stdin"))
}

/// `None` when the first line is empty (end of input or blank line).
fn read_password_opt() -> Result<Option<String>> {
    use std::io::{BufRead, IsTerminal, Write};
    let stdin = std::io::stdin();
    let tty = stdin.is_terminal();
    let set_echo = |on: bool| {
        let _ = std::process::Command::new("stty").arg(if on { "echo" } else { "-echo" }).status();
    };
    if tty {
        eprint!("Password: ");
        let _ = std::io::stderr().flush();
        set_echo(false);
    }
    let mut line = String::new();
    let read = stdin.lock().read_line(&mut line);
    if tty {
        set_echo(true);
        eprintln!();
    }
    read.context("lettura della password da stdin")?;
    let password = line.trim_end_matches(['\n', '\r']).to_string();
    Ok(if password.is_empty() { None } else { Some(password) })
}

async fn user(cmd: UserCmd) -> Result<()> {
    use noct_auth::accounts;
    let pool = connect().await?;
    let meta = noct_core::RequestMeta::default();
    // Without a human actor: the event is `system` and the payload reports `via = noct-ctl`
    let actor = noct_audit::AuditActor::System;
    match cmd {
        UserCmd::Create { email, username } => {
            // empty stdin: generate a random password and print it once
            let (password, generated) = match read_password_opt()? {
                Some(p) => (p, false),
                None => (noct_core::security::token::random_secret(18), true),
            };
            let shown = generated.then(|| password.clone());
            let new = accounts::NewUser { username, email, password };
            let created = accounts::create_user(&pool, new, actor, &meta, "noct-ctl")
                .await
                .map_err(|e| anyhow!("{}", e.detail))?;
            println!("{}", created.id);
            if let Some(p) = shown {
                println!("generated_password={p}");
                eprintln!("Password generata: mostrata una sola volta.");
            }
            eprintln!("Utente `{}` creato (ruolo {}, attivo).", created.username, created.platform_role);
        }
        UserCmd::ResetPassword { email } => {
            let password = read_password()?;
            accounts::reset_password(&pool, &email, password, actor, &meta, "noct-ctl")
                .await
                .map_err(|e| anyhow!("{}", e.detail))?;
            eprintln!("Password reimpostata; sessioni revocate.");
        }
    }
    Ok(())
}

// ---- audit ---------------------------------------------------------------------------------------------------------

/// Minimal state for the commands that use only database, storage and configuration.
async fn light_state() -> Result<noct_core::AppState> {
    let config = Config::from_env(&|k| env(k)).map_err(|e| anyhow!(e))?;
    let pool = connect().await?;
    let config = effective_config(&pool, &config).await?;
    let services = noct_core::Services::connect(&config).await.map_err(|e| anyhow!(e))?;
    Ok(noct_core::AppState::new(pool, config, services, Default::default()))
}

async fn audit(cmd: AuditCmd) -> Result<()> {
    let st = light_state().await?;
    match cmd {
        AuditCmd::Maintain => {
            let archive = env("NOCT_AUDIT_ARCHIVE_ENABLED").is_none_or(|v| !matches!(v.as_str(), "0" | "false" | "no"));
            let report = noct_audit::maintenance::run_once(&st, archive).await?;
            println!("settimane archiviate: {}", report.archived_weeks.len());
            println!("eventi cancellati: {}", report.deleted_rows);
        }
        AuditCmd::Restore { week } => {
            let n = noct_audit::maintenance::restore_week(&st, &week).await?;
            println!("{week}: {n} eventi reinseriti");
        }
    }
    Ok(())
}

// ---- Garage ----------------------------------------------------------------------------------------------------------

const GARAGE_ZONE: &str = "dc1";
const GARAGE_READY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

fn required(name: &str) -> Result<String> {
    env(name).filter(|v| !v.is_empty()).ok_or_else(|| anyhow!("{name} obbligatoria"))
}

/// A freshly started Garage is not usable: no role in the layout, no key, and the buckets
/// created via S3 would only have a *local* alias to the key, which the web endpoint does not resolve.
/// This command brings Garage to the expected state and is safe to run again (also in parallel:
/// initContainer of several replicas).
async fn garage_bootstrap() -> Result<()> {
    use serde_json::{Value, json};
    let base = env("NOCT_GARAGE_ADMIN_URL").unwrap_or_else(|| "http://garage:3903".into());
    let token = required("NOCT_GARAGE_ADMIN_TOKEN")?;
    let key_id = required("NOCT_S3_ACCESS_KEY_ID")?;
    let secret = required("NOCT_S3_SECRET_ACCESS_KEY")?;
    let capacity: u64 = env("NOCT_GARAGE_NODE_CAPACITY_BYTES").and_then(|v| v.parse().ok()).unwrap_or(1_073_741_824);
    let site = env("NOCT_SITE_SLUG").unwrap_or_else(|| "notturni".into());
    let bucket = |var: &str, default: &str| env(var).unwrap_or_else(|| default.into());
    let mut plan = vec![
        (bucket("NOCT_S3_BUCKET_AVATARS", "avatars"), true),
        (bucket("NOCT_S3_BUCKET_CONTENT", "notturni-content"), true),
        (bucket("NOCT_S3_BUCKET_AUDIT", "notturni-audit"), false),
    ];
    // Backup destination on the same Garage (local development): in production it is an external provider
    if let (Some(b), Some(e)) = (env("NOCT_BACKUP_S3_BUCKET"), env("NOCT_BACKUP_S3_ENDPOINT_URL"))
        && Some(e) == env("NOCT_S3_ENDPOINT_URL")
    {
        plan.push((b, false));
    }

    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).build()?;
    let call =
        |method: reqwest::Method, path: &str| client.request(method, format!("{base}{path}")).bearer_auth(&token);

    let deadline = std::time::Instant::now() + GARAGE_READY_TIMEOUT;
    let status: Value = loop {
        match call(reqwest::Method::GET, "/v2/GetClusterStatus").send().await {
            Ok(r) if r.status().is_success() => break r.json().await?,
            Ok(r) if matches!(r.status().as_u16(), 401 | 403) => bail!("Garage admin API: token rifiutato"),
            _ => {}
        }
        if std::time::Instant::now() > deadline {
            bail!("Garage admin API non raggiungibile su {base} dopo {}s", GARAGE_READY_TIMEOUT.as_secs());
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    };

    // layout
    let node = status["nodes"]
        .as_array()
        .and_then(|n| n.iter().find(|n| n["isUp"].as_bool() == Some(true)))
        .ok_or_else(|| anyhow!("Garage: nessun nodo attivo nel cluster"))?;
    let node_id = node["id"].as_str().unwrap_or_default();
    if node["role"].is_null() {
        call(reqwest::Method::POST, "/v2/UpdateClusterLayout")
            .json(&json!({"roles": [{"id": node_id, "zone": GARAGE_ZONE, "capacity": capacity, "tags": []}]}))
            .send()
            .await?
            .error_for_status()?;
        let version = status["layoutVersion"].as_i64().unwrap_or(0) + 1;
        call(reqwest::Method::POST, "/v2/ApplyClusterLayout")
            .json(&json!({"version": version}))
            .send()
            .await?
            .error_for_status()?;
        println!("layout: nodo {} assegnato ({capacity} byte)", &node_id[..node_id.len().min(16)]);
    } else {
        println!("layout: nodo {} già assegnato", &node_id[..node_id.len().min(16)]);
    }

    // application key
    let has_key = || async {
        call(reqwest::Method::GET, "/v2/GetKeyInfo")
            .query(&[("id", &key_id)])
            .send()
            .await
            .map(|r| r.status().is_success())
    };
    if has_key().await? {
        println!("chiave {key_id} già presente");
    } else {
        let r = call(reqwest::Method::POST, "/v2/ImportKey")
            .json(&json!({"accessKeyId": key_id, "secretAccessKey": secret, "name": site}))
            .send()
            .await?;
        // Several replicas can run the bootstrap together: if another one imported it, that is fine
        if !r.status().is_success() && !has_key().await? {
            bail!(
                "import della chiave rifiutato da Garage ({}): formato richiesto NOCT_S3_ACCESS_KEY_ID = 'GK' + 24 hex, NOCT_S3_SECRET_ACCESS_KEY = 64 hex",
                r.status()
            );
        }
        println!("chiave {key_id} importata");
    }

    // bucket with global alias
    for (name, public) in plan {
        let mut r = call(reqwest::Method::GET, "/v2/GetBucketInfo").query(&[("globalAlias", &name)]).send().await?;
        if r.status().as_u16() == 404 {
            r = call(reqwest::Method::POST, "/v2/CreateBucket").json(&json!({"globalAlias": name})).send().await?;
            if !r.status().is_success() {
                // Created in the meantime by another instance
                r = call(reqwest::Method::GET, "/v2/GetBucketInfo").query(&[("globalAlias", &name)]).send().await?;
            }
        }
        let info: Value = r.error_for_status()?.json().await?;
        let id = info["id"].as_str().ok_or_else(|| anyhow!("Garage: bucket senza id"))?.to_string();
        call(reqwest::Method::POST, "/v2/AllowBucketKey")
            .json(&json!({"bucketId": id, "accessKeyId": key_id, "permissions": {"read": true, "write": true, "owner": true}}))
            .send()
            .await?
            .error_for_status()?;
        let website =
            if public { json!({"enabled": true, "indexDocument": "index.html"}) } else { json!({"enabled": false}) };
        call(reqwest::Method::POST, "/v2/UpdateBucket")
            .query(&[("id", &id)])
            .json(&json!({"websiteAccess": website}))
            .send()
            .await?
            .error_for_status()?;
        println!("bucket {name} pronto ({})", if public { "pubblico" } else { "privato" });
    }
    Ok(())
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    use noct_core::mail::SmtpSecurity;
    use noct_platform::settings::{SmtpSecrets, SmtpSettings};
    use uuid::Uuid;

    /// Synthetic key, as long as requested and without placeholders.
    const KEY: &str = "k7Qz2vN9mW4xR8tY1pL6sD3fG0hJ5kBc";
    const PASSWORD: &str = "synthetic-smtp-password-42";

    /// Ephemeral database migrated with the default modules. Returns the pool and the admin to delete it.
    async fn scratch_db() -> (PgPool, PgPool, String) {
        let admin_url = std::env::var("NOCT_TEST_DATABASE_URL").expect("NOCT_TEST_DATABASE_URL non impostata");
        let admin = PgPoolOptions::new().max_connections(2).connect(&admin_url).await.unwrap();
        let name = format!("noct_ctl_{}", Uuid::new_v4().simple());
        sqlx::query(&format!("CREATE DATABASE {name}")).execute(&admin).await.unwrap();
        let url = format!("{}/{name}", admin_url.rsplit_once('/').unwrap().0);
        let pool = PgPoolOptions::new().max_connections(2).connect(&url).await.unwrap();
        let registry = Registry::new(noct_bundle::all()).unwrap_or_else(|e| panic!("{e}"));
        let enabled = registry.resolve_enabled(Some(&[])).unwrap_or_else(|e| panic!("{e}"));
        registry.migrate(&pool, &enabled).await.unwrap();
        (pool, admin, name)
    }

    async fn drop_db(pool: PgPool, admin: PgPool, name: &str) {
        pool.close().await;
        sqlx::query(&format!("DROP DATABASE {name} WITH (FORCE)")).execute(&admin).await.unwrap();
    }

    fn keyed_config() -> Config {
        let mut config = Config::minimal("postgres://unused/unused");
        config.secrets_key = Some(KEY.into());
        config
    }

    fn smtp() -> SmtpSettings {
        SmtpSettings {
            host: "smtp.example.com".into(),
            port: 465,
            security: SmtpSecurity::Tls,
            user: Some("mailer".into()),
            from: "noreply@example.com".into(),
        }
    }

    /// Saves SMTP with a secret, as the API does.
    async fn save_smtp(pool: &PgPool) {
        let mut tx = pool.begin().await.unwrap();
        let secrets = SmtpSecrets { password: Some(PASSWORD.into()) };
        settings::save(&mut tx, &keyed_config(), &smtp(), &secrets, None).await.unwrap();
        tx.commit().await.unwrap();
    }

    async fn version(pool: &PgPool) -> i64 {
        sqlx::query_scalar("SELECT version FROM noct_module_state WHERE id = 1")
            .fetch_optional(pool)
            .await
            .unwrap()
            .unwrap_or(0)
    }

    async fn audit_count(pool: &PgPool) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'platform.settings_reset'")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[test]
    fn unknown_section_is_rejected_and_stable_names_are_accepted() {
        assert_eq!(parse_section("smtp").unwrap(), Section::Smtp);
        assert_eq!(parse_section("storage").unwrap(), Section::Storage);
        let err = parse_section("web").unwrap_err().to_string();
        assert!(err.contains("web") && err.contains("smtp") && err.contains("storage"), "{err}");
    }

    #[test]
    fn table_lists_every_section_and_never_shows_secret_values() {
        let rows = [SettingRow {
            section: "smtp".into(),
            updated_at: DateTime::parse_from_rfc3339("2026-11-28T10:00:00Z").unwrap().with_timezone(&Utc),
            has_secrets: true,
        }];
        let text = format_settings(&rows);
        assert!(text.contains("smtp") && text.contains("sì"), "{text}");
        assert!(text.contains("storage") && text.contains("non impostata"), "{text}");
        assert!(!text.contains(PASSWORD) && !text.contains("enc:v1:"), "{text}");
    }

    #[tokio::test]
    async fn show_hides_secrets_and_reports_their_presence() {
        let (pool, admin, name) = scratch_db().await;
        save_smtp(&pool).await;
        let rows = setting_rows(&pool).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].has_secrets);
        let text = format_settings(&rows);
        assert!(!text.contains(PASSWORD) && !text.contains("enc:v1:") && !text.contains("mailer"), "{text}");
        drop_db(pool, admin, &name).await;
    }

    #[tokio::test]
    async fn reset_removes_the_row_bumps_the_version_and_audits() {
        let (pool, admin, name) = scratch_db().await;
        save_smtp(&pool).await;
        let before = version(&pool).await;

        assert!(reset_section(&pool, Section::Smtp).await.unwrap());
        assert!(setting_rows(&pool).await.unwrap().is_empty());
        assert_eq!(version(&pool).await, before + 1);
        assert_eq!(audit_count(&pool).await, 1);

        // Second time: nothing to delete, neither the version nor the audit change
        assert!(!reset_section(&pool, Section::Smtp).await.unwrap());
        assert_eq!(version(&pool).await, before + 1);
        assert_eq!(audit_count(&pool).await, 1);
        drop_db(pool, admin, &name).await;
    }

    #[tokio::test]
    async fn reset_works_on_a_broken_row_without_the_key() {
        let (pool, admin, name) = scratch_db().await;
        // Invalid data and undecryptable secret (no NOCT_SECRETS_KEY in this process)
        sqlx::query("INSERT INTO instance_settings (section, data, secrets) VALUES ('storage', '\"rotto\"'::jsonb, 'enc:v1:garbage')")
            .execute(&pool)
            .await
            .unwrap();
        let rows = setting_rows(&pool).await.unwrap();
        assert!(rows[0].has_secrets);

        assert!(reset_section(&pool, Section::Storage).await.unwrap());
        assert!(setting_rows(&pool).await.unwrap().is_empty());
        drop_db(pool, admin, &name).await;
    }
}
