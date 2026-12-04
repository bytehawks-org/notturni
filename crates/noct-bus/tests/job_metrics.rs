//! Job counters through the real in-memory consumer loop (global recorder, own test process).

use async_trait::async_trait;
use noct_bus::{Bus, ConsumerSpec, Handler, HandlerError, Kind, MemoryBus, Message};
use serde_json::json;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

/// Fails the first delivery with a transient error, then succeeds.
struct FailOnce {
    calls: AtomicU32,
}

#[async_trait]
impl Handler for FailOnce {
    async fn handle(&self, _msg: Message) -> Result<(), HandlerError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(HandlerError::Retry("first attempt".into()));
        }
        Ok(())
    }
}

#[tokio::test]
async fn job_deliveries_are_counted_by_result() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    let _ = metrics::set_global_recorder(recorder);

    let bus = MemoryBus::default();
    let handler = Arc::new(FailOnce { calls: AtomicU32::new(0) });
    let spec = ConsumerSpec {
        name: "metrics-test".into(),
        kind: Kind::Job,
        subject: "metrics.test".into(),
        max_deliver: 5,
        backoff: vec![Duration::from_millis(10)],
    };
    let consumer = bus.consume(spec, handler.clone()).await.unwrap();
    bus.publish(Kind::Job, "metrics.test", "job-1", &json!({"n": 1})).await.unwrap();

    // wait for the retry and the successful second delivery
    for _ in 0..200 {
        if handler.calls.load(Ordering::SeqCst) >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    consumer.stop().await;

    let text = handle.render();
    assert!(text.contains("noct_worker_jobs_total{job=\"metrics.test\",result=\"retry\"} 1"), "{text}");
    assert!(text.contains("noct_worker_jobs_total{job=\"metrics.test\",result=\"ok\"} 1"), "{text}");
    assert!(text.contains("noct_worker_job_duration_seconds_count{job=\"metrics.test\"} 2"), "{text}");
}
