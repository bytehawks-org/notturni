//! Dead letter and delivery limits of NatsBus (`NOCT_TEST_NATS_URL`, server with JetStream).

use async_nats::jetstream::consumer::pull;
use async_trait::async_trait;
use noct_bus::{Bus, ConsumerSpec, Handler, HandlerError, Kind, Message, NatsBus};
use serde_json::json;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

const SUBJECT: &str = "e18.check";

/// Always fails with a transient error and counts the calls.
#[derive(Default)]
struct AlwaysFails {
    calls: AtomicU32,
}

#[async_trait]
impl Handler for AlwaysFails {
    async fn handle(&self, _msg: Message) -> Result<(), HandlerError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(HandlerError::Retry("sempre guasto".into()))
    }
}

/// Unique prefix for each test: streams and consumers do not overlap.
fn unique_prefix(tag: &str) -> String {
    format!("t4{tag}{}", uuid::Uuid::new_v4().simple())
}

fn url() -> String {
    std::env::var("NOCT_TEST_NATS_URL").expect("NOCT_TEST_NATS_URL non impostata (es. nats://127.0.0.1:4222)")
}

fn spec(name: &str, max: u32) -> ConsumerSpec {
    ConsumerSpec {
        name: name.into(),
        kind: Kind::Job,
        subject: SUBJECT.into(),
        max_deliver: max,
        backoff: vec![Duration::from_millis(100)],
    }
}

/// Server configuration of the durable consumer, read directly from JetStream.
async fn server_max_deliver(prefix: &str, consumer: &str) -> i64 {
    let client = async_nats::connect(url()).await.unwrap();
    let js = async_nats::jetstream::new(client);
    let stream = js.get_stream(format!("{}_JOB", prefix.to_uppercase())).await.unwrap();
    let c = stream.get_consumer::<pull::Config>(consumer).await.unwrap();
    c.cached_info().config.max_deliver
}

async fn wait_for_dead_letter(bus: &NatsBus, id: &str) -> usize {
    for _ in 0..100 {
        let n = bus.dead_letters().await.unwrap().iter().filter(|d| d.id == id).count();
        if n > 0 {
            return n;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("messaggio {id} mai arrivato in dead letter");
}

#[tokio::test]
async fn consumer_has_no_server_side_delivery_limit() {
    let prefix = unique_prefix("a");
    let bus = NatsBus::connect(&url(), &prefix).await.unwrap();
    let _c = bus.consume(spec("t4", 2), Arc::new(AlwaysFails::default())).await.unwrap();
    // the limit stays in the app (`delivered > spec.max_deliver`), not in the server
    assert_eq!(server_max_deliver(&prefix, "job_t4").await, -1);
}

#[tokio::test]
async fn existing_consumer_with_old_limit_is_updated() {
    let prefix = unique_prefix("b");
    let bus = NatsBus::connect(&url(), &prefix).await.unwrap();
    // consumer created by the previous version: max_deliver = max + 1
    let client = async_nats::connect(url()).await.unwrap();
    let js = async_nats::jetstream::new(client);
    let stream = js.get_stream(format!("{}_JOB", prefix.to_uppercase())).await.unwrap();
    stream
        .create_consumer(pull::Config {
            durable_name: Some("job_t4".into()),
            filter_subject: format!("{prefix}.job.{SUBJECT}"),
            max_deliver: 3,
            ..Default::default()
        })
        .await
        .unwrap();
    let _c = bus.consume(spec("t4", 2), Arc::new(AlwaysFails::default())).await.unwrap();
    assert_eq!(server_max_deliver(&prefix, "job_t4").await, -1);
}

#[tokio::test]
async fn failing_message_reaches_dead_letters_exactly_once() {
    let prefix = unique_prefix("c");
    let bus = NatsBus::connect(&url(), &prefix).await.unwrap();
    let handler = Arc::new(AlwaysFails::default());
    let _c = bus.consume(spec("t4", 2), handler.clone()).await.unwrap();
    bus.publish(Kind::Job, SUBJECT, "t4-once", &json!({"x": 1})).await.unwrap();
    assert_eq!(wait_for_dead_letter(&bus, "t4-once").await, 1);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(bus.dead_letters().await.unwrap().iter().filter(|d| d.id == "t4-once").count(), 1);
    assert_eq!(handler.calls.load(Ordering::SeqCst), 2);
}
