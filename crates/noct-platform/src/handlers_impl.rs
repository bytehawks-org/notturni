//! `custom` handlers of the crate: the public configuration and footer routes.

use noct_core::{ApiError, RouteCtx};
use serde_json::{Map, Value, json};

pub async fn public_config(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let mut conn = st.db.acquire().await?;
    let platform = crate::get_in(&mut conn).await?;
    // null in `platform`, before installation and if the primary blog is being deleted
    let primary_blog_slug: Option<String> = sqlx::query_scalar(
        "SELECT b.slug FROM platform_config p JOIN blogs b ON b.id = p.primary_blog_id
         WHERE p.id = 1 AND b.deleted_at IS NULL",
    )
    .fetch_optional(&mut *conn)
    .await?;
    // `solo`: registration exists only for the first user (the owner); afterwards it answers 409, so the
    // effective mode is `closed` (reader sign-up has its own flag below)
    let registration_mode = if st.is_solo()
        && sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM users)").fetch_one(&mut *conn).await?
    {
        "closed".to_string()
    } else {
        platform.registration_mode
    };
    // active optional modules: the frontend hides the menus and the blocks of the others
    let modules: Vec<&str> = st
        .catalog
        .iter()
        .filter(|m| !m.is_core() && st.module_enabled(&m.name))
        .filter(|m| !(st.is_solo() && noct_core::OFF_IN_SOLO.contains(&m.name.as_str())))
        .map(|m| m.name.as_str())
        .collect();
    let mut out = json!({
        "modules": modules,
        "deployment_mode": st.module_config_str("auth", "deployment_mode").unwrap_or("platform"),
        "subdomains_enabled": st.config.subdomains_enabled,
        "turnstile_site_key": st.config.turnstile_site_key,
        "experimental_features": st.config.experimental_features,
        "default_locale": platform.default_locale,
        "registration_mode": registration_mode,
        "primary_blog_slug": primary_blog_slug,
        "sso_providers": [],
        // effective value: `solo`, enabled by the admin, with SMTP and a captcha secret configured
        "reader_signup_enabled": st.is_solo()
            && platform.reader_signup_enabled
            && st.config.smtp.is_some()
            && st.captcha_secret().is_some(),
    });
    out.as_object_mut().expect("oggetto").extend(st.admin_sections.public_config(st).await?);
    Ok(out)
}

pub async fn public_footer(ctx: RouteCtx) -> Result<Value, ApiError> {
    let row: (Option<String>, Option<String>, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT footer_column1_markdown, footer_column2_markdown, footer_column3_markdown, footer_bottom_bar_markdown
         FROM platform_config WHERE id = 1",
    )
    .fetch_optional(&ctx.state.db)
    .await?
    .unwrap_or_default();
    Ok(json!({"column1": row.0, "column2": row.1, "column3": row.2, "bottom_bar": row.3}))
}

// ---- interface texts ------------------------------------------------------------------------------------------

pub async fn texts_of(conn: &mut sqlx::PgConnection, locale: &str) -> Result<Value, ApiError> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT key, value FROM site_texts WHERE locale = $1 ORDER BY key")
            .bind(locale)
            .fetch_all(conn)
            .await?;
    let texts: Map<String, Value> = rows.into_iter().map(|(k, v)| (k, Value::String(v))).collect();
    Ok(json!({"locale": locale, "texts": texts}))
}

pub async fn get_site_texts(ctx: RouteCtx) -> Result<Value, ApiError> {
    let locale = ctx.query.get("locale").map(|l| l.to_ascii_lowercase()).unwrap_or_default();
    crate::rules::validate_text_locale(&locale).map_err(ApiError::bad_request)?;
    let mut conn = ctx.state.db.acquire().await?;
    texts_of(&mut conn, &locale).await
}
