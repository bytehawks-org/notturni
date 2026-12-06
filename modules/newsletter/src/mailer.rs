//! Choice of the mailer for the mail of a blog: the blog SMTP, then the owner's, then the global one.
//!
//! A row that exists but is unusable stops the job: it does not fall back to the next level, which
//! would send with a different sender than the configured one. Logs and errors carry only the level and
//! a fixed category, never addresses, credentials or server text.

use crate::{
    smtp_guard::{self, SmtpGuardError},
    smtp_settings::{self, Lookup, Saved},
};
use noct_core::{AppState, mail::Mailer};
use noct_mail::{SmtpMailer, SmtpSecurity};
use std::{fmt, sync::Arc};
use uuid::Uuid;

/// Where the chosen settings come from.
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

/// The mailer of a job.
pub struct Resolved {
    pub level: Level,
    pub mailer: Arc<dyn Mailer>,
    /// Blog or owner SMTP without encryption: whoever sends more messages checks the permission again
    /// with [`plaintext_still_allowed`].
    pub plaintext: bool,
}

#[derive(Debug)]
pub enum ResolveError {
    Database(sqlx::Error),
    /// The chosen row cannot be used until it is saved again.
    Broken {
        level: Level,
        category: &'static str,
    },
    /// The server name does not resolve: it may be a temporary problem.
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

/// The mailer for the mail of `blog`; `None` (platform digest) always uses the global one.
///
/// Call it once per job: the server address is checked here and fixed in the mailer.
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

/// `true` while the platform allows both an own SMTP and a plaintext connection.
pub async fn plaintext_still_allowed(st: &AppState) -> Result<bool, sqlx::Error> {
    let mut conn = st.db.acquire().await?;
    Ok(smtp_settings::custom_smtp_allowed(st, &mut conn).await? && smtp_settings::plaintext_allowed(&mut conn).await?)
}

/// The first row present between blog and owner, if the platform allows an own SMTP.
async fn tenant_settings(st: &AppState, blog: Uuid) -> Result<Option<(Level, Lookup)>, sqlx::Error> {
    // The connection returns to the pool before the server name is resolved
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

/// The mailer of the row and whether it sends in plaintext.
async fn build(st: &AppState, level: Level, row: Lookup) -> Result<(SmtpMailer, bool), ResolveError> {
    let broken = |category| ResolveError::Broken { level, category };
    let Lookup::Saved(saved) = row else { return Err(broken("invalid_data")) };
    let Saved { mut config, password_unreadable, .. } = *saved;
    if password_unreadable {
        return Err(broken("secrets_unreadable"));
    }
    let allow_private = smtp_guard::allow_private(st);
    // Read again on each job: with the switch off, a saved `none` row no longer sends
    let allow_plaintext = smtp_settings::plaintext_allowed(&mut *st.db.acquire().await?).await?;
    let ip =
        smtp_guard::resolve_destination(&config.host, config.port, config.security, allow_private, allow_plaintext)
            .await
            .map_err(|e| match e {
                SmtpGuardError::Unresolvable => ResolveError::Unresolvable { level },
                _ => broken("destination_refused"),
            })?;
    config.connect_addr = Some(ip);
    // The build error may repeat the sender: it is not propagated
    let mailer = if allow_plaintext { SmtpMailer::new_allowing_plaintext(&config) } else { SmtpMailer::new(&config) };
    let plaintext = config.security == SmtpSecurity::None;
    mailer.map(|m| (m, plaintext)).map_err(|_| broken("invalid_settings"))
}
