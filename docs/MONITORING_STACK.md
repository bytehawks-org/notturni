# External monitoring stack: installation and configuration

This page shows how to install the external monitoring tools next to Notturni and how to connect them on both
sides: the monitoring system and the platform. The tools are add-ons: Notturni works without them. It covers:

- **OpenTelemetry Collector**: metrics scraping, traces and logs pipeline.
- **Prometheus** and **Alertmanager**: metrics storage and alerts.
- **Grafana**: dashboards.
- **Jaeger**: traces.
- **Loki**: logs.
- **Zabbix**: alternative or addition to Prometheus, with the templates of this repository.

What Notturni exposes (endpoints, JSON contract, metric catalogue, access model) is in
[MONITORING.md](MONITORING.md). This page does not repeat it.

| Status | Meaning |
| --- | --- |
| ✅ validated | The file was checked with the official tool (`promtool`, `amtool`, `otelcol-contrib validate`). |
| ◐ compose | Tested on the compose `observability` profile ([MONITORING.md §8](MONITORING.md#8-observability-profile)). |
| ✗ not verified | Snippet written from the upstream documentation, not run on a cluster. Check the chart version before use. |

## Contents

1. [Architecture](#1-architecture)
2. [Tool choice and licenses](#2-tool-choice-and-licenses)
3. [Files in this repository](#3-files-in-this-repository)
4. [Platform side: Notturni configuration](#4-platform-side-notturni-configuration)
5. [Podman: monitoring stack](#5-podman-monitoring-stack)
6. [Kubernetes (K3s): monitoring stack](#6-kubernetes-k3s-monitoring-stack)
7. [Prometheus alert rules](#7-prometheus-alert-rules)
8. [Grafana](#8-grafana)
9. [Zabbix](#9-zabbix)
10. [Security, GDPR and NIS2](#10-security-gdpr-and-nis2)
11. [Verification checklist](#11-verification-checklist)

## 1. Architecture

```mermaid
flowchart LR
  subgraph N["Notturni"]
    API["noct-api<br/>/api/v1/monitor/metrics<br/>/api/v1/monitor/status"]
    WRK["noct-worker<br/>:9464 /metrics /health<br/>(platform)"]
    FE["frontend<br/>/api/health"]
  end
  subgraph M["Monitoring (add-on)"]
    COL["OTel Collector"]
    PROM["Prometheus"]
    AM["Alertmanager"]
    GRA["Grafana"]
    JAE["Jaeger"]
    LOKI["Loki"]
    ZBX["Zabbix server / proxy"]
  end
  API -- "scrape (Bearer)" --> COL
  WRK -- "scrape (Bearer)" --> COL
  API -- "OTLP traces" --> COL
  WRK -- "OTLP traces" --> COL
  N -. "stdout JSON logs" .-> COL
  COL --> PROM
  COL --> JAE
  COL --> LOKI
  PROM --> AM
  PROM & JAE & LOKI --> GRA
  API -- "HTTP agent (Bearer)" --> ZBX
  WRK -- "HTTP agent (Bearer)" --> ZBX
```

| Signal | Source in Notturni | Path | Storage | Viewer |
| --- | --- | --- | --- | --- |
| Metrics | `/api/v1/monitor/metrics` (API), `:9464/metrics` (worker) | Collector scrape, or Prometheus/PodMonitor scrape | Prometheus | Grafana |
| Status | `/api/v1/monitor/status` (JSON) | Zabbix HTTP agent | Zabbix | Zabbix |
| Traces | OTLP gRPC export (`NOCT_OTEL_ENDPOINT`) | Collector | Jaeger | Jaeger UI, Grafana |
| Logs | stdout (`NOCT_LOG_FORMAT=json`) | Collector `filelog` (Kubernetes) | Loki | Grafana |
| Alerts | Prometheus rules / Zabbix triggers | Alertmanager / Zabbix actions | — | email, chat, paging |

You can choose one of two paths, or use both:

- **Prometheus path**: Collector, Prometheus, Alertmanager and Grafana, plus Jaeger and Loki if you need traces and
  logs. Cloud-native, and fits a K3s cluster.
- **Zabbix path**: one Zabbix server (or a proxy in the cluster) with the two templates. Fits an existing Zabbix
  installation.

## 2. Tool choice and licenses

| Tool | License | Role | Alternative |
| --- | --- | --- | --- |
| OpenTelemetry Collector (contrib) | Apache-2.0 | Scrape, receive, route | — |
| Prometheus | Apache-2.0 | Metrics TSDB, rules | VictoriaMetrics (Apache-2.0), same PromQL and scrape config |
| Alertmanager | Apache-2.0 | Alert routing | — |
| Jaeger | Apache-2.0 | Trace storage and UI | Grafana Tempo (AGPL-3.0) |
| Grafana | AGPL-3.0 | Dashboards | Perses (Apache-2.0), less mature |
| Loki | AGPL-3.0 | Log storage | OpenSearch (Apache-2.0), heavier |
| Zabbix 7.0 LTS | AGPL-3.0 | Monitoring, alerts | — |

All the tools are open source and self-hosted: the data stays on your infrastructure (GDPR). Unchanged AGPL tools
used internally create no obligations. Review the obligations if you change them or offer them to third parties
([MONITORING.md §8](MONITORING.md#8-observability-profile)).

## 3. Files in this repository

| File | Use | Status |
| --- | --- | --- |
| `observability/otel-collector.yaml`, `observability/prometheus.yml`, `observability/grafana/` | Compose `observability` profile (proof of concept: metrics, debug traces) | ◐ compose |
| `monitoring/otel-collector/collector-full.yaml` | Collector with metrics, traces to Jaeger and logs to Loki | ✅ validated |
| `monitoring/prometheus/notturni-alerts.yaml` | 12 alert rules | ✅ validated (`promtool check rules`) |
| `monitoring/prometheus/notturni-alerts.test.yaml` | Unit tests of the rules | ✅ `promtool test rules` |
| `monitoring/alertmanager/alertmanager.example.yaml` | Alert routing example | ✅ validated (`amtool check-config`) |
| `monitoring/zabbix/template_notturni.yaml`, `template_notturni_worker.yaml` | Zabbix 7.0 templates | tested on Zabbix 7.0 against a stub |
| `observability/grafana/dashboards/notturni.json` | Grafana dashboard | ◐ compose |

## 4. Platform side: Notturni configuration

### 4.1 Variables

| Variable | Value | Effect |
| --- | --- | --- |
| `NOCT_MONITORING_TOKEN` | `openssl rand -hex 32` (at least 32 characters) | Turns on `/api/v1/monitor/*` and the worker `/metrics`. Without it they answer 404. |
| `NOCT_MONITORING_ALLOWED_CIDRS` | e.g. `10.42.0.0/16,192.168.10.0/24` | Only these clients can call the monitor endpoints (checked after the token). |
| `NOCT_WORKER_METRICS_ADDR` | `0.0.0.0:9464` | Worker listener (platform). Compose platform and Helm set it already. |
| `NOCT_LOG_FORMAT` | `json` | Structured logs for Loki. |
| `NOCT_OTEL_ENDPOINT` | `http://otel-collector:4317` | Trace export (OTLP gRPC). Unset = no traces. |
| `NOCT_OTEL_SAMPLE_RATIO` | `0.1` (default); `1.0` only for debugging | Fraction of sampled traces. |
| `NOCT_OTEL_SERVICE_NAME` | default `noct-api` / `noct-worker` | Change it only to tell instances apart. |

Full list: [PARAMETERS.md §3.15](PARAMETERS.md#315-monitoring-and-telemetry).

### 4.2 Podman (`.env`)

```bash
NOCT_MONITORING_TOKEN=<openssl rand -hex 32>
NOCT_LOG_FORMAT=json
NOCT_OTEL_ENDPOINT=http://otel-collector:4317
```

The collector must be on the same Podman network as `backend` and `worker` (the compose project network), or reachable
by host name.

### 4.3 Kubernetes (Helm values)

```bash
kubectl -n notturni create secret generic notturni-monitoring \
  --from-literal=NOCT_MONITORING_TOKEN="$(openssl rand -hex 32)"
```

```yaml
monitoring:
  tokenFrom:
    name: notturni-monitoring        # read by backend, worker and the PodMonitor
    key: NOCT_MONITORING_TOKEN
  publicPath: false                  # keep /api/v1/monitor closed at the ingress
observability:
  podMonitor:
    enabled: true                    # needs the Prometheus Operator CRDs (kube-prometheus-stack)
    interval: 30s
    labels:
      release: kube-prometheus-stack # label your Prometheus selects on
backend:
  extraEnv:
    - {name: NOCT_LOG_FORMAT, value: json}
    - {name: NOCT_OTEL_ENDPOINT, value: "http://otel-collector-opentelemetry-collector.monitoring.svc:4317"}
secrets:
  extra:
    # the worker has no extraEnv: it reads these keys from the chart Secret (platform)
    NOCT_LOG_FORMAT: json
    NOCT_OTEL_ENDPOINT: "http://otel-collector-opentelemetry-collector.monitoring.svc:4317"
```

Notes:

- `secrets.extra` works only with the chart-generated Secret. With `secrets.existingSecret`, add the keys to your
  Secret.
- Do not put `NOCT_OTEL_SERVICE_NAME` in the Secret: backend and worker would have the same service name.
- The bundled `networkPolicy.enabled: true` allows only same-release traffic and the ingress controller. Add a rule
  for the `monitoring` namespace (scrape on 8000 and 9464), or the scrapes fail.

```yaml
# Extra NetworkPolicy: let the monitoring namespace scrape Notturni (status: ✗ not verified)
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: notturni-allow-monitoring
  namespace: notturni
spec:
  podSelector: {}
  policyTypes: [Ingress]
  ingress:
    - from:
        - namespaceSelector:
            matchLabels:
              kubernetes.io/metadata.name: monitoring
      ports:
        - {protocol: TCP, port: 8000}
        - {protocol: TCP, port: 9464}
```

### 4.4 Check from the platform side

```bash
TOKEN=...   # the monitoring token
curl -s -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8000/api/v1/monitor/status | jq .status
curl -s -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8000/api/v1/monitor/metrics | grep noct_build_info
```

## 5. Podman: monitoring stack

### 5.1 Quick start: the built-in profile

The repository ships a proof of concept (Collector, Prometheus, Grafana) as a compose profile:

```bash
podman compose --profile observability up -d
```

Details: [MONITORING.md §8](MONITORING.md#8-observability-profile). It keeps traces in the Collector log (debug
exporter) and has no alerts.

### 5.2 Full stack on the same host

To add Alertmanager, Jaeger and Loki, create a `compose.monitoring.yaml` next to `compose.yaml` and start it with
both files (status: ✗ not verified as a whole; each image and configuration file is standard upstream):

```yaml
# compose.monitoring.yaml: use with
#   podman compose -f compose.yaml -f compose.monitoring.yaml --profile observability up -d
services:
  otel-collector:
    # replace the proof-of-concept configuration with the full one
    volumes:
      - ./monitoring/otel-collector/collector-full.yaml:/etc/otelcol-contrib/config.yaml:ro,Z
    environment:
      NOCT_MONITORING_TOKEN: ${NOCT_MONITORING_TOKEN:-}
      NOCT_COLLECTOR_TRACES_ENDPOINT: jaeger:4317
      NOCT_COLLECTOR_LOGS_ENDPOINT: http://loki:3100/otlp

  prometheus:
    command:
      - --config.file=/etc/prometheus/prometheus.yml
      - --storage.tsdb.retention.time=30d
    volumes:
      - ./monitoring/prometheus/prometheus-full.yml:/etc/prometheus/prometheus.yml:ro,Z
      - ./monitoring/prometheus/notturni-alerts.yaml:/etc/prometheus/rules/notturni-alerts.yaml:ro,Z

  alertmanager:
    profiles: ["observability"]
    image: docker.io/prom/alertmanager:v0.28.0
    ports: ["127.0.0.1:9093:9093"]
    volumes:
      - ./monitoring/alertmanager/alertmanager.yaml:/etc/alertmanager/alertmanager.yml:ro,Z
      - ./monitoring/alertmanager/secrets:/etc/alertmanager/secrets:ro,Z

  jaeger:
    profiles: ["observability"]
    image: docker.io/jaegertracing/jaeger:2.1.0
    ports: ["127.0.0.1:16686:16686"]   # UI; OTLP 4317 stays inside the compose network

  loki:
    profiles: ["observability"]
    image: docker.io/grafana/loki:3.3.2
    command: ["-config.file=/etc/loki/local-config.yaml"]
    ports: ["127.0.0.1:3100:3100"]
```

`monitoring/prometheus/prometheus-full.yml` (create it; it extends `observability/prometheus.yml`):

```yaml
global:
  scrape_interval: 15s
  evaluation_interval: 30s
rule_files:
  - /etc/prometheus/rules/*.yaml
alerting:
  alertmanagers:
    - static_configs:
        - targets: ["alertmanager:9093"]
scrape_configs:
  - job_name: otel-collector
    honor_labels: true           # keep job=noct-api / noct-worker from the Collector
    static_configs:
      - targets: ["otel-collector:8889"]
```

`monitoring/alertmanager/alertmanager.yaml`: copy `alertmanager.example.yaml`, set the addresses, and put the SMTP
password in `monitoring/alertmanager/secrets/smtp_password` (not in git).

Logs on Podman: the Collector does not read the Podman container logs in this setup. Use `podman logs` or
journald (`log_driver: journald`), or ship them with an agent that reads journald. Centralized logs are covered on
Kubernetes ([§6.5](#65-logs-loki-and-the-collector-daemonset)).

### 5.3 Monitoring stack on another host

Keep the monitoring stack on a separate host when you can: an outage of the Notturni host must not also stop the
alerts.

1. On the Notturni host, expose the API monitor path only to the monitoring host. Use a reverse proxy rule or a
   firewall rule, and set `NOCT_MONITORING_ALLOWED_CIDRS` to the address of the monitoring host.
2. Set `NOCT_COLLECTOR_API_TARGET` to the reachable address (e.g. `notturni.example.com:443`) and add
   `scheme: https` to the scrape job in your copy of `collector-full.yaml`.
3. The worker listener must never be public. In platform mode, scrape it from a Collector on the Notturni host.
   Or skip the worker metrics: the worker template of Zabbix and the `NotturniWorkerStalled` rule then stay silent.

## 6. Kubernetes (K3s): monitoring stack

All the components go in a `monitoring` namespace. The values below are minimal single-node settings
(status: ✗ not verified on a cluster; check each chart's `values.yaml` for the version you install).

```bash
kubectl create namespace monitoring
helm repo add prometheus-community https://prometheus-community.github.io/helm-charts
helm repo add open-telemetry https://open-telemetry.github.io/opentelemetry-helm-charts
helm repo add jaegertracing https://jaegertracing.github.io/helm-charts
helm repo add grafana https://grafana.github.io/helm-charts
helm repo update
```

### 6.1 Prometheus, Alertmanager and Grafana (kube-prometheus-stack)

`kps-values.yaml`:

```yaml
prometheus:
  prometheusSpec:
    retention: 30d
    # select PodMonitors and rules of every release, not only those of this chart
    podMonitorSelectorNilUsesHelmValues: false
    ruleSelectorNilUsesHelmValues: false
    storageSpec:
      volumeClaimTemplate:
        spec:
          accessModes: [ReadWriteOnce]
          resources: {requests: {storage: 20Gi}}
alertmanager:
  config:
    # paste the content of monitoring/alertmanager/alertmanager.example.yaml after editing it
    global: {}
grafana:
  adminPassword: ""            # use grafana.admin.existingSecret instead of a value in git
  admin:
    existingSecret: grafana-admin
  sidecar:
    dashboards: {enabled: true, label: grafana_dashboard}
  additionalDataSources:
    - name: Jaeger
      type: jaeger
      uid: noct-jaeger
      url: http://jaeger-query.monitoring.svc:16686
    - name: Loki
      type: loki
      uid: noct-loki
      url: http://loki.monitoring.svc:3100
# K3s: these control-plane targets are not reachable as separate pods
kubeEtcd: {enabled: false}
kubeControllerManager: {enabled: false}
kubeScheduler: {enabled: false}
kubeProxy: {enabled: false}
```

```bash
kubectl -n monitoring create secret generic grafana-admin \
  --from-literal=admin-user=admin --from-literal=admin-password="$(openssl rand -base64 24)"
helm upgrade --install kube-prometheus-stack prometheus-community/kube-prometheus-stack \
  -n monitoring -f kps-values.yaml
```

With `podMonitorSelectorNilUsesHelmValues: false`, the Notturni PodMonitor is selected without the `release` label.
The PodMonitor reads the token from the Secret in the `notturni` namespace. The chart's Prometheus can read Secrets
in all namespaces. If your RBAC is stricter, grant `get` on that Secret.

### 6.2 Alert rules as a PrometheusRule

```bash
{
  printf 'apiVersion: monitoring.coreos.com/v1\nkind: PrometheusRule\nmetadata:\n  name: notturni\n  namespace: monitoring\nspec:\n'
  sed 's/^/  /' monitoring/prometheus/notturni-alerts.yaml | grep -v '^  #'
} | kubectl apply -f -
```

### 6.3 OpenTelemetry Collector (traces and logs)

On Kubernetes the PodMonitor scrapes the metrics directly, so the Collector carries only traces and logs. A
DaemonSet reads the pod logs of the node.

`otel-values.yaml`:

```yaml
mode: daemonset
image:
  repository: otel/opentelemetry-collector-contrib
presets:
  logsCollection:
    enabled: true            # filelog receiver on /var/log/pods
  kubernetesAttributes:
    enabled: true            # adds k8s.namespace.name, k8s.pod.name, ...
config:
  receivers:
    filelog:
      include: [/var/log/pods/notturni_*/*/*.log]   # only the notturni namespace
  exporters:
    otlp/traces:
      endpoint: jaeger-collector.monitoring.svc:4317
      tls: {insecure: true}
    otlphttp/logs:
      endpoint: http://loki.monitoring.svc:3100/otlp
  service:
    pipelines:
      traces:
        exporters: [otlp/traces]
      logs:
        exporters: [otlphttp/logs]
      metrics: null          # metrics go through the PodMonitor
```

```bash
helm upgrade --install otel-collector open-telemetry/opentelemetry-collector -n monitoring -f otel-values.yaml
```

The Service name (`otel-collector-opentelemetry-collector`) is what `NOCT_OTEL_ENDPOINT` points to in
[§4.3](#43-kubernetes-helm-values).

### 6.4 Jaeger

`jaeger-values.yaml` (all-in-one, in-memory storage: traces are lost on restart, which is enough for sampling and
debugging):

```yaml
provisionDataStore: {cassandra: false}
allInOne:
  enabled: true
storage:
  type: memory
agent: {enabled: false}
collector: {enabled: false}
query: {enabled: false}
```

```bash
helm upgrade --install jaeger jaegertracing/jaeger -n monitoring -f jaeger-values.yaml
```

For persistent traces, use the Badger storage with a PVC, or OpenSearch.

### 6.5 Logs: Loki and the Collector DaemonSet

`loki-values.yaml` (single binary, filesystem storage):

```yaml
deploymentMode: SingleBinary
loki:
  auth_enabled: false
  commonConfig: {replication_factor: 1}
  storage: {type: filesystem}
  schemaConfig:
    configs:
      - from: "2026-01-01"
        store: tsdb
        object_store: filesystem
        schema: v13
        index: {prefix: index_, period: 24h}
  limits_config:
    retention_period: 720h     # 30 days (see §10)
  compactor:
    retention_enabled: true
    delete_request_store: filesystem
singleBinary:
  replicas: 1
  persistence: {size: 10Gi}
read: {replicas: 0}
write: {replicas: 0}
backend: {replicas: 0}
chunksCache: {enabled: false}
resultsCache: {enabled: false}
```

```bash
helm upgrade --install loki grafana/loki -n monitoring -f loki-values.yaml
```

Query example in Grafana (Explore → Loki): `{k8s_namespace_name="notturni"} | json | level="ERROR"`.

### 6.6 Resource estimate (single node)

| Component | Request CPU / memory | Disk |
| --- | --- | --- |
| Prometheus (30 days) | 200m / 512Mi | 20Gi |
| Alertmanager | 10m / 32Mi | — |
| Grafana | 50m / 128Mi | 1Gi |
| Collector (per node) | 50m / 128Mi | — |
| Jaeger (memory) | 50m / 256Mi | — |
| Loki | 100m / 256Mi | 10Gi |

These figures are estimates, not measurements.

## 7. Prometheus alert rules

File: `monitoring/prometheus/notturni-alerts.yaml`. The thresholds follow the defaults of the Zabbix macros.

| Alert | Expression (short) | For | Severity |
| --- | --- | --- | --- |
| `NotturniApiMetricsAbsent` | `absent(noct_build_info)` | 5m | critical |
| `NotturniComponentDown` | `noct_component_up == 0` | 3m | critical |
| `NotturniWorkerStalled` | last worker tick > 60 s | 2m | critical |
| `NotturniHighErrorRate` | 5xx ratio > 5% (with > 0.1 req/s) | 10m | warning |
| `NotturniHighLatencyP95` | p95 > 1 s | 10m | warning |
| `NotturniDbPoolSaturated` | used / max > 90% | 5m | warning |
| `NotturniOutboxBacklog` | pending > 500 | 10m | warning |
| `NotturniOutboxStale` | oldest age > 300 s | 5m | warning |
| `NotturniDeadLetters` | DLQ > 0 | 15m | warning |
| `NotturniJobsDead` | `dead` jobs in 15 min | — | warning |
| `NotturniOutboxRelayFailures` | relay failures in 15 min | — | warning |
| `NotturniMonitorAuthFailures` | failed monitor calls > 0.1/s | 10m | warning |

The rules use no `job` label, so they work with the Collector, a direct scrape or the PodMonitor. Check and test
them after every change:

```bash
promtool check rules monitoring/prometheus/notturni-alerts.yaml
promtool test rules monitoring/prometheus/notturni-alerts.test.yaml
```

## 8. Grafana

| Step | Podman profile | kube-prometheus-stack |
| --- | --- | --- |
| Prometheus datasource | provisioned, uid `noct-prometheus` | built in, uid `prometheus` |
| Dashboard | provisioned from `observability/grafana/dashboards/` | ConfigMap with the `grafana_dashboard` label (below) |
| Jaeger, Loki datasources | add them in `observability/grafana/provisioning/datasources/` | `additionalDataSources` ([§6.1](#61-prometheus-alertmanager-and-grafana-kube-prometheus-stack)) |

The dashboard refers to the datasource uid `noct-prometheus`. On kube-prometheus-stack, change the uid when you
create the ConfigMap:

```bash
sed 's/noct-prometheus/prometheus/g' observability/grafana/dashboards/notturni.json > /tmp/notturni.json
kubectl -n monitoring create configmap notturni-dashboard --from-file=notturni.json=/tmp/notturni.json
kubectl -n monitoring label configmap notturni-dashboard grafana_dashboard=1
```

Dashboard panels: request rate, p95 latency, 5xx, DB pool, outbox and DLQ backlog, component up. Useful additions:
a `noct_worker_jobs_total` panel by `job` and `result`, and a Loki logs panel filtered on the `notturni`
namespace.

## 9. Zabbix

The templates poll the HTTP endpoints directly (HTTP agent items), so no Zabbix agent is needed on the Notturni
hosts. Item, macro and trigger details: [MONITORING.md §11](MONITORING.md#11-zabbix).

### 9.1 Zabbix server on Podman

Zabbix 7.0 LTS with PostgreSQL (status: ✗ not verified as a whole; standard upstream images).

```yaml
# compose.zabbix.yaml: podman compose -f compose.zabbix.yaml up -d
services:
  zabbix-db:
    image: docker.io/library/postgres:16-alpine
    environment:
      POSTGRES_USER: zabbix
      POSTGRES_PASSWORD: ${NOCT_ZABBIX_DB_PASSWORD:?set NOCT_ZABBIX_DB_PASSWORD}
      POSTGRES_DB: zabbix
    volumes: [zabbix-db:/var/lib/postgresql/data]
  zabbix-server:
    image: docker.io/zabbix/zabbix-server-pgsql:alpine-7.0-latest
    environment:
      DB_SERVER_HOST: zabbix-db
      POSTGRES_USER: zabbix
      POSTGRES_PASSWORD: ${NOCT_ZABBIX_DB_PASSWORD}
      POSTGRES_DB: zabbix
    ports: ["10051:10051"]          # only for active proxies (see §9.3)
    depends_on: [zabbix-db]
  zabbix-web:
    image: docker.io/zabbix/zabbix-web-nginx-pgsql:alpine-7.0-latest
    environment:
      ZBX_SERVER_HOST: zabbix-server
      DB_SERVER_HOST: zabbix-db
      POSTGRES_USER: zabbix
      POSTGRES_PASSWORD: ${NOCT_ZABBIX_DB_PASSWORD}
      POSTGRES_DB: zabbix
      PHP_TZ: Europe/Rome
    ports: ["127.0.0.1:8080:8080"]
    depends_on: [zabbix-server]
volumes:
  zabbix-db: {}
```

First login: `Admin` / `zabbix`. Change the password at once.

### 9.2 Templates and hosts

1. Data collection → Templates → Import: `monitoring/zabbix/template_notturni.yaml` and, in platform mode,
   `template_notturni_worker.yaml`.
2. Data collection → Hosts → Create host `notturni-api`: no interface, template "Notturni by HTTP".
3. Macros on the host:

| Macro | Value |
| --- | --- |
| `{$NOTT.URL}` | public URL (`https://notturni.example.com`) or in-cluster URL through a proxy (`http://notturni-backend.notturni.svc:8000`) |
| `{$NOTT.TOKEN}` | the monitoring token, type **Secret text** |
| `{$NOTT.*}` thresholds | defaults are fine to start |

4. Platform: host `notturni-worker`, template "Notturni Worker by HTTP", `{$NOTT.WORKER.URL}` = worker listener
   address, same token.
5. Alerts → Actions → Trigger actions: send High and above to the on-call media (email, Matrix, ntfy, ...).

The same steps can be automated with the Zabbix API (`configuration.import`, `host.create`).

### 9.3 Zabbix proxy in the cluster (recommended on K3s)

A Zabbix server outside the cluster cannot reach the backend Service, and `/api/v1/monitor` is closed at the ingress
by default. Do not open it. Run an **active** Zabbix proxy in the `notturni` namespace instead: it polls the internal
Services and opens only an outbound connection to the server on port 10051.

```yaml
# Status: ✗ not verified on a cluster
apiVersion: apps/v1
kind: Deployment
metadata:
  name: zabbix-proxy
  namespace: notturni
spec:
  replicas: 1
  selector: {matchLabels: {app: zabbix-proxy}}
  template:
    metadata: {labels: {app: zabbix-proxy}}
    spec:
      containers:
        - name: proxy
          image: docker.io/zabbix/zabbix-proxy-sqlite3:alpine-7.0-latest
          env:
            - {name: ZBX_PROXYMODE, value: "0"}          # active
            - {name: ZBX_HOSTNAME, value: notturni-k3s}  # same name as the proxy in the Zabbix UI
            - {name: ZBX_SERVER_HOST, value: zabbix.example.com}
            - {name: ZBX_TLSCONNECT, value: psk}
            - {name: ZBX_TLSPSKIDENTITY, value: notturni-k3s}
            - {name: ZBX_TLSPSKFILE, value: /var/lib/zabbix/enc/proxy.psk}
          volumeMounts:
            - {name: psk, mountPath: /var/lib/zabbix/enc, readOnly: true}
          resources:
            requests: {cpu: 20m, memory: 64Mi}
            limits: {memory: 256Mi}
      volumes:
        - name: psk
          secret: {secretName: zabbix-proxy-psk}   # key proxy.psk: openssl rand -hex 32
---
# The chart has no Service for the worker listener: add one for the worker template (platform)
apiVersion: v1
kind: Service
metadata:
  name: notturni-worker-metrics
  namespace: notturni
spec:
  selector:
    app.kubernetes.io/instance: notturni
    app.kubernetes.io/component: worker
  ports:
    - {name: metrics, port: 9464, targetPort: 9464}
```

In the Zabbix UI: Administration → Proxies → Create proxy `notturni-k3s`, active, with the same PSK. Then set
**Monitored by proxy** on the two hosts and use the internal URLs:

| Host | Macro | Value |
| --- | --- | --- |
| `notturni-api` | `{$NOTT.URL}` | `http://notturni-backend.notturni.svc:8000` |
| `notturni-worker` | `{$NOTT.WORKER.URL}` | `http://notturni-worker-metrics.notturni.svc:9464` |

Check the selector labels of the worker Service with `kubectl -n notturni get pod --show-labels`: they depend on the
release name. With `networkPolicy.enabled`, allow the proxy pod to reach ports 8000 and 9464.

### 9.4 Zabbix and Prometheus together

Use one tool per alert to avoid duplicate pages. A good split: Zabbix handles availability and the on-call
(status, components, worker health), and Prometheus with Grafana handles capacity and trends (latency, pool, backlog).
Disable the overlapping triggers or rules on one side.

## 10. Security, GDPR and NIS2

| Topic | Rule |
| --- | --- |
| Token | Only in Secrets (`monitoring.tokenFrom`, Zabbix secret macro, Collector environment). Rotate it: update the Secret, restart backend and worker, update the scrapers. |
| Exposure | Keep `/api/v1/monitor` closed at the ingress. Use in-cluster scrapers or a Zabbix proxy. If you must open it: `monitoring.publicPath: true` with `allowedCIDRs`, plus `NOCT_MONITORING_ALLOWED_CIDRS`. |
| Worker listener | Never published (no Ingress, no host port). |
| UIs | Grafana, Prometheus, Alertmanager, Jaeger and Zabbix behind authentication and TLS; in compose they bind to `127.0.0.1`. |
| Personal data | Metrics carry none. **Logs** carry IP addresses and **traces** can carry route parameters: apply retention (30 days suggested, see [MONITORING.md §13](MONITORING.md#13-logs-personal-data-and-nis2)) and list them in the processing register. |
| Hosting | Keep the monitoring data in the EU, on your own infrastructure. Do not use SaaS backends without a DPA. |
| NIS2 | Alerts on availability and on `NotturniMonitorAuthFailures` support detection and incident handling. Keep the alert routing in the incident runbook. |

## 11. Verification checklist

| # | Check | Expected |
| --- | --- | --- |
| 1 | `curl` the status with the token ([§4.4](#44-check-from-the-platform-side)) | `"status":"ok"` |
| 2 | Same call without the token | 401 |
| 3 | Prometheus → Status → Targets | `noct-api` (and `noct-worker` in platform) UP |
| 4 | Query `noct_build_info` | one series per API replica, with `version` |
| 5 | Prometheus → Alerts | 12 Notturni rules loaded, inactive |
| 6 | Stop the worker (platform) for 3 minutes | `NotturniWorkerStalled` fires, mail arrives |
| 7 | Jaeger UI → service `noct-api` | traces appear (sampling 10%: make some requests) |
| 8 | Grafana → Explore → Loki `{k8s_namespace_name="notturni"}` | JSON log lines |
| 9 | Zabbix → Latest data on `notturni-api` | values every 30 s, no "unreachable" trigger |
| 10 | Public URL `https://<host>/api/v1/monitor/status` | 404 (closed at the ingress) |

Record the results in [MONITORING.md §14](MONITORING.md#14-verification-status) when you verify a part on a real
installation.
