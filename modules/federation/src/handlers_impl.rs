//! `custom` handlers. No answer holds private material: the sealed key is read only to tell if it opens.

use crate::{
    AdminFederationKey, InstanceDocument, InstanceKeyDoc, fqdn,
    keys::{self, ensure_first_key},
};
use chrono::{DateTime, Utc};
use noct_core::{ApiError, AppState, RouteCtx};
use noct_security::fedkey::PublicKey;
use serde_json::json;
use sqlx::FromRow;

/// Federation protocol major versions that this software speaks.
const PROTOCOL_VERSIONS: [u32; 1] = [1];

#[derive(FromRow)]
struct KeyRow {
    #[sqlx(default)]
    sealed_private_key: Option<String>,
    kid: String,
    public_key: String,
    state: String,
    created_at: DateTime<Utc>,
    not_after: Option<DateTime<Utc>>,
}

pub async fn instance_document(ctx: RouteCtx) -> Result<InstanceDocument, ApiError> {
    let st = &ctx.state;
    ensure_first_key(st).await?;
    // only keys that peers may trust: the active one and the not yet expired retiring ones
    let rows: Vec<KeyRow> = sqlx::query_as(
        "SELECT kid, public_key, state::text AS state, created_at, not_after FROM federation_keys
         WHERE state IN ('active', 'retiring') AND (not_after IS NULL OR not_after > now())
         ORDER BY state, created_at DESC",
    )
    .fetch_all(&st.db)
    .await?;
    let keys: Vec<InstanceKeyDoc> =
        rows.into_iter().map(|r| InstanceKeyDoc { kid: r.kid, r#pub: r.public_key, not_after: r.not_after }).collect();
    let solo = st.is_solo();
    let fqdn = st.config.instance_fqdn.clone();
    Ok(InstanceDocument {
        name: st.module_config_str("auth", "site_name").unwrap_or(&fqdn).to_string(),
        fqdn,
        kind: if solo { "solo" } else { "platform" }.into(),
        protocol_versions: json!(PROTOCOL_VERSIONS),
        software_version: env!("CARGO_PKG_VERSION").into(),
        keys: serde_json::to_value(keys).map_err(ApiError::internal)?,
        // a solo instance never accepts links of platforms; links of solo instances need the setting
        accepts: json!({ "platform_links": !solo, "solo_joins": crate::store::solo_joins_open(st).await? }),
    })
}

pub async fn admin_keys(ctx: RouteCtx) -> Result<Vec<AdminFederationKey>, ApiError> {
    ensure_first_key(&ctx.state).await?;
    key_list(&ctx.state).await
}

/// Every key as the administrator sees it, newest first.
pub(crate) async fn key_list(st: &AppState) -> Result<Vec<AdminFederationKey>, ApiError> {
    let rows: Vec<KeyRow> = sqlx::query_as(
        "SELECT kid, public_key, state::text AS state, created_at, not_after, sealed_private_key
         FROM federation_keys ORDER BY created_at DESC, kid",
    )
    .fetch_all(&st.db)
    .await?;
    let dns_name = fqdn::txt_name(&st.config.instance_fqdn);
    rows.into_iter()
        .map(|r| {
            let public = PublicKey::from_base64url(&r.public_key).map_err(ApiError::internal)?;
            Ok(AdminFederationKey {
                usable: keys::usable(st, &r.kid, r.sealed_private_key.as_deref()),
                kid: r.kid,
                state: r.state,
                dns_name: dns_name.clone(),
                txt_value: public.to_txt_record(),
                created_at: r.created_at,
                not_after: r.not_after,
            })
        })
        .collect()
}
