//! Publishes a snapshot when the module starts (process start or runtime enable).

use noct_core::AppState;

/// Never fails: a directory that cannot sign must not stop the whole API. The job retries.
pub async fn run(st: AppState) -> Result<(), String> {
    if let Err(e) = crate::snapshot::publish(&st).await {
        tracing::warn!(reason = %e.detail, "directory snapshot not published");
    }
    Ok(())
}
