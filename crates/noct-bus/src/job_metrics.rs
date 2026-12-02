//! Job and relay metrics recorded by the bus, whatever the backend (NATS or in-memory).
//!
//! Series:
//! - `noct_worker_jobs_total{job,result}` with `result` = `ok` | `error` | `retry` | `dead`;
//! - `noct_worker_job_duration_seconds{job}` (histogram, one sample per delivery).
//!
//! `job` is the job subject, a fixed set declared by the modules. It never carries payload data.
//! `ok`: the handler succeeded. `retry`: transient failure, a new delivery follows. `error`:
//! permanent failure, dead-lettered at once. `dead`: transient failure with retries exhausted.
//! Event consumers are not counted here.
//!
//! The relay counters `noct_outbox_relay_published_total` and `noct_outbox_relay_failed_total`
//! live in [`crate::outbox`].

use crate::{ConsumerSpec, Handler, HandlerError, Kind, Message};
use async_trait::async_trait;
use std::{sync::Arc, time::Instant};

/// Wraps the handler of a job consumer so that every delivery is counted and timed.
/// Event consumers get the handler back unchanged.
pub(crate) fn instrument(spec: &ConsumerSpec, handler: Arc<dyn Handler>) -> Arc<dyn Handler> {
    if spec.kind != Kind::Job {
        return handler;
    }
    Arc::new(Instrumented { max_deliver: spec.max_deliver, inner: handler })
}

struct Instrumented {
    max_deliver: u32,
    inner: Arc<dyn Handler>,
}

#[async_trait]
impl Handler for Instrumented {
    async fn handle(&self, msg: Message) -> Result<(), HandlerError> {
        let job = msg.subject.clone();
        // same rule as `decide`: a retry on the last allowed delivery becomes a dead letter
        let exhausted = msg.delivered >= self.max_deliver;
        let started = Instant::now();
        let outcome = self.inner.handle(msg).await;
        metrics::histogram!("noct_worker_job_duration_seconds", "job" => job.clone())
            .record(started.elapsed().as_secs_f64());
        let result = match &outcome {
            Ok(()) => "ok",
            Err(HandlerError::Permanent(_)) => "error",
            Err(HandlerError::Retry(_)) if exhausted => "dead",
            Err(HandlerError::Retry(_)) => "retry",
        };
        metrics::counter!("noct_worker_jobs_total", "job" => job, "result" => result).increment(1);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConsumerSpec;
    use serde_json::json;
    use std::time::Duration;

    struct Fixed(Result<(), HandlerError>);

    #[async_trait]
    impl Handler for Fixed {
        async fn handle(&self, _msg: Message) -> Result<(), HandlerError> {
            self.0.clone()
        }
    }

    fn spec(kind: Kind, max_deliver: u32) -> ConsumerSpec {
        ConsumerSpec {
            name: "c".into(),
            kind,
            subject: "newsletter.send".into(),
            max_deliver,
            backoff: vec![Duration::from_secs(1)],
        }
    }

    fn msg(kind: Kind, delivered: u32) -> Message {
        Message { kind, subject: "newsletter.send".into(), id: "1".into(), payload: json!({}), delivered }
    }

    /// Runs `f` on a current-thread runtime, so that the thread-local recorder sees its metrics.
    fn run_with<F: std::future::Future<Output = ()>>(recorder: &metrics_exporter_prometheus::PrometheusRecorder, f: F) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        metrics::with_local_recorder(recorder, || rt.block_on(f));
    }

    #[test]
    fn outcomes_map_to_result_labels() {
        let cases = [
            (Ok(()), 1, "ok"),
            (Err(HandlerError::Retry("x".into())), 1, "retry"),
            (Err(HandlerError::Retry("x".into())), 3, "dead"),
            (Err(HandlerError::Permanent("x".into())), 1, "error"),
        ];
        for (outcome, delivered, label) in cases {
            let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
            let handle = recorder.handle();
            let h = instrument(&spec(Kind::Job, 3), Arc::new(Fixed(outcome)));
            run_with(&recorder, async {
                let _ = h.handle(msg(Kind::Job, delivered)).await;
            });
            let text = handle.render();
            assert!(
                text.contains(&format!("noct_worker_jobs_total{{job=\"newsletter.send\",result=\"{label}\"}} 1")),
                "{label}: {text}"
            );
            assert!(text.contains("noct_worker_job_duration_seconds_count{job=\"newsletter.send\"} 1"), "{text}");
        }
    }

    #[test]
    fn event_consumers_are_not_counted() {
        let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
        let handle = recorder.handle();
        let h = instrument(&spec(Kind::Event, 3), Arc::new(Fixed(Ok(()))));
        run_with(&recorder, async {
            let _ = h.handle(msg(Kind::Event, 1)).await;
        });
        assert!(!handle.render().contains("noct_worker_jobs_total"));
    }
}
