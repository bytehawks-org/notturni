# 12. Monitoring

This chapter explains how to check that a Notturni instance is healthy. It covers the health endpoints, the
token-protected monitor endpoints, the Prometheus metrics, the worker listener, the optional observability stack
(OpenTelemetry Collector, Prometheus and Grafana), the Zabbix templates, the logs, and the alerts to set.

The full metric names, JSON fields and exposure rules are in [docs/MONITORING.md](../../../MONITORING.md). The
environment variables are in [docs/CONFIGURATION.md](../../../CONFIGURATION.md#monitoring-and-telemetry). This chapter
shows how to use them. The installation of the external tools (Prometheus, Alertmanager, Grafana, Jaeger, Loki,
Zabbix) and the ready alert rules are in [docs/MONITORING_STACK.md](../../../MONITORING_STACK.md).

## Contents

- [12.1 Monitoring surfaces](#121-monitoring-surfaces)
- [12.2 Health endpoints](#122-health-endpoints)
- [12.3 Enable the monitor endpoints](#123-enable-the-monitor-endpoints)
- [12.4 Read the status report](#124-read-the-status-report)
- [12.5 Metrics](#125-metrics)
- [12.6 Worker listener](#126-worker-listener)
- [12.7 Admin dashboard monitoring panel](#127-admin-dashboard-monitoring-panel)
- [12.8 Observability stack](#128-observability-stack)
- [12.9 Zabbix](#129-zabbix)
- [12.10 Traces](#1210-traces)
- [12.11 Logs](#1211-logs)
- [12.12 Dead letters and failed jobs](#1212-dead-letters-and-failed-jobs)
- [12.13 Alerts](#1213-alerts)
- [12.14 Protect the monitoring endpoints](#1214-protect-the-monitoring-endpoints)
- [12.15 Capacity signals](#1215-capacity-signals)

## 12.1 Monitoring surfaces

| Surface | Who uses it | Authentication | Where it runs |
| --- | --- | --- | --- |
| `GET /api/v1/health` | Probes and load balancers | None | API, port 8000 |
| `GET /api/v1/health/ready` | Readiness probes | None | API |
| `GET /api/v1/monitor/status` | Zabbix, scripts | Bearer token | API |
| `GET /api/v1/monitor/metrics` | Prometheus, the Collector | Bearer token | API |
| `GET /health` on the worker | Probes | None | Worker, port 9464 (platform only) |
| `GET /metrics` on the worker | Prometheus | Bearer token | Worker, port 9464 (platform only) |
| `GET /api/health` and `GET /api/health?deep=1` | Probes and diagnostics | None | Frontend, port 3000 |
| `monitoring` object in `GET /api/v1/admin/overview` | Admin dashboard | Admin session | API |
| OTLP traces | An OTLP backend | None (network level) | API and worker, when `NOCT_OTEL_ENDPOINT` is set |

## 12.2 Health endpoints

| Endpoint | Checks | Use it for |
| --- | --- | --- |
| `GET /api/v1/health` | Process is running | Liveness |
| `GET /api/v1/health/ready` | Dependencies that the API needs | Readiness. Compose uses this path for the backend healthcheck, so a down dependency marks the container unhealthy. |
| `GET /api/health` (frontend) | The frontend process answers | Liveness. It never calls the backend. |
| `GET /api/health?deep=1` (frontend) | Also calls `/api/v1/health` with a 2-second timeout | Diagnostics only. It answers `503` with `{"status":"unavailable"}` when the backend does not answer. |
| `GET /health` (worker) | The worker heartbeat ticked in the last 30 seconds | Liveness of the worker. It answers `503` otherwise. |

Use the shallow frontend path, `/api/health`, for liveness probes. Do not point a frequent probe at
`/api/health?deep=1`, because each call reaches the backend.

Check the readiness of a running instance:

```bash
curl -s http://localhost:8000/api/v1/health/ready
curl -s http://localhost:3000/api/health
```

On Kubernetes the probe paths are set in the manifests and in the Helm chart. See [docs/HELM.md](../../../HELM.md#probes).

## 12.3 Enable the monitor endpoints

The `/api/v1/monitor/*` endpoints and the worker `/metrics` endpoint are off until you set a token. Without the token,
they answer `404`.

1. Generate a token of at least 32 characters:

   ```bash
   openssl rand -hex 32
   ```

2. Put it in `.env` (Compose) or in the Kubernetes Secret `notturni-monitoring`, key `NOCT_MONITORING_TOKEN`
   (see [12.14](#1214-protect-the-monitoring-endpoints)).
3. Restart the API and the worker. The token is trimmed. The backend refuses a token shorter than 32 characters or
   the placeholder from `.env.example`, and the start fails.
4. Test the endpoint from the host:

   ```bash
   curl -s -H "Authorization: Bearer $NOCT_MONITORING_TOKEN" http://127.0.0.1:8000/api/v1/monitor/status
   ```

The token is never logged, and the API never returns it to a browser. Rotate the token by changing the value and restarting
the API, the worker, and every scraper or Collector that holds it.

### 12.3.1 Responses

| Code | Meaning |
| --- | --- |
| `200` | The token is valid and the client address is allowed. |
| `401` | The `Authorization` header is missing, is not a Bearer token, or the token is wrong. The response carries `WWW-Authenticate: Bearer`. |
| `403` | The token is valid but the client address is not in `NOCT_MONITORING_ALLOWED_CIDRS`. |
| `404` | `NOCT_MONITORING_TOKEN` is not set. |
| `429` | The failure throttle is active. The response carries `Retry-After`. The throttle applies even with the right token. |

Every monitor response carries `Cache-Control: no-store`.

## 12.4 Read the status report

`GET /api/v1/monitor/status` runs each probe on each call, with a 2-second timeout. A failing probe never causes a `5xx`:
the report is returned with `200`, and the failing component is marked `down`.

The fields:

| Field | Meaning |
| --- | --- |
| `status` | `down` when `components.db` is down. `degraded` when another component is down. `ok` otherwise. |
| `version`, `mode` | The release, and `solo` or `platform`. |
| `uptime_seconds` | Seconds since the API started. |
| `checked_at` | UTC time of the report. |
| `components.<name>.state` | `ok`, `down` or `disabled`. A component that the mode does not use is `disabled`, for example Redis in solo mode. `disabled` never counts as `down`. |
| `components.<name>.latency_ms` | Duration of the probe. |
| `components.<name>.detail` | Present only when the state is `down`: `check failed` or `timeout`. It holds no host names or addresses. |
| `backlog.outbox_pending`, `backlog.outbox_oldest_age_seconds` | Unpublished rows in the outbox and the age of the oldest one. `null` when the outbox is not available. |
| `backlog.dlq_messages` | Messages in the dead-letter stream. |
| `backlog.jobs_pending` | Pending messages in the job stream. `null` on the in-memory bus. |
| `backlog.scheduler_last_run_age_seconds` | Age of the last scheduler run. |
| `http.requests_total`, `http.error_5xx_total` | Counters since the API started. |
| `http.p50_ms`, `http.p95_ms` | The upper bound of the histogram bucket that holds the quantile. It is not interpolated. `null` when there were no requests. |
| `http.avg_ms` | Sum divided by count of the request duration, since the API started. |

The field names are the contract of the Zabbix templates. Do not rely on a field that is not in this table.

Components: `db`, `redis`, `nats`, `storage`, `moderation` and `smtp`. Check `docs/MONITORING.md` for the probe of each one.

## 12.5 Metrics

`GET /api/v1/monitor/metrics` returns the Prometheus text format. The main series are:

| Group | Metrics |
| --- | --- |
| HTTP (API) | `noct_http_requests_total` (labels `method`, `route`, `status_class`), `noct_http_request_duration_seconds`, `noct_http_in_flight` |
| Database (API) | `noct_db_pool_connections` (`state` = `idle`, `used`, `max`), `noct_db_query_probe_seconds` |
| Components | `noct_component_up`, `noct_component_latency_seconds` (label `component`) |
| Backlog | `noct_outbox_pending`, `noct_outbox_oldest_age_seconds`, `noct_dlq_messages`, `noct_jobs_pending` |
| Authentication | `noct_monitor_auth_failures_total` (label `reason`: `missing`, `wrong`, `forbidden_ip`, `throttled`) |
| Worker | `noct_worker_jobs_total` (labels `job`, `result`), `noct_worker_job_duration_seconds`, `noct_worker_last_tick_timestamp_seconds`, `noct_outbox_relay_published_total`, `noct_outbox_relay_failed_total` |
| Build | `noct_build_info` (labels `version`, `mode`) |

The route label is the route template, not the real URL. A counter with no events can be missing from the output
until the first event.

The `result` label of `noct_worker_jobs_total` means:

| `result` | Meaning |
| --- | --- |
| `ok` | The handler succeeded. |
| `retry` | The handler failed. The message is retried. |
| `error` | Permanent failure. The message goes to the dead-letter stream at once. |
| `dead` | The retries are used up. The message goes to the dead-letter stream. |

A message that cannot be parsed goes to the dead-letter stream before a handler runs, so it does not appear in this counter.

The full catalogue is in [docs/MONITORING.md](../../../MONITORING.md#4-metric-catalogue).

## 12.6 Worker listener

The worker has no HTTP listener unless `NOCT_WORKER_METRICS_ADDR` is set, for example `0.0.0.0:9464`. Compose, Kubernetes
and Helm set it in the platform profile only. In solo mode the worker runs inside the API, so job metrics appear on the
API `/api/v1/monitor/metrics` endpoint.

| Route | Authentication | Response |
| --- | --- | --- |
| `GET /health` | None | `200` while the heartbeat ticked in the last 30 seconds. `503` otherwise. No details in the body. |
| `GET /metrics` | Bearer `NOCT_MONITORING_TOKEN` | Prometheus text. `401` for a missing or wrong token. `404` when the token is not set. |

The heartbeat is a separate task that ticks every 5 seconds. It proves that the worker runtime runs. It does not prove
that each consumer makes progress. Use the `noct_worker_jobs_total` counter and the backlog to see the consumers.

> **Warning:** Never publish the worker listener through an ingress. The Compose file publishes no host port for it.

## 12.7 Admin dashboard monitoring panel

<!-- SCREENSHOT: Admin dashboard monitoring panel showing the worker and dead-letter counters -->
<!-- ![Admin dashboard monitoring panel showing the worker and dead-letter counters](../../images/en/12-monitoring-1.png) -->

The admin overview at `/admin` shows a **Monitoring** section. It reads `GET /api/v1/admin/overview`, which is available
to a Super Admin, an Administrator and a Moderator. The `monitoring` object of that response holds:

- `enabled`: `true` when `NOCT_MONITORING_TOKEN` is set.
- `outbox_pending`, `outbox_oldest_age_seconds`, `dlq_messages`: the backlog numbers. Each is `null` when the database
  or NATS does not answer.

The token and the allowed CIDRs are never returned to the browser. See [6.1](06-admin-dashboard.md#61-overview-admin).

## 12.8 Observability stack

The Compose profile `observability` adds three services: the OpenTelemetry Collector, Prometheus and Grafana. The profile
is off by default.

```bash
# Solo
podman compose --profile observability up -d

# Platform (adds the worker listener and the worker scrape target)
podman compose -f compose.yaml -f compose.platform.yaml --profile platform --profile observability up -d
```

Before you start the stack, set these variables in `.env`:

- `NOCT_MONITORING_TOKEN`: at least 32 characters. The Collector sends it as a Bearer token.
- `NOCT_GRAFANA_ADMIN_PASSWORD`: the password of the Grafana `admin` user. **Required:** without it, or with the
  value `admin`, the Grafana container exits at start.

| Service | Image | Host binding | Role |
| --- | --- | --- | --- |
| `otel-collector` | `otel/opentelemetry-collector-contrib:0.116.1` | `127.0.0.1:4317` (OTLP gRPC) and `127.0.0.1:4318` (OTLP HTTP) | Scrapes the API and the worker every 15 seconds. Re-exposes the metrics on port 8889 inside the compose network. Receives traces. |
| `prometheus` | `prom/prometheus:v3.1.0` | `127.0.0.1:9090` | Scrapes the Collector. |
| `grafana` | `grafana/grafana:11.4.0` | `127.0.0.1:3001` | Provisioned Prometheus data source and a starter dashboard. |

All three ports bind to the loopback address. Open them through an SSH tunnel or a reverse proxy with authentication. Do
not publish them on a public address.

The configuration files are in `observability/`: `otel-collector.yaml`, `prometheus.yml` and `grafana/`.

To remove Grafana, delete its service and `observability/grafana/`. Nothing else depends on it.

> **Note:** The Grafana image is AGPL-3.0 licensed. Review the AGPL obligations before a production deployment that
> serves Grafana to users or changes it.

To use your own Prometheus, scrape the Collector on port 8889 inside the compose network, or scrape the API directly
with a Bearer token on `/api/v1/monitor/metrics`. The worker serves `/metrics` on port 9464 with the same token.

## 12.9 Zabbix

Two Zabbix templates for Zabbix 7.0 LTS are in `monitoring/zabbix/`:

| File | Name in Zabbix | Use |
| --- | --- | --- |
| `template_notturni.yaml` | Notturni by HTTP | Solo and platform. Polls `/api/v1/monitor/status` and `/api/v1/monitor/metrics`. |
| `template_notturni_worker.yaml` | Notturni Worker by HTTP | Platform only. Polls the worker `/health` and `/metrics`. |

Procedure for the API template:

1. Set `NOCT_MONITORING_TOKEN` on the API, and restart the API.
2. In Zabbix, import `template_notturni.yaml`.
3. Create a host (no interface is needed) and link the template to it.
4. Set the macros `{$NOTT.URL}`, for example `https://notturni.example.com`, and `{$NOTT.TOKEN}`. Store `{$NOTT.TOKEN}`
   as a secret macro.

Procedure for the worker template (platform only): import `template_notturni_worker.yaml`, link it to a host or an
interface that reaches the worker listener, and set `{$NOTT.WORKER.URL}` (default `http://worker:9464`) and
`{$NOTT.TOKEN}`.

Solo mode: link only **Notturni by HTTP**. Components that are `disabled` are discovered as absent by low-level
discovery, so they do not raise an alarm.

The API template has these thresholds:

| Macro | Default | Meaning |
| --- | --- | --- |
| `{$NOTT.POLL}` | `30s` | Polling interval. |
| `{$NOTT.NODATA}` | `5m` | Time without data before the no-data trigger fires. |
| `{$NOTT.OUTBOX.MAX}` | `500` | Outbox pending threshold. |
| `{$NOTT.OUTBOX.AGE.MAX}` | `300` seconds | Outbox oldest age threshold. |
| `{$NOTT.SCHED.MAX}` | `900` seconds | Scheduler staleness threshold. |

## 12.10 Traces

Traces are sent when `NOCT_OTEL_ENDPOINT` is set, for example `http://otel-collector:4317`. The API and the worker
both export them.

| Variable | Default | Effect |
| --- | --- | --- |
| `NOCT_OTEL_ENDPOINT` | unset | OTLP gRPC endpoint. `https://` uses the system root certificates. An invalid value is logged, and the process starts without traces. |
| `NOCT_OTEL_SERVICE_NAME` | `noct-api` or `noct-worker` | The `service.name` on each trace. |
| `NOCT_OTEL_SAMPLE_RATIO` | `0.1` | The fraction of root traces that are sampled, from `0.0` to `1.0`. An invalid value stops the start. |

Sampling at `0.1` keeps about one in ten root traces. Raise the value only for a short debugging session.

## 12.11 Logs

| Variable | Default | Effect |
| --- | --- | --- |
| `NOCT_LOG_FORMAT` | `text` | `text` for people, `json` for log shippers. An invalid value stops the start. |

Read the logs:

```bash
podman compose logs -f backend
podman compose logs -f worker          # platform only
kubectl -n notturni logs deploy/backend
kubectl -n notturni logs deploy/worker
```

The log lines that matter most for this manual:

| Text in the log | Meaning |
| --- | --- |
| `Super Admin creato da NOCT_SUPER_ADMIN_*` | The first Super Admin was created ([5.2](05-first-start.md#52-creating-the-first-super-admin)). |
| `creazione del Super Admin non riuscita` | The bootstrap failed. The API started without the account. |
| `rate limit non verificabile, richiesta ammessa` | The cache did not answer, and the request passed (fail open). |
| `rate limit non verificabile, richiesta rifiutata` | The cache did not answer, and the request was refused (fail closed). |
| `backup completato` | A backup run finished ([11.3](11-backup-and-restore.md#113-what-a-backup-run-writes)). |
| `segreto TOTP illeggibile` | A TOTP secret cannot be decrypted. Check `NOCT_SECRETS_KEY` and `NOCT_SECRETS_SALT`. |

Log lines in Italian are the text the code writes. Search for them as they appear.

Monitor authentication failures are logged at the warning level. The client IP address is logged only on the first
failure of a window for a client.

Log retention and personal data are covered in [section 12.13](#1213-alerts) and in [14. GDPR and compliance](14-gdpr-and-compliance.md).

## 12.12 Dead letters and failed jobs

A background job that fails is retried. When the retries end, or when the failure is permanent, the message goes to the
dead-letter stream. The stream keeps messages for 30 days.

Check the dead letters:

```bash
podman compose exec backend noct-ctl dead-letters
```

For each dead letter, the command prints the kind, the subject, the ID, the consumer, the number of deliveries, the
reason and the payload. The command only reads: there is no command in this release that re-publishes a dead letter.
Fix the cause, then decide with the business owner whether the action must be done again by hand.

Check the outbox:

```bash
podman compose exec backend noct-ctl outbox
```

The command prints, for each kind and subject, the number of messages waiting and the number published. If an event is
stuck, it prints the subject and the last error.

Retries and delivery limits of the scheduled jobs are listed in the module manifests (`modules/*/module.toml`). The
backup job, for example, has two deliveries and a 30-minute backoff ([11.1.1](11-backup-and-restore.md#1111-job-retries)).

Stream retention:

| Stream | Retention |
| --- | --- |
| Events | 7 days |
| Jobs | 14 days |
| Dead letters | 30 days |

## 12.13 Alerts

Set these alerts on the platform. The thresholds are examples. Set them for your load.

| Alert | Source | Why |
| --- | --- | --- |
| `status` is not `ok` for more than a few minutes | `GET /api/v1/monitor/status` | A dependency is down or the database is down. |
| `noct_monitor_auth_failures_total` rate above a threshold | Metrics | Guessing the token, or a misconfigured scraper. |
| Dead-letter count above zero | `backlog.dlq_messages` or `noct_dlq_messages` | A job failed for good. |
| Outbox oldest age above 5 minutes | `noct_outbox_oldest_age_seconds` | The relay is stuck. |
| Worker `/health` returns `503` | Worker listener | The worker heartbeat stopped. |
| 5xx ratio above a threshold | `noct_http_requests_total` with `status_class="5xx"` | Application errors. |
| Backup job failed | `noct_worker_jobs_total{job="backup.run",result="dead"}` | The backup did not run. See [11.13](11-backup-and-restore.md#1113-failures-and-their-causes). |

The rules for logs and retention are a technical recommendation, not a legal rule. Confirm them with your DPO.

- Client IP addresses in the logs are personal data under the GDPR (Regulation (EU) 2016/679). Keep the logs that
  contain IP addresses for a limited period. A period of 30 days is a common choice. Record the period in your register
  of processing activities.
- Apply the same rule to the access logs of the reverse proxy.
- Metrics carry no personal data. Their labels are route templates, job names and reason codes.
- For NIS2 (Directive (EU) 2022/2555), monitoring and logs support incident detection and handling. Keep the
  authentication-failure alert in your incident runbook.

## 12.14 Protect the monitoring endpoints

The monitor endpoints have three layers of protection. Use all of them in production.

1. **Token.** `NOCT_MONITORING_TOKEN`, at least 32 characters. Store it in a secret store, and never inline it in a
   manifest or in a values file. On Kubernetes, the Helm value `monitoring.tokenFrom.name` and `monitoring.tokenFrom.key`
   reference an existing Secret. The Kubernetes manifests read the optional Secret `notturni-monitoring`.
2. **Client address.** `NOCT_MONITORING_ALLOWED_CIDRS`, for example `192.168.0.0/16,10.0.0.0/8`. A client outside the list gets
   `403`, even with the right token. A request with no known address never matches a non-empty list.
3. **Throttle.** The API counts failed requests (`401` and `403`) and refuses a client after 10 failures in 60 seconds. It
   refuses every client after 300 failures in 60 seconds (global cap). The IPv6 limit uses the /64 prefix. The counters
   are shared through Redis when it is set.

The throttle has a cost. While the global cap is reached, legitimate scrapers are also refused with `429`. Alert on
`noct_monitor_auth_failures_total`, so that an operator sees the event.

**Trusted proxies.** `NOCT_TRUSTED_PROXIES` changes how the client address is read. Without it, the address is the TCP
peer. With it, the address comes from the `X-Forwarded-For` header. Set it only when a reverse proxy really sits in front
of the API. The code trusts the header as soon as the variable is set, without checking the peer. A client that can
reach the API port directly can send a fake address and pass the allowlist. Keep the API port private.

**Ingress.** The Helm chart routes `/api/v1/monitor` to the frontend, which answers `404`, so the monitor endpoints are not
exposed by default. Setting `monitoring.publicPath: true` adds a route with a Traefik `ipAllowList` built from
`monitoring.allowedCIDRS`. The route is rendered only by `templates/ingress.yaml` in the chart. See [docs/HELM.md](../../../HELM.md) and
[docs/MONITORING.md](../../../MONITORING.md#10-exposure-model).

## 12.15 Capacity signals

Use these metrics to decide when to scale. Scaling does not fix every signal.

| Signal | Metric | Action |
| --- | --- | --- |
| Requests in progress per API pod | `noct_http_in_flight` | Add API replicas. This is the main signal. |
| Request rate | `rate(noct_http_requests_total[5m])` | Add API replicas. |
| p95 latency | `histogram_quantile(0.95, rate(noct_http_request_duration_seconds_bucket[5m]))` | Add API replicas, or check the database pool. |
| Database pool in use | `noct_db_pool_connections` with `state="used"` | Check the database connection limit before you add replicas. |
| Outbox backlog | `noct_outbox_pending`, `noct_outbox_oldest_age_seconds` | Add worker capacity, or check a stuck relay. This is not an API signal. |
| Dead letters | `noct_dlq_messages` | Investigate the failures. Scaling does not fix them. |

Replicas above one for the API need S3 object storage and NATS. The Helm chart enforces this. Redis shares the rate
limits between replicas. The bundled PostgreSQL, NATS, Garage and Redis manifests run one replica each. The chart does not
create a HorizontalPodAutoscaler.

---

Previous: [11. Backup and restore](11-backup-and-restore.md) · [Index](../README.md) · [Next: 13. Maintenance and upgrades](13-maintenance-and-upgrades.md)
