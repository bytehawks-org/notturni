//! Consumers of the module jobs (`[jobs.*]` of module.toml).

use noct_core::{
    AppState,
    bus::{HandlerError, Message},
};
use uuid::Uuid;

/// `media.relocate`: payload `{"blog_id": ...}` from the PATCH of a space whose visibility changed,
/// or the hourly run without payload, which moves the media of every space still misplaced.
pub async fn relocate(st: AppState, msg: Message) -> Result<(), HandlerError> {
    let blog = msg.payload.get("blog_id").and_then(|v| v.as_str()).and_then(|v| Uuid::parse_str(v).ok());
    let moved = crate::private::relocate(&st, blog).await.map_err(|e| HandlerError::Retry(e.detail))?;
    if moved > 0 {
        tracing::info!(media = moved, "media spostati nell'area della visibilità dello spazio");
    }
    Ok(())
}
