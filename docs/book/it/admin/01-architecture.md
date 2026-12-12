# 1. Architettura

Questo capitolo descrive le parti di un'istanza Notturni, come una richiesta e un job in background attraversano
queste parti, e dove si trovano ogni impostazione e ogni stato. Leggilo prima di installare o modificare
un'istanza. I capitoli successivi usano questi termini: [Modalità di deployment](02-deployment-modes.md),
[Installazione](03-installation.md) e [Configurazione](04-configuration.md).

Il capitolo descrive il codice così com'è nel repository (versione `0.3.27`). Dove una funzione è parziale o
sperimentale, il testo lo indica.

## Indice

- [1.1 Componenti](#11-componenti)
- [1.2 Binari](#12-binari)
- [1.3 Percorso di una richiesta](#13-percorso-di-una-richiesta)
- [1.4 Archivi dei dati](#14-archivi-dei-dati)
- [1.5 Messaggi, outbox e job](#15-messaggi-outbox-e-job)
- [1.6 Job in background](#16-job-in-background)
- [1.7 Moduli](#17-moduli)
- [1.8 Dove risiedono le impostazioni](#18-dove-risiedono-le-impostazioni)
- [1.9 Confini di sicurezza](#19-confini-di-sicurezza)
- [1.10 Stato di salute, log, metriche e tracce](#110-stato-di-salute-log-metriche-e-tracce)
- [1.11 Modalità di deployment in sintesi](#111-modalità-di-deployment-in-sintesi)
- [1.12 Limiti dell'architettura attuale](#112-limiti-dellarchitettura-attuale)

## 1.1 Componenti

Un'istanza Notturni è un insieme di processi e servizi esterni. La tabella elenca ogni parte, la sua funzione e
se un deployment la richiede.

| Componente | Funzione | Modalità platform | Modalità solo |
| --- | --- | --- | --- |
| **`noct-api`** (binario backend) | API HTTP sotto `/api/v1`. Gestisce autenticazione, autorizzazione, API di lettura pubblica, API della dashboard e API di amministrazione. Serve i file locali sotto `/storage` quando `NOCT_STORAGE_BACKEND=localstorage`. Indirizzo di ascolto predefinito `0.0.0.0:8000`. | Richiesto | Richiesto |
| **`noct-worker`** (binario backend) | Inoltra l'outbox al message bus, esegue i job periodici ed esegue i consumer di eventi (email, newsletter, backup, manutenzione e così via). Non ha una porta pubblica. Il listener delle metriche è spento, a meno che non sia impostato `NOCT_WORKER_METRICS_ADDR`. | Richiesto, come processo separato | Non necessario: l'API esegue il worker nello stesso processo (`NOCT_WORKER_INLINE`) |
| **`noct-ctl`** (binario backend) | Strumento a riga di comando per l'operatore: migrazioni, manifest dei moduli, impostazioni, utenti, token, manutenzione dell'audit, dead letter e bootstrap di Garage. Legge lo stesso ambiente dell'API. | Usato dall'operatore | Usato dall'operatore |
| **Frontend** (Next.js, App Router) | Sito pubblico, dashboard utente e dashboard di amministrazione. Renderizza le pagine sul server e nel browser. Porta predefinita `3000`. | Richiesto | Richiesto |
| **PostgreSQL** | Archivio dati principale. La CI esegue i test su PostgreSQL 16, 17 e 18. | Richiesto | Richiesto |
| **Redis** | Rate limit, cache e lock condivisi tra le repliche. Senza Redis, ogni processo mantiene il proprio stato in memoria. | Consigliato (Helm e compose lo abilitano) | Non usato (cache in memoria) |
| **NATS JetStream** | Message bus per eventi e job. Senza NATS, l'API usa un bus in memoria. | Richiesto per la consegna almeno una volta | Non usato (bus in memoria) |
| **Object storage** (compatibile S3: Garage, AWS S3, Cloudflare R2, altri) | Avatar, file multimediali e copie di backup in Markdown dei post. Selezionato con `NOCT_STORAGE_BACKEND=s3`. | Richiesto | Non usato |
| **Storage su filesystem locale** | Gli stessi oggetti, scritti in una directory e serviti da `noct-api`. Selezionato con `NOCT_STORAGE_BACKEND=localstorage` (predefinito). | Non consigliato con più repliche | Predefinito |
| **Garage** | Object store compatibile S3, usato nei profili di piattaforma di compose e Kubernetes. | Opzionale (incluso) | Non usato |
| **Proxy `s3-public`** | Proxy nginx in sola lettura che espone solo i prefissi pubblici degli oggetti di Garage. | Opzionale (incluso con Garage) | Non usato |
| **Servizio di moderazione delle immagini** (`moderation/`, Python) | Classifica ogni immagine caricata per nudità e contenuti sensibili. Viene eseguito all'interno della piattaforma e nessuna immagine lascia l'infrastruttura. Opera in modalità fail open: un errore del servizio non blocca mai un upload. Porta compose `8100`. | Opzionale | Spento per impostazione predefinita |
| **Server SMTP** | Invia email transazionali (codici MFA, reset della password, codici di registrazione dei lettori, newsletter, digest). Senza SMTP non viene inviata nessuna email. | Richiesto per MFA e reset via email | Opzionale |
| **`smtp-relay`** (container Postfix) | Smarthost opzionale davanti al provider SMTP. Profilo compose `mail-relay`. | Opzionale | Opzionale |
| **MailHog** | Cattura le email di test per lo sviluppo. Profilo compose `dev-mail`. Non per la produzione. | Non per la produzione | Non per la produzione |
| **Reverse proxy o ingress** | Termina il TLS e instrada `/api/*`, `/storage/*` e il resto del traffico. Caddy, nginx o Traefik su host; Traefik su K3s. | Richiesto | Richiesto |
| **cert-manager** (solo Kubernetes) | Emette certificati Let's Encrypt con DNS-01 per il dominio wildcard. | Richiesto su K3s | Richiesto su K3s |

Le colonne **platform** e **solo** descrivono i deployment di riferimento. La modalità stessa è impostata da
`NOCT_DEPLOYMENT_MODE`. Il confronto completo è in [Modalità di deployment](02-deployment-modes.md).

> **Nota:** Il file compose pubblica le porte di PostgreSQL, Redis e NATS sull'host per lo sviluppo. Non lasciare
> aperte queste porte in produzione. Vedi [Installazione](03-installation.md).

## 1.2 Binari

Il backend è un workspace Rust. Un'unica immagine container contiene i tre binari. Il comando del container
seleziona il ruolo.

| Binario | Comando di avvio | Porte | Ruolo |
| --- | --- | --- | --- |
| `noct-api` | `noct-api` | HTTP su `NOCT_BIND_ADDR` (predefinito `0.0.0.0:8000`) | API. Esegue all'avvio le migrazioni in sospeso (salvo `NOCT_AUTO_MIGRATE=false`). Crea il primo Super Admin da `NOCT_SUPER_ADMIN_*`. Avvia i consumer in linea quando non è configurato NATS. Ricarica le impostazioni salvate e lo stato dei moduli ogni 5 secondi. |
| `noct-worker` | `noct-worker` | Metriche e `/health` su `NOCT_WORKER_METRICS_ADDR`, solo se impostato | Relay dell'outbox, job periodici, consumer NATS. Esce con un codice diverso da zero se il supervisore dei consumer si ferma, così l'orchestratore lo riavvia. |
| `noct-ctl` | `noct-ctl <comando>` | nessuna | Comandi per l'operatore. Vedi [Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md) per l'elenco completo. I comandi che modificano i dati agiscono sul database in `NOCT_DATABASE_URL`. |

Esempi di comandi per l'operatore, eseguiti nel container dell'API (compose) o nel pod dell'API (Kubernetes):

```bash
podman compose exec backend noct-ctl validate
podman compose exec backend noct-ctl migrate status
podman compose exec backend noct-ctl modules
podman compose exec backend noct-ctl settings show
```

Il frontend è un processo Node.js separato (`server.js` dalla build standalone di Next.js). Non ha una connessione
al database. Legge le impostazioni pubbliche a runtime dall'ambiente e dall'endpoint di configurazione pubblica
dell'API.

## 1.3 Percorso di una richiesta

Una richiesta del browser segue una di tre strade, decise dal reverse proxy o dall'ingress:

```text
browser ──► reverse proxy (TLS) ──┬─ /api/*      ──► noct-api :8000 ──┬─► PostgreSQL
                                  ├─ /storage/*  ──► noct-api          ├─► Redis (opzionale)
                                  └─ tutte le altre ──► frontend :3000 ├─► NATS JetStream (opzionale)
                                                                       └─► S3 o storage locale

noct-worker (nessuna porta pubblica) ──► PostgreSQL (outbox), NATS, S3, SMTP
```

Regole che derivano da questa struttura:

- **`/api/*` va all'API.** Il browser chiama l'API sulla stessa origine, a meno che `NOCT_API_PUBLIC_URL` non
  punti a un'altra origine. In tal caso l'origine deve essere elencata in `NOCT_CORS_ORIGINS`.
- **`/storage/*` va all'API solo in modalità storage locale.** L'API serve i bucket `avatars` e `content` dal
  disco. L'archivio dell'audit non viene mai servito. Le risposte contengono `X-Content-Type-Options: nosniff`.
  Con S3, gli oggetti pubblici arrivano invece da `NOCT_S3_PUBLIC_URL`, che è un'origine separata (nel profilo di
  piattaforma incluso, il proxy `s3-public`).
- **Tutto il resto va al frontend.** Il frontend renderizza le pagine sul server. Per questo lavoro chiama l'API
  su `NOCT_BACKEND_INTERNAL_URL` (per esempio `http://backend:8000` con compose). Il browser non deve raggiungere
  questo indirizzo interno.
- **Sottodomini (solo piattaforma).** Con `NOCT_SUBDOMAINS_ENABLED=true`, ogni blog è servito anche su
  `<slug>.<domain>`. Il record DNS wildcard, il certificato wildcard e `NOCT_CORS_ORIGIN_REGEX` devono tutti
  corrispondere a questa impostazione. Con `false`, si raggiungono i blog solo per percorso (`/<slug>`).

### 1.3.1 Aggiornamento della cache dopo una modifica

Quando cambia un contenuto pubblico, l'API può chiedere al frontend di aggiornare la sua cache lato server. Lo fa
con una richiesta POST a `NOCT_FRONTEND_REVALIDATE_URL` (per esempio `http://frontend:3000/api/revalidate`),
autenticata con il segreto condiviso `NOCT_REVALIDATE_SECRET`, che deve avere lo stesso valore in entrambi i
processi. Se la variabile è vuota, la cache del frontend è solo basata sul tempo, e una modifica compare alla
scadenza della cache.

### 1.3.2 Proxy fidati e indirizzi dei client

L'API prende l'indirizzo del client per i rate limit, i record di audit e la allowlist del monitor dal peer TCP.
Quando `NOCT_TRUSTED_PROXIES` è maggiore di zero, prende l'indirizzo dall'ultimo valore di `X-Forwarded-For`.
Imposta `NOCT_TRUSTED_PROXIES` al numero di proxy davanti all'API. Impostalo a `0` quando i client raggiungono l'API
direttamente. Se l'API è raggiungibile senza un proxy e il valore è maggiore di `0`, un client può inviare un proprio
`X-Forwarded-For` e scegliere l'indirizzo che usano i rate limit. Il valore di riferimento è `1` per un reverse proxy.
In questo caso, lega la porta dell'API a `127.0.0.1`.

L'API accetta `X-Forwarded-For` solo da un peer TCP dentro `NOCT_TRUSTED_PROXY_CIDRS` (predefinito: loopback e reti
private, che comprendono la rete dei pod di K3s). Da ogni altro peer rimuove l'header e usa l'indirizzo del peer.
Imposta la variabile alla rete del tuo proxy per una regola più stretta.

## 1.4 Archivi dei dati

### 1.4.1 PostgreSQL

- Il database è la fonte di verità. Ogni entità usa una chiave primaria UUID.
- Le modifiche allo schema sono migrazioni versionate. Ogni modulo fornisce le proprie migrazioni, generate dal suo
  `db.toml`. Le migrazioni hanno un checksum: una migrazione già applicata non va modificata.
- Le migrazioni dei moduli attivi vengono eseguite all'avvio dell'API, sotto un advisory lock di PostgreSQL. Più
  repliche possono avviarsi nello stesso momento. Imposta `NOCT_AUTO_MIGRATE=false` per eseguire le migrazioni fuori
  dall'API (`noct-ctl migrate apply`). I manifest del worker lo impostano a `false`.
- `noct-ctl migrate status` mostra ogni migrazione come applicata, in sospeso o modificata. `noct-ctl migrate
  verify` confronta i manifest con il database.
- L'applicazione non richiede estensioni di PostgreSQL né un utente superuser.

Le migrazioni in sospeso e quelle applicate sono registrate nella tabella `noct_migrations`. Lo stato dei moduli
(attivo o no, e l'ultimo errore di caricamento) è in `noct_module_state`. Lo stato dei job schedulati è in
`noct_schedules`.

### 1.4.2 Redis

Redis contiene lo stato che ogni replica deve condividere:

- i contatori dei rate limit (per esempio i limiti di registrazione dei lettori e il limite di ricerca per IP);
- la cache;
- i lock.

Senza `NOCT_REDIS_URL` o `NOCT_REDIS_HOST`, la cache e i rate limit restano nella memoria del processo. Con più
repliche dell'API, ogni replica conta per conto proprio. Il punto in cui un limite fallisce in modo chiuso o aperto
dipende dalla funzione. Per la registrazione dei lettori, i limiti non vengono applicati quando la cache non
risponde (fail open, vedi [Configurazione](04-configuration.md#47-bus-dei-messaggi-e-cache)).

### 1.4.3 Object storage

Esistono due backend. La scelta è in `NOCT_STORAGE_BACKEND`.

| Backend | Dove finiscono gli oggetti | Chi li serve | Usato da |
| --- | --- | --- | --- |
| `localstorage` (predefinito) | `NOCT_LOCAL_STORAGE_BASE_PATH` (predefinito `./data/storage`; `/data/storage` nell'immagine) | `noct-api` sotto `/storage` | Installazioni solo, installazioni su una singola VM |
| `s3` | I bucket `NOCT_S3_BUCKET_AVATARS`, `NOCT_S3_BUCKET_CONTENT`, `NOCT_S3_BUCKET_AUDIT` nell'endpoint `NOCT_S3_ENDPOINT_URL` | L'URL pubblico `NOCT_S3_PUBLIC_URL` (il proxy o la CDN); il bucket dell'audit è privato | Installazioni di piattaforma: Garage, AWS S3, Cloudflare R2 o un altro servizio compatibile S3 |

I tre bucket contengono:

- `avatars` (pubblico): avatar del profilo.
- `content` (pubblico): file multimediali inclusi nei post, e la copia Markdown di ogni post pubblicato (usata dal
  backup).
- `audit` (privato): archivi del registro di audit, scritti dal job di manutenzione dell'audit.

L'endpoint S3 è sempre impostato dalla configurazione. Non è mai fisso nel codice. Le credenziali arrivano da
`NOCT_S3_ACCESS_KEY_ID` e `NOCT_S3_SECRET_ACCESS_KEY`. Quando entrambe sono vuote, si applica la catena di
credenziali predefinita di AWS (per esempio un ruolo IAM).

Il backend di storage si può salvare anche dal web. Vedi [Configurazione](04-configuration.md#416-impostazioni-web-precedenza-segreti-e-operazioni).

### 1.4.4 Limiti dello storage locale

`localstorage` tiene tutto su un solo filesystem. Ha queste conseguenze:

- L'API deve girare con una sola replica su un solo nodo: il volume è in lettura e scrittura per un solo pod. Il
  chart Helm rifiuta più di una replica del backend con lo storage locale.
- I backup devono copiare la directory dello storage oltre al database. Vedi [Backup e ripristino](11-backup-and-restore.md).
- L'URL pubblico dei file locali (`NOCT_LOCAL_STORAGE_PUBLIC_URL`) deve essere un URL reale che il browser raggiunge
  tramite il proxy. Il valore predefinito `http://localhost:8000/storage` funziona solo su una macchina di sviluppo.

## 1.5 Messaggi, outbox e job

Il backend usa una **outbox transazionale**. Una modifica che deve generare un evento o un job scrive una riga nella
tabella dell'outbox nella stessa transazione del database della modifica. Un relay separato pubblica poi la riga sul
bus. In questo modo un crash dopo il commit del database non fa perdere l'evento.

Il flusso è:

1. Una richiesta all'API modifica i dati e scrive una riga di outbox in una sola transazione.
2. Il relay in `noct-worker` legge le righe di outbox in sospeso e le pubblica sul bus.
3. Un consumer (in `noct-worker`, o in linea in `noct-api` senza NATS) gestisce ogni messaggio. Esegue l'handler del
   modulo: per esempio invia un'email, avvia una newsletter, scrive un backup o elimina un file.
4. I job periodici vengono accodati allo stesso modo. Una sola replica accoda un job periodico per ogni intervallo.

### 1.5.1 NATS JetStream (piattaforma)

Con `NOCT_NATS_URL` impostato:

- La consegna è almeno una volta. I consumer vengono creati con `max_deliver = -1` lato server. L'applicazione
  applica il limite di ogni messaggio. Una consegna oltre il limite finisce nello stream delle dead letter.
- Un messaggio viene confermato (`TERM`) solo dopo che la sua copia è confermata nello stream `DLQ` (retention di 30
  giorni). Se la copia non viene confermata, il messaggio viene riconsegnato dopo 30 secondi.
- Il prefisso dello stream e dei subject è `NOCT_NATS_PREFIX` (predefinito `noct`).

Lacuna nota: nessun test copre uno stream `DLQ` non disponibile. Durante un'interruzione di questo tipo, la
riconsegna prosegue ogni 30 secondi senza un limite di tentativi.

### 1.5.2 Bus in memoria (solo)

Senza `NOCT_NATS_URL`, il bus è in memoria (`MemoryBus`) e i consumer girano dentro il processo dell'API
(`NOCT_WORKER_INLINE` vale `true` per impostazione predefinita in questo caso). Gli effetti sono:

- I job ancora in attesa nell'outbox sopravvivono a un riavvio. Vengono elaborati al successivo avvio.
- Un job consegnato al bus in memoria ma non ancora consumato viene perso se il processo si ferma. Non viene
  riconsegnato. Questi job sono best-effort (per esempio le email e le notifiche).
- Le dead letter restano nella memoria del processo e si perdono al riavvio.

Usa NATS quando ti servono consegna almeno una volta per email, newsletter e backup.

### 1.5.3 Dead letter

I messaggi che arrivano allo stream delle dead letter si elencano con:

```bash
podman compose exec backend noct-ctl dead-letters
```

`noct-ctl outbox` mostra le righe dell'outbox ancora in attesa. Per la procedura di analisi e pulizia di una dead
letter, vedi [Monitoraggio](12-monitoring.md) e [Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md).

## 1.6 Job in background

La tabella elenca i job periodici eseguiti dalla piattaforma. L'orario è l'intervallo impostato nel manifest del
modulo (`schedule`).

| Job | Modulo | Pianificazione | Funzione |
| --- | --- | --- | --- |
| `newsletter.campaigns.dispatch` | `newsletter` | Ogni minuto | Invia le campagne newsletter in scadenza. |
| `gdpr.retry_objects` | `gdpr` | Ogni 5 minuti | Riprova le cancellazioni di oggetti di storage non riuscite quando un account è stato cancellato. Il backoff va da 1 minuto a 1 giorno. Dopo 7 giorni, le righe chiuse vengono rimosse. Tabella `gdpr_pending_object_deletions`. |
| Manutenzione della directory | `directory` | Ogni 5 minuti | Controlla 20 voci della directory non verificate da 24 ore. Solo piattaforma, e solo sull'autorità. |
| `audit.maintenance` | `noct-audit` (core) | Giornaliero | Archivia in storage ogni settimana ISO completata (se `NOCT_AUDIT_ARCHIVE_ENABLED=true`), poi elimina i record più vecchi della retention in giorni, senza mai superare l'ultima settimana archiviata. |
| `blogs.purge_deleted` | blog core | Giornaliero | Rimuove i blog eliminati da più di 30 giorni, con i loro file. |
| `backup.run` | `backup` | Giornaliero | Esegue `pg_dump` e replica i bucket nello storage S3 esterno (`NOCT_BACKUP_S3_*`). Senza un bucket esterno, si conserva solo la copia Markdown dei post. |
| Aggiornamento della copia di federazione | `federation` | Ogni 6 ore, o 1 ora dopo un errore | Aggiorna la copia memorizzata dello snapshot della directory. |

Altro lavoro viene eseguito in base agli eventi, non a una pianificazione. Per esempio, il codice MFA via email viene
inviato in modo asincrono dal worker.

Il ricaricamento delle impostazioni non è un job. L'API e il worker confrontano la versione delle impostazioni ogni 5
secondi e applicano una nuova versione senza riavvio.

## 1.7 Moduli

Notturni è costruito a partire da moduli. Un modulo aggiunge una funzione, per esempio commenti, una newsletter o
l'autenticazione a due fattori. Ogni modulo si trova in `modules/<nome>/` e ha tre file dichiarativi:

| File | Contenuto |
| --- | --- |
| `module.toml` | Identità (nome, versione), dipendenze, eventi, job, opzioni di configurazione e hook. |
| `api.toml` | Rotte e tipi di richiesta/risposta. |
| `db.toml` | Lo schema del database. |

Il generatore di codice (`noct-codegen`) produce dai file i tipi di richiesta e risposta, i router e le migrazioni.
La logica che non è un semplice CRUD sta negli handler scritti a mano.

### 1.7.1 Stato dei moduli

Quali moduli sono attivi è uno stato di runtime, non un'opzione di compilazione:

- Tutti i moduli compilati nel binario sono elencati da `noct-ctl modules` e da `GET /api/v1/admin/modules`.
- `NOCT_MODULES` imposta i moduli attivi solo alla **prima** installazione. Dopo, vale lo stato nel database.
  Modificare la variabile in seguito non ha effetto. Questo vale anche per un database usato per la prima volta in
  modalità platform e poi puntato a un'istanza solo.
- I moduli attivi si cambiano tramite l'API di amministrazione, senza riavvio. `POST
  /api/v1/admin/modules/{name}/enable` e `POST /api/v1/admin/modules/{name}/disable` (solo Super Admin). L'API e il
  worker convergono in circa 5 secondi.
- Un modulo disattivato conserva le sue tabelle e i suoi dati. Riattivarlo ripristina la funzione con i dati precedenti.

> **Nota:** La dashboard di amministrazione non ha una pagina per attivare o disattivare un modulo. La pagina
> `/admin/impostazioni` mostra i moduli attivi come parte del pannello infrastruttura in sola lettura. Per lo stato
> dei moduli usa l'API o i comandi `noct-ctl`. Vedi [Moduli](08-modules.md).

<!-- SCREENSHOT: Super Admin su /admin/impostazioni, scorrendo fino al pannello infrastruttura in sola lettura, con modalità di deployment, sottodomini, moduli attivi, bus, cache, worker inline e URL dello storage locale -->
<!-- ![Pannello infrastruttura nella pagina impostazioni di piattaforma](../../images/it/01-architecture-1.png) -->

### 1.7.2 Dipendenze e dati personali

- Un modulo può dipendere da altri moduli. Il manifest dichiara le dipendenze, e `noct-ctl validate` controlla le
  relazioni tra i moduli, incluse le differenze tra manifest e schema.
- Un modulo può dichiarare **provider di dati personali**. L'export e la cancellazione GDPR eseguono i provider di
  ogni modulo attivo. Eseguono anche i provider di un modulo compilato ma disattivato, se sono state applicate tutte
  le sue migrazioni. Così i dati di un modulo disattivato restano nell'ambito di un export o di una cancellazione. Un
  modulo disattivato senza migrazioni viene saltato.
- Un modulo può aggiungere impostazioni alla configurazione pubblica, sezioni alla dashboard di amministrazione,
  controlli al login e campi ai blog e ai post.

### 1.7.3 Famiglie di moduli

Le 25 directory di moduli in `modules/` rientrano in questi gruppi. L'elenco completo è in [Moduli](08-modules.md).

| Gruppo | Moduli |
| --- | --- |
| Autenticazione | `auth_mfa` (codici TOTP ed email), `auth_sso` (Google, Microsoft, GitHub, LinkedIn) |
| Contenuti | `pages`, `publications`, `taxonomy` (categorie), `notes` (note a piè di pagina e bibliografie), `fragments`, `wiki` (sperimentale), `git_sync` |
| Lettori e interazione | `comments`, `reports`, `newsletter`, `discovery` (feed, tendenze, ricerca), `interests`, `graph` (mappa dei link) |
| Sicurezza e privacy | `image_moderation`, `gdpr`, `legal` (informativa privacy e policy cookie), `link_preview` (fetch protetto da SSRF) |
| Identità e branding | `branding` (icona del portale, valori SEO predefiniti), `custom_domains` (verifica del dominio personale) |
| Operazioni | `backup` |
| Federazione (piattaforma) | `federation`, `directory` (solo piattaforma) |
| Riferimento | `sandbox` (modulo di test, non una funzione del prodotto) |

## 1.8 Dove risiedono le impostazioni

Un'impostazione può trovarsi in quattro posti. La tabella mostra l'ordine di precedenza e chi modifica ciascuno.

| Fonte | Esempi | Chi la modifica | Quando si applica |
| --- | --- | --- | --- |
| Variabili d'ambiente (`NOCT_*`) | `NOCT_DATABASE_URL`, `NOCT_JWT_SECRET`, `NOCT_BIND_ADDR`, `NOCT_NATS_URL` | L'operatore, in `.env`, nel file compose, nella ConfigMap o nei values Helm | All'avvio del processo. Serve un riavvio. |
| Valori della prima installazione | `NOCT_REGISTRATION_MODE`, `NOCT_DEFAULT_LOCALE`, `NOCT_MODULES`, `NOCT_DEFAULT_INTERESTS` | L'operatore, una volta | Letti solo quando il database non ha un valore. Le modifiche successive si fanno nella dashboard di amministrazione o nell'API di amministrazione. |
| Impostazioni di piattaforma nel database | modalità di registrazione, lingua predefinita, retention dell'audit, nomi riservati, footer, liste di verifica, registrazione dei lettori | Amministratori di piattaforma, in `/admin/impostazioni` e nell'API di amministrazione | Subito, alla lettura successiva. |
| Impostazioni dell'infrastruttura web (`instance_settings`) | SMTP, object storage, Turnstile, provider SSO, destinazione dei backup, SMTP del tenant | Super Admin, in `/admin/impostazioni` | Entro circa 5 secondi, senza riavvio. Una sezione salvata sostituisce l'intero gruppo di variabili d'ambiente di quella sezione. |

Le impostazioni dell'infrastruttura web sono un caso particolare. Una sezione salvata sostituisce tutte le sue
variabili d'ambiente. Nessun campo viene unito con l'ambiente. Eliminare la sezione riporta ai valori d'ambiente. I
segreti dentro queste sezioni sono cifrati con `NOCT_SECRETS_KEY`. Vedi
[Configurazione](04-configuration.md#416-impostazioni-web-precedenza-segreti-e-operazioni).

> **Attenzione:** Perdere o cambiare `NOCT_SECRETS_KEY` rende illeggibili i segreti cifrati. Rende illeggibili anche
> i segreti TOTP e le credenziali Git, se sono stati cifrati con quella chiave. Conserva una copia della chiave fuori
> dal database e fuori dal cluster.

## 1.9 Confini di sicurezza

Questa sezione descrive i controlli che offre l'architettura. La loro configurazione è in
[Configurazione](04-configuration.md) e il loro funzionamento è in [Sicurezza](10-security.md).

### 1.9.1 Autenticazione

- Le password sono hashate con Argon2.
- Il login usa l'indirizzo email, non lo username: `POST /api/v1/auth/login` con un campo `email`.
- La sessione del browser è un access token (JWT, durata predefinita 15 minuti) e un refresh token (durata
  predefinita 30 giorni, ruotato a ogni uso). Il refresh token viaggia in un cookie HTTP-only
  (`NOCT_SESSION_COOKIE_SECURE`, `NOCT_SESSION_COOKIE_SAMESITE`).
- L'MFA (modulo `auth_mfa`) usa TOTP o un codice via email. I segreti TOTP sono cifrati a riposo.
- L'SSO (modulo `auth_sso`) usa OAuth2 e OpenID Connect. Un login SSO che corrisponde a un'email già esistente
  richiede il secondo fattore di quell'account prima che il nuovo provider venga collegato.
- I token API iniziano con `noct_`. Il database conserva solo l'hash SHA-256. Il token del core engine
  (`noct-ctl token create --name core-engine`) serve per l'accesso macchina-a-macchina.

### 1.9.2 Autorizzazione

- Ruoli di piattaforma: `super_admin`, `amministratore` (Administrator), `moderatore` (Moderator) e `utente` (User). I
  ruoli Amministratore e Moderatore sono i valori salvati; l'interfaccia mostra le etichette tradotte. Le pagine di
  amministrazione sono aperte a `super_admin` e `amministratore`. Le pagine di moderazione sono aperte anche a
  `moderatore`.
- I ruoli nei blog sono per blog: proprietario, coautore (`co_autore`), mediatore (`mediatore`), revisore e autore.
  Un ruolo su un blog non dà alcun diritto su un altro blog.
- Solo Super Admin: salvare le impostazioni globali di SMTP, storage, backup e SSO, attivare o disattivare i moduli e
  creare account in modalità solo. Alcune di queste azioni richiedono anche uno step-up (password e, quando l'MFA è
  attiva, il codice).
- Gli account lettore (solo modalità solo) sono negati per impostazione predefinita su ogni rotta autenticata. Una
  rotta è aperta ai lettori solo quando il suo manifest dichiara `reader = true`.

### 1.9.3 Rete e browser

- **CORS.** `NOCT_CORS_ORIGINS` elenca le origini che possono chiamare l'API da un browser. Un'origine non elencata
  non riceve né la risposta né il cookie. `NOCT_CORS_ORIGIN_REGEX` corrisponde ai sottodomini di ogni blog.
- **Header di sicurezza.** L'ingress aggiunge gli header di sicurezza (`Middleware` in Kubernetes, opzione Helm
  `ingress.traefik.securityHeaders`). Il frontend imposta una content security policy. La direttiva `img-src` include
  l'origine dello storage.
- **Endpoint di monitoraggio.** `/api/v1/monitor/*` e `/metrics` del worker richiedono il bearer token
  `NOCT_MONITORING_TOKEN` (almeno 32 caratteri). `NOCT_MONITORING_ALLOWED_CIDRS` limita gli indirizzi dei client.
  Senza il token, gli endpoint rispondono `404`.
- **Listener del worker.** `NOCT_WORKER_METRICS_ADDR` non deve mai essere pubblicato tramite un ingress.

### 1.9.4 Contenuti e upload

- Ogni upload di immagine viene classificato dal servizio di moderazione delle immagini quando `image_moderation` è
  attivo. Le immagini segnalate restano sfocate finché il lettore non ci clicca. Un problema del servizio non blocca
  mai un upload (fail open).
- Senza il modulo di moderazione, nulla viene classificato in automatico. Gli autori contrassegnano a mano le immagini
  sensibili. Vedi [Configurazione](04-configuration.md#4106-moderazione-delle-immagini-spenta).
- Le anteprime dei link e l'accesso alla rete privata sono protetti contro il server-side request forgery (SSRF). Gli
  interruttori `*_ALLOW_PRIVATE` disattivano questa protezione e servono solo per lo sviluppo.

## 1.10 Stato di salute, log, metriche e tracce

| Endpoint o output | Processo | Accesso | Uso |
| --- | --- | --- | --- |
| `GET /api/v1/health` | API | Pubblico | Probe di liveness. |
| `GET /api/v1/health/ready` | API | Pubblico | Probe di readiness. Verifica database, cache, bus e storage. Restituisce `status` e una voce per servizio. |
| `GET /api/v1/monitor/status`, `GET /api/v1/monitor/metrics` | API | Bearer `NOCT_MONITORING_TOKEN` | Stato dettagliato e metriche Prometheus. |
| `GET /health` | Worker | Pubblico, su `NOCT_WORKER_METRICS_ADDR` | Liveness del worker. L'heartbeat prova che il runtime è in esecuzione. Non prova che i consumer funzionino. |
| `GET /metrics` | Worker | Bearer token | Metriche Prometheus del worker. |
| Health del frontend | Frontend | Pubblico | `GET /api/health`, e `GET /api/health?deep=1` per un controllo più approfondito. |
| Log | API, worker | stdout | Testo per impostazione predefinita. `NOCT_LOG_FORMAT=json` per i log shipper. Un valore non valido ferma l'avvio. |
| Tracce | API, worker | OTLP gRPC | Spente, a meno che non sia impostato `NOCT_OTEL_ENDPOINT`. `NOCT_OTEL_SAMPLE_RATIO` imposta la frazione campionata (predefinito `0.1`). |

Le metriche del pool del database (`noct_db_pool_connections`) vengono campionate ogni 15 secondi nel processo
dell'API, e solo quando è impostato il token di monitoraggio. L'elenco completo delle metriche e i template Zabbix
sono in [Monitoraggio](12-monitoring.md) e nel riferimento [MONITORING.md](../../../MONITORING.md).

## 1.11 Modalità di deployment in sintesi

`NOCT_DEPLOYMENT_MODE` seleziona uno di due profili. Il codice è lo stesso. Il profilo decide quali componenti
girano e quali valori predefiniti si applicano.

| | `platform` | `solo` |
| --- | --- | --- |
| Utenti | Molti utenti, registrazione aperta o solo su invito | Un proprietario, collaboratori creati dal Super Admin, account lettore opzionali |
| Indirizzi dei blog | `<slug>.<domain>` e `/<slug>` | Solo `/<slug>`; il blog principale è la home page `/` |
| Bus e cache | NATS JetStream e Redis, worker separato | In memoria, worker inline |
| Storage | Compatibile S3 | Filesystem locale |
| Moderazione delle immagini | Disponibile, di norma attiva | Spenta per impostazione predefinita |
| Repliche | Più repliche di API e worker | Una replica dell'API |

Il confronto completo, i profili compose e l'elenco interruttore per interruttore sono in
[Modalità di deployment](02-deployment-modes.md).

## 1.12 Limiti dell'architettura attuale

Questi limiti sono fatti del codice attuale. Pianifica tenendone conto.

- **Una sola replica dell'API con storage locale.** Un volume locale è in lettura e scrittura per un solo pod. Scala
  orizzontalmente solo con lo storage S3.
- **Bus in memoria in modalità solo.** I job consegnati al bus ma non ancora consumati si perdono in caso di crash. Le
  dead letter si perdono al riavvio. Vedi [1.5.2](#152-bus-in-memoria-solo).
- **Interruzione delle dead letter.** Se lo stream `DLQ` non è disponibile, un messaggio viene riconsegnato ogni 30
  secondi senza limite di tentativi. Questo caso non ha test.
- **Spazi sperimentali.** Gli spazi wiki e documentazione sono dietro `NOCT_EXPERIMENTAL_FEATURES` (`wiki`, `docs`).
  Sono spenti per impostazione predefinita e nell'interfaccia sono marcati come sperimentali.
- **Federazione e directory.** Sono limitate nella forma. Il contenuto remoto non viene copiato né fatto da proxy, e la
  directory non è ancora stata eseguita su uno stack in produzione. Vedi
  [Federazione e directory](15-federation-and-directory.md).
- **Ricaricamento delle impostazioni.** Le repliche possono applicare un'impostazione web in momenti diversi, entro
  circa 5 secondi.
- **Nessuna pagina di attivazione dei moduli nella dashboard.** Lo stato dei moduli si cambia solo tramite l'API di
  amministrazione o la shell dell'operatore.
- **Nessun filtro automatico delle immagini in modalità solo.** Senza il servizio di moderazione, le immagini sensibili
  non vengono filtrate. Sta all'operatore decidere se è accettabile per i contenuti ospitati.

---

Precedente: nessuno · [Indice](../README.md) · [Successivo: 2. Modalità di deployment](02-deployment-modes.md)
