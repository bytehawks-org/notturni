use noct_core::{ApiError, RouteCtx};
use serde_json::{Value, json};

/// Panoramica di piattaforma: KPI, code aperte, audit di oggi, salute dei servizi. Un moderatore vede
/// gli stessi numeri (sono aggregati, nessun dato personale). Le code dei moduli opzionali valgono 0
/// finché il modulo è spento; quando è attivo il modulo sovrascrive il contatore.
pub async fn admin_overview(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let (
        users_total,
        users_new_7d,
        blogs_total,
        blogs_suspended,
        posts_published,
        posts_in_review,
        hidden,
        audit_today,
    ): (i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM users),
                (SELECT count(*) FROM users WHERE created_at >= now() - interval '7 days'),
                (SELECT count(*) FROM blogs),
                (SELECT count(*) FROM blogs WHERE is_suspended),
                (SELECT count(*) FROM posts WHERE status = 'published' AND published_at <= now()),
                (SELECT count(*) FROM posts WHERE status = 'pending_review'),
                (SELECT count(*) FROM posts WHERE is_hidden),
                (SELECT count(*) FROM audit_log WHERE occurred_at >= date_trunc('day', now()))",
    )
    .fetch_one(&st.db)
    .await?;
    let mut out = json!({
        "users_total": users_total, "users_new_7d": users_new_7d, "blogs_total": blogs_total,
        "blogs_suspended": blogs_suspended, "posts_published": posts_published,
        "queue_pending_comments": 0, "queue_posts_in_review": posts_in_review, "queue_hidden_posts": hidden,
        "queue_open_reports": 0, "audit_today": audit_today,
        "deployment_mode": st.module_config_str("auth", "deployment_mode").unwrap_or("platform"),
    });
    let map = out.as_object_mut().expect("oggetto");
    map.extend(st.admin_sections.overview(st).await?);

    let mut services = vec![json!({"name": "postgres", "status": "ok", "detail": null})];
    for (name, backend, result) in st.services.check().await {
        services.push(json!({
            "name": name, "status": if result.is_ok() { "ok" } else { "down" }, "detail": backend,
        }));
    }
    services.push(match st.services.moderation.health().await {
        None => json!({"name": "moderation", "status": "unconfigured", "detail": null}),
        Some(up) => json!({"name": "moderation", "status": if up { "ok" } else { "down" }, "detail": null}),
    });
    map.insert("services".into(), Value::Array(services));
    map.insert("monitoring".into(), monitoring(&ctx).await);
    Ok(out)
}

/// Time limit of each monitoring probe: a slow dependency must not slow the overview.
const MONITOR_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// Monitoring summary for the dashboard card. Aggregates only; the token is never read out, only
/// its presence. Any value that cannot be read (DB or NATS down, timeout) is `null`.
async fn monitoring(ctx: &RouteCtx) -> Value {
    let st = &ctx.state;
    let (outbox, bus) = tokio::join!(
        tokio::time::timeout(MONITOR_TIMEOUT, noct_core::bus::outbox::pending_stats(&st.db)),
        tokio::time::timeout(MONITOR_TIMEOUT, st.services.bus.backlog()),
    );
    let outbox = outbox.ok().and_then(Result::ok);
    let dlq = bus.ok().and_then(Result::ok).and_then(|b| b.dlq_messages);
    json!({
        "enabled": st.config.telemetry.monitoring_token.is_some(),
        "outbox_pending": outbox.map(|o| o.0),
        // an empty queue has no oldest message: report 0
        "outbox_oldest_age_seconds": outbox.map(|o| o.1.unwrap_or(0.0).max(0.0)),
        "dlq_messages": dlq.map(|v| v as i64),
    })
}
