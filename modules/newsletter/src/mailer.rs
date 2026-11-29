//! Scelta del mailer per la posta di un blog: SMTP del blog, poi del proprietario, poi quello globale.
//!
//! Una riga presente ma inutilizzabile ferma il job: non si passa al livello successivo, che
//! spedirebbe con un mittente diverso da quello configurato. Log ed errori portano solo il livello e
//! una categoria fissa, mai indirizzi, credenziali o testo del server.

use crate::{
    smtp_guard::{self, SmtpGuardError},
    smtp_settings::{self, Lookup, Saved},
};
use noct_core::{AppState, mail::Mailer};
use noct_mail::{SmtpMailer, SmtpSecurity};
use std::{fmt, sync::Arc};
use uuid::Uuid;

/// Da dove vengono le impostazioni scelte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Blog,
    Owner,
    Global,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blog => "blog",
            Self::Owner => "owner",
            Self::Global => "global",
        }
    }
}

/// Il mailer di un job.
pub struct Resolved {
    pub level: Level,
    pub mailer: Arc<dyn Mailer>,
    /// SMTP di blog o proprietario senza cifratura: chi spedisce più messaggi ricontrolla il permesso
    /// con [`plaintext_still_allowed`].
    pub plaintext: bool,
}

#[derive(Debug)]
pub enum ResolveError {
    Database(sqlx::Error),
    /// La riga scelta non si può usare finché non viene salvata di nuovo.
    Broken {
        level: Level,
        category: &'static str,
    },
    /// Il nome del server non risolve: può essere un problema temporaneo.
    Unresolvable {
        level: Level,
    },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(e) => write!(f, "database: {e}"),
            Self::Broken { level, category } => {
                write!(f, "SMTP del livello `{}` non utilizzabile: {category}", level.as_str())
            }
            Self::Unresolvable { level } => write!(f, "SMTP del livello `{}` non raggiungibile: dns", level.as_str()),
        }
    }
}

impl std::error::Error for ResolveError {}

impl From<sqlx::Error> for ResolveError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}

/// Il mailer per la posta di `blog`; `None` (digest di piattaforma) usa sempre quello globale.
///
/// Va chiamata una volta per job: l'indirizzo del server viene verificato qui e fissato nel mailer.
pub async fn resolve_mailer(st: &AppState, blog: Option<Uuid>) -> Result<Resolved, ResolveError> {
    let chosen = match blog {
        Some(blog) => tenant_settings(st, blog).await?,
        None => None,
    };
    let resolved = match chosen {
        Some((level, row)) => {
            let (mailer, plaintext) = build(st, level, row).await?;
            Resolved { level, mailer: Arc::new(mailer), plaintext }
        }
        None => Resolved { level: Level::Global, mailer: st.services.mailer.clone(), plaintext: false },
    };
    tracing::info!(level = resolved.level.as_str(), "mailer scelto");
    Ok(resolved)
}

/// `true` finché la piattaforma consente sia un SMTP proprio sia la connessione in chiaro.
pub async fn plaintext_still_allowed(st: &AppState) -> Result<bool, sqlx::Error> {
    let mut conn = st.db.acquire().await?;
    Ok(smtp_settings::custom_smtp_allowed(st, &mut conn).await? && smtp_settings::plaintext_allowed(&mut conn).await?)
}

/// La prima riga presente fra blog e proprietario, se la piattaforma consente un SMTP proprio.
async fn tenant_settings(st: &AppState, blog: Uuid) -> Result<Option<(Level, Lookup)>, sqlx::Error> {
    // la connessione torna al pool prima di risolvere il nome del server
    let mut conn = st.db.acquire().await?;
    if !smtp_settings::custom_smtp_allowed(st, &mut conn).await? {
        return Ok(None);
    }
    let row = smtp_settings::lookup_blog(st, &mut conn, blog).await?;
    if !matches!(row, Lookup::Absent) {
        return Ok(Some((Level::Blog, row)));
    }
    let owner: Option<Uuid> =
        sqlx::query_scalar("SELECT owner_id FROM blogs WHERE id = $1").bind(blog).fetch_optional(&mut *conn).await?;
    let Some(owner) = owner else { return Ok(None) };
    let row = smtp_settings::lookup_user(st, &mut conn, owner).await?;
    Ok((!matches!(row, Lookup::Absent)).then_some((Level::Owner, row)))
}

/// Il mailer della riga e se spedisce in chiaro.
async fn build(st: &AppState, level: Level, row: Lookup) -> Result<(SmtpMailer, bool), ResolveError> {
    let broken = |category| ResolveError::Broken { level, category };
    let Lookup::Saved(saved) = row else { return Err(broken("invalid_data")) };
    let Saved { mut config, password_unreadable, .. } = *saved;
    if password_unreadable {
        return Err(broken("secrets_unreadable"));
    }
    let allow_private = smtp_guard::allow_private(st);
    // si rilegge a ogni job: spento l'interruttore, una riga `none` salvata non spedisce più
    let allow_plaintext = smtp_settings::plaintext_allowed(&mut *st.db.acquire().await?).await?;
    let ip =
        smtp_guard::resolve_destination(&config.host, config.port, config.security, allow_private, allow_plaintext)
            .await
            .map_err(|e| match e {
                SmtpGuardError::Unresolvable => ResolveError::Unresolvable { level },
                _ => broken("destination_refused"),
            })?;
    config.connect_addr = Some(ip);
    // l'errore di costruzione può ripetere il mittente: non si propaga
    let mailer = if allow_plaintext { SmtpMailer::new_allowing_plaintext(&config) } else { SmtpMailer::new(&config) };
    let plaintext = config.security == SmtpSecurity::None;
    mailer.map(|m| (m, plaintext)).map_err(|_| broken("invalid_settings"))
}
