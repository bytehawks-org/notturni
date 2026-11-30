//! Creates the first instance key when the module starts (process start or runtime enable).

use noct_core::AppState;

/// Never fails: a missing or unusable `NOCT_SECRETS_KEY` must not stop the whole API. The routes
/// report the problem and retry the creation.
pub async fn run(st: AppState) -> Result<(), String> {
    if crate::peers::allow_private(&st) {
        tracing::warn!(
            "NOCT_FEDERATION_ALLOW_PRIVATE is on: federation accepts private addresses, plain http and host:port \
             peers. Never use it in production."
        );
    }
    if let Err(e) = crate::keys::ensure_first_key(&st).await {
        tracing::warn!(error = %e.detail, "federation instance key not created");
    }
    Ok(())
}
