//! Event bus and work queues behind a trait.
//!
//! * **Events** (`post.published`): fan-out, each consumer receives the messages
//!   published after its creation.
//! * **Jobs** (`newsletter.send`): each message is processed by one consumer only.
//!
//! Implementations: NATS JetStream (production, several replicas) and in-memory
//! (single process, tests). The reliable exchange with the database goes through
//! dall'[`outbox`] transazionale.

mod job_metrics;
mod memory;
mod nats;
pub mod outbox;
mod subject;

pub use memory::MemoryBus;
pub use nats::NatsBus;
pub use subject::{subject_matches, validate_filter, validate_subject};

use async_trait::async_trait;
use std::{sync::Arc, time::Duration};
use tokio::{sync::watch, task::JoinHandle};

#[derive(Debug, thiserror::Error)]
pub enum BusError {
    #[error("subject non valido: {0}")]
    InvalidSubject(String),
    #[error("errore del bus: {0}")]
    Backend(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Event,
    Job,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Event => "event",
            Kind::Job => "job",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub kind: Kind,
    pub subject: String,
    /// Stable identifier (outbox id): the same on every delivery.
    pub id: String,
    pub payload: serde_json::Value,
    /// Delivery number, starting at 1.
    pub delivered: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerError {
    /// Transient error: retried according to the backoff.
    Retry(String),
    /// Permanent error: goes to the dead letter at once.
    Permanent(String),
}

#[async_trait]
pub trait Handler: Send + Sync {
    async fn handle(&self, msg: Message) -> Result<(), HandlerError>;
}

#[derive(Debug, Clone)]
pub struct ConsumerSpec {
    /// Stable name (durable): identifies the position of the consumer across restarts.
    pub name: String,
    pub kind: Kind,
    /// Subject or filter with `*` / `>`.
    pub subject: String,
    /// Total deliveries before the dead letter.
    pub max_deliver: u32,
    /// Wait before attempt n+1 (the last value applies to the following ones).
    pub backoff: Vec<Duration>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeadLetter {
    pub kind: Kind,
    pub subject: String,
    pub id: String,
    pub payload: serde_json::Value,
    pub consumer: String,
    pub reason: String,
    pub delivered: u32,
}

/// Outcome decided after an attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Ack,
    Retry(Duration),
    Dead(String),
}

const DEFAULT_BACKOFF: Duration = Duration::from_secs(5);

/// Policy common to all implementations: given the outcome of the attempt
/// `delivered`, what to do with the message.
pub fn decide(spec: &ConsumerSpec, delivered: u32, outcome: Result<(), HandlerError>) -> Decision {
    match outcome {
        Ok(()) => Decision::Ack,
        Err(HandlerError::Permanent(reason)) => Decision::Dead(reason),
        Err(HandlerError::Retry(reason)) if delivered >= spec.max_deliver => {
            Decision::Dead(format!("tentativi esauriti ({delivered}): {reason}"))
        }
        Err(HandlerError::Retry(_)) => {
            let idx = (delivered as usize).saturating_sub(1).min(spec.backoff.len().saturating_sub(1));
            Decision::Retry(spec.backoff.get(idx).copied().unwrap_or(DEFAULT_BACKOFF))
        }
    }
}

/// A running consumer. `stop()` stops it in an orderly way; if the
/// task is dropped, it is interrupted.
pub struct Consumer {
    pub(crate) stop: watch::Sender<bool>,
    pub(crate) task: JoinHandle<()>,
}

impl Consumer {
    pub async fn stop(mut self) {
        let _ = self.stop.send(true);
        let _ = (&mut self.task).await;
    }
}

impl Drop for Consumer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Messages waiting in the bus; `None` = the backend cannot tell. Read-only, for monitoring.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BusBacklog {
    /// Messages in the dead-letter stream.
    pub dlq_messages: Option<u64>,
    /// Job messages not yet acknowledged (the job stream is a work queue).
    pub jobs_pending: Option<u64>,
}

#[async_trait]
pub trait Bus: Send + Sync {
    fn backend(&self) -> &'static str;
    /// `id` makes the publication idempotent: the same id republished within the
    /// deduplication window does not produce a second message.
    async fn publish(&self, kind: Kind, subject: &str, id: &str, payload: &serde_json::Value) -> Result<(), BusError>;
    async fn consume(&self, spec: ConsumerSpec, handler: Arc<dyn Handler>) -> Result<Consumer, BusError>;
    /// Messages that exhausted their attempts or failed permanently (max 1000).
    async fn dead_letters(&self) -> Result<Vec<DeadLetter>, BusError>;
    async fn health(&self) -> Result<(), BusError>;
    /// Dead-letter and job counts for monitoring. The default reports nothing.
    async fn backlog(&self) -> Result<BusBacklog, BusError> {
        Ok(BusBacklog::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(max: u32, backoff: &[u64]) -> ConsumerSpec {
        ConsumerSpec {
            name: "c".into(),
            kind: Kind::Job,
            subject: "a.b".into(),
            max_deliver: max,
            backoff: backoff.iter().map(|s| Duration::from_secs(*s)).collect(),
        }
    }

    #[test]
    fn decision_policy() {
        let s = spec(3, &[1, 10]);
        let retry = || Err(HandlerError::Retry("x".into()));
        assert_eq!(decide(&s, 1, Ok(())), Decision::Ack);
        assert_eq!(decide(&s, 1, retry()), Decision::Retry(Duration::from_secs(1)));
        assert_eq!(decide(&s, 2, retry()), Decision::Retry(Duration::from_secs(10)));
        assert!(matches!(decide(&s, 3, retry()), Decision::Dead(r) if r.contains("tentativi esauriti")));
        assert_eq!(decide(&s, 1, Err(HandlerError::Permanent("no".into()))), Decision::Dead("no".into()));
        // without a declared backoff: default wait
        assert_eq!(decide(&spec(5, &[]), 4, retry()), Decision::Retry(DEFAULT_BACKOFF));
        // the last value applies to the following attempts
        assert_eq!(decide(&spec(9, &[2]), 7, retry()), Decision::Retry(Duration::from_secs(2)));
    }
}
