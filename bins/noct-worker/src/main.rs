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
use std::{future::Future, net::SocketAddr, sync::Arc};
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

    let result =
        run_until_stop(noct_api::shutdown_signal(), noct_api::supervise(rt, None, true, stop.subscribe()), &stop).await;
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

/// Runs `supervise` until either `signal` resolves or `supervise` returns on its own.
///
/// Both branches set `true` on `stop` (with `send_replace`, so the value is kept even when no receiver is alive), so the heartbeat and the listener stop too. When the
/// signal wins, `supervise` is awaited to completion so its graceful shutdown finishes. When
/// `supervise` ends first (for example after a failed consumer start), the error is logged and
/// returned, so the process exits non-zero and the orchestrator restarts it.
async fn run_until_stop<S, F>(signal: S, supervise: F, stop: &watch::Sender<bool>) -> Result<()>
where
    S: Future<Output = ()>,
    F: Future<Output = Result<()>>,
{
    tokio::pin!(signal);
    tokio::pin!(supervise);
    tokio::select! {
        () = &mut signal => {
            stop.send_replace(true);
            supervise.await
        }
        result = &mut supervise => {
            stop.send_replace(true);
            match &result {
                Ok(()) => tracing::error!("supervisione del worker terminata prima dello shutdown"),
                Err(e) => tracing::error!(error = %format!("{e:#}"), "supervisione del worker terminata prima dello shutdown"),
            }
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;
    use std::{future::pending, time::Duration};

    #[tokio::test]
    async fn supervisor_error_returns_without_waiting_for_signal() {
        let (stop, _) = watch::channel(false);
        let supervise = async { Err(anyhow!("avvio dei consumer fallito")) };
        let outcome = tokio::time::timeout(Duration::from_secs(5), run_until_stop(pending::<()>(), supervise, &stop))
            .await
            .expect("run_until_stop must not wait for the signal");
        let err = outcome.expect_err("supervisor error must be returned");
        assert!(format!("{err:#}").contains("avvio dei consumer fallito"));
        assert!(*stop.borrow(), "stop must be sent on supervisor exit");
    }

    #[tokio::test]
    async fn signal_sets_stop_and_awaits_supervisor_shutdown() {
        let (stop, _) = watch::channel(false);
        let mut shutdown = stop.subscribe();
        let finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = finished.clone();
        let supervise = async move {
            // completes only after stop is sent, like the real supervise loop
            shutdown.changed().await.expect("stop sender alive");
            tokio::time::sleep(Duration::from_millis(10)).await;
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        };
        let outcome = tokio::time::timeout(Duration::from_secs(5), run_until_stop(async {}, supervise, &stop))
            .await
            .expect("run_until_stop must finish");
        assert!(outcome.is_ok());
        assert!(*stop.borrow(), "stop must be sent on signal");
        assert!(finished.load(std::sync::atomic::Ordering::SeqCst), "supervisor must run to completion");
    }
}
