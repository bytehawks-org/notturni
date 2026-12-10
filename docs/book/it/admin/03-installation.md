# 3. Installazione

Questo capitolo spiega come installare un'istanza Notturni. Riporta i passaggi per ogni metodo supportato, i controlli
che mostrano che l'installazione funziona, e i compiti comuni del primo giorno. Le guide complete, con ogni pacchetto e
ogni file di sistema, sono in [docs/INSTALL.md](../../../INSTALL.md). I values di Helm sono in
[docs/HELM.md](../../../HELM.md).

Gli esempi usano `example.com` come dominio e `192.168.x.x` per le reti. Sostituiscili con i tuoi valori prima di
eseguire un comando.

Leggi [Architettura](01-architecture.md) e [Modalità di deployment](02-deployment-modes.md) prima di scegliere un
metodo. Le variabili da impostare sono in [Configurazione](04-configuration.md).

## Indice

- [3.1 Scegliere un metodo](#31-scegliere-un-metodo)
- [3.2 Requisiti](#32-requisiti)
- [3.3 Segreti e primo `.env`](#33-segreti-e-primo-env)
- [3.4 Metodo A: compose, solo (lean)](#34-metodo-a-compose-solo-lean)
- [3.5 Metodo B: compose, platform](#35-metodo-b-compose-platform)
- [3.6 Metodo C: compose su un host, pubblico](#36-metodo-c-compose-su-un-host-pubblico)
- [3.7 Metodo D: K3s con i manifest Kustomize](#37-metodo-d-k3s-con-i-manifest-kustomize)
- [3.8 Metodo E: chart Helm](#38-metodo-e-chart-helm)
- [3.9 Metodo F: macchina virtuale senza container](#39-metodo-f-macchina-virtuale-senza-container)
- [3.10 Verificare l'installazione](#310-verificare-linstallazione)
- [3.11 Primi compiti dopo l'installazione](#311-primi-compiti-dopo-linstallazione)
- [3.12 Rimuovere un'installazione](#312-rimuovere-uninstallazione)
- [3.13 Problemi di installazione](#313-problemi-di-installazione)

## 3.1 Scegliere un metodo

| Metodo | Modalità | Usalo per | Sezione |
| --- | --- | --- | --- |
| A. Compose, lean | `solo` | Prova, sviluppo, un sito personale su un portatile o un piccolo server | [3.4](#34-metodo-a-compose-solo-lean) |
| B. Compose, platform | `platform` | Prova o sviluppo della piattaforma completa | [3.5](#35-metodo-b-compose-platform) |
| C. Compose su un host | una delle due | Una piccola istanza pubblica su un server, con il proprio reverse proxy e TLS | [3.6](#36-metodo-c-compose-su-un-host-pubblico) |
| D. K3s con Kustomize | `platform` (riferimento) | Produzione su un nodo K3s, espandibile a un cluster | [3.7](#37-metodo-d-k3s-con-i-manifest-kustomize) |
| E. Chart Helm | `solo` per impostazione predefinita, oppure `platform` | Kubernetes con values per ambiente | [3.8](#38-metodo-e-chart-helm) |
| F. Macchina virtuale | una delle due | Produzione senza container, con systemd (Debian, Ubuntu, Rocky, AlmaLinux) | [3.9](#39-metodo-f-macchina-virtuale-senza-container) |

I file compose sono per lo sviluppo e le prove. Pubblicano le porte dei servizi sull'host. Per un'installazione di
produzione usa i metodi D, E o F, e il metodo C solo se chiudi le porte in più come descritto nella sua sezione.

## 3.2 Requisiti

### 3.2.1 Risorse

| Risorsa | Minimo (prova, solo) | Consigliato (platform) |
| --- | --- | --- |
| CPU e RAM | 2 vCPU, 2 GB | 4 vCPU, 4 GB (8 GB quando l'immagine viene compilata sull'host) |
| Disco | 20 GB | 50 GB, con un volume dati dedicato |
| Architettura | x86_64 o ARM64 | x86_64 o ARM64 |
| Rete in ingresso | porte 80 e 443 | porte 80 e 443; SSH solo dalla rete di gestione |

La prima compilazione del backend Rust richiede diversi minuti e circa 4 GB di RAM. Una build di release da sorgente
richiede circa 10 GB di disco.

### 3.2.2 Elementi esterni

| Elemento | Necessario per | Obbligatorio? |
| --- | --- | --- |
| Dominio con record `A` o `AAAA` verso il server | Tutti i metodi | Sì |
| Record wildcard `*.example.com` | Blog su sottodomini (`subdomains.enabled`, platform) | Solo con i sottodomini |
| Server SMTP | Codici MFA, reset della password via email, codici di registrazione dei lettori, newsletter, digest | Consigliato. In modalità solo è opzionale: il recupero usa allora `noct-ctl user reset-password` |
| Provider DNS con API | Certificato wildcard con DNS-01 (Cloudflare è il predefinito nei manifest) | Solo con certificati wildcard |
| Storage S3 esterno | Copia di backup giornaliera (`NOCT_BACKUP_S3_*`) | Consigliato in produzione. Usa un provider esterno al server. |
| Chiavi Turnstile (Cloudflare) | Captcha dei commenti, registrazione dei lettori | Solo per quelle funzioni |

### 3.2.3 Software

| Metodo | Software sull'host |
| --- | --- |
| A, B, C | Podman con `podman compose` (o `podman-compose`), oppure Docker con il plugin Compose, Git e OpenSSL |
| D, E | Un'installazione di K3s (con Traefik e `local-path` inclusi), `kubectl` e, per E, anche Helm 3 (il chart è testato con Helm 3.19.0) |
| F | Debian 12 o 13, Ubuntu 22.04 o 24.04, Rocky Linux o AlmaLinux 9 o 10. PostgreSQL 16 o successivo, Redis 7 o successivo, server NATS, Node.js 22 per il frontend |

> **Nota:** Controlla il sistema operativo prima di eseguire un comando specifico per un sistema. `/etc/os-release` mostra
> il nome e la versione dell'host.

## 3.3 Segreti e primo `.env`

Il backend rifiuta di avviarsi con i valori segnaposto di `.env.example`. Rifiuta anche un JWT secret troppo corto.
Crea un file `.env` con segreti casuali invece di copiare l'esempio.

### 3.3.1 Generare il file

Dalla radice del repository:

```bash
git clone https://github.com/bytehawks-org/notturni.git && cd notturni
scripts/gen-env.sh                 # crea .env con segreti casuali; stampa la password del Super Admin
scripts/gen-env.sh --platform      # lo stesso, più i segreti di S3 e Garage (installazioni platform)
```

Lo script fa quanto segue:

- Copia `.env.example` in `.env`. Non sovrascrive un file esistente.
- Scrive valori casuali per `NOCT_JWT_SECRET` (48 byte casuali), `NOCT_SECRETS_KEY` (32 byte casuali),
  `NOCT_POSTGRES_PASSWORD`, `NOCT_REVALIDATE_SECRET` e `NOCT_SUPER_ADMIN_PASSWORD`.
- Con `--platform`, scrive anche `NOCT_S3_ACCESS_KEY_ID`, `NOCT_S3_SECRET_ACCESS_KEY`, `NOCT_GARAGE_RPC_SECRET` e
  `NOCT_GARAGE_ADMIN_TOKEN`, e decommenta le loro righe.
- Stampa la password del Super Admin una sola volta, sul terminale. La password viene anche salvata in `.env`.
- La modalità del file è `600`.

Esegui lo script solo dove l'output del terminale non viene registrato (i log della CI e le sessioni di schermo
condiviso non sono luoghi sicuri). Copia la password del Super Admin in un gestore di password.

Lo script non cambia la modalità. Imposta `NOCT_DEPLOYMENT_MODE` a mano (vedi la sezione successiva).

### 3.3.2 Modificare i valori per l'installazione

Cambia le variabili che dipendono dalla tua installazione:

| Variabile | Valore tipico | Note |
| --- | --- | --- |
| `NOCT_INSTANCE_FQDN` | `example.com` | Dominio pubblico. Base dei link nelle email e degli identificatori di federazione. Non includere una porta. |
| `NOCT_DEPLOYMENT_MODE` | `solo` o `platform` | Vedi [Modalità di deployment](02-deployment-modes.md). |
| `NOCT_SUPER_ADMIN_EMAIL` | l'email dell'amministratore | Il login avviene tramite email. |
| `NOCT_SUPER_ADMIN_USERNAME` | `superadmin` (predefinito negli esempi) | Lo username non serve per il login. |
| `NOCT_CORS_ORIGINS` | `https://example.com` | Ogni origine da cui viene servito il frontend. |
| `NOCT_CORS_ORIGIN_REGEX` | `https://([a-z0-9-]+[.])?example[.]com` | Per i blog su sottodomini. `[.]` funziona anche in un `EnvironmentFile` di systemd. |
| `NOCT_SUBDOMAINS_ENABLED` | `true` su platform, `false` su solo | Deve corrispondere al DNS wildcard e al certificato wildcard. |
| `NOCT_SESSION_COOKIE_SECURE` | `true` con https | `false` solo per una prova su http. |
| `NOCT_TRUSTED_PROXIES` | `1` dietro un reverse proxy; `0` quando i client raggiungono l'API direttamente | Valori errati permettono ai client di aggirare i rate limit per IP. Vedi [Architettura, 1.3.2](01-architecture.md#132-proxy-fidati-e-indirizzi-dei-client). |
| `NOCT_SMTP_HOST`, `NOCT_SMTP_PORT`, `NOCT_SMTP_USER`, `NOCT_SMTP_PASSWORD`, `NOCT_SMTP_FROM_EMAIL` | il tuo provider SMTP | `NOCT_SMTP_HOST` vuoto significa che non viene inviata nessuna email. |
| `NOCT_BACKUP_S3_*` | un bucket S3 esterno | Vuoto significa che il backup `pg_dump` è disattivato. |
| `NOCT_MODERATION_SERVICE_URL` | `http://moderation:8100` su platform | Vuoto significa che non c'è classificazione automatica delle immagini. |

Tieni `.env` fuori da Git e in un luogo sicuro. Non cambiare `NOCT_SECRETS_KEY` dopo aver salvato un'impostazione web. La
chiave è descritta in [Configurazione](04-configuration.md#44-segreti-e-sessioni).

> **Attenzione:** Conserva una copia di `NOCT_SECRETS_KEY` (e di `NOCT_SECRETS_SALT`, se lo imposti) fuori dal database e
> fuori dal server. Un dump del database contiene i segreti cifrati. Per leggerli serve la chiave.

## 3.4 Metodo A: compose, solo (lean)

Questo metodo avvia PostgreSQL, il backend con il suo worker inline e il frontend. Usa lo storage su file locali.

### 3.4.1 Prerequisiti

Installa Podman con il provider compose. Su Fedora:

```bash
sudo dnf install podman podman-compose
podman compose version
```

Su Debian o Ubuntu, `sudo apt install podman podman-compose`. Con Docker, usa il plugin Docker Compose e sostituisci
`podman compose` con `docker compose` in ogni comando. Il file è lo stesso.

### 3.4.2 Passaggi

1. Clona il repository e crea `.env`:

   ```bash
   git clone https://github.com/bytehawks-org/notturni.git && cd notturni
   scripts/gen-env.sh
   ```

   Annota la password del Super Admin che lo script stampa.

2. Controlla la modalità in `.env`. `.env.example` imposta i valori solo:

   ```text
   NOCT_DEPLOYMENT_MODE=solo
   NOCT_SUBDOMAINS_ENABLED=false
   NOCT_STORAGE_BACKEND=localstorage
   ```

3. Compila e avvia lo stack:

   ```bash
   podman compose up -d --build
   ```

   La prima compilazione richiede diversi minuti. Il backend attende che PostgreSQL sia healthy.

4. Controlla i servizi in esecuzione. Devono girare solo `postgres`, `backend` e `frontend`:

   ```bash
   podman compose ps
   curl -s http://localhost:8000/api/v1/health/ready
   ```

   L'endpoint `ready` restituisce `"status":"ok"` quando database, cache, bus e storage funzionano.

5. Apri il frontend su `http://localhost:3000` e accedi con `NOCT_SUPER_ADMIN_EMAIL` e la password del passaggio 1.
   Cambia quella password dopo il primo accesso.

Indirizzi dei servizi in questo metodo:

| Servizio | Indirizzo |
| --- | --- |
| Frontend (sito pubblico, dashboard, amministrazione) | `http://localhost:3000` |
| API e documento OpenAPI | `http://localhost:8000/api/v1/openapi.json` |
| File caricati (storage locale, servito dall'API) | `http://localhost:8000/storage/...` |

Nessuna email viene inviata finché non imposti SMTP. Per leggere le email di prova, avvia MailHog e indica il backend:

```bash
# in .env
NOCT_SMTP_HOST=mailhog
NOCT_SMTP_PORT=1025
NOCT_SMTP_USE_TLS=false
```

```bash
podman compose --profile dev-mail up -d
```

MailHog è poi su `http://localhost:8025`. Riavvia il backend dopo aver modificato `.env`:
`podman compose up -d --force-recreate backend`.

### 3.4.3 Comandi quotidiani

```bash
podman compose logs -f backend                                   # log dell'API
podman compose exec backend noct-ctl migrate status              # stato delle migrazioni
podman compose exec backend noct-ctl settings show               # sezioni salvate dal web (senza valori)
podman compose exec backend noct-ctl token create --name core-engine   # token macchina-a-macchina, mostrato una volta
podman compose up -d --build backend                             # ricompila dopo un git pull
podman compose down                                              # ferma; i dati restano nei volumi
podman compose down -v                                           # ferma ed ELIMINA tutti i dati
```

> **Attenzione:** `podman compose down -v` elimina il volume del database e il volume dello storage locale.

## 3.5 Metodo B: compose, platform

Questo metodo aggiunge Redis, NATS, un worker separato, Garage (storage compatibile S3), il proxy di lettura
`s3-public` e il servizio di moderazione delle immagini.

### 3.5.1 Passaggi

1. Crea `.env` con i segreti di S3 e Garage:

   ```bash
   scripts/gen-env.sh --platform
   ```

2. Imposta modalità e storage in `.env`:

   ```text
   NOCT_DEPLOYMENT_MODE=platform
   NOCT_SUBDOMAINS_ENABLED=true
   NOCT_STORAGE_BACKEND=s3
   ```

   La regione di Garage deve corrispondere a `s3_region` in `garage/garage.toml`. Nel repository entrambi valgono `garage`.

3. Avvia lo stack con entrambi i file compose. Usa il profilo `platform` e il file di override:

   ```bash
   podman compose -f compose.yaml -f compose.platform.yaml --profile platform up -d --build
   ```

   Il file di override punta il backend a Redis (`redis`), NATS (`nats://nats:4222`), Garage e al servizio di
   moderazione. Senza il file di override, i container partono ma il backend mantiene le impostazioni solo.

4. Controlla i servizi:

   ```bash
   podman compose -f compose.yaml -f compose.platform.yaml --profile platform ps
   curl -s http://localhost:8000/api/v1/health/ready
   ```

   `garage-bootstrap` viene eseguito una volta, crea il layout, la chiave e i bucket di Garage, e termina con codice
   `0`. È lo stato atteso. Lo stato è `Exited (0)`, non `Up`.

5. Controlla il log del worker per errori di avvio:

   ```bash
   podman compose -f compose.yaml -f compose.platform.yaml --profile platform logs -f worker
   ```

Il file compose esegue il worker come servizio `worker`. L'API gira senza il worker inline quando NATS è impostato
(`NOCT_WORKER_INLINE` è `false`).

> **Nota:** Attiva la moderazione delle immagini nell'API di amministrazione (modulo `image_moderation`). Il solo URL non
> basta. Vedi [Moduli](08-modules.md).

## 3.6 Metodo C: compose su un host, pubblico

Usa questo metodo per una piccola istanza pubblica su un solo server. Mantiene lo stack compose e aggiunge sull'host un
reverse proxy con TLS. Chiudi tutte le porte tranne quella del proxy.

### 3.6.1 Passaggi

1. Installa il reverse proxy. L'esempio usa Caddy, che ottiene da solo i certificati da Let's Encrypt. I passaggi di
   installazione di Caddy per ogni distribuzione sono in
   [INSTALL.md, sezione 4.9](../../../INSTALL.md#49-reverse-proxy-and-tls).

2. Usa questo `Caddyfile` per un singolo dominio:

   ```caddyfile
   example.com {
       encode zstd gzip
       header {
           Strict-Transport-Security "max-age=31536000"
           X-Content-Type-Options nosniff
           Referrer-Policy strict-origin-when-cross-origin
       }
       handle /api/* {
           reverse_proxy 127.0.0.1:8000
       }
       handle /storage/* {
           reverse_proxy 127.0.0.1:8000
       }
       handle {
           reverse_proxy 127.0.0.1:3000
       }
   }
   ```

   Mantieni `/storage/*` solo con `NOCT_STORAGE_BACKEND=localstorage`.

3. Imposta i valori pubblici in `.env`:

   | Variabile | Valore |
   | --- | --- |
   | `NOCT_SESSION_COOKIE_SECURE` | `true` |
   | `NOCT_CORS_ORIGINS` | `https://example.com` |
   | `NOCT_OAUTH_REDIRECT_BASE_URL` | `https://example.com` (oppure l'origine dell'API, se diversa) |
   | `NOCT_FRONTEND_URL` | `https://example.com` |
   | `NOCT_S3_PUBLIC_URL` | l'URL pubblico del proxy degli oggetti (solo platform) |
   | `NOCT_LOCAL_STORAGE_PUBLIC_URL` | `https://example.com/storage` (solo modalità solo) |
   | `NOCT_TRUSTED_PROXIES` | `1` |

4. Passa al frontend l'URL pubblico del sito. In `compose.yaml`, sotto il servizio `frontend`, aggiungi queste variabili.
   Il frontend le legge a runtime, quindi non serve una nuova build:

   ```text
   NOCT_SITE_URL=https://example.com
   NOCT_SITE_NAME=Example Site
   ```

   Rimuovi gli argomenti di build `NEXT_PUBLIC_*` del frontend. Sono pensati per `localhost`.

5. Chiudi le porte in più. Rimuovi ogni voce `ports:`, oppure legala a `127.0.0.1`, per i servizi che non sono pubblici:
   `postgres`, `redis`, `nats`, `garage`, `s3-public`, `mailhog`, `smtp-relay` e `moderation`. Il servizio `backend`
   pubblica già la porta `8000` solo su `127.0.0.1`. Lega anche il servizio `frontend` all'indirizzo di loopback:

   ```text
   frontend:  "127.0.0.1:3000:3000"
   ```

   L'API prende l'indirizzo del client da `X-Forwarded-For` quando `NOCT_TRUSTED_PROXIES=1`. Un client che raggiunge
   direttamente la porta 8000 può inviare un proprio header e aggirare i limiti per IP. Per questo la porta deve essere
   legata solo all'indirizzo di loopback.

6. Usa un SMTP reale al posto di MailHog. Imposta `NOCT_SMTP_HOST`, `NOCT_SMTP_PORT`, le credenziali e
   `NOCT_SMTP_USE_TLS=true`. La porta 465 usa il TLS implicito. Le altre porte usano STARTTLS. Puoi anche salvare
   le impostazioni SMTP più tardi in `/admin/impostazioni`.

7. Configura il backup verso uno storage S3 esterno (`NOCT_BACKUP_S3_*`). Rimuovi i valori predefiniti che puntano al
   Garage locale. Il modulo backup copia lì il database e i bucket.

8. Imposta l'avvio dello stack al boot. Con Podman rootless, abilita il lingering per l'utente, poi genera una unit
   systemd con `podman generate systemd` oppure un file Quadlet. Esegui prima `loginctl enable-linger <utente>`.

9. Avvia lo stack, poi controlla l'indirizzo pubblico:

   ```bash
   curl -s https://example.com/api/v1/health/ready
   ```

Per un'istanza platform su un solo host, il reverse proxy richiede anche il wildcard dei sottodomini (`*.example.com`).
Per un'istanza solo basta un certificato per il dominio principale.

> **Attenzione:** Un'istanza pubblica senza firewall espone PostgreSQL sulla porta `5432` e Redis sulla porta `6379` nel
> file compose predefinito. Rimuovi quelle porte prima di andare online.

## 3.7 Metodo D: K3s con i manifest Kustomize

I manifest in `k8s/` sono il riferimento per la piattaforma. Girano prima su un nodo K3s singolo. Usano Traefik (incluso
in K3s), la storage class `local-path` e cert-manager per i certificati.

La guida completa è in [INSTALL.md, sezione 3](../../../INSTALL.md#3-k3s) e le note sui manifest sono in
[k8s/README.md](../../../../k8s/README.md). I passaggi seguenti mostrano l'ordine del lavoro.

### 3.7.1 Prerequisiti

- Una VM o un server con 4 vCPU e 4 GB di RAM, accesso root, porte 80 e 443 aperte a Internet, e porta 6443 aperta solo
  alla rete di gestione.
- Record DNS `example.com` e `*.example.com` che puntano al nodo.
- Un provider DNS con API per la sfida DNS-01. I manifest usano Cloudflare.
- Immagini dei container in un registry (GHCR, tramite il workflow CI), oppure compilate sul nodo.

### 3.7.2 Passaggi

1. Installa K3s:

   ```bash
   curl -sfL https://get.k3s.io | sh -
   sudo kubectl get nodes                  # il nodo deve essere Ready
   mkdir -p ~/.kube && sudo cp /etc/rancher/k3s/k3s.yaml ~/.kube/config && sudo chown $USER ~/.kube/config
   ```

   Su Rocky Linux e AlmaLinux con SELinux, l'installer di K3s propone il pacchetto `k3s-selinux`. Apri il firewall per
   HTTP, HTTPS e l'API Kubernetes, come descritto in INSTALL.md.

2. Installa cert-manager. Non fa parte di K3s:

   ```bash
   kubectl apply -f https://github.com/cert-manager/cert-manager/releases/download/v1.16.2/cert-manager.yaml
   kubectl -n cert-manager rollout status deploy/cert-manager-webhook
   ```

3. Controlla le immagini. `k8s/kustomization.yaml` imposta il tag delle immagini di backend, frontend e moderazione
   (`0.3.16` in questa release). Il workflow CI `publish-images` le pubblica quando viene inviato un tag git `vX.Y.Z`. I
   pacchetti GHCR devono essere leggibili dal cluster: pubblici, oppure con un image pull secret.

   Per compilare invece le immagini sul nodo, segui INSTALL.md, sezione 3.4-B.

4. Crea il file dei segreti a partire dall'esempio. È nel `.gitignore`. Non farne il commit:

   ```bash
   cd k8s
   cp secret.example.yaml secret.yaml
   ```

   Sostituisci ogni valore di esempio. Genera i valori con:

   | Chiave | Comando |
   | --- | --- |
   | `NOCT_JWT_SECRET` | `openssl rand -base64 48` |
   | `NOCT_SECRETS_KEY` | `openssl rand -base64 32` |
   | `NOCT_GARAGE_ADMIN_TOKEN` | `openssl rand -base64 32` |
   | `NOCT_GARAGE_RPC_SECRET` | `openssl rand -hex 32` |
   | `NOCT_S3_SECRET_ACCESS_KEY` | `openssl rand -hex 32` |
   | `NOCT_S3_ACCESS_KEY_ID` | `echo GK$(openssl rand -hex 12)` (copia lo stesso valore in `configmap.yaml`) |
   | `NOCT_CLOUDFLARE_API_TOKEN` | Un token Cloudflare con il permesso `Zone:DNS:Edit` solo sulla zona |

   Il backend non si avvia con i valori segnaposto.

5. Modifica `k8s/configmap.yaml` per la tua installazione: `NOCT_INSTANCE_FQDN`, `NOCT_CORS_ORIGINS`,
   `NOCT_CORS_ORIGIN_REGEX`, `NOCT_OAUTH_REDIRECT_BASE_URL`, `NOCT_S3_PUBLIC_URL`, i valori `NOCT_SMTP_*`,
   `NOCT_TURNSTILE_SITE_KEY` (usa la tua chiave) e `NOCT_BACKUP_S3_*`.

6. Sostituisci il dominio nei manifest. Il dominio di esempio è `notturni.eu`. Esegui questo comando per elencare ogni
   punto:

   ```bash
   grep -rn notturni.eu k8s/
   ```

   Cambialo in `ingress.yaml`, `ingressroute.yaml`, `ingressroute-s3.yaml`, `certificate.yaml` e
   `cert-manager-issuer.yaml` (l'email di Let's Encrypt e la zona DNS).

7. Applica i manifest e attendi i pod:

   ```bash
   kubectl apply -k .
   kubectl -n notturni get pods -w                 # ogni pod in Running; il backend attende Garage
   kubectl -n notturni get certificate             # READY=True dopo qualche minuto
   curl -s https://example.com/api/v1/health/ready
   ```

   All'avvio, il backend crea il Super Admin da `NOCT_SUPER_ADMIN_*` nel file `secret.yaml`.

La network policy chiude ogni traffico in ingresso, tranne quello verso il frontend, il backend e `s3-public`, e solo da
Traefik nel namespace `kube-system`. I deployment girano come non-root.

### 3.7.3 Operazioni su K3s

| Attività | Comando |
| --- | --- |
| Log | `kubectl -n notturni logs deploy/backend -f` e `deploy/worker` |
| Stato delle migrazioni | `kubectl -n notturni exec deploy/backend -- noct-ctl migrate status` |
| Token macchina-a-macchina | `kubectl -n notturni exec deploy/backend -- noct-ctl token create --name core-engine` |
| Aggiornamento | Cambia il tag in `k8s/kustomization.yaml`, poi `kubectl apply -k .`. Le migrazioni vengono eseguite all'avvio. |
| Più repliche | `kubectl -n notturni scale deploy/backend --replicas=3` (uguale per `deploy/worker`) |
| Rimuovere lo stack | `kubectl delete -k .`. I volume claim restano finché non li elimini. |

Sostituire la storage class: i manifest usano `local-path`. Longhorn è l'obiettivo per un cluster multi-nodo. Cambia
`storageClassName` in `postgres.yaml` e `garage.yaml` quando passi a Longhorn.

## 3.8 Metodo E: chart Helm

Il chart Helm in `helm/notturni/` installa lo stesso stack con i values. Il suo predefinito è il profilo solo. Il chart è
testato con `helm lint` e `helm template`, e i suoi test sono in `bins/noct-api/tests/helm_chart.rs`. Il profilo solo è stato
installato e verificato su un cluster reale; il profilo piattaforma non ancora (vedi [HELM.md](../../../HELM.md)).

### 3.8.1 Avvio rapido solo

1. Crea il namespace e un Secret gestito da te:

   ```bash
   kubectl create namespace notturni
   kubectl -n notturni create secret generic notturni-secrets \
     --from-literal=NOCT_POSTGRES_PASSWORD="$(openssl rand -hex 16)" \
     --from-literal=NOCT_JWT_SECRET="$(openssl rand -base64 48)" \
     --from-literal=NOCT_REVALIDATE_SECRET="$(openssl rand -hex 24)"
   ```

   Il chart può generare questi valori. In tal caso lascia vuoto `secrets.existingSecret`. Il chart non genera
   `NOCT_SECRETS_KEY`. Aggiungila al tuo Secret prima di salvare qualsiasi impostazione web.

2. Scrivi un file di values, `my-solo.yaml`:

   ```yaml
   mode: solo
   ingress:
     host: example.com
   secrets:
     existingSecret: notturni-secrets
   ```

   `ingress.host` è l'unico valore obbligatorio. Aggiungi i valori SMTP quando hai un server SMTP:

   ```yaml
   smtp:
     host: smtp.example.com
   ```

3. Esegui il render, l'installazione e il controllo:

   ```bash
   helm lint helm/notturni -f my-solo.yaml
   helm install notturni helm/notturni -n notturni --create-namespace -f my-solo.yaml
   kubectl -n notturni get pods,pvc,ingress
   kubectl -n notturni rollout status deploy/notturni-backend
   ```

4. Crea il primo Super Admin. Puoi lasciare vuoto `admin.email` e registrarti su `https://example.com/` (il primo utente
   diventa Super Admin), oppure impostare `admin.email` e `admin.username` nei values. Nel secondo caso, leggi la password
   generata dal Secret:

   ```bash
   kubectl -n notturni get secret notturni-secrets \
     -o jsonpath='{.data.NOCT_SUPER_ADMIN_PASSWORD}' | base64 -d; echo
   ```

   Con `secrets.existingSecret`, fornisci `NOCT_SUPER_ADMIN_PASSWORD` nel tuo Secret.

### 3.8.2 Valori di piattaforma

Per la configurazione platform, copia `helm/notturni/ci/platform-values.yaml`, poi modifica il dominio e l'email
dell'emittente dei certificati. Il file attiva lo stack completo: Redis, NATS con un worker, Garage con `s3-public`,
moderazione, il relay SMTP, i sottodomini wildcard, cert-manager e le network policy. I values sono descritti in
[HELM.md, sezione 2](../../../HELM.md#2-profiles-solo-and-platform).

Controlla il file prima di installare. Contiene valori di esempio.

### 3.8.3 Regole del chart

- Il chart rifiuta più di una replica del backend con storage locale, e più di una replica senza NATS. Si ferma al
  render con un errore.
- I sottodomini richiedono `mode: platform`.
- Con lo storage locale, `helm uninstall` conserva i volume claim (`persistence.keepOnUninstall: true`).

### 3.8.4 Installazione dal registry OCI

Il chart è pubblicato in `oci://ghcr.io/bytehawks-org/charts/notturni` (Helm 3.8 o successivo). Una release si installa con
`helm install notturni oci://ghcr.io/bytehawks-org/charts/notturni --version <versione del chart> -n notturni -f my-solo.yaml`.
La versione del chart di questa release è `0.3.16`. I tag `develop` sono mutabili: fissa una versione per un'installazione
riproducibile.

## 3.9 Metodo F: macchina virtuale senza container

Usa questo metodo quando i container non sono ammessi o non sono voluti. I servizi girano sotto systemd. I passaggi
completi sono in INSTALL.md. Questa sezione elenca l'ordine del lavoro.

| Passaggio | Debian e Ubuntu | Rocky Linux e AlmaLinux |
| --- | --- | --- |
| Pacchetti | [INSTALL.md 4.1](../../../INSTALL.md#41-base-packages) | [INSTALL.md 5.1](../../../INSTALL.md#51-packages) |
| PostgreSQL 16+, ruolo e database | [4.2](../../../INSTALL.md#42-postgresql) (`CREATE ROLE`, `CREATE DATABASE`) | [5.1](../../../INSTALL.md#51-packages) (`postgresql-setup --initdb`), poi 4.2 |
| Redis 7+ su loopback | [4.3](../../../INSTALL.md#43-redis) | [5.1](../../../INSTALL.md#51-packages) |
| NATS JetStream | [4.4](../../../INSTALL.md#44-nats-jetstream) | [5.2](../../../INSTALL.md#52-nats) (con `restorecon`) |
| Utente di servizio e directory | [4.5](../../../INSTALL.md#45-service-user-and-directories) | lo stesso |
| Binari del backend | [4.6](../../../INSTALL.md#46-backend-binaries) (compilare o estrarre dall'immagine) | [5.3](../../../INSTALL.md#53-binaries-frontend-services) (compilare da sorgente) |
| File d'ambiente | [4.7](../../../INSTALL.md#47-configuration-and-frontend) | lo stesso |
| Frontend (Node.js 22) | [4.7](../../../INSTALL.md#47-configuration-and-frontend) | [5.3](../../../INSTALL.md#53-binaries-frontend-services) |
| Unit systemd | [4.8](../../../INSTALL.md#48-systemd-services) | lo stesso |
| Reverse proxy e TLS | [4.9](../../../INSTALL.md#49-reverse-proxy-and-tls) (Caddy) | [5.5](../../../INSTALL.md#55-reverse-proxy) |
| SELinux | non applicabile | [5.4](../../../INSTALL.md#54-selinux): mantienilo in enforcing |
| Firewall | [4.11](../../../INSTALL.md#411-firewall-and-hardening) (`ufw`) | [5.6](../../../INSTALL.md#56-firewall) (`firewalld`) |

L'ordine del lavoro è:

1. Installa PostgreSQL, Redis e NATS. Lega Redis e NATS a `127.0.0.1`. PostgreSQL ascolta su `localhost` per
   impostazione predefinita. Non aprire la porta `5432` nel firewall.
2. Crea l'utente di sistema `notturni`, la directory di stato `/var/lib/notturni` e la directory di configurazione
   `/etc/notturni`.
3. Compila i binari (`noct-api`, `noct-worker`, `noct-ctl`), oppure estraili dall'immagine su un host con una glibc
   compatibile. Installali in `/usr/local/bin`.
4. Crea `/etc/notturni/notturni.env` dall'output di `gen-env.sh`. Imposta `NOCT_POSTGRES_HOST=127.0.0.1`,
   `NOCT_REDIS_HOST=127.0.0.1`, `NOCT_NATS_URL=nats://127.0.0.1:4222`, `NOCT_BIND_ADDR=127.0.0.1:8000` e gli URL
   pubblici. Rendi il file leggibile solo da `root` e dal gruppo `notturni` (modalità `640`).
5. Compila il frontend con `npm ci` e `npm run build`. Copia l'output standalone in `/opt/notturni/frontend`.
6. Crea le tre unit systemd: `noct-api`, `noct-worker` e `notturni-frontend`. Abilitale e avviale. Il worker deve usare
   lo stesso `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY` e lo stesso database dell'API.
7. Metti il reverse proxy davanti ai servizi, con `/api/*` e `/storage/*` verso la porta 8000 e il resto verso la porta 3000.

Controlla il primo avvio con il journal:

```bash
journalctl -u noct-api -n 30 --no-pager      # cerca la riga che indica che l'API ascolta su 127.0.0.1:8000
curl -s http://127.0.0.1:8000/api/v1/health/ready
```

Le migrazioni e la creazione del Super Admin avvengono al primo avvio dell'API. Per un aggiornamento, compila o estrai i
binari, copiali e riavvia i servizi. Vedi [Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md).

## 3.10 Verificare l'installazione

Esegui questi controlli dopo qualsiasi metodo. Sostituisci il dominio con il tuo.

1. **Readiness.** L'API riporta i quattro servizi:

   ```bash
   curl -s https://example.com/api/v1/health/ready
   # {"services":{"bus":{...},"cache":{...},"database":{...},"storage":{...}},"status":"ok"}
   ```

2. **Login.** Il login usa l'indirizzo email. Il corpo della richiesta contiene `email`, non `username`:

   ```bash
   curl -s -c cookies.txt -H 'content-type: application/json' \
     -d '{"email":"admin@example.com","password":"<password del Super Admin>"}' \
     https://example.com/api/v1/auth/login
   ```

   Il comando salva il cookie di refresh in `cookies.txt`. Elimina il file dopo il test.

3. **Configurazione pubblica.** Questo endpoint mostra la modalità e le funzioni attive:

   ```bash
   curl -s https://example.com/api/v1/config
   ```

4. **Infrastruttura nella dashboard.** Accedi al sito, apri `/admin`, poi la panoramica. I servizi `postgres`, `cache`,
   `bus` e `storage` devono risultare `ok`.

   <!-- SCREENSHOT: Panoramica di amministrazione su /admin con i servizi postgres, cache, bus e storage mostrati come ok -->
   <!-- ![Panoramica di amministrazione con lo stato dei servizi](../../images/it/03-installation-1.png) --> Il pannello
   infrastruttura in `/admin/impostazioni` mostra la modalità, i sottodomini, il bus (`memory` o `nats`), la cache
   (`memory` o `redis`) e lo storage.

5. **Percorso completo.** Crea un blog, pubblica un post e apri la sua pagina pubblica. Poi richiedi il reset della
   password e verifica che l'email arrivi. Se non arriva, leggi il log del worker:
   `journalctl -u noct-worker` su una VM, oppure `podman compose logs worker` con compose.

6. **Monitoraggio (facoltativo).** Imposta `NOCT_MONITORING_TOKEN` (almeno 32 caratteri) e riavvia l'API. Senza il token,
   gli endpoint di monitoraggio rispondono `404`:

   ```bash
   curl -s -H "Authorization: Bearer $NOCT_MONITORING_TOKEN" http://127.0.0.1:8000/api/v1/monitor/status
   ```

   L'elenco completo degli endpoint e i template Zabbix sono in [Monitoraggio](12-monitoring.md).

## 3.11 Primi compiti dopo l'installazione

Esegui questi compiti nella prima sessione, prima di aprire l'istanza agli utenti:

1. Cambia la password del Super Admin nell'interfaccia. L'installer stampa una password generata.
2. Attiva l'MFA per l'account del Super Admin. Serve che il modulo `auth_mfa` sia attivo.
3. Controlla le impostazioni SMTP con un'email di prova. La prova va al tuo indirizzo ed è limitata a 5 richieste all'ora per utente.
4. Verifica che `NOCT_SECRETS_KEY` sia salvata fuori dal server, e che la destinazione del backup sia esterna.
5. Configura le impostazioni di piattaforma: modalità di registrazione, lingua predefinita, nomi di blog riservati e
   retention dell'audit. Vedi [Primo avvio](05-first-start.md) e [Dashboard di amministrazione](06-admin-dashboard.md).
6. In modalità solo, crea gli account collaboratore con `/admin/utenti/nuovo` se ti servono. Vedi
   [Modalità di deployment, 2.6](02-deployment-modes.md#26-collaboratori-e-lettori-in-modalità-solo).
7. Controlla i moduli. Attiva solo quelli che ti servono. Vedi [Moduli](08-modules.md).

## 3.12 Rimuovere un'installazione

| Metodo | Cosa fare | Cosa resta |
| --- | --- | --- |
| A, B, C (compose) | `podman compose down` ferma lo stack. `podman compose down -v` elimina anche i volumi. | I volumi restano dopo `down` senza `-v`. |
| D (Kustomize) | `kubectl delete -k k8s/` | I PersistentVolumeClaim e i loro dati restano. Eliminali a mano quando non ti servono più i dati. |
| E (Helm) | `helm uninstall notturni -n notturni` | I volume claim restano quando `persistence.keepOnUninstall` è `true` (predefinito). |
| F (VM) | Ferma e disabilita i servizi, rimuovi le unit, i binari e `/etc/notturni`, ed elimina il database | Prima fai il backup del database e dello storage. |

> **Attenzione:** Rimuovere un'installazione elimina i dati personali che la piattaforma conserva. Fai un backup finale
> prima di rimuovere un volume o eliminare un database. Vedi [Backup e ripristino](11-backup-and-restore.md).

## 3.13 Problemi di installazione

Qui sono elencati i problemi più comuni. La guida completa alla risoluzione dei problemi è in
[Risoluzione dei problemi](16-troubleshooting.md).

| Sintomo | Causa | Soluzione |
| --- | --- | --- |
| Il backend si chiude all'avvio con un messaggio sul JWT secret di esempio | `.env` è stato copiato da `.env.example` | Esegui `scripts/gen-env.sh`, oppure imposta `NOCT_JWT_SECRET` a `openssl rand -base64 48`. |
| Il Super Admin non viene creato | Password mancante o troppo corta, oppure una delle tre variabili `NOCT_SUPER_ADMIN_*` è vuota | Imposta tutte e tre le variabili e riavvia l'API. |
| Il login fallisce con errori su "username" | Il login usa l'email | Invia `email` nella richiesta di login. |
| Il worker non si avvia su platform | Il file di override manca nel comando | Usa `-f compose.yaml -f compose.platform.yaml --profile platform`. |
| `garage-bootstrap` mostra `Exited (0)` | Normale: viene eseguito una volta | Nessuna azione. |
| I pod restano in `ImagePullBackOff` su K3s | Il tag dell'immagine non è pubblicato, il pacchetto GHCR è privato, oppure l'immagine non è stata importata | Controlla il tag e la visibilità del pacchetto, oppure importa l'immagine compilata in locale. |
| Il browser non resta autenticato | `NOCT_SESSION_COOKIE_SECURE=true` su http, oppure l'origine manca in `NOCT_CORS_ORIGINS` | Usa https, oppure imposta il flag del cookie a `false` per una prova su http. |
| Immagini o avatar non si vedono | `NOCT_S3_PUBLIC_URL` o `NOCT_LOCAL_STORAGE_PUBLIC_URL` errati, oppure `/storage` non è instradato verso l'API | Correggi l'URL pubblico e la regola del proxy. |

---

Precedente: [2. Modalità di deployment](02-deployment-modes.md) · [Indice](../README.md) · [Successivo: 4. Configurazione](04-configuration.md)
