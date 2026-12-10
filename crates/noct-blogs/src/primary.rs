//! Primary blog of the instance in `solo` mode: created idempotently at the first
//! registration and at startup, marked in `platform_config.primary_blog_id`.

use crate::rules;
use noct_audit::{AuditActor, Entry};
use noct_core::{ApiError, RequestMeta};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

/// Transactional lock shared with the registration (`noct-auth`): it serializes the first
/// registration, the startup and the replicas that start together.
pub const REGISTRATION_LOCK: i64 = 727_274_001;

/// Site data used to name the primary blog.
#[derive(Debug, Clone, Default)]
pub struct SiteInfo {
    /// `NOCT_SITE_NAME`. The name saved in `/admin/seo` wins over it; with neither, the owner's
    /// username is used.
    pub name: Option<String>,
}

impl SiteInfo {
    /// Reads `auth.site_name` (`NOCT_SITE_NAME`) from the module configuration.
    pub fn from_state(st: &noct_core::AppState) -> Self {
        Self { name: st.module_config_str("auth", "site_name").map(str::to_string) }
    }
}

/// Slug derived from a free name: lowercase ASCII, digits and hyphens; never empty.
pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    for c in input.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    // leaves room for the `-N` suffix within 63 characters
    let out = out.trim_end_matches('-');
    let out: String = out.chars().take(55).collect();
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "blog".into() } else { out }
}

/// Logs (one line, slugs only) the existing blogs that collide with the site routes in
/// solo mode, excluding the primary blog. It neither renames nor deletes anything: a query
/// error is only logged, it does not block the startup.
async fn warn_route_collisions(conn: &mut PgConnection, primary: Option<Uuid>) -> Result<(), ApiError> {
    let reserved: Vec<&str> = rules::SOLO_ROUTE_COLLISIONS.to_vec();
    let found: Result<Vec<String>, sqlx::Error> =
        sqlx::query_scalar("SELECT slug FROM blogs WHERE slug = ANY($1) AND id IS DISTINCT FROM $2 ORDER BY slug")
            .bind(reserved)
            .bind(primary)
            .fetch_all(&mut *conn)
            .await;
    match found {
        Ok(slugs) if !slugs.is_empty() => {
            tracing::warn!(slugs = ?slugs, "blog solo con slug in collisione con le rotte del sito");
        }
        Ok(_) => {}
        Err(e) => tracing::error!(error = %e, "controllo delle collisioni di slug non riuscito"),
    }
    Ok(())
}

/// Site name saved from the web (`/admin/seo`, table `site_branding` of the optional `branding`
/// module): it wins over `NOCT_SITE_NAME`. `None` without the table or without a value.
async fn saved_site_name(conn: &mut PgConnection) -> Result<Option<String>, ApiError> {
    let table: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('site_branding')::text").fetch_one(&mut *conn).await?;
    if table.is_none() {
        return Ok(None);
    }
    Ok(sqlx::query_scalar("SELECT site_name FROM site_branding WHERE id = 1")
        .fetch_optional(&mut *conn)
        .await?
        .flatten())
}

/// Ensures that the primary blog exists. `Ok(None)` if it was already there (valid marker), `Ok(Some(id))`
/// if it created it. The marker is valid only if it points to an existing blog: after a final deletion
/// (`purge_deleted`) the blog is recreated at the next startup. A blog in its grace period
/// (`deleted_at` set) still exists and stays restorable.
///
/// Call inside a transaction: it takes [`REGISTRATION_LOCK`] and writes blog, marker and
/// audit (`blog.primary_created`, system actor) together.
pub async fn ensure_primary_blog(
    conn: &mut PgConnection,
    owner_id: Uuid,
    site: &SiteInfo,
) -> Result<Option<Uuid>, ApiError> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(REGISTRATION_LOCK).execute(&mut *conn).await?;
    let platform = noct_platform::get_in(&mut *conn).await?;
    let current: Option<Uuid> =
        sqlx::query_scalar("SELECT primary_blog_id FROM platform_config WHERE id = 1 FOR UPDATE")
            .fetch_one(&mut *conn)
            .await?;
    warn_route_collisions(conn, current).await?;
    if let Some(id) = current {
        let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM blogs WHERE id = $1)")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
        if exists {
            return Ok(None);
        }
    }
    let username: String =
        sqlx::query_scalar("SELECT username FROM users WHERE id = $1").bind(owner_id).fetch_one(&mut *conn).await?;
    let saved = saved_site_name(conn).await?;
    let name = [saved.as_deref(), site.name.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|n| !n.is_empty())
        .unwrap_or(&username);
    let title: String = name.chars().take(255).collect();
    let base = slugify(name);
    let mut n = 1u32;
    let slug = loop {
        let candidate = if n == 1 { base.clone() } else { format!("{base}-{n}") };
        n += 1;
        if rules::validate_slug_solo(&candidate).is_err() {
            continue;
        }
        let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM blogs WHERE slug = $1)")
            .bind(&candidate)
            .fetch_one(&mut *conn)
            .await?;
        if !taken {
            break candidate;
        }
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO blogs (slug, title, owner_id, visibility, default_locale, kind, display_mode)
         VALUES ($1, $2, $3, 'public', $4, 'blog', 'feed') RETURNING id",
    )
    .bind(&slug)
    .bind(&title)
    .bind(owner_id)
    .bind(&platform.default_locale)
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query("UPDATE platform_config SET primary_blog_id = $1 WHERE id = 1").bind(id).execute(&mut *conn).await?;
    noct_audit::record(
        conn,
        Entry {
            action: "blog.primary_created",
            actor: AuditActor::System,
            target: Some(("blog", id)),
            blog_id: Some(id),
            meta: &RequestMeta::default(),
            payload: json!({ "slug": slug, "owner_id": owner_id }),
        },
    )
    .await
    .map_err(ApiError::internal)?;
    Ok(Some(id))
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn site_named_like_a_root_page_gets_a_suffixed_solo_slug() {
        // same logic as the loop in `ensure_primary_blog`: reserved candidates are skipped
        let base = slugify("Media");
        assert_eq!(base, "media");
        assert!(crate::rules::validate_slug_solo(&base).is_err());
        assert!(crate::rules::validate_slug_solo("media-2").is_ok());
    }

    #[test]
    fn slugify_produces_valid_slugs() {
        assert_eq!(slugify("Il Mio Diario"), "il-mio-diario");
        assert_eq!(slugify("  --Anna_Rossi.. "), "anna-rossi");
        assert_eq!(slugify("Città"), "citt");
        assert_eq!(slugify("???"), "blog");
        assert_eq!(slugify(&"a".repeat(100)).len(), 55);
    }
}
