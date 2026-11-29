//! `MemoryBus`: a consumer restart in the same process loses no message.

use async_trait::async_trait;
use noct_bus::{Bus, ConsumerSpec, Handler, HandlerError, Kind, MemoryBus, Message};
use serde_json::json;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::Semaphore;

/// Records each delivery. It can fail every delivery, or wait on a gate before it returns.
struct Probe {
    seen: Mutex<Vec<(String, u32)>>,
    fail: AtomicBool,
    gate: Semaphore,
}

impl Probe {
    fn with(fail: bool, permits: usize) -> Arc<Self> {
        Arc::new(Self { seen: Mutex::default(), fail: AtomicBool::new(fail), gate: Semaphore::new(permits) })
    }
    fn ok() -> Arc<Self> {
        Self::with(false, Semaphore::MAX_PERMITS)
    }
    fn failing() -> Arc<Self> {
        Self::with(true, Semaphore::MAX_PERMITS)
    }
    fn blocked() -> Arc<Self> {
        Self::with(false, 0)
    }
    fn seen(&self) -> Vec<(String, u32)> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl Handler for Probe {
    async fn handle(&self, msg: Message) -> Result<(), HandlerError> {
        self.seen.lock().unwrap().push((msg.id, msg.delivered));
        self.gate.acquire().await.unwrap().forget();
        if self.fail.load(Ordering::SeqCst) {
            return Err(HandlerError::Retry("transient".into()));
        }
        Ok(())
    }
}

fn spec(name: &str, kind: Kind, backoff_ms: u64) -> ConsumerSpec {
    ConsumerSpec {
        name: name.into(),
        kind,
        subject: "a.b".into(),
        max_deliver: 3,
        backoff: vec![Duration::from_millis(backoff_ms)],
    }
}

fn job() -> ConsumerSpec {
    spec("worker", Kind::Job, 300)
}

fn event(name: &str) -> ConsumerSpec {
    spec(name, Kind::Event, 300)
}

async fn publish(bus: &MemoryBus, kind: Kind, id: &str) {
    bus.publish(kind, "a.b", id, &json!({})).await.unwrap();
}

/// Waits for `n` deliveries, then a little longer so an extra delivery shows up.
async fn deliveries(p: &Probe, n: usize) -> Vec<(String, u32)> {
    for _ in 0..200 {
        if p.seen().len() >= n {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    p.seen()
}

fn d(items: &[(&str, u32)]) -> Vec<(String, u32)> {
    items.iter().map(|(id, n)| (id.to_string(), *n)).collect()
}

#[tokio::test]
async fn a_job_published_after_a_stop_reaches_the_next_consumer() {
    let bus = MemoryBus::default();
    let old = Probe::ok();
    bus.consume(job(), old.clone()).await.unwrap().stop().await;
    publish(&bus, Kind::Job, "j1").await;
    let new = Probe::ok();
    let c = bus.consume(job(), new.clone()).await.unwrap();
    assert_eq!(deliveries(&new, 1).await, d(&[("j1", 1)]));
    assert!(old.seen().is_empty());
    c.stop().await;
}

#[tokio::test]
async fn a_job_skips_a_stopped_consumer_when_another_one_is_running() {
    let bus = MemoryBus::default();
    let first = bus.consume(job(), Probe::ok()).await.unwrap();
    let live = Probe::ok();
    let c = bus.consume(job(), live.clone()).await.unwrap();
    first.stop().await;
    publish(&bus, Kind::Job, "j1").await;
    assert_eq!(deliveries(&live, 1).await, d(&[("j1", 1)]));
    c.stop().await;
}

#[tokio::test]
async fn stop_completes_the_message_in_the_handler_and_keeps_the_queued_ones() {
    let bus = MemoryBus::default();
    let old = Probe::blocked();
    let c = bus.consume(job(), old.clone()).await.unwrap();
    publish(&bus, Kind::Job, "j1").await;
    publish(&bus, Kind::Job, "j2").await;
    publish(&bus, Kind::Job, "j3").await;
    deliveries(&old, 1).await;
    // `join!` polls `stop` first: the signal is sent before the gate opens
    tokio::join!(c.stop(), async { old.gate.add_permits(10) });
    assert_eq!(old.seen(), d(&[("j1", 1)]));
    let new = Probe::ok();
    let c = bus.consume(job(), new.clone()).await.unwrap();
    assert_eq!(deliveries(&new, 2).await, d(&[("j2", 1), ("j3", 1)]));
    c.stop().await;
}

#[tokio::test]
async fn a_delayed_retry_reaches_the_next_consumer_with_its_delivery_count() {
    let bus = MemoryBus::default();
    let old = Probe::failing();
    let c = bus.consume(job(), old.clone()).await.unwrap();
    publish(&bus, Kind::Job, "j1").await;
    deliveries(&old, 1).await;
    c.stop().await;
    // the delay ends while no consumer runs
    tokio::time::sleep(Duration::from_millis(400)).await;
    let new = Probe::failing();
    let c = bus.consume(job(), new.clone()).await.unwrap();
    assert_eq!(deliveries(&new, 2).await, d(&[("j1", 2), ("j1", 3)]));
    assert_eq!(old.seen(), d(&[("j1", 1)]));
    assert_eq!(bus.dead_letters().await.unwrap()[0].delivered, 3);
    c.stop().await;
}

#[tokio::test]
async fn a_retry_keeps_its_delay_across_a_restart() {
    let bus = MemoryBus::default();
    let slow = spec("worker", Kind::Job, 800);
    let old = Probe::failing();
    let c = bus.consume(slow.clone(), old.clone()).await.unwrap();
    publish(&bus, Kind::Job, "j1").await;
    deliveries(&old, 1).await;
    c.stop().await;
    let new = Probe::ok();
    let c = bus.consume(slow, new.clone()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(new.seen().is_empty(), "the backoff is not over");
    assert_eq!(deliveries(&new, 1).await, d(&[("j1", 2)]));
    c.stop().await;
}

#[tokio::test]
async fn events_in_the_gap_reach_the_same_name_and_not_a_new_one() {
    let bus = MemoryBus::default();
    bus.consume(event("known"), Probe::ok()).await.unwrap().stop().await;
    publish(&bus, Kind::Event, "e1").await;
    publish(&bus, Kind::Event, "e2").await;
    let known = Probe::ok();
    let fresh = Probe::ok();
    let a = bus.consume(event("known"), known.clone()).await.unwrap();
    let b = bus.consume(event("fresh"), fresh.clone()).await.unwrap();
    publish(&bus, Kind::Event, "e3").await;
    assert_eq!(deliveries(&known, 3).await, d(&[("e1", 1), ("e2", 1), ("e3", 1)]));
    assert_eq!(fresh.seen(), d(&[("e3", 1)]));
    a.stop().await;
    b.stop().await;
}

#[tokio::test]
async fn queued_events_and_event_retries_survive_a_restart() {
    let bus = MemoryBus::default();
    let old = Probe::with(true, 0);
    let c = bus.consume(event("known"), old.clone()).await.unwrap();
    publish(&bus, Kind::Event, "e1").await;
    publish(&bus, Kind::Event, "e2").await;
    deliveries(&old, 1).await;
    tokio::join!(c.stop(), async { old.gate.add_permits(10) });
    assert_eq!(old.seen(), d(&[("e1", 1)]));
    let new = Probe::ok();
    let c = bus.consume(event("known"), new.clone()).await.unwrap();
    assert_eq!(deliveries(&new, 2).await, d(&[("e2", 1), ("e1", 2)]));
    c.stop().await;
}

#[tokio::test]
async fn a_dropped_consumer_returns_the_interrupted_message() {
    let bus = MemoryBus::default();
    let old = Probe::blocked();
    let c = bus.consume(job(), old.clone()).await.unwrap();
    publish(&bus, Kind::Job, "j1").await;
    deliveries(&old, 1).await;
    drop(c);
    let new = Probe::ok();
    let c = bus.consume(job(), new.clone()).await.unwrap();
    assert_eq!(deliveries(&new, 1).await, d(&[("j1", 2)]));
    c.stop().await;
}

#[tokio::test]
async fn a_cancelled_stop_returns_the_interrupted_event() {
    let bus = MemoryBus::default();
    let old = Probe::blocked();
    let c = bus.consume(event("known"), old.clone()).await.unwrap();
    publish(&bus, Kind::Event, "e1").await;
    deliveries(&old, 1).await;
    assert!(tokio::time::timeout(Duration::from_millis(50), c.stop()).await.is_err());
    let new = Probe::ok();
    let c = bus.consume(event("known"), new.clone()).await.unwrap();
    assert_eq!(deliveries(&new, 1).await, d(&[("e1", 2)]));
    c.stop().await;
}

#[tokio::test]
async fn an_interrupted_last_delivery_goes_to_the_dead_letters() {
    let bus = MemoryBus::default();
    let once = ConsumerSpec { max_deliver: 1, ..job() };
    let old = Probe::blocked();
    let c = bus.consume(once.clone(), old.clone()).await.unwrap();
    publish(&bus, Kind::Job, "j1").await;
    deliveries(&old, 1).await;
    drop(c);
    let new = Probe::ok();
    let c = bus.consume(once, new.clone()).await.unwrap();
    assert!(deliveries(&new, 0).await.is_empty());
    let dead = bus.dead_letters().await.unwrap();
    assert_eq!((dead.len(), dead[0].id.as_str(), dead[0].delivered), (1, "j1", 1));
    c.stop().await;
}
