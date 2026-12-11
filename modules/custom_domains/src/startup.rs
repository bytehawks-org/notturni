//! At module start (process start or runtime enable): loads the CORS allowlist of the Space domains
//! and starts, once per process, the loop that refreshes it. With several API replicas a change made
//! on another replica reaches this one within [`REFRESH`].

use noct_core::AppState;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// Interval between two refreshes of the allowlist.
pub const REFRESH: Duration = Duration::from_secs(30);

static STARTED: AtomicBool = AtomicBool::new(false);

pub async fn run(st: AppState) -> Result<(), String> {
    crate::blog_domains::refresh_origins(&st).await;
    if !STARTED.swap(true, Ordering::SeqCst) {
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(REFRESH);
            tick.tick().await;
            loop {
                tick.tick().await;
                crate::blog_domains::refresh_origins(&st).await;
            }
        });
    }
    Ok(())
}
