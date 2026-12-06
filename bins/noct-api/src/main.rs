use anyhow::{Context, Result};
use noct_api::LiveRouter;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    // read before `bootstrap` so that start-up errors already use the chosen log format
    let telemetry = noct_core::TelemetryConfig::from_env(&|k| std::env::var(k).ok()).unwrap_or_else(|e| {
        eprintln!("warning: {e}; monitoring settings ignored");
        Default::default()
    });
    let _telemetry_guard = noct_telemetry::init_tracing(&telemetry, "noct-api");

    let rt = noct_api::bootstrap(Arc::new(|k| std::env::var(k).ok())).await?;
    // with NATS the consumers run in the `noct-worker` processes; otherwise they run here, in the API process
    let inline_workers = rt.state.config.worker_inline;
    let bind = rt.state.config.bind_addr.clone();
    let live = LiveRouter::new(noct_api::app(&rt.registry, &rt.enabled, rt.state.clone()));
    let service = live.service();
    let (stop, stopped) = tokio::sync::watch::channel(false);

    let listener = tokio::net::TcpListener::bind(&bind).await.with_context(|| format!("bind su {bind}"))?;
    tracing::info!(%bind, inline_workers, "in ascolto");
    let server = async move {
        axum::serve(listener, service.into_make_service_with_connect_info::<std::net::SocketAddr>())
            .with_graceful_shutdown(async move {
                noct_api::shutdown_signal().await;
                let _ = stop.send(true);
            })
            .await
            .map_err(anyhow::Error::from)
    };
    // nello stesso task: il supervisore tiene allineati router e consumer ai moduli attivi
    tokio::try_join!(server, noct_api::supervise(rt, Some(live), inline_workers, stopped))?;
    Ok(())
}
