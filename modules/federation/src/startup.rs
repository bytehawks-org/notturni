//! Creates the first instance key when the module starts (process start or runtime enable) and
//! synchronises with the directory in the background.

use noct_core::AppState;
use std::time::Duration;

/// The first synchronisation waits until the process serves requests: a directory authority verifies
/// this instance while it handles the registration.
const DIRECTORY_DELAY: Duration = Duration::from_secs(10);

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
    if !st.is_solo() {
        tokio::spawn(async move {
            tokio::time::sleep(DIRECTORY_DELAY).await;
            if let Err(e) = crate::directory_client::sync(&st, true).await {
                tracing::warn!(reason = %e.detail, "directory not synchronised at startup");
            }
        });
    }
    Ok(())
}
