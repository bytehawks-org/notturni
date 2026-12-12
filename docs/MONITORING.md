# Monitoring

This page describes how Notturni exposes its health and metrics: the endpoints and their JSON contract,
the access model, the metric catalogue, the probes, the optional `observability` stack, the Zabbix
templates, the exposure rules and the scale-up signals. Variable names are in
[CONFIGURATION.md](CONFIGURATION.md#monitoring-and-telemetry). Deployment steps are in
[INSTALL.md](INSTALL.md), [HELM.md](HELM.md) and [k8s/README.md](../k8s/README.md). Installation and configuration
of the external tools (Prometheus, Alertmanager, Grafana, Jaeger, Loki, Zabbix server and proxy), with ready alert
rules: [MONITORING_STACK.md](MONITORING_STACK.md).

## Contents

1. [Surfaces at a glance](#1-surfaces-at-a-glance)
2. [Endpoints and JSON contract](#2-endpoints-and-json-contract)
3. [Access model](#3-access-model)
4. [Metric catalogue](#4-metric-catalogue)
5. [Worker listener](#5-worker-listener)
6. [Probes](#6-probes)
7. [Admin overview and frontend health](#7-admin-overview-and-frontend-health)
8. [Observability profile (Collector, Prometheus, Grafana)](#8-observability-profile)
9. [OpenTelemetry traces](#9-opentelemetry-traces)
10. [Exposure model](#10-exposure-model)
11. [Zabbix](#11-zabbix)
12. [Scale-up signals and HPA hints](#12-scale-up-signals-and-hpa-hints)
13. [Logs, personal data and NIS2](#13-logs-personal-data-and-nis2)
14. [Verification status](#14-verification-status)

## 1. Surfaces at a glance

| Surface | Who uses it | Auth | Where |
| --- | --- | --- | --- |
| `GET /api/v1/health`, `GET /api/v1/health/ready` | probes, load balancers | public | API |
| `GET /api/v1/monitor/status` | Zabbix, scripts | Bearer token | API |
| `GET /api/v1/monitor/metrics` | Prometheus, Collector | Bearer token | API |
| `GET /health`, `GET /metrics` on the worker | probes, Prometheus, Zabbix (platform only) | `/health` public, `/metrics` Bearer token | worker, port 9464 by default |
| `GET /api/health`, `GET /api/health?deep=1` | probes, diagnostics | public | frontend (Next.js) |
| `GET /api/v1/admin/overview` (`monitoring` object) | admin dashboard | admin session | API |
| Trace export (OTLP) | Collector, any OTLP backend | none (network-level) | API and worker, only when `NOCT_OTEL_ENDPOINT` is set |

Monitoring is off until `NOCT_MONITORING_TOKEN` is set. Without a token, the `/monitor` routes return 404
and the worker metrics listener does not answer `/metrics`.

## 2. Endpoints and JSON contract

### `GET /api/v1/monitor/status`

Returns the component and backlog state as JSON. Requires `Authorization: Bearer <NOCT_MONITORING_TOKEN>`.
Every probe runs on each call, with a 2 s timeout, concurrently. A failing probe never turns the response into
a 5xx: the report is returned with status 200 and the component marked `down`.

Example (synthetic values, platform mode):

```json
{
  "version": "0.3.28",
  "mode": "platform",
  "uptime_seconds": 4211,
  "status": "degraded",
  "checked_at": "2026-12-02T10:00:00Z",
  "components": {
    "db": {"state": "ok", "latency_ms": 2},
    "redis": {"state": "ok", "latency_ms": 1},
    "nats": {"state": "down", "latency_ms": 2000, "detail": "timeout"},
    "storage": {"state": "ok", "latency_ms": 9},
    "moderation": {"state": "disabled", "latency_ms": 0},
    "smtp": {"state": "disabled", "latency_ms": 0}
  },
  "backlog": {
    "outbox_pending": 0,
    "outbox_oldest_age_seconds": 0.0,
    "dlq_messages": 0,
    "jobs_pending": null,
    "scheduler_last_run_age_seconds": 42.0
  },
  "http": {
    "requests_total": 1280,
    "error_5xx_total": 3,
    "p50_ms": 10.0,
    "p95_ms": 100.0,
    "avg_ms": 12.4
  }
}
```

| Field | Meaning |
| --- | --- |
| `version`, `mode` | Crate version; `solo` or `platform`. |
| `uptime_seconds` | Seconds since the monitor router was built, which is at API start. |
| `status` | `down` if `components.db` is down; `degraded` if any other component is down; otherwise `ok`. |
| `checked_at` | UTC time of the report, RFC 3339. |
| `components.<name>.state` | `ok`, `down` or `disabled`. `disabled` means the component is not configured in this mode (for example Redis in solo). `disabled` never counts as `down`. |
| `components.<name>.latency_ms` | Duration of the probe. |
| `components.<name>.detail` | Only when `down`: `check failed` or `timeout`. No hostnames or internal addresses. |
| `backlog.outbox_pending`, `backlog.outbox_oldest_age_seconds` | Unpublished rows in `noct_outbox`, and the age of the oldest one. `0` when the queue is empty. `null` when the outbox table is not available (events module off) or the database is down. |
| `backlog.dlq_messages` | Messages in the dead-letter stream. `null` when unavailable; on the in-memory bus (solo) the value is reported as a count. |
| `backlog.jobs_pending` | Pending messages in the job stream. `null` on the in-memory bus and when NATS stream information is unavailable. |
| `backlog.scheduler_last_run_age_seconds` | Age of the last scheduler run (`noct_schedules`). `null` when unavailable. |
| `http.requests_total`, `http.error_5xx_total` | Counters since process start, read from the recorder. |
| `http.p50_ms`, `http.p95_ms` | Upper bound of the histogram bucket that contains the quantile (not interpolated), cumulative since process start. `null` when there are no requests. |
| `http.avg_ms` | Sum / count of `noct_http_request_duration_seconds`, cumulative. |

The field names are the contract used by the Zabbix templates. Renaming a field is a breaking change.
The HTTP aggregates count the API process only; the monitor routes themselves are not counted.

### `GET /api/v1/monitor/metrics`

Prometheus text format (`text/plain`), rendered from the process recorder. The same token and access checks
apply. The catalogue is in [section 4](#4-metric-catalogue). Series appear only after the first sample or
event; a counter with no events may be absent.

### Status codes

| Code | When | Notes |
| --- | --- | --- |
| 200 | Token valid and client allowed | Body as above. |
| 401 | Header missing, not `Bearer`, or wrong token | Sends `WWW-Authenticate: Bearer`. |
| 403 | Token valid but client address outside `NOCT_MONITORING_ALLOWED_CIDRS` | Only checked after a valid token. |
| 404 | `NOCT_MONITORING_TOKEN` not set | The endpoint does not exist. |
| 429 | Client or global failure throttle active | Sends `Retry-After` (seconds). Applies even with the right token. |

All monitor responses send `Cache-Control: no-store`.

## 3. Access model

Order of checks, per request:

1. No token configured: 404.
2. Throttle: the global lock, then the client lock (see below). Locked: 429.
3. Bearer token: missing or wrong gives 401. The comparison is constant-time; the length of the token can leak.
4. Client address: if `NOCT_MONITORING_ALLOWED_CIDRS` is set and the address is not inside one of the CIDRs, 403. A request with no known address never matches a non-empty allowlist.

### Token

- `NOCT_MONITORING_TOKEN` is trimmed. Startup fails when it is shorter than 32 characters
  (`MIN_MONITORING_TOKEN_CHARS`) or when it matches the `.env.example` placeholder. Generate it with
  `openssl rand -hex 32`.
- Unset (or empty) means off, not an error.
- The token is never logged and never printed by `Debug`.
- Rotation: change the value in the environment or the Secret, then restart the API, the worker and any
  scraper or Collector that holds it.

### Client address

- Without `NOCT_TRUSTED_PROXIES`, the address is the TCP peer.
- With `NOCT_TRUSTED_PROXIES` set, the address comes from `X-Forwarded-For` (`client_ip` in `noct-core`).
  Set it only when a reverse proxy really sits in front of the API. Known limit: `client_ip` trusts the
  header as soon as the count is greater than zero, without checking the peer, so a directly reachable port
  lets a client forge the address (see [section 10](#10-exposure-model)).

### Throttle

Failures (401 and 403) are counted in the application cache. Redis shares the counters between replicas;
solo uses the in-process memory cache.

| Limit | Value | Effect |
| --- | --- | --- |
| Per client | 10 failures per 60 s | The client gets 429 until the window ends (at most 60 s), even with the right token. |
| Per IPv6 /64 | Same as above, keyed on the /64 prefix | Rotating the low bits of an IPv6 address does not reset the counter. IPv4 is keyed on the full address. |
| Global cap | 300 failures per 60 s across all clients | Everybody gets 429 for the rest of the window, even with the right token. |

Trade-off, by design: while the global cap is hit, legitimate scrapers are refused too. Alert on
`noct_monitor_auth_failures_total` (see [section 13](#13-logs-personal-data-and-nis2)) so that an operator sees it.
If the cache returns an error, the throttle does not apply for that request (fail open).

### Failure log and counter

- Each refused request (401, 403, 429 from the throttle) increments `noct_monitor_auth_failures_total{reason}`,
  with `reason` one of `missing`, `wrong`, `forbidden_ip`, `throttled`.
- Each failure is logged at warn level with `reason`. The client address is logged only on the first failure
  of a window for that client. The token is never logged.

## 4. Metric catalogue

Names are a contract: the Zabbix templates and the Collector configuration use them.
"API" means the API process; "worker" means the worker process (platform) or the inline worker in the API (solo).

### HTTP and database (API)

| Metric | Type | Labels | Source and notes |
| --- | --- | --- | --- |
| `noct_http_requests_total` | counter | `method`, `route`, `status_class` | `bins/noct-api/src/metrics_layer.rs`. `route` is the axum route template (`MatchedPath`); unmatched requests use `unmatched`. `method` is one of the standard methods, else `OTHER`. `status_class` is `1xx` to `5xx`, or `other`. Never the raw path, IP, user or blog. |
| `noct_http_request_duration_seconds` | histogram | `method`, `route` | Buckets from 5 ms to 10 s. Same label rules. |
| `noct_http_in_flight` | gauge | none | Requests in progress. Main HPA candidate. |
| `noct_db_pool_connections` | gauge | `state` = `idle`, `used`, `max` | Sampled every 15 s. `max` is the pool size compiled into the API. |
| `noct_db_query_probe_seconds` | gauge | none | Duration of the last `SELECT 1`. Keeps the last successful value when a probe fails. |
| `noct_build_info` | gauge | `version`, `mode` | Always 1. |

The monitor routes (`/api/v1/monitor/...`) are excluded from the HTTP histogram and counter.
Each response carries an `x-request-id` header: a short incoming UUID-like value is reused, otherwise one is
generated. It is also written to the tracing span.

### Components and backlog (API sampler)

| Metric | Type | Labels | Notes |
| --- | --- | --- | --- |
| `noct_component_up` | gauge | `component` | 1 for `ok`, 0 for `down`. Not set for `disabled` components. |
| `noct_component_latency_seconds` | gauge | `component` | Last probe duration. Not set for `disabled`. |
| `noct_outbox_pending` | gauge | none | Same source as `backlog.outbox_pending`. |
| `noct_outbox_oldest_age_seconds` | gauge | none | |
| `noct_dlq_messages` | gauge | none | |
| `noct_jobs_pending` | gauge | none | |

The sampler runs every 15 s, in the API process, only when a token is set. Gauges keep their last value when
a later read is unavailable.

### Auth

| Metric | Type | Labels | Notes |
| --- | --- | --- | --- |
| `noct_monitor_auth_failures_total` | counter | `reason` = `missing`, `wrong`, `forbidden_ip`, `throttled` | Independent of the HTTP metrics. |

### Worker jobs and relay

| Metric | Type | Labels | Notes |
| --- | --- | --- | --- |
| `noct_worker_jobs_total` | counter | `job`, `result` | Counted at the job dispatcher (`crates/noct-bus/src/job_metrics.rs`), so solo and platform both count. |
| `noct_worker_job_duration_seconds` | histogram | `job` | Handler duration. |
| `noct_worker_last_tick_timestamp_seconds` | gauge | none | Unix time of the last heartbeat tick (worker). |
| `noct_outbox_relay_published_total` | counter | none | Outbox rows relayed to NATS (`crates/noct-bus/src/outbox.rs`). |
| `noct_outbox_relay_failed_total` | counter | none | Relay attempts that failed. |

`job` is the job type name from a fixed set, never payload data.

`result` values:

| `result` | Meaning |
| --- | --- |
| `ok` | The handler succeeded. |
| `retry` | The handler failed and the message will be retried. |
| `error` | Permanent failure: the message is dead-lettered at once. |
| `dead` | Retries exhausted: the message is dead-lettered. |

Both `error` and `dead` end in the dead-letter stream. A message that cannot be parsed is dead-lettered
before the handler runs, so it does not appear in `noct_worker_jobs_total`.

## 5. Worker listener

The worker has no HTTP server unless `NOCT_WORKER_METRICS_ADDR` is set (for example `0.0.0.0:9464`).
Compose, Kubernetes and Helm set it in the platform profile only.

| Route | Auth | Response |
| --- | --- | --- |
| `GET /health` | none | 200 while the heartbeat ticked in the last 30 s; 503 otherwise. No body detail. |
| `GET /metrics` | Bearer `NOCT_MONITORING_TOKEN` | Prometheus text. 401 on a missing or wrong token; 404 when the token is unset. Same throttle and counter as the API. |

- The heartbeat is a separate task that ticks every 5 s. It proves that the worker runtime is running, not that
  each consumer makes progress. The 30 s threshold is fixed.
- Solo runs the worker inline in the API: there is no listener, and job metrics appear on the API
  `/api/v1/monitor/metrics`.
- Never publish the listener through an ingress. The Compose service publishes no host port for it.

## 6. Probes

| Workload | Liveness | Readiness | Notes |
| --- | --- | --- | --- |
| backend (API) | `GET /api/v1/health` on 8000 | `GET /api/v1/health/ready` on 8000 | Compose uses the readiness path, so a down dependency marks the container unhealthy. |
| worker | `GET /health` on 9464 (platform) | same | Listener only in platform. |
| frontend | `GET /api/health` on 3000 | same | Shallow: never calls the backend. |

Compose healthchecks cover the backend, worker and frontend. The Collector image has no shell or curl, so it has
no healthcheck. Probe paths in `k8s/` and the Helm chart match the table; the chart values are in
[HELM.md](HELM.md#probes).

Recommendation: use the shallow `/api/health` for liveness, and do not point frequent probes at
`/api/health?deep=1`. The frontend probe used to be `GET /`, which renders pages and calls the backend.

## 7. Admin overview and frontend health

### `monitoring` object in `GET /api/v1/admin/overview`

Session-authenticated (super admin, administrator, moderator). The monitor token is never returned to the browser.

```json
"monitoring": {"enabled": true, "outbox_pending": 0, "outbox_oldest_age_seconds": 0.0, "dlq_messages": 0}
```

- `enabled`: `true` when `NOCT_MONITORING_TOKEN` is set.
- The three values are `null` when unavailable (database or NATS down, or no such table). Each is read with a
  2 s timeout, and a failure never fails the overview.
- The admin dashboard shows a compact card with these values and a hint when `enabled` is `false`.

### `GET /api/health` (frontend)

| Request | Behaviour | Response |
| --- | --- | --- |
| `GET /api/health` | Liveness. Does not call the backend. | 200 `{"status":"ok"}` |
| `GET /api/health?deep=1` | Also calls the backend `/api/v1/health` with a 2 s timeout. | 200 `{"status":"ok"}` when reachable; 503 `{"status":"unavailable"}` otherwise |

Both send `Cache-Control: no-store` and contain no version, host or internal URL. The backend URL is read from
`NOCT_BACKEND_INTERNAL_URL` (fallback `NEXT_PUBLIC_API_URL`, then `http://localhost:8000`). The proxy matcher
excludes `api/`, so the route is not rewritten or redirected by middleware.

## 8. Observability profile

Compose profile `observability` adds the OpenTelemetry Collector, Prometheus and Grafana. It is off by default.

```bash
# Solo
podman compose --profile observability up -d

# Platform (adds the worker listener and the worker scrape target)
podman compose -f compose.yaml -f compose.platform.yaml --profile platform --profile observability up -d
```

Set `NOCT_MONITORING_TOKEN` (at least 32 characters) in `.env` before starting. The Collector reads it from the
environment and sends it as a Bearer token. Set `NOCT_GRAFANA_ADMIN_PASSWORD` as well.

| Service | Image (pinned) | Host binding | Role |
| --- | --- | --- | --- |
| `otel-collector` | `otel/opentelemetry-collector-contrib:0.116.1` | `127.0.0.1:4317` (OTLP gRPC), `127.0.0.1:4318` (OTLP HTTP) | Scrapes `noct-api` (`backend:8000`, `/api/v1/monitor/metrics`) and `noct-worker` (`worker:9464`, `/metrics`) every 15 s. Re-exposes them on `:8889` (internal). Receives OTLP traces and writes them to the debug exporter. |
| `prometheus` | `prom/prometheus:v3.1.0` | `127.0.0.1:9090` | Scrapes the Collector (`otel-collector:8889`). |
| `grafana` | `grafana/grafana:11.4.0` | `127.0.0.1:3001` (container port 3000) | Provisioned Prometheus datasource and a starter dashboard: request rate, p95 latency, 5xx, DB pool, outbox and DLQ backlog, component up. |

Grafana login: user `admin`. The password is `NOCT_GRAFANA_ADMIN_PASSWORD`; it is **required**: when it is unset or
`admin`, the Grafana container exits at start. All three ports bind to loopback.

Using your own tools:

- Any Prometheus-compatible stack can scrape the Collector on `:8889` (inside the compose network) or the API
  directly with `authorization: {type: Bearer, credentials_file: ...}` and the path `/api/v1/monitor/metrics`.
  The worker listener is `:9464/metrics` with the same Bearer token.
- Any OTLP backend can receive traces: change the `traces` pipeline in `observability/otel-collector.yaml`.
- Grafana is removable: delete the `grafana` service and `observability/grafana/`. Nothing else depends on it.
- Grafana is AGPL-3.0. The owner accepted it for this proof of concept. Review the AGPL obligations before a
  production deployment that serves Grafana to users or modifies it.

Configuration files: `observability/otel-collector.yaml`, `observability/prometheus.yml`,
`observability/grafana/`. A full stack (Alertmanager, Jaeger, Loki, alert rules) and the Kubernetes setup are in
[MONITORING_STACK.md](MONITORING_STACK.md).

## 9. OpenTelemetry traces

| Variable | Default | Meaning |
| --- | --- | --- |
| `NOCT_OTEL_ENDPOINT` | unset (off) | OTLP gRPC endpoint, for example `http://otel-collector:4317` in the compose network. `https://` is supported. |
| `NOCT_OTEL_SERVICE_NAME` | `noct-api` or `noct-worker` | `service.name` of the process. |
| `NOCT_OTEL_SAMPLE_RATIO` | `0.1` | Fraction of root traces sampled (0.0 to 1.0). Child spans follow the parent. |

- The exporter uses gRPC only. HTTP OTLP is not enabled in the binaries.
- `https://` endpoints use the system root store. A minimal image needs `ca-certificates` (the backend image has it).
- If the exporter cannot be built, the process logs a warning and starts without traces. An unreachable
  collector does not stop startup; the batch exporter drops spans silently in that case.
- `NOCT_LOG_FORMAT=json` writes logs as JSON for log shippers. The default is `text`.

## 10. Exposure model

| Layer | Default | To expose more |
| --- | --- | --- |
| Compose | Backend published as `127.0.0.1:8000`; the worker listener has no host port; Collector, Prometheus and Grafana bind to loopback. | Change the bind address in `compose.yaml` deliberately. |
| Helm and `k8s/ingress.yaml` | The `/api/v1/monitor` path is routed to the frontend, which answers 404. The rule is more specific than `/api`. | `monitoring.publicPath: true` adds a Traefik route with an `ipAllowList` built from `monitoring.allowedCIDRs` (required when `publicPath` is true; the chart fails without it). |
| Scrapers | In-cluster, through the backend Service (or the PodMonitor). | Keep scrapers inside the cluster network. |
| Token | Helm: `monitoring.tokenFrom.{name,key}` references an existing Secret (default off). Kubernetes: optional Secret `notturni-monitoring`, key `NOCT_MONITORING_TOKEN`. | Create the Secret with `openssl rand -hex 32`. Never inline the token in values or manifests. |

Helm values (see [HELM.md](HELM.md)):

```yaml
monitoring:
  publicPath: false       # true only with a Traefik ipAllowList
  allowedCIDRs: []        # required when publicPath is true
  tokenFrom:
    name: ""              # existing Secret name
    key: NOCT_MONITORING_TOKEN
observability:
  podMonitor:
    enabled: false        # needs the Prometheus Operator CRDs
```

Not verified on a cluster: the ingress deny rule, the Traefik allowlist and the PodMonitor (rendered and
dry-run only). Behind a load balancer, check the Traefik `ipStrategy`, or the allowlist sees the balancer address.

## 11. Zabbix

Two templates, both for Zabbix 7.0 LTS (YAML export), in `monitoring/zabbix/`:

| File | Name in Zabbix | Use |
| --- | --- | --- |
| `template_notturni.yaml` | Notturni by HTTP | Solo and platform. Polls `/api/v1/monitor/status` and `/api/v1/monitor/metrics`. |
| `template_notturni_worker.yaml` | Notturni Worker by HTTP | Platform only. Polls the worker listener `/health` and `/metrics`. |

Setup, API template:

1. Set `NOCT_MONITORING_TOKEN` on the API and restart it.
2. Import `template_notturni.yaml`.
3. Create a host (no interface needed) and link the template.
4. Set `{$NOTT.URL}` (for example `https://notturni.example.com`) and `{$NOTT.TOKEN}` (secret macro).

Platform worker template: import `template_notturni_worker.yaml`, link it to a host or interface that reaches
the worker listener, and set `{$NOTT.WORKER.URL}` (default `http://worker:9464`) and `{$NOTT.TOKEN}`.

Solo: link only "Notturni by HTTP". Components that are `disabled` (for example Redis in solo) are discovered
by low-level discovery as absent, so they raise no alarm.

Macros (API template defaults):

| Macro | Default | Used by |
| --- | --- | --- |
| `{$NOTT.URL}` | `https://notturni.example.com` | Base URL, no trailing slash. |
| `{$NOTT.TOKEN}` | (secret) | Bearer token. |
| `{$NOTT.POLL}` | `30s` | Polling interval. |
| `{$NOTT.NODATA}` | `5m` | No-data trigger. |
| `{$NOTT.OUTBOX.MAX}` | `500` | Outbox pending threshold. |
| `{$NOTT.OUTBOX.AGE.MAX}` | `300` s | Outbox oldest age threshold. |
| `{$NOTT.SCHED.MAX}` | `900` s | Scheduler staleness. |
| `{$NOTT.LATENCY.P95.MAX}` | `1000` ms | p95 threshold. |
| `{$NOTT.LATENCY.AVG.MAX}` | `500` ms | Average latency threshold. |
| `{$NOTT.COMP.LATENCY.MAX}` | `1000` ms | Component probe latency. |
| `{$NOTT.5XX.RATE.MAX}` | `0.5` | 5xx rate threshold. |
| `{$NOTT.DBPOOL.PCT.MAX}` | `90` % | DB pool used / max. |

Worker template macros: `{$NOTT.WORKER.URL}` (default `http://worker:9464`), `{$NOTT.TOKEN}`, `{$NOTT.POLL}`,
`{$NOTT.WORKER.ERR.MAX}` (default `0.1` per second).

Triggers, API template:

| Trigger | Severity |
| --- | --- |
| Endpoint unreachable or token rejected (HTTP code not 200) | High |
| No data for `{$NOTT.NODATA}` | High |
| Status not ok for 3 checks | High |
| Component down (per component) | High |
| Component probe slow (per component) | Warning |
| Outbox pending above `{$NOTT.OUTBOX.MAX}` or oldest age above `{$NOTT.OUTBOX.AGE.MAX}` | Average |
| Scheduler stale | Average |
| 5xx rate above threshold | Average |
| p95 or average latency above threshold | Warning |
| DB pool used above `{$NOTT.DBPOOL.PCT.MAX}` % | Warning |
| DLQ not empty | Warning |
| Version changed | Info |

Component and data triggers depend on "endpoint unreachable", so one outage raises one alarm.

Triggers, worker template:

| Trigger | Severity |
| --- | --- |
| `/health` not 200 for 3 checks | High |
| Last tick older than 60 s | High |
| Jobs died (`dead`) in the last 15 min | Average |
| Permanent error rate (`error`) above `{$NOTT.WORKER.ERR.MAX}` | Warning |
| Outbox relay failures increased in 15 min | Warning |

Limits:

- The p95 and average values from `/status` are cumulative since process start. The per-interval average
  comes from the metrics endpoint.
- Worker items stay empty until a job has run, and rates stay at 0 while counters do not move.
- Discovery per `job` is not implemented; the worker template aggregates per `result`.
- The worker `/health` web scenario is not part of the API template.

Validation files: `check_paths.py` checks every JSONPath against `sample_status.json` (synthetic), and
`sample_metrics.txt` and `sample_worker_metrics.txt` are synthetic Prometheus samples. Run with
`python3 -I monitoring/zabbix/check_paths.py`. The templates contain no real hostnames or tokens.

Details and the setup steps: [monitoring/zabbix/README.md](../monitoring/zabbix/README.md). Zabbix server on Podman
and an active Zabbix proxy inside K3s: [MONITORING_STACK.md §9](MONITORING_STACK.md#9-zabbix).

## 12. Scale-up signals and HPA hints

A HorizontalPodAutoscaler is documented only; the chart does not create one.

| Signal | Source | Suggests |
| --- | --- | --- |
| In-flight requests per backend pod | `noct_http_in_flight` | Backend replicas (the main signal). |
| Request rate | `rate(noct_http_requests_total[5m])` | Backend replicas. |
| p95 latency | `histogram_quantile(0.95, rate(noct_http_request_duration_seconds_bucket[5m]))` | Backend replicas, or the DB pool. |
| DB pool used / max | `noct_db_pool_connections` | The database connection limit, before adding replicas. |
| Outbox pending or oldest age | `noct_outbox_pending`, `noct_outbox_oldest_age_seconds` | Worker capacity or a stuck relay. Not a backend signal. |
| DLQ messages | `noct_dlq_messages` | Investigate failures; scaling does not fix them. |

Backend replicas above 1 require `storage.type=s3` and `nats.enabled=true`; the chart enforces it, and
`redis.enabled=true` shares the rate limits. PostgreSQL, NATS, Garage and Redis are single-replica Deployments
in the bundled manifests.

## 13. Logs, personal data and NIS2

- Monitor authentication failures log the client IP address once per window. The IP address is personal data
  under GDPR (EU 2016/679).
- Recommendation (to confirm with the owner and the DPO): keep the logs that contain client IPs for at most 30 days,
  unless an open security investigation requires more. Document the retention in the processing register.
  Apply the same rule to reverse-proxy access logs.
- Metrics carry no personal data: labels are route templates, fixed job names and fixed reason sets.
  Status responses carry no hostnames, IPs, users or blog names.
- NIS2 (Directive (EU) 2022/2555): operational monitoring and logging support the incident handling and the
  detection duties. Keep the auth-failure counter and its alert in the incident runbook, and keep the retention
  period in the risk documentation. This is a technical note, not a legal assessment.
- Alerting suggestions: `noct_monitor_auth_failures_total` rate above a threshold (possible guessing, or a
  misconfigured scraper); `status` not `ok` for more than a few minutes; DLQ messages above zero; worker
  `/health` 503; `noct_http_requests_total` `status_class="5xx"` ratio above a threshold.

## 14. Verification status

| Item | Status |
| --- | --- |
| API endpoints, auth, throttle, JSON contract | Covered by Rust integration tests with Postgres and NATS (`bins/noct-api/tests/monitor.rs`). |
| Worker listener | Unit tests (`crates/noct-telemetry/src/worker.rs`); live check of `/health` and `/metrics` with the token. The 503 path is covered by a unit test only. |
| Compose stack (solo and platform, observability) | Live: services healthy, Prometheus targets up, Grafana provisioned. |
| OTLP trace from the API to the Collector | Not verified. A test OTLP/HTTP trace was accepted by the Collector; the API export itself was not asserted. |
| Frontend `/api/health` | Vitest tests and a live `next start` check. |
| Zabbix templates | Imported and tested live on Zabbix 7.0 against a stub. The JSON paths match a live API response, but a Zabbix server has not polled a running Notturni instance. |
| Helm, k8s manifests | `helm lint`, `helm template` assertions, `kubectl apply --dry-run=client`. |
| PodMonitor, k8s probes, ingress deny, Traefik allowlist | Not verified on a cluster. |
| Prometheus alert rules (`monitoring/prometheus/`), full Collector configuration, Alertmanager example | `promtool check rules` and `promtool test rules`, `otelcol-contrib validate`, `amtool check-config`. Not run against a live instance. |

See also [ROADMAP.md](../ROADMAP.md) for the status of the monitoring rows.
