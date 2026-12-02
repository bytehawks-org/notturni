//! Processo di sola elaborazione in background: relay dell'outbox, pianificatore dei job periodici e
//! consumer di eventi e job dei moduli attivi. Stesso binario di configurazione dell'API; se ne
//! possono avviare più repliche (NATS distribuisce i job fra loro). Segue anche l'attivazione a caldo
//! dei moduli decisa dall'amministrazione.

use anyhow::Result;
use noct_core::cache::MemoryCache;
use noct_telemetry::{
    auth::MonitorAuth,
    worker::{Heartbeat, bind, router, run_heartbeat, serve},
};
use std::{net::SocketAddr, sync::Arc};
use tokio::sync::watch;

#[tokio::main]
async fn main() -> Result<()> {
    // read before `bootstrap` so that start-up errors already use the chosen log format
    let telemetry = noct_core::TelemetryConfig::from_env(&|k| std::env::var(k).ok()).unwrap_or_else(|e| {
        eprintln!("warning: {e}; monitoring settings ignored");
        Default::default()
    });
    let _telemetry_guard = noct_telemetry::init_tracing(&telemetry, "noct-worker");
    // job and relay counters are recorded whether or not the listener is on
    noct_telemetry::install_recorder();
    let rt = noct_api::bootstrap(Arc::new(|k| std::env::var(k).ok())).await?;
    tracing::info!(modules = rt.enabled.len(), "worker in esecuzione");
    let (stop, _) = watch::channel(false);

    // heartbeat for /health: it ticks now, so the first probe after the listener binds passes
    let heartbeat = Arc::new(Heartbeat::default());
    heartbeat.tick();
    let heartbeat_task = tokio::spawn(run_heartbeat(heartbeat.clone(), stop.subscribe()));
    let mut listener_task = None;
    if let Some(addr) = &telemetry.worker_metrics_addr {
        // the address is validated by TelemetryConfig; the listener is off when the variable is unset
        let addr: SocketAddr = addr.parse()?;
        let auth = Arc::new(MonitorAuth::new(&telemetry, 0, Some(Arc::new(MemoryCache::default()))));
        let listener = bind(addr).await?;
        tracing::info!(%addr, "listener di salute e metriche del worker");
        listener_task = Some(tokio::spawn(serve(listener, router(auth, heartbeat), stop.subscribe())));
    }

    let signal = async {
        noct_api::shutdown_signal().await;
        let _ = stop.send(true);
    };
    let (_, result) = tokio::join!(signal, noct_api::supervise(rt, None, true, stop.subscribe()));
    if let Err(e) = heartbeat_task.await {
        tracing::error!(error = %e, "heartbeat del worker");
    }
    if let Some(task) = listener_task {
        match task.await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::error!(error = %e, "listener del worker"),
            Err(e) => tracing::error!(error = %e, "listener del worker"),
        }
    }
    result
}
