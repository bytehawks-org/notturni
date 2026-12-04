//! Shared logging, tracing and metrics setup for `noct-api` and `noct-worker`.
//!
//! Nothing here may panic or block the process start: a failed OTLP setup logs a warning and the
//! process continues with plain logging.

pub mod auth;
pub mod worker;

use metrics_exporter_prometheus::{Matcher, PrometheusBuilder, PrometheusHandle};
use noct_core::{LogFormat, TelemetryConfig};
use std::sync::OnceLock;
use tracing_subscriber::{EnvFilter, Layer, Registry, layer::SubscriberExt, util::SubscriberInitExt};

/// Flushes pending traces when dropped. Keep it alive for the whole process.
#[must_use = "dropping the guard flushes and stops trace export"]
pub struct Guard {
    #[cfg(feature = "otlp")]
    provider: Option<opentelemetry_sdk::trace::SdkTracerProvider>,
}

impl Guard {
    /// True when an OTLP exporter is running.
    pub fn otlp_enabled(&self) -> bool {
        #[cfg(feature = "otlp")]
        {
            self.provider.is_some()
        }
        #[cfg(not(feature = "otlp"))]
        {
            false
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        #[cfg(feature = "otlp")]
        if let Some(p) = self.provider.take() {
            let _ = p.shutdown();
        }
    }
}

/// Whether OTLP export is requested: an endpoint is set.
pub fn otlp_requested(cfg: &TelemetryConfig) -> bool {
    cfg.otel_endpoint.is_some()
}

fn filter() -> EnvFilter {
    EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())
}

type BoxLayer = Box<dyn Layer<Registry> + Send + Sync>;

/// The fmt layer for the chosen format.
fn fmt_layer(format: LogFormat) -> BoxLayer {
    match format {
        LogFormat::Text => tracing_subscriber::fmt::layer().boxed(),
        LogFormat::Json => tracing_subscriber::fmt::layer().json().boxed(),
    }
}

/// Installs the global subscriber: fmt (text or JSON), an `EnvFilter` (`RUST_LOG`, default `info`) and,
/// when `NOCT_OTEL_ENDPOINT` is set and the `otlp` feature is on, an OTLP trace layer.
/// `default_service` names the service unless `NOCT_OTEL_SERVICE_NAME` overrides it.
/// Takes the telemetry section only, so it can run before the full `Config` is read (a bad database URL
/// must still be logged in the chosen format). Safe to call twice: a second call keeps the first subscriber.
pub fn init_tracing(t: &TelemetryConfig, default_service: &str) -> Guard {
    let fmt = fmt_layer(t.log_format);
    #[cfg(feature = "otlp")]
    let (otel, provider) = match build_otlp(t, default_service) {
        Ok(Some((layer, provider))) => (Some(layer), Some(provider)),
        Ok(None) => (None, None),
        Err(e) => {
            // the subscriber is not installed yet: the warning goes out once it is
            eprintln!("warning: OTLP trace export disabled: {e}");
            (None, None)
        }
    };
    #[cfg(not(feature = "otlp"))]
    {
        let _ = default_service;
        if otlp_requested(t) {
            eprintln!("warning: NOCT_OTEL_ENDPOINT is set but this build has no `otlp` feature");
        }
    }
    let registry = tracing_subscriber::registry().with(fmt).with(filter());
    #[cfg(feature = "otlp")]
    let registry = registry.with(otel);
    let _ = registry.try_init();
    Guard {
        #[cfg(feature = "otlp")]
        provider,
    }
}

#[cfg(feature = "otlp")]
type OtelLayer = Box<dyn Layer<tracing_subscriber::layer::Layered<EnvFilter, Layered0>> + Send + Sync>;
#[cfg(feature = "otlp")]
type Layered0 = tracing_subscriber::layer::Layered<BoxLayer, Registry>;

#[cfg(feature = "otlp")]
fn build_otlp(
    t: &TelemetryConfig,
    default_service: &str,
) -> Result<Option<(OtelLayer, opentelemetry_sdk::trace::SdkTracerProvider)>, String> {
    use opentelemetry::trace::TracerProvider as _;
    use opentelemetry_otlp::{SpanExporter, WithExportConfig};
    use opentelemetry_sdk::{Resource, trace::Sampler};

    let Some(endpoint) = &t.otel_endpoint else { return Ok(None) };
    let exporter =
        SpanExporter::builder().with_tonic().with_endpoint(endpoint.clone()).build().map_err(|e| e.to_string())?;
    let name = t.otel_service_name.clone().unwrap_or_else(|| default_service.to_string());
    let provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_sampler(Sampler::ParentBased(Box::new(Sampler::TraceIdRatioBased(t.otel_sample_ratio))))
        .with_resource(Resource::builder().with_service_name(name.clone()).build())
        .build();
    let tracer = provider.tracer(name);
    let layer: OtelLayer = Box::new(tracing_opentelemetry::layer().with_tracer(tracer));
    Ok(Some((layer, provider)))
}

/// Upper bounds (seconds) of `noct_http_request_duration_seconds`: 5 ms to 10 s.
pub const HTTP_DURATION_BUCKETS: &[f64] = &[0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0];

static RECORDER: OnceLock<PrometheusHandle> = OnceLock::new();

/// Installs the global Prometheus recorder (once) and returns its handle. Later calls return the
/// same handle. If another recorder is already installed the handle still renders, but empty.
pub fn install_recorder() -> PrometheusHandle {
    RECORDER
        .get_or_init(|| {
            // explicit buckets: the `_bucket` series (and the monitor p50/p95) need them
            let builder = PrometheusBuilder::new()
                .set_buckets_for_metric(
                    Matcher::Full("noct_http_request_duration_seconds".into()),
                    HTTP_DURATION_BUCKETS,
                )
                .unwrap_or_else(|_| PrometheusBuilder::new());
            let recorder = builder.build_recorder();
            let handle = recorder.handle();
            if metrics::set_global_recorder(recorder).is_err() {
                tracing::warn!("a metrics recorder is already installed");
            }
            handle
        })
        .clone()
}

/// Renders the current metrics in the Prometheus text format; empty before [`install_recorder`].
pub fn render() -> String {
    RECORDER.get().map(PrometheusHandle::render).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    type Config = TelemetryConfig;

    fn cfg(vars: &[(&str, &str)]) -> Config {
        TelemetryConfig::from_env(&|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())).unwrap()
    }

    #[test]
    fn log_format_selection() {
        assert_eq!(cfg(&[]).log_format, LogFormat::Text);
        assert_eq!(cfg(&[("NOCT_LOG_FORMAT", "json")]).log_format, LogFormat::Json);
        // both layers build without panicking
        let _ = fmt_layer(LogFormat::Text);
        let _ = fmt_layer(LogFormat::Json);
    }

    #[test]
    fn otlp_off_when_endpoint_unset() {
        let c = cfg(&[]);
        assert!(!otlp_requested(&c));
        let guard = init_tracing(&c, "noct-test");
        assert!(!guard.otlp_enabled());
    }

    #[cfg(feature = "otlp")]
    #[tokio::test]
    async fn invalid_endpoint_does_not_panic() {
        let c = cfg(&[("NOCT_OTEL_ENDPOINT", "not a url")]);
        let guard = init_tracing(&c, "noct-test");
        drop(guard);
    }

    #[cfg(feature = "otlp")]
    #[tokio::test]
    async fn https_endpoint_builds_without_network() {
        let c = cfg(&[("NOCT_OTEL_ENDPOINT", "https://collector.example.com:4317")]);
        // the exporter connects lazily: building it needs a TLS provider but no network
        let built = build_otlp(&c, "noct-test").expect("https endpoint must build");
        assert!(built.is_some());
        if let Some((_, provider)) = built {
            let _ = provider.shutdown();
        }
    }

    #[test]
    fn recorder_renders_a_counter() {
        let handle = install_recorder();
        metrics::counter!("noct_test_total", "kind" => "unit").increment(3);
        let text = handle.render();
        assert!(text.contains("noct_test_total{kind=\"unit\"} 3"), "{text}");
        assert!(render().contains("noct_test_total"));
        // second install returns the same recorder
        assert!(install_recorder().render().contains("noct_test_total"));
    }
}
