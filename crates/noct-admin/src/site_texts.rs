//! UI texts that administrators can rewrite (home, newsletter module): the table and the rules
//! live in the `platform` crate, which also exposes the public read (`GET /site-texts`).

use crate::{
    config::LOCALES,
    handlers_impl::{actor_id, audit},
};
use noct_core::{ApiError, RouteCtx, revalidate};
use noct_platform::{rules, texts_of};
use serde_json::{Value, json};

pub async fn put_site_texts(ctx: RouteCtx, body: crate::AdminSiteTextsIn) -> Result<Value, ApiError> {
    // in solo mode the texts are fixed: the overrides already saved stay and keep being served
    if ctx.state.is_solo() {
        return Err(ApiError::forbidden(noct_core::tr!("admin.site_texts_fixed_solo")));
    }
    let admin = actor_id(&ctx)?;
    let locale = ctx.path.get("locale").map(|l| l.to_ascii_lowercase()).unwrap_or_default();
    if !LOCALES.contains(&locale.as_str()) {
        return Err(ApiError::bad_request(noct_core::tr!("admin.language_unsupported")));
    }
    let changes = rules::parse_changes(&body.texts).map_err(ApiError::bad_request)?;

    let mut tx = ctx.state.db.begin().await?;
    let (mut set, mut cleared) = (Vec::new(), Vec::new());
    for (key, value) in &changes {
        match value {
            Some(v) => {
                sqlx::query(
                    "INSERT INTO site_texts (locale, key, value, updated_by) VALUES ($1, $2, $3, $4)
                     ON CONFLICT (locale, key) DO UPDATE SET value = EXCLUDED.value, updated_by = EXCLUDED.updated_by,
                        updated_at = now()",
                )
                .bind(&locale)
                .bind(key)
                .bind(v)
                .bind(admin)
                .execute(&mut *tx)
                .await?;
                set.push(key.as_str());
            }
            None => {
                sqlx::query("DELETE FROM site_texts WHERE locale = $1 AND key = $2")
                    .bind(&locale)
                    .bind(key)
                    .execute(&mut *tx)
                    .await?;
                cleared.push(key.as_str());
            }
        }
    }
    audit(&mut tx, &ctx, "site_texts.updated", None, json!({"locale": locale, "set": set, "cleared": cleared})).await?;
    let out = texts_of(&mut tx, &locale).await?;
    tx.commit().await?;
    // shown on every public page: a single shared tag
    ctx.state.services.revalidate.spawn(vec![revalidate::site_texts()]);
    Ok(out)
}
