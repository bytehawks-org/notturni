//! Personal domain of a Space: claim, DNS verification (same TXT record as the user domain) and
//! the list of active domains read by the frontend proxy, the CORS layer and the Kubernetes
//! reconciler. A domain is *active* when it is verified and its Space is public, not suspended and
//! not deleted: only then does it serve the Space.

use crate::{DomainRequest, dns, handlers_impl, rules};
use noct_audit::{Entry, user_actor};
use noct_core::{
    Actor, ApiError, AppState, BlogRef, RouteCtx, Timestamp, map_db_error, parse_uuid, revalidate,
    security::token::random_secret,
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use std::collections::HashSet;
use uuid::Uuid;

/// `(domain, slug)` of the active domains, sorted by domain. Empty in `solo` mode.
pub async fn active(st: &AppState) -> Result<Vec<(String, String)>, sqlx::Error> {
    if st.is_solo() {
        return Ok(Vec::new());
    }
    active_in(&st.db).await
}

async fn active_in(db: &PgPool) -> Result<Vec<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT d.domain, b.slug FROM blog_domains d JOIN blogs b ON b.id = d.blog_id
         WHERE d.status = 'verified' AND b.visibility = 'public' AND NOT b.is_suspended AND b.deleted_at IS NULL
         ORDER BY d.domain",
    )
    .fetch_all(db)
    .await
}

/// Replaces the CORS allowlist of this process with the active domains. Errors keep the old set.
pub async fn refresh_origins(st: &AppState) {
    if !st.module_enabled("custom_domains") {
        noct_core::origins::set_extra(HashSet::new());
        return;
    }
    match active(st).await {
        Ok(rows) => {
            noct_core::origins::set_extra(rows.into_iter().map(|(domain, _)| format!("https://{domain}")).collect())
        }
        Err(e) => tracing::warn!(error = %e, "domini degli Spazi non letti: allowlist CORS invariata"),
    }
}

fn actor(ctx: &RouteCtx) -> Result<&Actor, ApiError> {
    ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized(noct_core::tr!("custom_domains.auth_required")))
}

/// The Space of the path, owner only; not available in `solo` mode.
fn owned(ctx: &RouteCtx) -> Result<(&BlogRef, &Actor), ApiError> {
    let actor = actor(ctx)?;
    let blog = ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope `blog` assente"))?;
    if blog.owner_id != actor.user_id {
        return Err(ApiError::forbidden(noct_core::tr!("custom_domains.space_owner_only")));
    }
    if ctx.state.is_solo() {
        return Err(ApiError::bad_request(noct_core::tr!("custom_domains.space_domain_solo")));
    }
    Ok((blog, actor))
}

/// Name to point the domain to with a CNAME: the Space subdomain, or the site host without subdomains.
fn cname_target(st: &AppState, slug: &str) -> String {
    let host = st.config.instance_fqdn.to_lowercase();
    if st.config.subdomains_enabled { format!("{slug}.{host}") } else { host }
}

/// The addresses of the `apex_ipv4`/`apex_ipv6` setting (A or AAAA records of an apex domain).
fn apex_addresses(st: &AppState, key: &str, v6: bool) -> Vec<String> {
    match st.module_config.get("custom_domains").and_then(|c| c.get(key)) {
        Some(noct_manifest::ConfigValue::String(raw)) => rules::addresses(raw, v6),
        _ => Vec::new(),
    }
}

fn out(
    st: &AppState,
    blog: &BlogRef,
    domain: &str,
    status: &str,
    token: &str,
    verified_at: Option<Timestamp>,
) -> Value {
    let active = status == "verified" && blog.visibility == "public" && !blog.is_suspended && blog.deleted_at.is_none();
    json!({
        "domain": domain, "status": status,
        "txt_record_name": rules::txt_record_name(domain), "txt_record_value": rules::txt_record_value(token),
        "cname_target": cname_target(st, &blog.slug), "active": active, "verified_at": verified_at,
        "apex": rules::is_apex(domain),
        "a_records": apex_addresses(st, "apex_ipv4", false), "aaaa_records": apex_addresses(st, "apex_ipv6", true),
    })
}

async fn audit(
    conn: &mut PgConnection,
    ctx: &RouteCtx,
    actor: &Actor,
    blog: &BlogRef,
    action: &str,
    payload: Value,
) -> Result<(), ApiError> {
    let who = user_actor(&mut *conn, actor.user_id).await.map_err(ApiError::internal)?;
    noct_audit::record(
        conn,
        Entry { action, actor: who, target: Some(("blog", blog.id)), blog_id: Some(blog.id), meta: &ctx.meta, payload },
    )
    .await
    .map_err(ApiError::internal)
}

/// After a change that can add or remove an active domain: the Space pages (canonical address), the
/// portal feeds and sitemaps (domain list)
/// and the CORS allowlist of this replica.
async fn changed(st: &AppState, slug: &str) {
    st.services.revalidate.spawn(vec![revalidate::blog(slug), revalidate::feed()]);
    refresh_origins(st).await;
}

type Row = (String, String, String, Option<Timestamp>);

async fn current(db: &PgPool, blog: &BlogRef) -> Result<Option<Row>, ApiError> {
    Ok(sqlx::query_as(
        "SELECT domain, verification_token, status::text, verified_at FROM blog_domains WHERE blog_id = $1",
    )
    .bind(blog.id)
    .fetch_optional(db)
    .await?)
}

pub async fn get_blog_domain(ctx: RouteCtx) -> Result<Value, ApiError> {
    let (blog, _) = owned(&ctx)?;
    let (domain, token, status, verified_at) = current(&ctx.state.db, blog)
        .await?
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("custom_domains.domain_not_set")))?;
    Ok(out(&ctx.state, blog, &domain, &status, &token, verified_at))
}

/// Registers (or replaces) the domain of the Space, pending verification.
pub async fn set_blog_domain(ctx: RouteCtx, body: DomainRequest) -> Result<Value, ApiError> {
    let (blog, actor) = owned(&ctx)?;
    let domain =
        rules::validate_domain(&body.domain, &ctx.state.config.instance_fqdn).map_err(ApiError::bad_request)?;
    let previous = current(&ctx.state.db, blog).await?;
    if let Some((same, token, status, verified_at)) = &previous
        && *same == domain
    {
        // The same domain again: nothing to reset (a verified domain stays verified)
        return Ok(out(&ctx.state, blog, same, status, token, *verified_at));
    }
    let token = random_secret(16);
    let mut tx = ctx.state.db.begin().await?;
    // Only a domain already verified by another Space blocks: a pending claim proves nothing
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM blog_domains WHERE domain = $1 AND blog_id <> $2 AND status = 'verified')",
    )
    .bind(&domain)
    .bind(blog.id)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(ApiError::conflict(noct_core::tr!("custom_domains.space_domain_taken")));
    }
    sqlx::query("DELETE FROM blog_domains WHERE domain = $1 AND blog_id <> $2 AND status <> 'verified'")
        .bind(&domain)
        .bind(blog.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO blog_domains (blog_id, domain, verification_token, created_by_id) VALUES ($1, $2, $3, $4)
         ON CONFLICT ON CONSTRAINT uq_blog_domains_blog DO UPDATE SET domain = EXCLUDED.domain,
            verification_token = EXCLUDED.verification_token, status = 'pending', verified_at = NULL,
            created_by_id = EXCLUDED.created_by_id, updated_at = now()",
    )
    .bind(blog.id)
    .bind(&domain)
    .bind(&token)
    .bind(actor.user_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let taken = noct_core::tr!("custom_domains.space_domain_taken");
        map_db_error(e, &[("uq_blog_domains_domain", 409, taken.as_str())])
    })?;
    let was_verified = previous.as_ref().is_some_and(|p| p.2 == "verified");
    audit(&mut tx, &ctx, actor, blog, "blog.domain_set", json!({"domain": domain, "previous": previous.map(|p| p.0)}))
        .await?;
    tx.commit().await?;
    if was_verified {
        changed(&ctx.state, &blog.slug).await;
    }
    Ok(out(&ctx.state, blog, &domain, "pending", &token, None))
}

/// Queries DNS: if the TXT record matches, the domain is verified and serves the Space.
pub async fn verify_blog_domain(ctx: RouteCtx) -> Result<Value, ApiError> {
    let (blog, actor) = owned(&ctx)?;
    let (domain, token, status, verified_at) = current(&ctx.state.db, blog)
        .await?
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("custom_domains.domain_not_set")))?;
    if status == "verified" {
        return Ok(out(&ctx.state, blog, &domain, &status, &token, verified_at));
    }
    let found = dns::txt_matches(
        &handlers_impl::dns_server(&ctx),
        handlers_impl::dns_timeout(&ctx),
        &rules::txt_record_name(&domain),
        &rules::txt_record_value(&token),
    )
    .await;
    if !found {
        sqlx::query("UPDATE blog_domains SET status = 'failed', updated_at = now() WHERE blog_id = $1 AND domain = $2 AND status <> 'verified'")
            .bind(blog.id)
            .bind(&domain)
            .execute(&ctx.state.db)
            .await?;
        return Err(ApiError::bad_request(noct_core::tr!("custom_domains.txt_record_mismatch")));
    }
    let mut tx = ctx.state.db.begin().await?;
    // Another Space may have verified the same domain in the meantime: the first one wins
    let verified_at: Option<Timestamp> = sqlx::query_scalar(
        "UPDATE blog_domains SET status = 'verified', verified_at = now(), updated_at = now()
         WHERE blog_id = $1 AND domain = $2
           AND NOT EXISTS (SELECT 1 FROM blog_domains o WHERE o.domain = $2 AND o.blog_id <> $1 AND o.status = 'verified')
         RETURNING verified_at",
    )
    .bind(blog.id)
    .bind(&domain)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(verified_at) = verified_at else {
        return Err(ApiError::conflict(noct_core::tr!("custom_domains.space_domain_taken")));
    };
    audit(&mut tx, &ctx, actor, blog, "blog.domain_verified", json!({"domain": domain})).await?;
    tx.commit().await?;
    changed(&ctx.state, &blog.slug).await;
    Ok(out(&ctx.state, blog, &domain, "verified", &token, Some(verified_at)))
}

pub async fn delete_blog_domain(ctx: RouteCtx) -> Result<(), ApiError> {
    let (blog, actor) = owned(&ctx)?;
    let mut tx = ctx.state.db.begin().await?;
    let removed: Option<(String, String)> =
        sqlx::query_as("DELETE FROM blog_domains WHERE blog_id = $1 RETURNING domain, status::text")
            .bind(blog.id)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some((domain, _)) = &removed {
        audit(&mut tx, &ctx, actor, blog, "blog.domain_removed", json!({"domain": domain})).await?;
    }
    tx.commit().await?;
    if removed.is_some_and(|(_, status)| status == "verified") {
        changed(&ctx.state, &blog.slug).await;
    }
    Ok(())
}

/// Public: the domains that serve a Space. Their Spaces are public, and so are the domains in DNS.
pub async fn list_domain_mappings(ctx: RouteCtx) -> Result<Value, ApiError> {
    let rows = active(&ctx.state).await?;
    Ok(Value::Array(rows.into_iter().map(|(domain, slug)| json!({"domain": domain, "slug": slug})).collect()))
}

type AdminRow = (Uuid, String, String, bool, String, String, String, Option<Timestamp>, Timestamp);

/// Platform staff: the domains of every Space, with the state, the Space and its owner.
pub async fn admin_list_blog_domains(ctx: RouteCtx) -> Result<Value, ApiError> {
    actor(&ctx)?;
    let q = ctx.query.get("q").map(|q| q.trim().to_lowercase()).unwrap_or_default();
    let rows: Vec<AdminRow> = sqlx::query_as(
        "SELECT d.id, d.domain, d.status::text,
                d.status = 'verified' AND b.visibility = 'public' AND NOT b.is_suspended AND b.deleted_at IS NULL,
                b.slug, b.title, u.username, d.verified_at, d.created_at
         FROM blog_domains d JOIN blogs b ON b.id = d.blog_id JOIN users u ON u.id = b.owner_id
         WHERE $1 = '' OR d.domain LIKE '%' || $1 || '%' OR lower(b.slug) LIKE '%' || $1 || '%'
            OR lower(b.title) LIKE '%' || $1 || '%'
         ORDER BY d.created_at DESC LIMIT 500",
    )
    .bind(&q)
    .fetch_all(&ctx.state.db)
    .await?;
    Ok(Value::Array(
        rows.into_iter()
            .map(|(id, domain, status, active, slug, title, owner, verified_at, created_at)| {
                json!({
                    "id": id, "domain": domain, "status": status, "active": active, "blog_slug": slug,
                    "blog_title": title, "owner_username": owner, "verified_at": verified_at, "created_at": created_at,
                })
            })
            .collect(),
    ))
}

/// Platform staff: removes the domain of a Space (for example a domain used to mislead).
pub async fn admin_delete_blog_domain(ctx: RouteCtx) -> Result<(), ApiError> {
    let actor = actor(&ctx)?;
    let id = parse_uuid(ctx.path.get("id").map(String::as_str).unwrap_or_default())?;
    let mut tx = ctx.state.db.begin().await?;
    let removed: Option<(String, String, Uuid, String)> = sqlx::query_as(
        "DELETE FROM blog_domains d USING blogs b WHERE d.id = $1 AND b.id = d.blog_id
         RETURNING d.domain, d.status::text, b.id, b.slug",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((domain, status, blog_id, slug)) = removed else {
        return Err(ApiError::not_found(noct_core::tr!("custom_domains.domain_not_set")));
    };
    let who = user_actor(&mut tx, actor.user_id).await.map_err(ApiError::internal)?;
    noct_audit::record(
        &mut tx,
        Entry {
            action: "blog.domain_removed_by_admin",
            actor: who,
            target: Some(("blog", blog_id)),
            blog_id: Some(blog_id),
            meta: &ctx.meta,
            payload: json!({"domain": domain}),
        },
    )
    .await
    .map_err(ApiError::internal)?;
    tx.commit().await?;
    if status == "verified" {
        changed(&ctx.state, &slug).await;
    }
    Ok(())
}
