# 12. Monitoraggio

Questo capitolo spiega come verificare che un'istanza Notturni funzioni correttamente. Tratta gli endpoint di salute,
gli endpoint di monitoraggio protetti da token, le metriche Prometheus, il listener del worker, lo stack di osservabilità
facoltativo (OpenTelemetry Collector, Prometheus e Grafana), i template Zabbix, i log e gli avvisi da impostare.

I nomi completi delle metriche, i campi JSON e le regole di esposizione sono in [docs/MONITORING.md](../../../MONITORING.md).
Le variabili d'ambiente sono in [docs/CONFIGURATION.md](../../../CONFIGURATION.md#monitoring-and-telemetry). Questo
capitolo mostra come usarle. L'installazione degli strumenti esterni (Prometheus, Alertmanager, Grafana, Jaeger, Loki,
Zabbix) e le regole di allarme pronte sono in [docs/MONITORING_STACK.md](../../../MONITORING_STACK.md) (in inglese).

## Indice

- [12.1 Superfici di monitoraggio](#121-superfici-di-monitoraggio)
- [12.2 Endpoint di salute](#122-endpoint-di-salute)
- [12.3 Abilitare gli endpoint di monitoraggio](#123-abilitare-gli-endpoint-di-monitoraggio)
- [12.4 Leggere il report di stato](#124-leggere-il-report-di-stato)
- [12.5 Metriche](#125-metriche)
- [12.6 Listener del worker](#126-listener-del-worker)
- [12.7 Pannello di monitoraggio della dashboard di amministrazione](#127-pannello-di-monitoraggio-della-dashboard-di-amministrazione)
- [12.8 Stack di osservabilità](#128-stack-di-osservabilità)
- [12.9 Zabbix](#129-zabbix)
- [12.10 Trace](#1210-trace)
- [12.11 Log](#1211-log)
- [12.12 Dead letter e job falliti](#1212-dead-letter-e-job-falliti)
- [12.13 Avvisi](#1213-avvisi)
- [12.14 Proteggere gli endpoint di monitoraggio](#1214-proteggere-gli-endpoint-di-monitoraggio)
- [12.15 Segnali di capacità](#1215-segnali-di-capacità)

## 12.1 Superfici di monitoraggio

| Superficie | Chi la usa | Autenticazione | Dove gira |
| --- | --- | --- | --- |
| `GET /api/v1/health` | Probe e load balancer | Nessuna | API, porta 8000 |
| `GET /api/v1/health/ready` | Probe di readiness | Nessuna | API |
| `GET /api/v1/monitor/status` | Zabbix, script | Bearer token | API |
| `GET /api/v1/monitor/metrics` | Prometheus, il Collector | Bearer token | API |
| `GET /health` sul worker | Probe | Nessuna | Worker, porta 9464 (solo piattaforma) |
| `GET /metrics` sul worker | Prometheus | Bearer token | Worker, porta 9464 (solo piattaforma) |
| `GET /api/health` e `GET /api/health?deep=1` | Probe e diagnostica | Nessuna | Frontend, porta 3000 |
| Oggetto `monitoring` in `GET /api/v1/admin/overview` | Dashboard di amministrazione | Sessione di amministrazione | API |
| Trace OTLP | Un backend OTLP | Nessuna (a livello di rete) | API e worker, quando è impostato `NOCT_OTEL_ENDPOINT` |

## 12.2 Endpoint di salute

| Endpoint | Verifica | Uso |
| --- | --- | --- |
| `GET /api/v1/health` | Il processo è in esecuzione | Liveness |
| `GET /api/v1/health/ready` | Le dipendenze che l'API richiede | Readiness. Compose usa questo percorso per l'healthcheck del backend, quindi una dipendenza non disponibile rende il container non sano. |
| `GET /api/health` (frontend) | Il processo frontend risponde | Liveness. Non chiama mai il backend. |
| `GET /api/health?deep=1` (frontend) | Chiama anche `/api/v1/health` con un timeout di 2 secondi | Solo diagnostica. Risponde `503` con `{"status":"unavailable"}` quando il backend non risponde. |
| `GET /health` (worker) | Il battito del worker è avvenuto negli ultimi 30 secondi | Liveness del worker. Altrimenti risponde `503`. |

Per le probe di liveness usa il percorso superficiale del frontend, `/api/health`. Non puntare una probe frequente su
`/api/health?deep=1`, perché ogni chiamata raggiunge il backend.

Verifica la readiness di un'istanza in esecuzione:

```bash
curl -s http://localhost:8000/api/v1/health/ready
curl -s http://localhost:3000/api/health
```

Su Kubernetes i percorsi delle probe sono impostati nei manifest e nel chart Helm. Vedi
[docs/HELM.md](../../../HELM.md#probes).

## 12.3 Abilitare gli endpoint di monitoraggio

Gli endpoint `/api/v1/monitor/*` e l'endpoint `/metrics` del worker restano disattivati finché non imposti un token.
Senza il token rispondono `404`.

1. Genera un token di almeno 32 caratteri:

   ```bash
   openssl rand -hex 32
   ```

2. Inseriscilo in `.env` (Compose) oppure nel Secret Kubernetes `notturni-monitoring`, chiave `NOCT_MONITORING_TOKEN`
   (vedi [12.14](#1214-proteggere-gli-endpoint-di-monitoraggio)).
3. Riavvia l'API e il worker. Gli spazi iniziali e finali del token vengono rimossi. Il backend rifiuta un token più corto
   di 32 caratteri o il segnaposto di `.env.example`, e l'avvio fallisce.
4. Prova l'endpoint dall'host:

   ```bash
   curl -s -H "Authorization: Bearer $NOCT_MONITORING_TOKEN" http://127.0.0.1:8000/api/v1/monitor/status
   ```

Il token non viene mai scritto nel log, e l'API non lo restituisce mai a un browser. Per ruotare il token, cambia il valore
e riavvia l'API, il worker e ogni scraper o Collector che lo usa.

### 12.3.1 Risposte

| Codice | Significato |
| --- | --- |
| `200` | Il token è valido e l'indirizzo del client è ammesso. |
| `401` | Manca l'header `Authorization`, non è un Bearer token, oppure il token è errato. La risposta contiene `WWW-Authenticate: Bearer`. |
| `403` | Il token è valido, ma l'indirizzo del client non è in `NOCT_MONITORING_ALLOWED_CIDRS`. |
| `404` | `NOCT_MONITORING_TOKEN` non è impostato. |
| `429` | Il limite sugli errori è attivo. La risposta contiene `Retry-After`. Il limite si applica anche con il token corretto. |

Ogni risposta di monitoraggio contiene `Cache-Control: no-store`.

## 12.4 Leggere il report di stato

`GET /api/v1/monitor/status` esegue ogni probe a ogni chiamata, con un timeout di 2 secondi. Una probe in errore non
produce mai un `5xx`: il report viene restituito con `200`, e il componente in errore è segnato come `down`.

I campi:

| Campo | Significato |
| --- | --- |
| `status` | `down` quando `components.db` è `down`. `degraded` quando è `down` un altro componente. `ok` negli altri casi. |
| `version`, `mode` | La release, e `solo` o `platform`. |
| `uptime_seconds` | Secondi dall'avvio dell'API. |
| `checked_at` | Ora UTC del report. |
| `components.<name>.state` | `ok`, `down` o `disabled`. Un componente che la modalità non usa è `disabled`, per esempio Redis in modalità `solo`. `disabled` non viene mai conteggiato come `down`. |
| `components.<name>.latency_ms` | Durata della probe. |
| `components.<name>.detail` | Presente solo quando lo stato è `down`: `check failed` o `timeout`. Non contiene nomi host né indirizzi. |
| `backlog.outbox_pending`, `backlog.outbox_oldest_age_seconds` | Righe non pubblicate nell'outbox, e l'età della più vecchia. `null` quando l'outbox non è disponibile. |
| `backlog.dlq_messages` | Messaggi nel flusso dead-letter. |
| `backlog.jobs_pending` | Messaggi in attesa nel flusso dei job. `null` sul bus in memoria. |
| `backlog.scheduler_last_run_age_seconds` | Età dell'ultima esecuzione dello scheduler. |
| `http.requests_total`, `http.error_5xx_total` | Contatori dall'avvio dell'API. |
| `http.p50_ms`, `http.p95_ms` | Il limite superiore del bucket dell'istogramma che contiene il quantile. Non viene interpolato. `null` quando non ci sono state richieste. |
| `http.avg_ms` | Somma divisa per il numero di durate delle richieste, dall'avvio dell'API. |

I nomi dei campi sono il contratto dei template Zabbix. Non fare affidamento su un campo che non compare in questa tabella.

Componenti: `db`, `redis`, `nats`, `storage`, `moderation` e `smtp`. Per la probe di ciascuno, vedi `docs/MONITORING.md`.

## 12.5 Metriche

`GET /api/v1/monitor/metrics` restituisce il formato testuale di Prometheus. Le serie principali sono:

| Gruppo | Metriche |
| --- | --- |
| HTTP (API) | `noct_http_requests_total` (etichette `method`, `route`, `status_class`), `noct_http_request_duration_seconds`, `noct_http_in_flight` |
| Database (API) | `noct_db_pool_connections` (`state` = `idle`, `used`, `max`), `noct_db_query_probe_seconds` |
| Componenti | `noct_component_up`, `noct_component_latency_seconds` (etichetta `component`) |
| Backlog | `noct_outbox_pending`, `noct_outbox_oldest_age_seconds`, `noct_dlq_messages`, `noct_jobs_pending` |
| Autenticazione | `noct_monitor_auth_failures_total` (etichetta `reason`: `missing`, `wrong`, `forbidden_ip`, `throttled`) |
| Worker | `noct_worker_jobs_total` (etichette `job`, `result`), `noct_worker_job_duration_seconds`, `noct_worker_last_tick_timestamp_seconds`, `noct_outbox_relay_published_total`, `noct_outbox_relay_failed_total` |
| Build | `noct_build_info` (etichette `version`, `mode`) |

L'etichetta `route` è il template della rotta, non l'URL reale. Un contatore senza eventi può non comparire nell'output
fino al primo evento.

L'etichetta `result` di `noct_worker_jobs_total` ha questo significato:

| `result` | Significato |
| --- | --- |
| `ok` | Il gestore è riuscito. |
| `retry` | Il gestore è fallito. Il messaggio viene ritentato. |
| `error` | Errore permanente. Il messaggio va subito nel flusso dead-letter. |
| `dead` | I tentativi sono esauriti. Il messaggio va nel flusso dead-letter. |

Un messaggio che non può essere letto va nel flusso dead-letter prima che venga eseguito un gestore, quindi non compare in
questo contatore.

Il catalogo completo è in [docs/MONITORING.md](../../../MONITORING.md#4-metric-catalogue).

## 12.6 Listener del worker

Il worker non ha un listener HTTP, a meno che non sia impostato `NOCT_WORKER_METRICS_ADDR`, per esempio `0.0.0.0:9464`.
Compose, Kubernetes e Helm lo impostano solo nel profilo di piattaforma. In modalità `solo` il worker gira dentro l'API,
quindi le metriche dei job compaiono nell'endpoint `/api/v1/monitor/metrics` dell'API.

| Rotta | Autenticazione | Risposta |
| --- | --- | --- |
| `GET /health` | Nessuna | `200` mentre il battito è avvenuto negli ultimi 30 secondi. `503` altrimenti. Nessun dettaglio nel corpo. |
| `GET /metrics` | Bearer `NOCT_MONITORING_TOKEN` | Testo Prometheus. `401` per un token mancante o errato. `404` quando il token non è impostato. |

Il battito è un task separato che scatta ogni 5 secondi. Dimostra che il runtime del worker è in esecuzione. Non dimostra
che ogni consumer avanzi. Per vedere i consumer, usa il contatore `noct_worker_jobs_total` e il backlog.

> **Attenzione:** Non pubblicare mai il listener del worker tramite un ingress. Il file Compose non pubblica una porta
> dell'host per questo listener.

## 12.7 Pannello di monitoraggio della dashboard di amministrazione

<!-- SCREENSHOT: Pannello di monitoraggio della dashboard di amministrazione con i contatori del worker e dei dead letter -->
<!-- ![Pannello di monitoraggio della dashboard di amministrazione con i contatori del worker e dei dead letter](../../images/it/12-monitoring-1.png) -->

La panoramica di amministrazione in `/admin` mostra la sezione **Monitoraggio**. Legge `GET /api/v1/admin/overview`, che è
disponibile per Super Admin, Amministratore e Moderatore. L'oggetto `monitoring` di questa risposta contiene:

- `enabled`: `true` quando `NOCT_MONITORING_TOKEN` è impostato.
- `outbox_pending`, `outbox_oldest_age_seconds`, `dlq_messages`: i numeri del backlog. Ciascuno è `null` quando il database
  o NATS non risponde.

Il token e i CIDR ammessi non vengono mai restituiti al browser. Vedi [6.1](06-admin-dashboard.md#61-panoramica-admin).

## 12.8 Stack di osservabilità

Il profilo Compose `observability` aggiunge tre servizi: OpenTelemetry Collector, Prometheus e Grafana. Il profilo è
disattivato per default.

```bash
# Solo
podman compose --profile observability up -d

# Platform (aggiunge il listener del worker e il target di scraping del worker)
podman compose -f compose.yaml -f compose.platform.yaml --profile platform --profile observability up -d
```

Prima di avviare lo stack, imposta queste variabili in `.env`:

- `NOCT_MONITORING_TOKEN`: almeno 32 caratteri. Il Collector lo invia come Bearer token.
- `NOCT_GRAFANA_ADMIN_PASSWORD`: la password dell'utente `admin` di Grafana. **Obbligatoria:** senza la variabile, o con
  il valore `admin`, il container di Grafana termina all'avvio.

| Servizio | Immagine | Binding sull'host | Ruolo |
| --- | --- | --- | --- |
| `otel-collector` | `otel/opentelemetry-collector-contrib:0.116.1` | `127.0.0.1:4317` (OTLP gRPC) e `127.0.0.1:4318` (OTLP HTTP) | Esegue lo scraping di API e worker ogni 15 secondi. Riespone le metriche sulla porta 8889 dentro la rete compose. Riceve i trace. |
| `prometheus` | `prom/prometheus:v3.1.0` | `127.0.0.1:9090` | Esegue lo scraping del Collector. |
| `grafana` | `grafana/grafana:11.4.0` | `127.0.0.1:3001` | Data source Prometheus già configurato e una dashboard di partenza. |

Tutte e tre le porte sono legate all'indirizzo di loopback. Raggiungile tramite un tunnel SSH o un reverse proxy con
autenticazione. Non pubblicarle su un indirizzo pubblico.

I file di configurazione si trovano in `observability/`: `otel-collector.yaml`, `prometheus.yml` e `grafana/`.

Per rimuovere Grafana, elimina il suo servizio e la directory `observability/grafana/`. Nient'altro dipende da essa.

> **Nota:** L'immagine di Grafana è distribuita con licenza AGPL-3.0. Verifica gli obblighi dell'AGPL prima di un deployment
> di produzione che offre Grafana agli utenti o la modifica.

Per usare un tuo Prometheus, esegui lo scraping del Collector sulla porta 8889 dentro la rete compose, oppure esegui lo
scraping diretto dell'API su `/api/v1/monitor/metrics` con un Bearer token. Il worker serve `/metrics` sulla porta 9464
con lo stesso token.

## 12.9 Zabbix

Due template Zabbix per Zabbix 7.0 LTS si trovano in `monitoring/zabbix/`:

| File | Nome in Zabbix | Uso |
| --- | --- | --- |
| `template_notturni.yaml` | Notturni by HTTP | Solo e platform. Interroga `/api/v1/monitor/status` e `/api/v1/monitor/metrics`. |
| `template_notturni_worker.yaml` | Notturni Worker by HTTP | Solo piattaforma. Interroga `/health` e `/metrics` del worker. |

Procedura per il template dell'API:

1. Imposta `NOCT_MONITORING_TOKEN` sull'API, e riavvia l'API.
2. In Zabbix, importa `template_notturni.yaml`.
3. Crea un host (non serve un'interfaccia) e collegagli il template.
4. Imposta le macro `{$NOTT.URL}`, per esempio `https://notturni.example.com`, e `{$NOTT.TOKEN}`. Salva `{$NOTT.TOKEN}`
   come macro segreta.

Procedura per il template del worker (solo piattaforma): importa `template_notturni_worker.yaml`, collegalo a un host o a
un'interfaccia che raggiunge il listener del worker, e imposta `{$NOTT.WORKER.URL}` (default `http://worker:9464`) e
`{$NOTT.TOKEN}`.

Modalità `solo`: collega solo **Notturni by HTTP**. I componenti `disabled` vengono scoperti come assenti dalla low-level
discovery, quindi non generano allarmi.

Il template dell'API ha queste soglie:

| Macro | Default | Significato |
| --- | --- | --- |
| `{$NOTT.POLL}` | `30s` | Intervallo di polling. |
| `{$NOTT.NODATA}` | `5m` | Tempo senza dati prima che scatti il trigger di assenza di dati. |
| `{$NOTT.OUTBOX.MAX}` | `500` | Soglia degli elementi in attesa nell'outbox. |
| `{$NOTT.OUTBOX.AGE.MAX}` | `300` secondi | Soglia dell'età dell'elemento più vecchio nell'outbox. |
| `{$NOTT.SCHED.MAX}` | `900` secondi | Soglia di obsolescenza dello scheduler. |

## 12.10 Trace

I trace vengono inviati quando è impostato `NOCT_OTEL_ENDPOINT`, per esempio `http://otel-collector:4317`. API e worker
li esportano entrambi.

| Variabile | Default | Effetto |
| --- | --- | --- |
| `NOCT_OTEL_ENDPOINT` | non impostato | Endpoint OTLP gRPC. `https://` usa i certificati radice di sistema. Un valore non valido viene scritto nel log, e il processo parte senza trace. |
| `NOCT_OTEL_SERVICE_NAME` | `noct-api` o `noct-worker` | Il `service.name` di ogni trace. |
| `NOCT_OTEL_SAMPLE_RATIO` | `0.1` | La frazione dei trace radice campionati, da `0.0` a `1.0`. Un valore non valido interrompe l'avvio. |

Con il valore `0.1` si campiona circa uno su dieci dei trace radice. Aumenta il valore solo per una breve sessione di debug.

## 12.11 Log

| Variabile | Default | Effetto |
| --- | --- | --- |
| `NOCT_LOG_FORMAT` | `text` | `text` per le persone, `json` per gli strumenti di raccolta dei log. Un valore non valido interrompe l'avvio. |

Leggi i log:

```bash
podman compose logs -f backend
podman compose logs -f worker          # solo piattaforma
kubectl -n notturni logs deploy/backend
kubectl -n notturni logs deploy/worker
```

Le righe di log più importanti per questo manuale:

| Testo nel log | Significato |
| --- | --- |
| `Super Admin creato da NOCT_SUPER_ADMIN_*` | È stato creato il primo Super Admin ([5.2](05-first-start.md#52-creare-il-primo-super-admin)). |
| `creazione del Super Admin non riuscita` | Il bootstrap è fallito. L'API è partita senza l'account. |
| `rate limit non verificabile, richiesta ammessa` | La cache non ha risposto, e la richiesta è passata (fail open). |
| `rate limit non verificabile, richiesta rifiutata` | La cache non ha risposto, e la richiesta è stata rifiutata (fail closed). |
| `backup completato` | Un'esecuzione del backup è terminata ([11.3](11-backup-and-restore.md#113-cosa-scrive-unesecuzione-del-backup)). |
| `segreto TOTP illeggibile` | Un segreto TOTP non può essere decifrato. Controlla `NOCT_SECRETS_KEY` e `NOCT_SECRETS_SALT`. |

Le righe di log sono riportate come le scrive il codice, in italiano. Cercale così come appaiono.

I fallimenti di autenticazione del monitoraggio vengono scritti al livello `warning`. L'indirizzo IP del client viene scritto
solo al primo fallimento di una finestra per quel client.

La conservazione dei log e i dati personali sono trattati nella [sezione 12.13](#1213-avvisi) e nel capitolo
[14. GDPR e conformità](14-gdpr-and-compliance.md).

## 12.12 Dead letter e job falliti

Un job in background che fallisce viene ritentato. Quando i tentativi finiscono, o quando il fallimento è permanente, il
messaggio va nel flusso dead-letter. Il flusso conserva i messaggi per 30 giorni.

Controlla i dead letter:

```bash
podman compose exec backend noct-ctl dead-letters
```

Per ogni dead letter, il comando stampa il tipo, il soggetto, l'ID, il consumer, il numero di consegne, il motivo e il
payload. Il comando si limita a leggere: in questa release non esiste un comando che ripubblichi un dead letter. Risolvi
la causa, poi decidi con il responsabile del servizio se l'azione va ripetuta a mano.

Controlla l'outbox:

```bash
podman compose exec backend noct-ctl outbox
```

Il comando stampa, per ogni tipo e soggetto, il numero di messaggi in attesa e quello dei messaggi pubblicati. Se un evento
è bloccato, stampa il soggetto e l'ultimo errore.

I tentativi e i limiti di consegna dei job pianificati sono elencati nei manifest dei moduli (`modules/*/module.toml`). Il
job di backup, per esempio, ha due consegne e un'attesa di 30 minuti ([11.1.1](11-backup-and-restore.md#1111-ritentativi-del-job)).

Conservazione dei flussi:

| Flusso | Conservazione |
| --- | --- |
| Eventi | 7 giorni |
| Job | 14 giorni |
| Dead letter | 30 giorni |

## 12.13 Avvisi

Imposta questi avvisi sulla piattaforma. Le soglie sono esempi. Impostale in base al tuo carico.

| Avviso | Fonte | Motivo |
| --- | --- | --- |
| `status` diverso da `ok` per più di qualche minuto | `GET /api/v1/monitor/status` | Una dipendenza è in errore, oppure il database è in errore. |
| Frequenza di `noct_monitor_auth_failures_total` sopra una soglia | Metriche | Tentativi di indovinare il token, oppure uno scraper configurato male. |
| Numero di dead letter maggiore di zero | `backlog.dlq_messages` o `noct_dlq_messages` | Un job è fallito in modo definitivo. |
| Età dell'elemento più vecchio nell'outbox sopra 5 minuti | `noct_outbox_oldest_age_seconds` | Il relay è bloccato. |
| `/health` del worker restituisce `503` | Listener del worker | Il battito del worker si è fermato. |
| Rapporto di 5xx sopra una soglia | `noct_http_requests_total` con `status_class="5xx"` | Errori dell'applicazione. |
| Job di backup fallito | `noct_worker_jobs_total{job="backup.run",result="dead"}` | Il backup non è stato eseguito. Vedi [11.13](11-backup-and-restore.md#1113-errori-e-relative-cause). |

Le regole per i log e la conservazione sono una raccomandazione tecnica, non una norma di legge. Confermale con il tuo DPO.

- Gli indirizzi IP dei client nei log sono dati personali ai sensi del GDPR (Regolamento (UE) 2016/679). Conserva i log che
  contengono indirizzi IP per un periodo limitato. Un periodo di 30 giorni è una scelta comune. Registra il periodo nel
  registro dei trattamenti.
- Applica la stessa regola ai log di accesso del reverse proxy.
- Le metriche non contengono dati personali. Le loro etichette sono template di rotte, nomi di job e codici di motivo.
- Per la direttiva NIS2 (Direttiva (UE) 2022/2555), il monitoraggio e i log supportano il rilevamento e la gestione degli
  incidenti. Inserisci l'avviso sui fallimenti di autenticazione nel tuo runbook degli incidenti.

## 12.14 Proteggere gli endpoint di monitoraggio

Gli endpoint di monitoraggio hanno tre livelli di protezione. In produzione usali tutti.

1. **Token.** `NOCT_MONITORING_TOKEN`, di almeno 32 caratteri. Conservalo in un secret store, e non inserirlo mai in
   chiaro in un manifest o in un file di valori. Su Kubernetes, il valore Helm `monitoring.tokenFrom.name` e
   `monitoring.tokenFrom.key` fanno riferimento a un Secret esistente. I manifest Kubernetes leggono il Secret facoltativo
   `notturni-monitoring`.
2. **Indirizzo del client.** `NOCT_MONITORING_ALLOWED_CIDRS`, per esempio `192.168.0.0/16,10.0.0.0/8`. Un client fuori
   dall'elenco riceve `403`, anche con il token corretto. Una richiesta senza un indirizzo noto non corrisponde mai a un
   elenco non vuoto.
3. **Limite sugli errori.** L'API conta le richieste fallite (`401` e `403`) e rifiuta un client dopo 10 errori in 60
   secondi. Rifiuta ogni client dopo 300 errori in 60 secondi (limite globale). Il limite IPv6 usa il prefisso /64. I
   contatori sono condivisi tramite Redis quando è impostato.

Il limite sugli errori ha un costo. Mentre il limite globale è raggiunto, anche gli scraper legittimi vengono rifiutati con
`429`. Configura un avviso su `noct_monitor_auth_failures_total`, così un operatore vede l'evento.

**Proxy attendibili.** `NOCT_TRUSTED_PROXIES` cambia il modo in cui viene letto l'indirizzo del client. Senza di esso,
l'indirizzo è quello del peer TCP. Con esso, l'indirizzo viene letto dall'header `X-Forwarded-For`. Impostalo solo quando
un reverse proxy si trova davvero davanti all'API. Il codice considera attendibile l'header non appena la variabile è
impostata, senza verificare il peer. Un client che può raggiungere direttamente la porta dell'API può inviare un indirizzo
falso e superare la lista di ammessi. Tieni privata la porta dell'API.

**Ingress.** Il chart Helm instrada `/api/v1/monitor` verso il frontend, che risponde `404`, quindi gli endpoint di
monitoraggio non sono esposti per default. Impostando `monitoring.publicPath: true` si aggiunge una rotta con un
`ipAllowList` di Traefik costruito da `monitoring.allowedCIDRS`. La rotta è generata solo da `templates/ingress.yaml` nel
chart. Vedi [docs/HELM.md](../../../HELM.md) e [docs/MONITORING.md](../../../MONITORING.md#10-exposure-model).

## 12.15 Segnali di capacità

Usa queste metriche per decidere quando scalare. Scalare non risolve ogni segnale.

| Segnale | Metrica | Azione |
| --- | --- | --- |
| Richieste in corso per pod API | `noct_http_in_flight` | Aggiungi repliche dell'API. È il segnale principale. |
| Frequenza delle richieste | `rate(noct_http_requests_total[5m])` | Aggiungi repliche dell'API. |
| Latenza p95 | `histogram_quantile(0.95, rate(noct_http_request_duration_seconds_bucket[5m]))` | Aggiungi repliche dell'API, oppure controlla il pool del database. |
| Pool del database in uso | `noct_db_pool_connections` con `state="used"` | Controlla il limite di connessioni del database prima di aggiungere repliche. |
| Backlog dell'outbox | `noct_outbox_pending`, `noct_outbox_oldest_age_seconds` | Aggiungi capacità al worker, oppure controlla un relay bloccato. Non è un segnale dell'API. |
| Dead letter | `noct_dlq_messages` | Analizza i fallimenti. Scalare non li risolve. |

Repliche dell'API superiori a una richiedono storage a oggetti S3 e NATS. Il chart Helm lo impone. Redis condivide i limiti
di frequenza tra le repliche. I manifest inclusi di PostgreSQL, NATS, Garage e Redis avviano una replica ciascuno. Il chart
non crea un HorizontalPodAutoscaler.

---

Precedente: [11. Backup e ripristino](11-backup-and-restore.md) · [Indice](../README.md) · [Successivo: 13. Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md)
