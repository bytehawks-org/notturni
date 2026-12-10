//! What the templates must know about the installation: the controller data entered by the administrator and the
//! active features and the values derived from the configuration (so the text describes what the Service really does).

use noct_core::Timestamp;
use noct_core::{ApiError, AppState};
use noct_manifest::ConfigValue;
use sqlx::FromRow;
use std::collections::{BTreeMap, BTreeSet};

/// Days within which a GDPR request is answered (art. 12): same constant as the `gdpr` module.
const DEADLINE_DAYS: i64 = 30;

#[derive(Debug, Default, Clone, FromRow)]
pub struct Settings {
    pub controller_name: Option<String>,
    pub controller_address: Option<String>,
    pub controller_email: Option<String>,
    pub controller_registry: Option<String>,
    pub dpo_contact: Option<String>,
    pub hosting_description: Option<String>,
    pub processors: Option<String>,
    pub backup_retention: Option<String>,
    pub audit_archive_retention: Option<String>,
    pub minimum_age: Option<i32>,
}

pub const SETTINGS_SELECT: &str = "SELECT controller_name, controller_address, controller_email, controller_registry, dpo_contact,
    hosting_description, processors, backup_retention, audit_archive_retention, minimum_age FROM legal_settings WHERE id = 1";

impl Settings {
    pub async fn load(db: &sqlx::PgPool) -> Result<Settings, sqlx::Error> {
        Ok(sqlx::query_as(SETTINGS_SELECT).fetch_optional(db).await?.unwrap_or_default())
    }

    /// Like [`load`](Self::load), inside an already open transaction (it sees changes not yet committed).
    pub async fn load_in(conn: &mut sqlx::PgConnection) -> Result<Settings, sqlx::Error> {
        Ok(sqlx::query_as(SETTINGS_SELECT).fetch_optional(conn).await?.unwrap_or_default())
    }

    /// Field by field, as text (`«»` if empty).
    pub fn values(&self) -> BTreeMap<String, String> {
        let t = |v: &Option<String>| v.clone().unwrap_or_default();
        [
            ("controller_name", t(&self.controller_name)),
            ("controller_address", t(&self.controller_address)),
            ("controller_email", t(&self.controller_email)),
            ("controller_registry", t(&self.controller_registry)),
            ("dpo_contact", t(&self.dpo_contact)),
            ("hosting_description", t(&self.hosting_description)),
            ("processors", t(&self.processors)),
            ("backup_retention", t(&self.backup_retention)),
            ("audit_archive_retention", t(&self.audit_archive_retention)),
            ("minimum_age", self.minimum_age.map(|a| a.to_string()).unwrap_or_default()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
    }
}

#[derive(Debug, Clone)]
pub struct Facts {
    pub flags: BTreeMap<String, bool>,
    /// controller data plus derived values (`instance_fqdn`, `session_days`...), without `last_update`
    pub values: BTreeMap<String, String>,
}

fn int(st: &AppState, module: &str, key: &str) -> Option<i64> {
    match st.module_config.get(module)?.get(key)? {
        ConfigValue::Int(n) => Some(*n),
        _ => None,
    }
}

/// `true` if the newsletter addresses can go through an SMTP chosen by a blog or by a user.
/// It requires the `newsletter` module to be active, and its tables (absent if the module was never enabled,
/// so check them with `to_regclass`) and at least one of these conditions: a saved SMTP row of a blog or user
/// or, only in `platform` mode, the platform switch turned on. In `solo` the own SMTP
/// is always allowed: only a saved configuration counts.
async fn tenant_smtp(st: &AppState, newsletter_on: bool) -> Result<bool, sqlx::Error> {
    if !newsletter_on {
        return Ok(false);
    }
    let tables: bool = sqlx::query_scalar(
        "SELECT to_regclass('newsletter_platform_settings') IS NOT NULL
            AND to_regclass('newsletter_smtp_blog') IS NOT NULL
            AND to_regclass('newsletter_smtp_user') IS NOT NULL",
    )
    .fetch_one(&st.db)
    .await?;
    if !tables {
        return Ok(false);
    }
    sqlx::query_scalar(
        "SELECT (NOT $1 AND EXISTS (SELECT 1 FROM newsletter_platform_settings WHERE id = 1 AND custom_smtp_allowed))
            OR EXISTS (SELECT 1 FROM newsletter_smtp_blog)
            OR EXISTS (SELECT 1 FROM newsletter_smtp_user)",
    )
    .bind(st.is_solo())
    .fetch_one(&st.db)
    .await
}

/// Peers of the federation by role. Set names are sorted, so the text lists them in a stable order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Roles {
    /// Peers that this instance queries: the search text is sent to them.
    pub hub: BTreeSet<String>,
    /// Peers that query this instance: they receive its public posts.
    pub origin: BTreeSet<String>,
}

/// An active federation link with the kinds that were accepted and the flags, as stored.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct LinkRow {
    pub peer_fqdn: String,
    /// `outbound` | `inbound`
    pub direction: String,
    /// `one_way` | `two_way`
    pub mode: String,
    /// Kind of the peer when the link was made.
    pub accepted: String,
    /// Kind of the peer at its last verification, if known.
    pub verified: Option<String>,
    pub share_out: bool,
    pub share_in: bool,
}

/// Active links whose peer is not blocked. Same filter as `effective` in `modules/federation/src/store.rs`.
const LINKS_SELECT: &str = "SELECT l.peer_fqdn, l.direction::text AS direction, l.mode::text AS mode,
    l.peer_kind::text AS accepted, p.kind::text AS verified, l.share_out, l.share_in
    FROM federation_links l LEFT JOIN federation_peers p ON p.fqdn = l.peer_fqdn
    WHERE l.state = 'active' AND l.mode IS NOT NULL AND NOT COALESCE(p.blocked, false)";

/// Same rule as `kinds_allowed` in `modules/federation/src/links.rs`: platform to platform in both
/// modes, solo to platform one way, solo to solo two way. A platform never links to a solo instance.
fn kinds_allowed(requester: &str, receiver: &str, mode: &str) -> bool {
    match (requester, receiver) {
        ("platform", "platform") => true,
        ("solo", "platform") => mode == "one_way",
        ("solo", "solo") => mode == "two_way",
        _ => false,
    }
}

/// Roles of the links that the federation would use. A peer counts only if it is allowed both as
/// accepted and as verified now, as in `effective` of the federation module. In `solo` the hub role
/// can come only from a two-way link with another solo instance.
pub fn link_roles(rows: &[LinkRow], solo: bool) -> Roles {
    let local = if solo { "solo" } else { "platform" };
    let mut roles = Roles::default();
    for row in rows {
        let current = row.verified.as_deref().unwrap_or(&row.accepted);
        let allowed = [row.accepted.as_str(), current].into_iter().all(|peer| match row.direction.as_str() {
            "outbound" => kinds_allowed(local, peer, &row.mode),
            "inbound" => kinds_allowed(peer, local, &row.mode),
            _ => false,
        });
        if !allowed {
            continue;
        }
        if row.share_out {
            roles.origin.insert(row.peer_fqdn.clone());
        }
        if row.share_in {
            roles.hub.insert(row.peer_fqdn.clone());
        }
    }
    roles
}

/// Federation roles of this installation. Empty when the module is off or its tables are missing.
/// The origin role also needs a space that its owner chose to share. Only that check is made here:
/// the indexing and portal settings that the federation module also applies are not read.
async fn federation_roles(st: &AppState) -> Result<Roles, sqlx::Error> {
    if !st.module_enabled("federation") {
        return Ok(Roles::default());
    }
    let tables: bool = sqlx::query_scalar(
        "SELECT to_regclass('federation_links') IS NOT NULL
            AND to_regclass('federation_peers') IS NOT NULL
            AND to_regclass('federation_space_settings') IS NOT NULL",
    )
    .fetch_one(&st.db)
    .await?;
    if !tables {
        return Ok(Roles::default());
    }
    let rows: Vec<LinkRow> = sqlx::query_as(LINKS_SELECT).fetch_all(&st.db).await?;
    let mut roles = link_roles(&rows, st.is_solo());
    let shared: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM federation_space_settings fs
            JOIN blogs b ON b.id = fs.blog_id WHERE fs.shared AND fs.owner_id = b.owner_id)",
    )
    .fetch_one(&st.db)
    .await?;
    if !shared {
        roles.origin.clear();
    }
    Ok(roles)
}

pub async fn compute(st: &AppState, settings: &Settings) -> Result<Facts, ApiError> {
    let on = |m: &str| st.module_enabled(m);
    let tenant_smtp = tenant_smtp(st, on("newsletter")).await?;
    let roles = federation_roles(st).await?;
    let peers = |set: &BTreeSet<String>| set.iter().cloned().collect::<Vec<_>>().join(", ");
    let configured = |module: &str, key: &str| on(module) && st.module_config_str(module, key).is_some();
    let provider = |name: &str| {
        configured("auth_sso", &format!("{name}_client_id")) && configured("auth_sso", &format!("{name}_client_secret"))
    };
    let (google, microsoft, github, linkedin) =
        (provider("google"), provider("microsoft"), provider("github"), provider("linkedin"));
    let sso = google || microsoft || github || linkedin;
    let platform = noct_platform::get(&st.db).await?;
    let retention = noct_platform::audit_retention(st, &platform);
    // reader sign-up (solo only): enabled by the admin, with SMTP and a captcha, as in `GET /config`
    let reader_accounts =
        st.is_solo() && platform.reader_signup_enabled && st.config.smtp.is_some() && st.captcha_secret().is_some();
    // The anti-abuse check (comments open to everyone, reader sign-up) exists only with the keys of
    // Cloudflare Turnstile
    let turnstile =
        (on("comments") || reader_accounts) && st.config.turnstile_site_key.is_some() && st.captcha_secret().is_some();
    let flags: BTreeMap<String, bool> = [
        ("newsletter", on("newsletter")),
        ("comments", on("comments")),
        ("turnstile", turnstile),
        ("sso", sso),
        ("sso_google", google),
        ("sso_microsoft", microsoft),
        ("sso_github", github),
        ("sso_linkedin", linkedin),
        ("mfa", on("auth_mfa")),
        ("custom_domains", on("custom_domains")),
        ("git_sync", on("git_sync")),
        ("link_preview", on("link_preview")),
        ("image_moderation", on("image_moderation") && st.config.moderation_service_url.is_some()),
        ("smtp", st.config.smtp.is_some()),
        ("backup", configured("backup", "s3_bucket")),
        ("audit_archive", st.module_flag("audit", "archive_enabled").unwrap_or(false)),
        ("reports", on("reports")),
        ("gdpr_tools", on("gdpr")),
        ("discovery", on("discovery")),
        // reader accounts (solo only): sign-up with email verification, as in `GET /config`
        ("reader_accounts", reader_accounts),
        ("solo", st.module_config_str("auth", "deployment_mode") == Some("solo")),
        // Recipients that may process data outside the EEA for the active features
        ("transfers", sso || turnstile),
        // Own SMTP of a blog or user: the newsletter addresses pass through the chosen provider
        ("tenant_smtp", tenant_smtp),
        // Federated search, querying side: the typed text goes to the listed instances
        ("federation_hub", !roles.hub.is_empty()),
        // Federated search, answering side: public posts of the shared spaces go to the listed instances
        ("federation_origin", !roles.origin.is_empty()),
        ("federation", !roles.hub.is_empty() || !roles.origin.is_empty()),
        // Remote results in cache: 15 minutes in process memory, 60 minutes with Redis/Valkey
        ("federation_cache_redis", st.services.cache.backend() == "redis"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();

    let mut values = settings.values();
    values.extend(
        [
            ("instance_fqdn", st.config.instance_fqdn.clone()),
            ("session_days", int(st, "auth", "refresh_ttl_days").unwrap_or(30).to_string()),
            ("audit_days", retention.hot_days.to_string()),
            ("audit_archive_days", retention.archive_days.to_string()),
            ("deletion_days", DEADLINE_DAYS.to_string()),
            ("grace_days", noct_blogs::BLOG_DELETE_GRACE_DAYS.to_string()),
            ("federation_hub_peers", peers(&roles.hub)),
            ("federation_origin_peers", peers(&roles.origin)),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v)),
    );
    Ok(Facts { flags, values })
}

/// Update date to write in the text: the publication date, or today for the preview.
pub fn today() -> String {
    Timestamp::now().format_ymd()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(peer: &str, direction: &str, mode: &str, share_out: bool, share_in: bool) -> LinkRow {
        LinkRow {
            peer_fqdn: peer.into(),
            direction: direction.into(),
            mode: mode.into(),
            accepted: "platform".into(),
            verified: None,
            share_out,
            share_in,
        }
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn two_way_link_between_platforms_has_both_roles() {
        let roles = link_roles(&[row("a.example.com", "outbound", "two_way", true, true)], false);
        assert_eq!(roles.hub, set(&["a.example.com"]));
        assert_eq!(roles.origin, set(&["a.example.com"]));
    }

    #[test]
    fn one_way_roles_follow_the_flags() {
        // requested by this instance: it queries the peer, it does not answer it
        let out = link_roles(&[row("b.example.com", "outbound", "one_way", false, true)], false);
        assert_eq!(out.hub, set(&["b.example.com"]));
        assert!(out.origin.is_empty());
        // received by this instance: it answers the peer, it does not query it
        let inb = link_roles(&[row("c.example.com", "inbound", "one_way", true, false)], false);
        assert!(inb.hub.is_empty());
        assert_eq!(inb.origin, set(&["c.example.com"]));
    }

    #[test]
    fn roles_are_sorted_by_peer_name() {
        let rows = [
            row("z.example.com", "outbound", "two_way", true, true),
            row("a.example.com", "outbound", "two_way", true, true),
        ];
        let roles = link_roles(&rows, false);
        assert_eq!(roles.hub.iter().cloned().collect::<Vec<_>>(), ["a.example.com", "z.example.com"]);
    }

    #[test]
    fn no_link_means_no_roles() {
        assert_eq!(link_roles(&[], false), Roles::default());
    }

    #[test]
    fn a_solo_instance_has_no_hub_role_towards_a_platform() {
        // a platform cannot link to a solo, and a one-way request to a platform queries nothing
        let roles = link_roles(&[row("a.example.com", "inbound", "one_way", false, true)], true);
        assert!(roles.hub.is_empty());
        let roles = link_roles(&[row("a.example.com", "outbound", "one_way", true, false)], true);
        assert!(roles.hub.is_empty());
        assert_eq!(roles.origin, set(&["a.example.com"]));
    }

    #[test]
    fn a_two_way_link_between_solo_instances_has_both_roles() {
        for direction in ["outbound", "inbound"] {
            let mut peer = row("s.example.com", direction, "two_way", true, true);
            peer.accepted = "solo".into();
            let roles = link_roles(std::slice::from_ref(&peer), true);
            assert_eq!(roles.hub, set(&["s.example.com"]), "{direction}");
            assert_eq!(roles.origin, set(&["s.example.com"]), "{direction}");
            // now verified as a platform: not allowed
            peer.verified = Some("platform".into());
            assert_eq!(link_roles(&[peer], true), Roles::default(), "{direction}");
        }
    }

    #[test]
    fn solo_instances_have_no_one_way_link() {
        for (direction, share_out) in [("outbound", true), ("inbound", false)] {
            let mut peer = row("s.example.com", direction, "one_way", share_out, !share_out);
            peer.accepted = "solo".into();
            assert_eq!(link_roles(&[peer], true), Roles::default(), "{direction}");
        }
    }

    #[test]
    fn a_solo_peer_is_allowed_only_one_way_towards_a_platform() {
        let mut solo_peer = row("s.example.com", "inbound", "two_way", true, true);
        solo_peer.accepted = "solo".into();
        assert_eq!(link_roles(std::slice::from_ref(&solo_peer), false), Roles::default());
        solo_peer.mode = "one_way".into();
        solo_peer.share_in = false;
        let roles = link_roles(std::slice::from_ref(&solo_peer), false);
        assert_eq!(roles.origin, set(&["s.example.com"]));
        assert!(roles.hub.is_empty());
    }

    #[test]
    fn a_peer_that_is_no_longer_allowed_is_dropped() {
        // accepted as platform, but now verified as solo with a two-way link: not allowed
        let mut peer = row("d.example.com", "outbound", "two_way", true, true);
        peer.verified = Some("solo".into());
        assert_eq!(link_roles(&[peer], false), Roles::default());
    }

    #[test]
    fn unknown_kinds_and_directions_grant_nothing() {
        let mut odd = row("u.example.com", "sideways", "two_way", true, true);
        assert_eq!(link_roles(std::slice::from_ref(&odd), false), Roles::default());
        odd.direction = "outbound".into();
        odd.accepted = "unknown".into();
        assert_eq!(link_roles(std::slice::from_ref(&odd), false), Roles::default());
    }
}
