//! Jobs of the module (`[jobs.*]` in module.toml).

use crate::{
    content,
    handlers_impl::{SUBJECT_CAMPAIGN, Settings, load_settings},
    list_key,
    mailer::{ResolveError, Resolved, plaintext_still_allowed, resolve_mailer},
    tokens,
};
use noct_core::Timestamp;
use noct_core::{
    AppState,
    bus::{HandlerError, Kind, Message, outbox},
    mail::{Email, MailError},
    markdown::{render_safe_html, snippet::strip_tags},
};
use noct_posts::permalink::Permalinks;
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

const BATCH: i64 = 100;
/// The same value as `[jobs.send_campaign] max_deliver` in module.toml.
const CAMPAIGN_MAX_DELIVER: u32 = 5;

fn retry(e: impl ToString) -> HandlerError {
    HandlerError::Retry(e.to_string())
}

fn fqdn(st: &AppState) -> &str {
    &st.config.instance_fqdn
}

fn payload_uuid(msg: &Message, key: &str) -> Result<Uuid, HandlerError> {
    msg.payload
        .get(key)
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| HandlerError::Permanent(format!("payload senza `{key}` valido")))
}

// ---- conferma -------------------------------------------------------------------------------------------------------

/// An unusable SMTP row does not improve by retrying; the rest does.
fn resolve_failure(e: ResolveError) -> HandlerError {
    match e {
        ResolveError::Broken { .. } => HandlerError::Permanent(e.to_string()),
        ResolveError::Database(_) | ResolveError::Unresolvable { .. } => retry(e),
    }
}

/// Subject and body of the confirmation email in the space language (`it`; English for any other).
fn confirmation_text(locale: &str, label: &str, link: &str) -> (String, String) {
    let hours = crate::CONFIRM_TTL_HOURS;
    if locale == "it" {
        (
            format!("Conferma la tua iscrizione alla newsletter di {label}"),
            format!(
                "Conferma la tua iscrizione alla newsletter di {label} cliccando questo link:\n\n{link}\n\n\
                 Il link scade tra {hours} ore. Se non hai richiesto tu questa iscrizione, ignora pure questa email."
            ),
        )
    } else {
        (
            format!("Confirm your subscription to the {label} newsletter"),
            format!(
                "Confirm your subscription to the {label} newsletter by clicking this link:\n\n{link}\n\n\
                 The link expires in {hours} hours. If you did not request this subscription, ignore this email."
            ),
        )
    }
}

/// Sends the confirmation link. The message carries only the subscriber id: the token is derived here.
/// In `solo` it uses the blog or owner SMTP; in the platform it always uses the global one.
pub async fn send_confirmation(st: AppState, msg: Message) -> Result<(), HandlerError> {
    let id = payload_uuid(&msg, "subscriber_id")?;
    let row: Option<(String, String, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT email, status::text, blog_id, confirm_nonce FROM newsletter_subscribers
         WHERE id = $1 AND (confirm_expires_at IS NULL OR confirm_expires_at > now())",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await
    .map_err(retry)?;
    // Already confirmed, unsubscribed, expired or deleted: nothing to send
    let Some((email, status, blog, Some(nonce))) = row else { return Ok(()) };
    if status != "pending" {
        return Ok(());
    }
    let (label, locale): (String, String) = match blog {
        Some(b) => sqlx::query_as("SELECT title, default_locale FROM blogs WHERE id = $1")
            .bind(b)
            .fetch_optional(&st.db)
            .await
            .map_err(retry)?
            .unwrap_or_default(),
        None => ("Notturni".to_string(), "en".to_string()),
    };
    let link = format!(
        "https://{}/newsletter/confirm?token={}",
        fqdn(&st),
        tokens::confirm_token(st.config.jwt_secret.as_bytes(), id, nonce)
    );
    let (subject, body) = confirmation_text(&locale, &label, &link);
    let mailer = resolve_mailer(&st, blog.filter(|_| st.is_solo())).await.map_err(resolve_failure)?;
    mailer
        .mailer
        .send(&Email::text(email, subject, body))
        .await
        // The error text may contain addresses: only the category passes
        .map_err(|e| match e {
            MailError::NotConfigured => retry(e),
            e => retry(format!("invio fallito ({}): {}", mailer.level.as_str(), e.category())),
        })
}

// ---- campagne -------------------------------------------------------------------------------------------------------

struct Content {
    subject: String,
    text: String,
    markdown: String,
}

enum Outcome {
    Send(Content),
    /// Nothing to send: the post no longer exists, the blog is not reachable…
    Skip(&'static str, &'static str),
}

async fn build_content(
    st: &AppState,
    links: &Permalinks,
    kind: &str,
    post: Option<Uuid>,
    blog_slug: Option<&str>,
    subject: String,
    body_markdown: Option<String>,
) -> Result<Outcome, sqlx::Error> {
    if kind != "post_notification" {
        let body = body_markdown.unwrap_or_default();
        return Ok(Outcome::Send(Content { subject, text: body.clone(), markdown: body }));
    }
    let (Some(post), Some(blog_slug)) = (post, blog_slug) else {
        return Ok(Outcome::Skip("failed", "notifica senza post"));
    };
    let row: Option<(String, String, String, bool)> = sqlx::query_as(
        "SELECT title, slug, CASE WHEN password_hash IS NULL THEN content ELSE '' END,
                (status = 'published' AND NOT is_hidden) FROM posts WHERE id = $1",
    )
    .bind(post)
    .fetch_optional(&st.db)
    .await?;
    let Some((title, slug, content, visible)) = row else { return Ok(Outcome::Skip("failed", "post non trovato")) };
    if !visible {
        return Ok(Outcome::Skip("canceled", "il post non è più pubblicato"));
    }
    let excerpt = content::excerpt(&strip_tags(&content));
    let url = noct_core::permalink::absolute_url(st, blog_slug, &links.of(blog_slug, &slug)).await;
    Ok(Outcome::Send(Content {
        subject,
        text: format!("{title}\n\n{excerpt}\n\nLeggi tutto: {url}"),
        markdown: format!("### {title}\n\n{excerpt}\n\n[Leggi tutto]({url})"),
    }))
}

async fn finish(db: &sqlx::PgPool, id: Uuid, status: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE newsletter_campaigns SET status = $2::newsletter_campaign_status, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .execute(db)
    .await
    .map(|_| ())
}

/// Sends a campaign to the confirmed subscribers of the list. Idempotent: whoever has already received the
/// campaign (`newsletter_deliveries`) does not receive it again if the send resumes; a lock
/// advisory prevents two workers from working on the same campaign.
pub async fn send_campaign(st: AppState, msg: Message) -> Result<(), HandlerError> {
    let id = payload_uuid(&msg, "campaign_id")?;
    let mut lock = st.db.acquire().await.map_err(retry)?;
    let key = format!("newsletter:campaign:{id}");
    let got: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock(hashtextextended($1, 0))")
        .bind(&key)
        .fetch_one(&mut *lock)
        .await
        .map_err(retry)?;
    if !got {
        return Err(retry("campagna già in invio da un altro worker"));
    }
    let result = process(&st, id, msg.delivered).await;
    // If the connection drops, the lock is released by itself
    let _ = sqlx::query("SELECT pg_advisory_unlock(hashtextextended($1, 0))").bind(&key).execute(&mut *lock).await;
    result
}

type CampaignHead = (String, String, Option<Uuid>, Option<Uuid>, String, Option<String>);

async fn process(st: &AppState, id: Uuid, delivered: u32) -> Result<(), HandlerError> {
    let head: Option<CampaignHead> = sqlx::query_as(
        "SELECT kind::text, status::text, blog_id, post_id, subject, body_markdown FROM newsletter_campaigns WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await
    .map_err(retry)?;
    // Cancelled, already sent, no longer sending or gone (redelivery): nothing to do
    let Some((kind, status, blog, post, subject, body)) = head else { return Ok(()) };
    if status != "sending" {
        return Ok(());
    }
    let (label, slug) = match blog {
        None => ("Notturni".to_string(), None),
        Some(b) => {
            let row: Option<(String, String, bool)> = sqlx::query_as(
                "SELECT title, slug, (NOT is_suspended AND NOT is_paused AND deleted_at IS NULL) FROM blogs WHERE id = $1",
            )
            .bind(b)
            .fetch_optional(&st.db)
            .await
            .map_err(retry)?;
            match row {
                Some((title, slug, true)) => (title, Some(slug)),
                _ => {
                    tracing::info!(campaign = %id, "blog sospeso, in pausa o cancellato: campagna annullata");
                    return finish(&st.db, id, "canceled").await.map_err(retry);
                }
            }
        }
    };
    let links = Permalinks::load(st).await.map_err(|e| retry(format!("{e:?}")))?;
    let mut content =
        match build_content(st, &links, &kind, post, slug.as_deref(), subject, body).await.map_err(retry)? {
            Outcome::Send(c) => c,
            Outcome::Skip(status, why) => {
                tracing::warn!(campaign = %id, why, "campagna non inviabile");
                return finish(&st.db, id, status).await.map_err(retry);
            }
        };
    let mailer = match resolve_mailer(st, blog).await {
        Ok(m) => m,
        Err(e) => {
            // After the last delivery the campaign must not stay "sending"
            let last = matches!(e, ResolveError::Unresolvable { .. }) && delivered >= CAMPAIGN_MAX_DELIVER;
            if last || matches!(e, ResolveError::Broken { .. }) {
                tracing::error!(campaign = %id, error = %e, "campagna non inviata");
                finish(&st.db, id, "failed").await.map_err(retry)?;
            }
            return Err(resolve_failure(e));
        }
    };
    let settings = load_settings(&st.db, blog).await.map_err(retry)?;
    let rendered = if kind == "post_notification" {
        render_safe_html(&content.markdown)
    } else if st.module_enabled("snippets") {
        // `[[noct:...]]` tags of the campaign: HTML in the HTML part, text in the text part
        let doc = noct_snippets::engine::Doc { blog_id: blog, post_id: None };
        let (html, text) = noct_snippets::expand::render_document(st, &doc, &content.markdown)
            .await
            .map_err(|e| retry(format!("{e:?}")))?;
        content.text = text;
        html
    } else {
        // module off: the tags are not shown as text
        content.text = strip_tags(&content.text);
        render_safe_html(&strip_tags(&content.markdown))
    };
    // the frame of the `layouts` module (`newsletter` page), when the Space or the platform has one
    let frame = noct_layouts::email::saved(st, blog).await.map_err(retry)?;
    let rendered = match frame {
        Some(layout) => {
            let space = slug.as_deref().zip(blog).map(|(slug, id)| noct_layouts::email::Space { id, slug });
            let body = noct_layouts::email::Body { html: &rendered, text: &content.text };
            let (html, text) =
                noct_layouts::email::render(st, space, &layout, body).await.map_err(|e| retry(format!("{e:?}")))?;
            content.text = text;
            html
        }
        None => rendered,
    };
    // A post notification goes to whoever was subscribed when the post came out: the event is handled
    // asynchronously, and a reader who confirms in between must not receive an older post as news
    let cutoff: Option<Timestamp> = match (kind.as_str(), post) {
        ("post_notification", Some(post)) => sqlx::query_scalar("SELECT published_at FROM posts WHERE id = $1")
            .bind(post)
            .fetch_optional(&st.db)
            .await
            .map_err(retry)?
            .flatten(),
        _ => None,
    };
    let key = list_key(blog);
    let failed = deliver(st, &mailer, id, &key, cutoff, &label, &content, &rendered, &settings).await?;
    let sent: i64 = sqlx::query_scalar("SELECT count(*) FROM newsletter_deliveries WHERE campaign_id = $1")
        .bind(id)
        .fetch_one(&st.db)
        .await
        .map_err(retry)?;
    sqlx::query(
        "UPDATE newsletter_campaigns SET status = 'sent', sent_at = now(), recipient_count = $2, failed_count = $3,
                updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(sent as i32)
    .bind(failed)
    .execute(&st.db)
    .await
    .map_err(retry)?;
    tracing::info!(campaign = %id, recipients = sent, failed, "campagna inviata");
    Ok(())
}

/// Sends to all recipients not yet reached; returns how many sends failed.
#[allow(clippy::too_many_arguments)] // internal function with a single caller
async fn deliver(
    st: &AppState,
    mailer: &Resolved,
    campaign: Uuid,
    list: &str,
    cutoff: Option<Timestamp>,
    label: &str,
    content: &Content,
    rendered: &str,
    settings: &Settings,
) -> Result<i32, HandlerError> {
    let secret = st.config.jwt_secret.as_bytes();
    let (mut last, mut failed) = (Uuid::nil(), 0);
    loop {
        // The subscribers are read again for each block: whoever unsubscribes during the send does not receive the rest
        let batch: Vec<(Uuid, String, Option<Timestamp>)> = sqlx::query_as(
            "SELECT s.id, s.email, s.confirmed_at FROM newsletter_subscribers s
             WHERE s.list_key = $1 AND s.status = 'confirmed' AND s.id > $2
               AND NOT EXISTS (SELECT 1 FROM newsletter_deliveries d WHERE d.campaign_id = $3 AND d.subscriber_id = s.id)
               AND ($5::timestamptz IS NULL OR s.confirmed_at IS NULL OR s.confirmed_at <= $5)
             ORDER BY s.id LIMIT $4",
        )
        .bind(list)
        .bind(last)
        .bind(campaign)
        .bind(BATCH)
        .bind(cutoff)
        .fetch_all(&st.db)
        .await
        .map_err(retry)?;
        let Some(&(tail, ..)) = batch.last() else { return Ok(failed) };
        last = tail;
        for (subscriber, email, confirmed_at) in batch {
            let link = format!(
                "https://{}/newsletter/unsubscribe?token={}",
                fqdn(st),
                tokens::unsubscribe_token(secret, subscriber)
            );
            let html = content::html_body(
                rendered,
                settings.banner_url.as_deref(),
                &settings.banner_alt_text,
                label,
                confirmed_at,
                &link,
            );
            let text = format!("{}{}", content.text, content::text_footer(label, confirmed_at, &link));
            let email = Email::alternative(email, content.subject.clone(), text, html)
                .with_from_name(settings.sender_name.clone().unwrap_or_else(|| label.to_string()));
            // The switch can turn off while the campaign runs: no other message is sent in plaintext
            if mailer.plaintext && !plaintext_still_allowed(st).await.map_err(retry)? {
                tracing::error!(campaign = %campaign, "SMTP in chiaro non più consentito: campagna interrotta");
                finish(&st.db, campaign, "failed").await.map_err(retry)?;
                return Err(HandlerError::Permanent("SMTP in chiaro non più consentito".into()));
            }
            match mailer.mailer.send(&email).await {
                Ok(()) => {
                    // If the worker stops here, on resume this subscriber does not receive a second copy
                    sqlx::query("INSERT INTO newsletter_deliveries (campaign_id, subscriber_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
                        .bind(campaign)
                        .bind(subscriber)
                        .execute(&st.db)
                        .await
                        .map_err(retry)?;
                }
                Err(MailError::NotConfigured) => {
                    // A problem with the whole installation, not with a single recipient: it stops and is visible
                    tracing::error!(campaign = %campaign, "SMTP non configurato: campagna non inviata");
                    finish(&st.db, campaign, "failed").await.map_err(retry)?;
                    return Err(HandlerError::Permanent("SMTP non configurato".into()));
                }
                Err(e) => {
                    tracing::warn!(campaign = %campaign, category = %e.category(), "invio fallito per un destinatario");
                    failed += 1;
                }
            }
        }
    }
}

// ---- campagne pianificate -------------------------------------------------------------------------------------------

/// Starts sending the scheduled campaigns that are due. Returns how many started.
pub async fn dispatch_due_campaigns(conn: &mut PgConnection) -> Result<usize, HandlerError> {
    let due: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE newsletter_campaigns SET status = 'sending', updated_at = now()
         WHERE status = 'scheduled' AND scheduled_at <= now() RETURNING id",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(retry)?;
    for id in &due {
        outbox::enqueue(conn, Kind::Job, SUBJECT_CAMPAIGN, &json!({"campaign_id": id})).await.map_err(retry)?;
    }
    Ok(due.len())
}

/// Periodic job: the enqueueing at regular intervals is done by the Phase 7 scheduler.
pub async fn dispatch_due(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    let mut tx = st.db.begin().await.map_err(retry)?;
    let n = dispatch_due_campaigns(&mut tx).await?;
    tx.commit().await.map_err(retry)?;
    if n > 0 {
        tracing::info!(campaigns = n, "campagne pianificate messe in invio");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_confirmation_text_follows_the_space_language() {
        let (subject, body) = confirmation_text("it", "Diario", "https://x/c");
        assert!(subject.starts_with("Conferma la tua iscrizione") && body.contains("https://x/c"), "{subject}");
        for locale in ["en", "de", ""] {
            let (subject, body) = confirmation_text(locale, "Diario", "https://x/c");
            assert_eq!(subject, "Confirm your subscription to the Diario newsletter");
            assert!(body.contains("https://x/c") && body.contains("expires"), "{body}");
        }
    }

    #[test]
    fn the_campaign_delivery_limit_matches_the_manifest() {
        let manifest = include_str!("../module.toml");
        let job = manifest.split("[jobs.send_campaign]").nth(1).and_then(|s| s.split("\n[").next()).unwrap();
        assert!(job.contains(&format!("max_deliver = {CAMPAIGN_MAX_DELIVER}\n")), "{job}");
    }
}
