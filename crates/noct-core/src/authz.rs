use crate::Timestamp;
use crate::{AccessRequirement, ApiError, AppState, Policy, RateKey, RouteSpec};
use axum::http::HeaderMap;
use sqlx::Row;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Actor {
    pub user_id: Uuid,
    pub platform_role: String,
    /// Reader account: only routes flagged `reader` accept it among the authenticated ones.
    pub is_reader: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenOwner {
    /// Core engine (machine-to-machine): no associated user.
    Core,
    User(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenPrincipal {
    pub id: Uuid,
    pub owner: TokenOwner,
}

/// Result of identifying the request.
#[derive(Debug, Clone)]
pub enum Identity {
    Anonymous,
    /// Credentials present but not valid (expired, revoked, tampered...).
    Invalid,
    /// User session (JWT).
    User(Actor),
    Token(TokenPrincipal),
}

/// Request data useful for audit and rate limit.
#[derive(Debug, Clone, Default)]
pub struct RequestMeta {
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

/// Internal header with the IP of the TCP peer: the `noct-api` middleware sets it
/// (always overwriting the one sent by the client).
pub const PEER_IP_HEADER: &str = "x-noct-peer-ip";

/// Client IP. With `trusted_proxies = N` it takes the N-th value from the right of
/// `X-Forwarded-For` (the one written by the last trusted hop: the client controls the
/// values on the left and can forge them). Without enough values, or with
/// 0 trusted proxies, it uses the IP of the peer. A value that is not an IP is discarded.
pub fn client_ip(headers: &HeaderMap, trusted_proxies: usize) -> Option<String> {
    let from_xff = (trusted_proxies > 0)
        .then(|| {
            let parts: Vec<&str> = headers
                .get("x-forwarded-for")?
                .to_str()
                .ok()?
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect();
            parts.len().checked_sub(trusted_proxies).map(|i| parts[i].to_string())
        })
        .flatten();
    from_xff
        .or_else(|| headers.get(PEER_IP_HEADER).and_then(|v| v.to_str().ok()).map(str::to_string))
        .filter(|ip| ip.parse::<std::net::IpAddr>().is_ok())
}

pub fn request_meta(headers: &HeaderMap, trusted_proxies: usize) -> RequestMeta {
    RequestMeta {
        ip: client_ip(headers, trusted_proxies),
        user_agent: headers
            .get(axum::http::header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.chars().take(500).collect()),
    }
}

#[derive(Debug, Clone)]
pub struct Access {
    pub actor: Option<Actor>,
    pub token: Option<TokenPrincipal>,
    pub blog: Option<BlogRef>,
    pub meta: RequestMeta,
}

#[derive(Debug, Clone)]
pub struct BlogRef {
    pub id: Uuid,
    pub slug: String,
    pub owner_id: Uuid,
    pub visibility: String,
    pub is_suspended: bool,
    pub is_paused: bool,
    pub deleted_at: Option<Timestamp>,
}

/// Identifies the caller: API token (`noct_…`) or JWT access token.
pub async fn authenticate(st: &AppState, headers: &HeaderMap) -> Result<Identity, ApiError> {
    let Some(value) = headers.get(axum::http::header::AUTHORIZATION) else {
        return Ok(Identity::Anonymous);
    };
    let Some(token) = value.to_str().ok().and_then(|v| v.strip_prefix("Bearer ")) else {
        return Ok(Identity::Invalid);
    };
    if noct_security::token::is_api_token(token) {
        token_identity(st, token).await
    } else {
        jwt_identity(st, token).await
    }
}

async fn jwt_identity(st: &AppState, token: &str) -> Result<Identity, ApiError> {
    let now = Timestamp::now().unix();
    let Ok(claims) = noct_security::jwt::decode(st.config.jwt_secret.as_bytes(), token, "access", now) else {
        return Ok(Identity::Invalid);
    };
    let row = sqlx::query(
        "SELECT platform_role::text AS role, is_active, is_reader, credentials_changed_at FROM users WHERE id = $1",
    )
    .bind(claims.sub)
    .fetch_optional(&st.db)
    .await?;
    let Some(row) = row else { return Ok(Identity::Invalid) };
    if !row.get::<bool, _>("is_active") {
        return Ok(Identity::Invalid);
    }
    // A password change invalidates the access tokens issued before. `iat` is in whole
    // seconds: compare it with the change truncated to the second, otherwise a login right
    // after the change (same second) would be rejected.
    if let Some(changed) = row.get::<Option<Timestamp>, _>("credentials_changed_at")
        && claims.iat < changed.unix()
    {
        return Ok(Identity::Invalid);
    }
    Ok(Identity::User(Actor { user_id: claims.sub, platform_role: row.get("role"), is_reader: row.get("is_reader") }))
}

async fn token_identity(st: &AppState, token: &str) -> Result<Identity, ApiError> {
    let hash = noct_security::token::sha256_hex(token);
    let row = sqlx::query(
        "SELECT t.id, t.owner_type::text AS owner_type, t.user_id,
                (t.expires_at IS NOT NULL AND t.expires_at <= now()) AS expired,
                (t.revoked_at IS NOT NULL) AS revoked,
                COALESCE(u.is_active, true) AS owner_active,
                COALESCE(u.is_reader, false) AS owner_reader
         FROM api_tokens t LEFT JOIN users u ON u.id = t.user_id
         WHERE t.token_hash = $1",
    )
    .bind(&hash)
    .fetch_optional(&st.db)
    .await?;
    let Some(row) = row else { return Ok(Identity::Invalid) };
    if row.get::<bool, _>("expired") || row.get::<bool, _>("revoked") || !row.get::<bool, _>("owner_active")
        // readers cannot use API tokens, including tokens issued before the account became a reader
        || row.get::<bool, _>("owner_reader")
    {
        return Ok(Identity::Invalid);
    }
    let id: Uuid = row.get("id");
    let owner = match (row.get::<String, _>("owner_type").as_str(), row.get::<Option<Uuid>, _>("user_id")) {
        ("core", None) => TokenOwner::Core,
        ("user", Some(uid)) => TokenOwner::User(uid),
        _ => return Ok(Identity::Invalid), // riga incoerente: meglio rifiutare
    };
    // tracks the last use without a write for each request
    sqlx::query("UPDATE api_tokens SET last_used_at = now() WHERE id = $1 AND (last_used_at IS NULL OR last_used_at < now() - interval '1 minute')")
        .bind(id)
        .execute(&st.db)
        .await?;
    Ok(Identity::Token(TokenPrincipal { id, owner }))
}

/// Blog-scoped read routes that may answer `401 access_required` instead of `404` to an anonymous
/// caller on a `members` blog. For these, `enforce` lets a gated request through and the handler
/// must call `access_gate` (after checking the content exists) or return `404`.
/// Every other scoped route keeps the `404`.
const ACCESS_GATED_ROUTES: &[(&str, &str)] = &[("posts", "list_posts"), ("posts", "get_post_by_permalink")];

/// The `401 access_required` decision, shared by all gated reads. It applies only to an
/// anonymous caller on a `members` blog that is not suspended, paused or in deletion.
/// `private` and every unavailable blog return `None`: the caller keeps the `404`.
pub fn access_gate(blog: &BlogRef, is_authenticated: bool) -> Option<ApiError> {
    let gated = !is_authenticated
        && blog.visibility == "members"
        && !blog.is_suspended
        && !blog.is_paused
        && blog.deleted_at.is_none();
    gated.then(|| ApiError::access_required(AccessRequirement::Login))
}

/// Common pipeline for every route: identity → rate limit → policy → blog in the
/// scope (404) → visibility/write.
pub async fn enforce(
    st: &AppState,
    headers: &HeaderMap,
    route: &RouteSpec,
    blog_slug: Option<&str>,
) -> Result<Access, ApiError> {
    let meta = request_meta(headers, st.config.trusted_proxies);
    let identity = authenticate(st, headers).await?;
    let (actor, token) = match identity {
        Identity::User(a) => (Some(a), None),
        Identity::Token(t) => (None, Some(t)),
        Identity::Anonymous | Identity::Invalid => (None, None),
    };

    if let Some(rate) = &route.rate {
        let who = match (rate.key, &actor) {
            (RateKey::User, Some(a)) => format!("user:{}", a.user_id),
            _ => format!("ip:{}", meta.ip.as_deref().unwrap_or("unknown")),
        };
        let key = format!("{}:{}:{who}", route.module, route.id);
        st.limiter
            .check(&key, rate.max, Duration::from_secs(rate.window_secs))
            .await
            .map_err(ApiError::too_many_requests)?;
    }

    let authenticated = match route.policy {
        Policy::Public => true,
        Policy::User | Policy::BlogWrite | Policy::PlatformRole(_) => actor.is_some(),
        Policy::Token => token.is_some(),
        Policy::UserOrToken => actor.is_some() || token.is_some(),
    };
    if !authenticated {
        return Err(ApiError::unauthorized(crate::tr!("core.not_authenticated")));
    }
    // deny by default: a reader uses an authenticated route only if the manifest allows it
    if !matches!(route.policy, Policy::Public) && !route.reader && actor.as_ref().is_some_and(|a| a.is_reader) {
        return Err(ApiError::forbidden(crate::tr!("core.reader_account_forbidden")));
    }
    if let (Policy::PlatformRole(roles), Some(a)) = (&route.policy, &actor)
        && !roles.contains(&a.platform_role.as_str())
    {
        return Err(ApiError::forbidden(crate::tr!("core.insufficient_permissions")));
    }
    // with `mfa_required_for_admins`, administrators without MFA cannot use the administration area
    if let (Policy::PlatformRole(_), Some(a)) = (&route.policy, &actor)
        && matches!(a.platform_role.as_str(), "super_admin" | "amministratore")
    {
        let blocked: Option<bool> = sqlx::query_scalar(
            "SELECT NOT u.mfa_enabled AND coalesce((SELECT mfa_required_for_admins FROM platform_config WHERE id = 1), FALSE)
             FROM users u WHERE u.id = $1",
        )
        .bind(a.user_id)
        .fetch_optional(&st.db)
        .await?;
        if blocked == Some(true) {
            return Err(ApiError::forbidden(crate::tr!("core.admin_two_factor_required")));
        }
    }

    let mut blog = None;
    if let Some(slug) = blog_slug {
        let b = load_blog(st, slug).await?.ok_or_else(|| ApiError::not_found(crate::tr!("core.blog_not_found")))?;
        match route.policy {
            Policy::BlogWrite => {
                let user = actor.as_ref().map(|a| a.user_id);
                if !can_write_blog(st, user, &b).await? {
                    return Err(ApiError::forbidden(crate::tr!("core.blog_write_required")));
                }
            }
            _ => {
                if !can_view_blog(st, actor.as_ref().map(|a| a.user_id), &b).await? {
                    // These handlers decide between `401 access_required` and `404` themselves
                    // (the 401 needs the content to exist) and MUST NOT return data.
                    let deferred = ACCESS_GATED_ROUTES.contains(&(route.module, route.id))
                        && access_gate(&b, actor.is_some()).is_some();
                    if !deferred {
                        // a blog that is not visible does not reveal that it exists
                        return Err(ApiError::not_found(crate::tr!("core.blog_not_found")));
                    }
                }
            }
        }
        blog = Some(b);
    }
    Ok(Access { actor, token, blog, meta })
}

pub async fn load_blog(st: &AppState, slug: &str) -> Result<Option<BlogRef>, ApiError> {
    let row = sqlx::query(&format!("SELECT {BLOG_REF_COLS} FROM blogs WHERE slug = $1"))
        .bind(slug)
        .fetch_optional(&st.db)
        .await?;
    Ok(row.map(|r| blog_ref(&r)))
}

/// Like [`load_blog`], by id.
pub async fn load_blog_by_id(st: &AppState, id: Uuid) -> Result<Option<BlogRef>, ApiError> {
    let row = sqlx::query(&format!("SELECT {BLOG_REF_COLS} FROM blogs WHERE id = $1"))
        .bind(id)
        .fetch_optional(&st.db)
        .await?;
    Ok(row.map(|r| blog_ref(&r)))
}

const BLOG_REF_COLS: &str = "id, slug, owner_id, visibility::text AS visibility, is_suspended, is_paused, deleted_at";

fn blog_ref(r: &sqlx::postgres::PgRow) -> BlogRef {
    BlogRef {
        id: r.get("id"),
        slug: r.get("slug"),
        owner_id: r.get("owner_id"),
        visibility: r.get("visibility"),
        is_suspended: r.get("is_suspended"),
        is_paused: r.get("is_paused"),
        deleted_at: r.get("deleted_at"),
    }
}

/// Role of `user` in the blog (`None` if not a member; the owner has no membership).
pub async fn membership_role(st: &AppState, user: Uuid, blog: Uuid) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar("SELECT role::text FROM blog_memberships WHERE user_id = $1 AND blog_id = $2")
        .bind(user)
        .bind(blog)
        .fetch_optional(&st.db)
        .await?)
}

/// Who can write: not suspended or deleted; the owner always; a private blog
/// is a diary (owner only); otherwise the author/co-author role.
pub async fn can_write_blog(st: &AppState, user: Option<Uuid>, blog: &BlogRef) -> Result<bool, ApiError> {
    let Some(user) = user else { return Ok(false) };
    if blog.is_suspended || blog.deleted_at.is_some() {
        return Ok(false);
    }
    if blog.owner_id == user {
        return Ok(true);
    }
    if blog.visibility == "private" {
        return Ok(false);
    }
    Ok(matches!(membership_role(st, user, blog.id).await?.as_deref(), Some("autore" | "co_autore")))
}

/// Who can view: suspended → nobody; in deletion → owner only;
/// paused → owner and members; then by visibility public/members/private.
pub async fn can_view_blog(st: &AppState, user: Option<Uuid>, blog: &BlogRef) -> Result<bool, ApiError> {
    if blog.is_suspended {
        return Ok(false);
    }
    if blog.deleted_at.is_some() {
        return Ok(user == Some(blog.owner_id));
    }
    if blog.is_paused {
        let Some(user) = user else { return Ok(false) };
        return Ok(blog.owner_id == user || membership_role(st, user, blog.id).await?.is_some());
    }
    if blog.visibility == "public" {
        return Ok(true);
    }
    let Some(user) = user else { return Ok(false) };
    if blog.visibility == "members" {
        return Ok(true);
    }
    Ok(blog.owner_id == user || membership_role(st, user, blog.id).await?.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut m = HeaderMap::new();
        for (k, v) in pairs {
            m.insert(axum::http::HeaderName::from_bytes(k.as_bytes()).unwrap(), v.parse().unwrap());
        }
        m
    }

    #[test]
    fn client_ip_trusts_only_the_hop_we_control() {
        // a malicious client prepends a fake IP; Traefik appends the real one at the end
        let headers = h(&[("x-forwarded-for", "6.6.6.6, 203.0.113.9")]);
        assert_eq!(client_ip(&headers, 1).as_deref(), Some("203.0.113.9"));
        // two trusted hops (CDN + ingress): the second from the right
        let headers = h(&[("x-forwarded-for", "6.6.6.6, 198.51.100.7, 10.0.0.2")]);
        assert_eq!(client_ip(&headers, 2).as_deref(), Some("198.51.100.7"));
    }

    #[test]
    fn client_ip_falls_back_to_the_peer() {
        assert_eq!(client_ip(&h(&[(PEER_IP_HEADER, "192.0.2.1")]), 1).as_deref(), Some("192.0.2.1"));
        // 0 trusted proxies: the client header is ignored entirely
        let headers = h(&[("x-forwarded-for", "6.6.6.6"), (PEER_IP_HEADER, "192.0.2.1")]);
        assert_eq!(client_ip(&headers, 0).as_deref(), Some("192.0.2.1"));
        // fewer values than the expected proxies: the header is not reliable
        let headers = h(&[("x-forwarded-for", "6.6.6.6"), (PEER_IP_HEADER, "192.0.2.1")]);
        assert_eq!(client_ip(&headers, 2).as_deref(), Some("192.0.2.1"));
        assert_eq!(client_ip(&HeaderMap::new(), 1), None);
    }

    #[test]
    fn client_ip_rejects_garbage() {
        assert_eq!(client_ip(&h(&[("x-forwarded-for", "non-un-ip")]), 1), None);
        assert_eq!(client_ip(&h(&[("x-forwarded-for", "1.2.3.4; DROP TABLE")]), 1), None);
        assert_eq!(client_ip(&h(&[("x-forwarded-for", "2001:db8::1")]), 1).as_deref(), Some("2001:db8::1"));
    }

    #[test]
    fn user_agent_is_truncated() {
        let long = "x".repeat(900);
        let m = request_meta(&h(&[("user-agent", &long)]), 1);
        assert_eq!(m.user_agent.unwrap().len(), 500);
    }
}
