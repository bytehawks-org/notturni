# Zabbix template for Notturni

Full guide (endpoints, access model, triggers, validation): [docs/MONITORING.md](../../docs/MONITORING.md#11-zabbix).
Zabbix server installation and an in-cluster proxy for K3s: [docs/MONITORING_STACK.md](../../docs/MONITORING_STACK.md#9-zabbix).

`template_notturni.yaml` is a Zabbix 7.0 LTS template ("Notturni by HTTP"). It works for solo and platform installations.
Components that are `disabled` (for example Redis in solo mode) are not discovered, so they raise no alarm.

## Setup

1. Set `NOCT_MONITORING_TOKEN` on the API (and optionally the CIDR allowlist) and restart it.
2. In Zabbix: Data collection > Templates > Import `template_notturni.yaml`.
3. Create a host (no interface needed) and link the template.
4. On the host set the macros `{$NOTT.URL}` (for example `https://notturni.example.com`) and `{$NOTT.TOKEN}` (secret).
5. Optional: tune the threshold macros `{$NOTT.*}`.

## Triggers

| Trigger | Severity |
| --- | --- |
| Endpoint unreachable or token rejected (HTTP code not 200) | High |
| No data for `{$NOTT.NODATA}` | High |
| Status not ok for 3 checks | High |
| Component down (per component) | High |
| Component probe slow (per component) | Warning |
| Outbox pending or oldest age above threshold | Average |
| Scheduler stale | Average |
| 5xx rate above threshold | Average |
| p95 / average latency above threshold, DB pool above `{$NOTT.DBPOOL.PCT.MAX}`%, DLQ not empty | Warning |
| Version changed | Info |

Component and data triggers depend on "endpoint unreachable". The p95 value is cumulative since process start.

## Worker template (platform)

`template_notturni_worker.yaml` ("Notturni Worker by HTTP") polls the worker listener (`/health` and `/metrics`, default port 9464).

- Solo: link only "Notturni by HTTP". There is no separate worker.
- Platform: link both templates. Link the worker template to a host (or interface) that reaches the worker listener, and set `{$NOTT.WORKER.URL}` (default `http://worker:9464`) and `{$NOTT.TOKEN}`.
- Job series appear only after the first job ran.

| Trigger | Severity |
| --- | --- |
| `/health` not 200 for 3 checks | High |
| Last tick older than 60 s | High |
| Jobs died (retries exhausted) in 15 min | Average |
| Permanent error rate above `{$NOTT.WORKER.ERR.MAX}` | Warning |
| Outbox relay failures increased in 15 min | Warning |

## Validation

- `python3 -I check_paths.py` checks every JSONPath against `sample_status.json` (synthetic response, same shape as the API).
- `sample_metrics.txt` is a synthetic Prometheus sample.
- `sample_worker_metrics.txt` is a synthetic sample of the worker listener `/metrics`.
