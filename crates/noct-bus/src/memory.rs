use crate::{
    Bus, BusError, Consumer, ConsumerSpec, DeadLetter, Decision, Handler, Kind, Message, decide, subject_matches,
};
use crate::{validate_filter, validate_subject};
use async_trait::async_trait;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex, MutexGuard},
};
use tokio::{sync::watch, time::Instant};

/// A message that waits for a consumer. A retry is not delivered before `ready_at`.
struct Queued {
    msg: Message,
    ready_at: Instant,
}

impl Queued {
    fn now(msg: Message) -> Self {
        Self { msg, ready_at: Instant::now() }
    }
}

/// State of a durable event consumer. It stays when the consumer stops.
#[derive(Default)]
struct Durable {
    subject: String,
    queue: VecDeque<Queued>,
}

#[derive(Default)]
struct Inner {
    /// Work queue shared by all job consumers.
    jobs: VecDeque<Queued>,
    /// Event consumers by `ConsumerSpec::name`.
    events: HashMap<String, Durable>,
    dead: Vec<DeadLetter>,
    seen: HashSet<(Kind, String)>,
}

impl Inner {
    /// The queue that feeds `spec`. An event queue exists from the first `consume` of its name.
    fn queue(&mut self, spec: &ConsumerSpec) -> &mut VecDeque<Queued> {
        match spec.kind {
            Kind::Job => &mut self.jobs,
            Kind::Event => &mut self.events.entry(spec.name.clone()).or_default().queue,
        }
    }

    fn bury(&mut self, spec: &ConsumerSpec, msg: Message, reason: String) {
        self.dead.push(DeadLetter {
            kind: msg.kind,
            subject: msg.subject,
            id: msg.id,
            payload: msg.payload,
            consumer: spec.name.clone(),
            reason,
            delivered: msg.delivered,
        });
    }
}

#[derive(Default)]
struct Shared {
    inner: Mutex<Inner>,
    /// Marked as changed each time a message enters a queue.
    changed: watch::Sender<()>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        // no code can panic halfway through an update, so a poisoned state is still consistent
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Removes the first message that `spec` can handle now. If there is none, returns when the
    /// first delayed one becomes ready (`None`: nothing is waiting).
    fn take(&self, spec: &ConsumerSpec) -> Result<Message, Option<Instant>> {
        let now = Instant::now();
        let mut inner = self.lock();
        let queue = inner.queue(spec);
        let mut next: Option<Instant> = None;
        let mut found = None;
        for (i, q) in queue.iter().enumerate() {
            if !subject_matches(&spec.subject, &q.msg.subject) {
                continue;
            }
            if q.ready_at <= now {
                found = Some(i);
                break;
            }
            next = Some(next.map_or(q.ready_at, |n| n.min(q.ready_at)));
        }
        found.and_then(|i| queue.remove(i)).map(|q| q.msg).ok_or(next)
    }
}

/// The message in the handler. If the task ends before [`InFlight::settle`] (abort, panic), the
/// drop returns the message to its queue as a new delivery, or to the dead letters.
struct InFlight<'a> {
    shared: &'a Shared,
    spec: &'a ConsumerSpec,
    msg: Option<Message>,
}

impl InFlight<'_> {
    fn settle(mut self, decision: Decision) {
        let Some(msg) = self.msg.take() else { return };
        match decision {
            Decision::Ack => return,
            Decision::Retry(delay) => {
                let msg = Message { delivered: msg.delivered + 1, ..msg };
                let ready_at = Instant::now() + delay;
                self.shared.lock().queue(self.spec).push_back(Queued { msg, ready_at });
            }
            Decision::Dead(reason) => self.shared.lock().bury(self.spec, msg, reason),
        }
        self.shared.changed.send_replace(());
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        let Some(msg) = self.msg.take() else { return };
        {
            let mut inner = self.shared.lock();
            if msg.delivered >= self.spec.max_deliver {
                let reason = format!("consumer interrupted at delivery {}", msg.delivered);
                inner.bury(self.spec, msg, reason);
            } else {
                let msg = Message { delivered: msg.delivered + 1, ..msg };
                inner.queue(self.spec).push_front(Queued::now(msg));
            }
        }
        self.shared.changed.send_replace(());
    }
}

/// In-process bus: same semantics (retry with backoff, dead letter, dedup by id)
/// but without persistence or several processes. For tests and `solo` installations.
///
/// The queues belong to the bus, not to the consumer task, so a consumer restart loses nothing:
///
/// * jobs wait in one work queue until a running consumer with a matching subject takes them;
/// * each event consumer name keeps its own queue while it is stopped, like a durable consumer.
///   A new name receives only the events published after its first `consume`. Consumers that
///   run at the same time with the same name share the queue.
///
/// [`Consumer::stop`] lets the current handler finish. A dropped consumer interrupts it, and the
/// message counts as one more delivery.
#[derive(Clone, Default)]
pub struct MemoryBus {
    shared: Arc<Shared>,
}

#[async_trait]
impl Bus for MemoryBus {
    fn backend(&self) -> &'static str {
        "memory"
    }

    async fn publish(&self, kind: Kind, subject: &str, id: &str, payload: &serde_json::Value) -> Result<(), BusError> {
        validate_subject(subject)?;
        {
            let mut inner = self.shared.lock();
            if inner.seen.len() > 10_000 {
                inner.seen.clear();
            }
            if !inner.seen.insert((kind, id.to_string())) {
                return Ok(()); // duplicato
            }
            let msg = Message {
                kind,
                subject: subject.to_string(),
                id: id.to_string(),
                payload: payload.clone(),
                delivered: 1,
            };
            match kind {
                Kind::Event => inner
                    .events
                    .values_mut()
                    .filter(|d| subject_matches(&d.subject, subject))
                    .for_each(|d| d.queue.push_back(Queued::now(msg.clone()))),
                // a work queue: only one consumer per message
                Kind::Job => inner.jobs.push_back(Queued::now(msg)),
            }
        }
        self.shared.changed.send_replace(());
        Ok(())
    }

    async fn consume(&self, spec: ConsumerSpec, handler: Arc<dyn Handler>) -> Result<Consumer, BusError> {
        validate_filter(&spec.subject)?;
        if spec.kind == Kind::Event {
            let mut inner = self.shared.lock();
            let durable = inner.events.entry(spec.name.clone()).or_default();
            durable.subject.clone_from(&spec.subject);
            // a changed filter also drops the queued events that no longer match
            durable.queue.retain(|q| subject_matches(&spec.subject, &q.msg.subject));
        }
        let handler = crate::job_metrics::instrument(&spec, handler);
        let (stop, mut stopped) = watch::channel(false);
        let shared = self.shared.clone();
        let mut changed = shared.changed.subscribe();
        let task = tokio::spawn(async move {
            // checked before each message: after a stop the queued messages stay in the bus
            while !*stopped.borrow() {
                changed.mark_unchanged();
                match shared.take(&spec) {
                    Ok(msg) => {
                        let flight = InFlight { shared: &shared, spec: &spec, msg: Some(msg.clone()) };
                        let delivered = msg.delivered;
                        let outcome = handler.handle(msg).await;
                        flight.settle(decide(&spec, delivered, outcome));
                        // a handler that never waits must not block the runtime
                        tokio::task::yield_now().await;
                    }
                    Err(next) => {
                        let delay_over = async {
                            match next {
                                Some(at) => tokio::time::sleep_until(at).await,
                                None => std::future::pending().await,
                            }
                        };
                        tokio::select! {
                            _ = stopped.changed() => break,
                            // the sender lives in `shared`, which this task holds
                            _ = changed.changed() => {}
                            _ = delay_over => {}
                        }
                    }
                }
            }
        });
        Ok(Consumer { stop, task })
    }

    async fn dead_letters(&self) -> Result<Vec<DeadLetter>, BusError> {
        Ok(self.shared.lock().dead.iter().take(1000).cloned().collect())
    }

    async fn backlog(&self) -> Result<crate::BusBacklog, BusError> {
        Ok(crate::BusBacklog { dlq_messages: Some(self.shared.lock().dead.len() as u64), jobs_pending: None })
    }

    async fn health(&self) -> Result<(), BusError> {
        Ok(())
    }
}
