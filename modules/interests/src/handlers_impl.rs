//! Custom handlers of the module.

use noct_core::{ApiError, RouteCtx};
use serde_json::Value;

/// Source of truth of the list: `interests_settings.items`. Without a row (new installation)
/// the list is empty.
pub async fn list_interests(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    // solo: no interest offered
    if ctx.state.is_solo() {
        return Ok(Vec::new());
    }
    let items: Option<Value> =
        sqlx::query_scalar("SELECT items FROM interests_settings WHERE id = 1").fetch_optional(&ctx.state.db).await?;
    Ok(match items {
        Some(Value::Array(list)) => list,
        _ => Vec::new(),
    })
}
