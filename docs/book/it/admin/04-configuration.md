# 4. Configurazione

Questo capitolo spiega come configurare un'istanza Notturni. La maggior parte delle impostazioni sono variabili
d'ambiente (`NOCT_*`). Alcune impostazioni possono anche essere salvate dal web dal Super Admin, e alcune diventano
attive senza riavvio. Il capitolo raggruppa le variabili per area, riporta le regole che le riguardano e mostra come
impostarle in modo sicuro.

La tabella di riferimento completa, con ogni variabile, il suo ambito e il suo valore predefinito esatto, è in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md). Questo capitolo non la ripete per intero. Usa il riferimento quando
ti serve una variabile che non è elencata qui. Il file di esempio è [.env.example](../../../../.env.example).
La corrispondenza tra ogni variabile e il valore Helm, divisa per ambito, è in
[docs/PARAMETERS.md](../../../PARAMETERS.md) (in inglese).

## Indice

- [4.1 Come viene caricata la configurazione](#41-come-viene-caricata-la-configurazione)
- [4.2 Identità dell'istanza](#42-identità-dellistanza)
- [4.3 Primo Super Admin](#43-primo-super-admin)
- [4.4 Segreti e sessioni](#44-segreti-e-sessioni)
- [4.5 Browser: CORS e frontend](#45-browser-cors-e-frontend)
- [4.6 Database](#46-database)
- [4.7 Bus dei messaggi e cache](#47-bus-dei-messaggi-e-cache)
- [4.8 Object storage](#48-object-storage)
- [4.9 Backup e audit](#49-backup-e-audit)
- [4.10 Email, moderazione e captcha](#410-email-moderazione-e-captcha)
- [4.11 Provider di identità esterni (SSO)](#411-provider-di-identità-esterni-sso)
- [4.12 Altri moduli](#412-altri-moduli)
- [4.13 Federazione e directory](#413-federazione-e-directory)
- [4.14 Monitoraggio e telemetria](#414-monitoraggio-e-telemetria)
- [4.15 Kubernetes, Helm e variabili solo per i test](#415-kubernetes-helm-e-variabili-solo-per-i-test)
- [4.16 Impostazioni web: precedenza, segreti e operazioni](#416-impostazioni-web-precedenza-segreti-e-operazioni)
- [4.17 Impostazioni che risiedono nel database](#417-impostazioni-che-risiedono-nel-database)
- [4.18 Rifiuti all'avvio](#418-rifiuti-allavvio)
- [4.19 Esempi](#419-esempi)
- [4.20 Checklist prima del go-live](#420-checklist-prima-del-go-live)

## 4.1 Come viene caricata la configurazione

### 4.1.1 Fonti e precedenza

| Fonte | Dove si trova | Letta da | Quando si applica |
| --- | --- | --- | --- |
| File `.env` | Radice del repository (compose), oppure `/etc/notturni/notturni.env` (VM) | Compose, `EnvironmentFile` di `systemd` | All'avvio del processo |
| Blocco `environment:` di compose | `compose.yaml`, `compose.platform.yaml` | Il container | All'avvio del container. Sovrascrive `.env` per i servizi che nomina. |
| ConfigMap Kubernetes | `k8s/configmap.yaml` (valori non sensibili) | I Deployment | All'avvio del pod. Una modifica richiede un riavvio del Deployment. |
| Secret Kubernetes | `k8s/secret.yaml` oppure il Secret indicato in Helm con `secrets.existingSecret` | Backend e worker tramite `envFrom` | All'avvio del pod |
| Values di Helm | `values.yaml` e il file che passi con `-f` | I template del chart | Al render |
| Database (`platform_config`, `instance_settings`, stato dei moduli) | Il database | L'API e il worker | Subito, oppure entro circa 5 secondi per le impostazioni dell'infrastruttura web |

Regole:

- **Un valore vuoto equivale a una variabile non impostata.** Per una variabile con un valore predefinito, un valore vuoto
  dà il predefinito. Per una variabile senza predefinito, dà "non configurata".
- **Una modifica ha effetto dopo il riavvio** del processo interessato. Cambia `.env` o la ConfigMap, poi riavvia il
  processo. Il frontend legge a runtime `NOCT_SITE_URL`, `NOCT_API_PUBLIC_URL` e `NOCT_SITE_NAME`, quindi un cambio di
  dominio non richiede una nuova build. Con compose, usa `podman compose up -d --force-recreate <servizio>`. Con
  Kubernetes, usa `kubectl rollout restart`.
- **Sovrascritture di compose.** Il file compose imposta alcune variabili ai nomi dei servizi interni (per esempio
  `NOCT_POSTGRES_HOST=postgres`). Questi valori prevalgono su `.env` per quel container.
- **Alcuni valori sono letti solo alla prima installazione.** L'elenco è in [4.17](#417-impostazioni-che-risiedono-nel-database).
  Cambiare la variabile in seguito non ha effetto.

### 4.1.2 Ambito di ogni variabile

Il riferimento marca ogni variabile con il suo ambito:

| Ambito | Significato |
| --- | --- |
| `core` | Letta dal codice di piattaforma (`crates/noct-core/src/config.rs`). |
| `auth`, `auth_mfa`, `auth_sso`, `backup`, `comments`, `newsletter`, `custom_domains`, `federation`, `directory`, `link_preview`, `git_sync`, `interests`, `garage`, `smtp-relay`, `s3-public`, `compose`, `frontend`, `noct-ctl` | Letta da quel modulo, o da quel componente. |

Una variabile appartiene a un solo modulo. Il modulo è attivo o inattivo a runtime. Un modulo inattivo non legge le sue
variabili, e le sue impostazioni web salvate non vengono applicate. Vedi [4.16](#416-impostazioni-web-precedenza-segreti-e-operazioni).

### 4.1.3 Variabili segrete

Una variabile marcata **Segreto** non deve essere committata, registrata nei log o mostrata in uno screenshot. In
Kubernetes va in un Secret. `scripts/gen-env.sh` genera valori casuali per i segreti che conosce. Il backend non scrive
mai un segreto nei propri log né nel registro di audit.

## 4.2 Identità dell'istanza

| Variabile | Predefinito | Cosa imposta |
| --- | --- | --- |
| `NOCT_INSTANCE_FQDN` | `notturni.eu` | Il dominio pubblico. È la base dei link nelle email, la base degli identificatori di federazione e il dominio email del sigillo di verifica. La mappa dei link lo usa per riconoscere i link tra post di questa istanza. Deve corrispondere a `NOCT_SITE_URL`. Usa un nome host senza porta. |
| `NOCT_SITE_SLUG` | `notturni` | Lo spazio dei nomi dei percorsi degli oggetti su S3. Usalo per tenere separate più installazioni su un solo bucket. Solo lettere minuscole, cifre e `-`. Esempio: `staging`. |
| `NOCT_DEPLOYMENT_MODE` | `platform` nel codice; `solo` in `.env.example` e nel chart Helm | `platform` (multiutente) o `solo` (un solo proprietario). Il frontend lo legge a runtime. Vedi [Modalità di deployment](02-deployment-modes.md). |
| `NOCT_SUBDOMAINS_ENABLED` | `true` | `true`: i blog sono serviti anche su `<slug>.<domain>`. `false`: solo indirizzi per percorso (`/<slug>`). L'API si limita a riportare questo flag. Il frontend cambia il proprio routing e la sua content security policy. `.env.example` imposta `false`. `k8s/configmap.yaml` imposta `true`. |
| `NOCT_REGISTRATION_MODE` | `open` | Il **primo** valore della modalità di registrazione: `open`, `invite` o `closed`. Cambialo in seguito in `/admin/impostazioni`. |
| `NOCT_DEFAULT_LOCALE` | `it` | La prima lingua dell'interfaccia: `it` o `en`. Cambiala in seguito in `/admin/impostazioni`. |
| `NOCT_DEFAULT_INTERESTS` | 16 interessi integrati | Lista JSON di interessi usata alla prima installazione. Un valore vuoto usa la lista predefinita. Esempio: `[{"key":"music","translations":{"it":"Musica","en":"Music"}}]`. |
| `NOCT_EXPERIMENTAL_FEATURES` | vuoto (tutto spento) | Lista separata da virgole di `wiki` e `docs`. Abilita la creazione di spazi di questi tipi. Spenta: la piattaforma offre solo blog, e l'API risponde `400` per gli altri tipi. Spegnere una funzione non elimina né nasconde gli spazi già creati. Un nome sconosciuto ferma l'avvio. Esempio: `wiki,docs`. |
| `NOCT_MODULES` | lista predefinita dei moduli | I moduli attivi alla **prima** installazione, separati da virgole. Dopo, vale lo stato nel database. Vedi [Moduli](08-modules.md). |
| `NOCT_BIND_ADDR` | `0.0.0.0:8000` | L'indirizzo di ascolto dell'API. Usa `127.0.0.1:8000` dietro un proxy sullo stesso host. |
| `NOCT_TRUSTED_PROXIES` | `1` | Il numero di proxy fidati davanti all'API. Imposta l'indirizzo del client usato per i rate limit, l'audit e la allowlist del monitor. Vedi [Architettura, 1.3.2](01-architecture.md#132-proxy-fidati-e-indirizzi-dei-client). |
| `NOCT_APP_ENV` | non impostata | Un'etichetta. La legge il frontend. Con `production`, l'URL predefinito del sito è `https://$NOCT_INSTANCE_FQDN`. Il backend non la legge. |

> **Attenzione:** `NOCT_TRUSTED_PROXIES=0` quando l'API è raggiungibile senza un proxy. Un valore superiore al numero
> reale di proxy permette a un client di scegliere il proprio indirizzo con `X-Forwarded-For`.

## 4.3 Primo Super Admin

Il Super Admin viene creato all'avvio dell'API, se non esiste. La creazione è idempotente: un secondo avvio non fa nulla.

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_SUPER_ADMIN_USERNAME` | non impostata | Lo username del Super Admin. Se manca una delle tre variabili, la creazione è disattivata. |
| `NOCT_SUPER_ADMIN_EMAIL` | non impostata | L'indirizzo email. Il login usa questo indirizzo. |
| `NOCT_SUPER_ADMIN_PASSWORD` | non impostata | **Segreto.** Il backend rifiuta il segnaposto di `.env.example`. Usa un valore generato: `scripts/gen-env.sh` ne scrive uno. |

Esempio in `.env`:

```dotenv
NOCT_SUPER_ADMIN_USERNAME=superadmin
NOCT_SUPER_ADMIN_EMAIL=admin@example.com
NOCT_SUPER_ADMIN_PASSWORD=<generata da gen-env.sh>
```

Cambia la password del Super Admin nell'interfaccia dopo il primo accesso.

> **Nota:** In modalità solo, anche la prima registrazione diventa Super Admin.

## 4.4 Segreti e sessioni

### 4.4.1 Chiavi di firma e di cifratura

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_JWT_SECRET` | nessuno (**obbligatorio**) | **Segreto.** Firma gli access token, i codici monouso derivati e i link firmati. Almeno 32 byte casuali. Il backend rifiuta i valori corti e il segnaposto. Genera con: `openssl rand -base64 48`. |
| `NOCT_SECRETS_KEY` | derivata da `NOCT_JWT_SECRET` | **Segreto.** La chiave dedicata che cifra a riposo i segreti TOTP, le credenziali Git (token e chiavi SSH) e ogni segreto salvato dal web. È obbligatoria prima di salvare qualsiasi impostazione web (senza di essa l'API risponde `409`). Almeno 32 caratteri. Genera con: `openssl rand -base64 32`. |
| `NOCT_SECRETS_SALT` | non impostata | **Segreto.** Un salt opzionale della chiave dedicata. Almeno 16 caratteri. Funziona solo insieme a `NOCT_SECRETS_KEY`; senza la chiave, l'avvio fallisce. La chiave viene derivata dal salt con HKDF-SHA256. Conservalo insieme alla chiave. |

Leggi con attenzione quanto segue prima di impostare queste chiavi:

- **Se `NOCT_SECRETS_KEY` è vuota**, i valori TOTP e Git usano una chiave derivata da `NOCT_JWT_SECRET`. Ruotare il JWT
  secret rende illeggibili quei valori. Imposta `NOCT_SECRETS_KEY` su ogni istanza di produzione.
- **Cambiare o rimuovere `NOCT_SECRETS_KEY` rende illeggibili i valori cifrati.** Le impostazioni web segnalano
  `problem: secrets_unreadable`. Non esiste un comando di rotazione. Ripristina la chiave precedente, oppure elimina la
  sezione e inserisci di nuovo i suoi segreti.
- **Cambiare o rimuovere `NOCT_SECRETS_SALT`** ha effetti in quattro punti. Una riga `storage` salata ferma l'API e il
  worker all'avvio (codice di uscita `1`). Le altre sezioni salate segnalano `secrets_unreadable`. I segreti TOTP cifrati
  con il salt non si possono leggere: la route di verifica MFA risponde `500`, e il log riporta
  `segreto TOTP illeggibile`. I valori cifrati prima che il salt fosse impostato continuano a funzionare.
- **Aggiungere il salt non ricifra i valori salvati.** Un salvataggio identico non scrive nulla. Per cifrare un valore con
  il salt, cambialo, oppure elimina la sua sezione e salvala di nuovo.
- **Conserva una copia di entrambe le chiavi fuori dal database e fuori dal server.** Un dump del database contiene i
  valori cifrati. Un dump conservato insieme alla chiave non è protetto.

### 4.4.2 Durata di token e sessioni

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES` | `15` | Durata dell'access token. |
| `NOCT_JWT_REFRESH_TOKEN_TTL_DAYS` | `30` | Durata del refresh token (cookie di sessione). Il refresh token ruota a ogni uso. |

Un reset della password revoca ogni sessione attiva. Un reset da `noct-ctl user reset-password` invalida anche gli access
token già emessi. Un access token emesso nello stesso secondo del reset resta valido fino alla scadenza, perché il
confronto usa i secondi.

### 4.4.3 Cookie di sessione

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_SESSION_COOKIE_SECURE` | `true` | L'attributo `Secure` del cookie di refresh. Usa `false` solo per lo sviluppo su http. |
| `NOCT_SESSION_COOKIE_SAMESITE` | `lax` | L'attributo `SameSite`. |
| `NOCT_SESSION_COOKIE_DOMAIN` | non impostata | Impostala solo quando frontend e API condividono un dominio padre. Esempio: `.example.com`. |

> **Attenzione:** Con `NOCT_SESSION_COOKIE_SECURE=true`, il browser non invia il cookie su http. Una prova su http
> richiede `false`.

### 4.4.4 Autenticazione a più fattori

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_MFA_DISABLE_REQUIRES_CODE` | `true` | Disattivare l'MFA richiede un codice valido. Con `false`, vale il comportamento precedente, **tranne per `super_admin`**, che richiede sempre il codice. |

## 4.5 Browser: CORS e frontend

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_CORS_ORIGINS` | `http://localhost:3000` | Lista separata da virgole delle origini autorizzate a chiamare l'API da un browser. Elenca ogni origine da cui viene servito il frontend. Un'origine non elencata non riceve né la risposta né il cookie. Esempio: `https://example.com`. |
| `NOCT_CORS_ORIGIN_REGEX` | non impostata | Un'espressione regolare per i sottodomini di ogni blog. Corrisponde all'intera origine. Esempio: `https://([a-z0-9-]+\.)?example\.com`. In un `EnvironmentFile` di systemd, scrivi `[.]` al posto di `\.`. |
| `NOCT_FRONTEND_REVALIDATE_URL` | non impostata | L'URL che l'API chiama per aggiornare la cache del frontend dopo una modifica, per esempio `http://frontend:3000/api/revalidate`. Vuoto: la cache del frontend è basata solo sul tempo. |
| `NOCT_REVALIDATE_SECRET` | non impostata | **Segreto.** Il segreto condiviso della chiamata di revalidazione. Deve essere uguale in API e frontend. Genera con: `openssl rand -hex 24`. |
| `NOCT_BACKEND_INTERNAL_URL` | `NEXT_PUBLIC_API_URL`, poi `http://localhost:8000` | Solo frontend. L'URL dell'API per il rendering lato server. Usa il nome interno del servizio (`http://backend:8000` con compose), così le richieste del server restano dentro il cluster o l'host. |
| `NOCT_SITE_NAME` | `Notturni` nel frontend; non impostata nell'API | Il nome della piattaforma nell'intestazione, nella pagina di login, nella dashboard, nei titoli, nel feed e nel manifest. Il nome salvato in `/admin/seo` ha la precedenza nel frontend. L'API lo usa per il titolo del blog principale in modalità solo, e ne deriva lo slug. Se è vuota, si usa lo username del proprietario. |
| `NOCT_SITE_URL` | `https://$NOCT_INSTANCE_FQDN` con `NOCT_APP_ENV=production`; altrimenti `NEXT_PUBLIC_SITE_URL`, poi `http://localhost:3000` | Solo frontend. L'URL pubblico del sito. Serve per i link canonici, la sitemap, i sottodomini dei blog e la content security policy. Letto a runtime. |
| `NOCT_API_PUBLIC_URL` | `NEXT_PUBLIC_API_URL`, poi l'URL del sito | Solo frontend. L'URL dell'API che usa il browser. Vuoto: stessa origine del sito, che è il caso normale dietro il proxy. Letto a runtime. |
| `NEXT_PUBLIC_API_URL`, `NEXT_PUBLIC_SITE_URL` | vuote | Argomenti di build del frontend per lo sviluppo locale. Sono incorporati nel bundle. In produzione, usa le variabili `NOCT_*`: hanno effetto senza una nuova build. |

> **Nota:** `NOCT_SITE_URL` e `NOCT_API_PUBLIC_URL` sono letti a runtime dal frontend. Un cambio di dominio richiede solo
> un riavvio del frontend.

## 4.6 Database

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_DATABASE_URL` | nessuno | Un unico URL di connessione. Sovrascrive le variabili separate. Esempio: `postgres://notturni:<password>@postgres:5432/notturni`. Obbligatoria, a meno che non siano impostate le quattro variabili `NOCT_POSTGRES_*`. |
| `NOCT_POSTGRES_USER` | nessuno | L'utente del database. |
| `NOCT_POSTGRES_PASSWORD` | vuota | **Segreto.** La password del database. |
| `NOCT_POSTGRES_DB` | nessuno | Il nome del database. |
| `NOCT_POSTGRES_HOST` | `localhost` | L'host. Con compose, `postgres`. |
| `NOCT_POSTGRES_PORT` | `5432` | La porta. |
| `NOCT_AUTO_MIGRATE` | `true` | Applica all'avvio dell'API le migrazioni dei moduli attivi, sotto un advisory lock di PostgreSQL. `false`: applicale con `noct-ctl migrate apply`. I manifest del worker impostano `false`. |

Esempio, con le variabili separate:

```dotenv
NOCT_POSTGRES_HOST=127.0.0.1
NOCT_POSTGRES_USER=notturni
NOCT_POSTGRES_PASSWORD=<generata>
NOCT_POSTGRES_DB=notturni
```

Crea il ruolo e il database su una VM con:

```bash
sudo -u postgres psql -c "CREATE ROLE notturni LOGIN PASSWORD '<generata>'"
sudo -u postgres psql -c "CREATE DATABASE notturni OWNER notturni"
```

È richiesto PostgreSQL 16 o successivo. La CI esegue i test su PostgreSQL 16, 17 e 18. L'applicazione non richiede
estensioni né un ruolo superuser.

## 4.7 Bus dei messaggi e cache

### 4.7.1 Bus dei messaggi

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_NATS_URL` | non impostata (bus in memoria) | NATS JetStream per eventi e job. Vuoto: il bus in memoria, per lo sviluppo o la modalità solo. Con NATS, i consumer girano in `noct-worker`. Esempio: `nats://nats:4222`. |
| `NOCT_NATS_PREFIX` | `noct` | Il prefisso degli stream e dei subject. |
| `NOCT_WORKER_INLINE` | `true` senza NATS; `false` con NATS | Esegue i consumer dentro il processo dell'API. Impostala in modo esplicito solo se ti serve una disposizione diversa. |

L'avvio sul bus in memoria ha i limiti descritti in [Architettura, 1.5.2](01-architecture.md#152-bus-in-memoria-solo).

### 4.7.2 Cache e rate limit

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_REDIS_URL` | non impostata | Un unico URL Redis. Sovrascrive host e porta. Esempio: `redis://redis:6379/0`. |
| `NOCT_REDIS_HOST` | non impostato (cache in memoria) | L'host Redis. Vuoto: cache e rate limit sono in memoria, per processo. |
| `NOCT_REDIS_PORT` | `6379` | La porta. |
| `NOCT_REDIS_DB` | `0` | Il numero del database. |

Redis contiene i contatori dei rate limit, la cache e i lock. Con più repliche dell'API, usa Redis perché i limiti siano
condivisi. Per la registrazione dei lettori, se Redis non risponde, i limiti non vengono applicati (fail open).

## 4.8 Object storage

### 4.8.1 Scelta del backend

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_STORAGE_BACKEND` | `localstorage` | `s3` (Garage, AWS S3, Cloudflare R2 e altri servizi compatibili S3) oppure `localstorage` (filesystem, servito dall'API sotto `/storage`). Un'impostazione web salvata (`storage`) sostituisce l'intero gruppo S3, inclusa questa variabile. |

### 4.8.2 Impostazioni S3

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_S3_ENDPOINT_URL` | nessuno (obbligatoria con `s3`) | L'endpoint dell'API S3. Non è mai fisso nel codice. Le impostazioni web accettano `https`, oppure `http` solo per `localhost` o la stessa origine. Esempio: `http://garage:3900`. |
| `NOCT_S3_PUBLIC_URL` | nessuno (obbligatoria con `s3`) | L'URL pubblico degli oggetti (avatar e file multimediali), servito dal proxy `s3-public` o da una CDN. Su AWS S3 è diverso dall'endpoint. Esempio: `https://media.example.com`. |
| `NOCT_S3_REGION` | non impostata | La regione. Garage la verifica: deve corrispondere a `s3_region` in `garage/garage.toml` (`garage`). |
| `NOCT_S3_ACCESS_KEY_ID` | non impostata (catena di credenziali AWS) | L'ID della chiave di accesso. Con Garage: `GK` seguito da 24 caratteri esadecimali. |
| `NOCT_S3_SECRET_ACCESS_KEY` | non impostata | **Segreto.** Con Garage: 64 caratteri esadecimali. |
| `NOCT_S3_BUCKET_AVATARS` | `avatars` | Il bucket pubblico degli avatar. |
| `NOCT_S3_BUCKET_CONTENT` | `notturni-content` | Il bucket dei file multimediali inclusi nei post e della copia Markdown dei post. |
| `NOCT_S3_BUCKET_AUDIT` | `notturni-audit` | Il bucket privato degli archivi di audit. |
| `NOCT_S3_PUBLIC_ACCESS` | `website` | La modalità di esposizione pubblica dei bucket Garage. Usata solo da `compose.yaml`. |

Se `NOCT_S3_ACCESS_KEY_ID` e `NOCT_S3_SECRET_ACCESS_KEY` sono entrambe vuote, si applica la catena di credenziali
predefinita dell'SDK AWS. Su AWS, significa un ruolo IAM.

### 4.8.3 Storage locale

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_LOCAL_STORAGE_BASE_PATH` | `./data/storage` (`/data/storage` nell'immagine) | La directory dei file. |
| `NOCT_LOCAL_STORAGE_PUBLIC_URL` | `http://localhost:8000/storage` | L'URL pubblico dello storage locale, **come lo raggiunge il browser**. Dietro un ingress, usa l'URL reale, per esempio `https://example.com/storage`. Il chart Helm lo ricava da `ingress.host`. Anche il frontend lo legge, per consentire l'origine nella content security policy. |

Sono serviti solo i bucket `avatars` e `content`. L'archivio di audit non viene mai servito. Le risposte contengono
`X-Content-Type-Options: nosniff` e un header di cache.

> **Attenzione:** L'URL pubblico predefinito funziona solo su una macchina di sviluppo. Un'istanza pubblica con storage
> locale richiede `NOCT_LOCAL_STORAGE_PUBLIC_URL` impostata al suo indirizzo reale, e il proxy deve instradare `/storage`
> verso l'API.

### 4.8.4 Garage (object storage incluso)

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_GARAGE_RPC_SECRET` | nessuno (obbligatoria con Garage) | **Segreto.** Il segreto RPC di Garage: 64 caratteri esadecimali. Genera con: `openssl rand -hex 32`. |
| `NOCT_GARAGE_ADMIN_TOKEN` | nessuno (obbligatoria con Garage) | **Segreto.** Il token dell'API di amministrazione di Garage. La porta non viene pubblicata. Genera con: `openssl rand -base64 32`. |
| `NOCT_GARAGE_ADMIN_URL` | `http://garage:3903` | Usata da `noct-ctl garage-bootstrap`. Su una VM, usa `http://127.0.0.1:3903`. |
| `NOCT_GARAGE_NODE_CAPACITY_BYTES` | `1073741824` (1 GiB) | La capacità assegnata al nodo Garage al bootstrap. |
| `NOCT_GARAGE_WEB_UPSTREAM` | `garage:3902` | L'upstream del proxy `s3-public`. |

`noct-ctl garage-bootstrap` configura il layout di Garage, la chiave e i bucket. È idempotente. Il profilo compose
`platform` lo esegue come servizio `garage-bootstrap`.

## 4.9 Backup e audit

### 4.9.1 Backup esterno

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_BACKUP_S3_BUCKET` | non impostato (backup disattivato) | Il bucket dello storage **esterno**. Senza di esso, si conserva solo la copia Markdown dei post. Un'impostazione web salvata (`backup_s3`) sostituisce tutte le variabili `NOCT_BACKUP_S3_*`. |
| `NOCT_BACKUP_S3_ENDPOINT_URL` | non impostata | L'endpoint S3 esterno. Esempio: `https://s3.example.com`. |
| `NOCT_BACKUP_S3_REGION` | non impostata | La regione. Esempio: `eu-central-1`. |
| `NOCT_BACKUP_S3_ACCESS_KEY_ID` | non impostata | La chiave di accesso. |
| `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | non impostata | **Segreto.** |

Il modulo di backup (`backup`) esegue ogni giorno un `pg_dump` e replica i bucket su questa destinazione. Il binario
`pg_dump` arriva dal pacchetto `postgresql-client`, che l'immagine e la VM installano. Usa un provider esterno al
server, preferibilmente nell'UE. Il backup contiene dati personali. Vedi [Backup e ripristino](11-backup-and-restore.md).

### 4.9.2 Registro di audit

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_AUDIT_ARCHIVE_ENABLED` | `true` | Archivia in storage le settimane ISO completate del registro di audit prima che la retention le elimini. La retention in giorni si imposta in `/admin/impostazioni`. |
| `NOCT_AUDIT_RETENTION_DAYS` | — | Giorni nel database (7-3650). Se impostata vince sul valore del pannello (default 35), che diventa in sola lettura. |
| `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS` | — | Giorni degli archivi settimanali su storage (30-3650, mai meno del database). Se impostata vince sul valore del pannello (default 365). |

Il job di manutenzione dell'audit viene eseguito ogni giorno. Archivia le settimane completate, poi elimina i record più
vecchi della retention, senza mai superare l'ultima settimana archiviata. Per ripristinare una settimana archiviata, usa
`noct-ctl audit restore 2026w36`.

## 4.10 Email, moderazione e captcha

### 4.10.1 SMTP

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_SMTP_HOST` | non impostato (nessuna email inviata) | Il server SMTP per codici MFA, reset della password, codici di registrazione dei lettori, newsletter e digest. Vuoto: nessuna email viene inviata. Un'impostazione web salvata (`smtp`) sostituisce l'intero gruppo `NOCT_SMTP_*`. |
| `NOCT_SMTP_PORT` | `587` | La porta SMTP. |
| `NOCT_SMTP_USER` | non impostato | L'utente SMTP. |
| `NOCT_SMTP_PASSWORD` | non impostata | **Segreto.** |
| `NOCT_SMTP_USE_TLS` | `true` | `true`: TLS implicito sulla porta 465, STARTTLS obbligatorio sulle altre porte. `false`: in chiaro. Usa `false` solo per MailHog o un altro server di test locale. |
| `NOCT_SMTP_FROM_EMAIL` | `no-reply@notturni.eu` | L'indirizzo del mittente. Impostalo a un indirizzo del tuo dominio. |
| `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` | `false` | Consente che i server SMTP di blog e utenti siano su reti private. **Disattiva la protezione SSRF**: solo sviluppo e test. Non tocca l'SMTP globale. |

Ogni invio e ogni controllo di salute si ferma dopo 15 secondi. Senza SMTP, il reset della password deve usare
`noct-ctl user reset-password` (vedi [4.10.5](#4105-recupero-della-password-senza-smtp)).

Il dominio del mittente deve pubblicare i record SPF, DKIM e DMARC. Notturni non li verifica.

### 4.10.2 Relay SMTP (solo compose)

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_SMTP_RELAY_HOST` | non impostato (invio diretto) | Lo smarthost del servizio containerizzato `smtp-relay`. L'invio diretto richiede SPF, DKIM e un record DNS inverso corrispondente. |
| `NOCT_SMTP_RELAY_USERNAME` | non impostato | Le credenziali dello smarthost. |
| `NOCT_SMTP_RELAY_PASSWORD` | non impostata | **Segreto.** |

Avvia il relay con `podman compose --profile mail-relay up -d` quando lo usi.

### 4.10.3 Moderazione delle immagini

Richiede il modulo `image_moderation`. Impostare solo l'URL non classifica le immagini.

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_MODERATION_SERVICE_URL` | non impostato (nessuna classificazione) | L'URL del servizio di moderazione delle immagini. Esempio: `http://moderation:8100`. Vuoto, oppure il modulo `image_moderation` spento, significa che gli upload non vengono mai classificati. |

Il servizio opera in fail open: un errore del servizio non blocca mai un upload. Per le regole quando la moderazione è
spenta, vedi [4.10.6](#4106-moderazione-delle-immagini-spenta).

### 4.10.4 Captcha Turnstile

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_TURNSTILE_SITE_KEY` | non impostata | La chiave pubblica del sito di Cloudflare Turnstile. Il frontend la legge da `GET /api/v1/config`. Il widget dei commenti e il widget di registrazione dei lettori la richiedono, insieme al segreto. Un'impostazione web salvata (`turnstile`) sostituisce entrambe le chiavi Turnstile. |
| `NOCT_TURNSTILE_SECRET_KEY` | non impostata | **Segreto.** Letta a livello di piattaforma. La registrazione dei lettori la usa anche quando il modulo `comments` è spento. Senza di essa, non si può selezionare l'opzione "commenti aperti a tutti", e la registrazione dei lettori resta spenta. Può essere salvata anche dal web (solo scrittura). |
| `NOCT_TURNSTILE_VERIFY_URL` | l'endpoint di Cloudflare | Cambia solo nei test. |

Il backend verifica il captcha a ogni richiesta con il segreto. Il widget nel browser richiede la chiave del sito.

### 4.10.5 Recupero della password senza SMTP

Senza SMTP, nessuna email di reset esce dal server. Il recupero usa la shell del deployment:

```bash
printf '%s\n' "$NEW_PASSWORD" | podman compose exec -T backend noct-ctl user reset-password --email admin@example.com
printf '%s\n' "$NEW_PASSWORD" | kubectl -n notturni exec -i deploy/notturni-backend -- noct-ctl user reset-password --email admin@example.com
```

La password viene letta dalla prima riga dello standard input, mai da un argomento. Il comando imposta la password,
elimina ogni sessione e scrive l'evento di audit `admin.user_password_reset` (attore `system`, nessuna password nel
payload). Gli utenti sconosciuti o inattivi ricevono un errore generico. Gli account solo SSO vengono rifiutati.

### 4.10.6 Moderazione delle immagini spenta

Con `image_moderation` inattivo (predefinito della modalità solo), nessun upload viene classificato. `is_sensitive` resta `false`.

Gli autori contrassegnano le immagini a mano:

- i chip delle categorie nella libreria dei media;
- la finestra di avviso del contenuto per l'immagine di copertina (`cover_image_is_sensitive`, che funziona solo nella
  stessa richiesta che imposta un nuovo `cover_image_url`);
- il titolo `sensitive:<categoria>` su un'immagine inline.

Le pagine pubbliche sfocano un'immagine segnalata o con una categoria.

> **Attenzione:** Senza il servizio di moderazione, nulla filtra automaticamente le immagini sensibili. Ai sensi di GDPR
> e NIS2, sta all'operatore decidere se questo è accettabile per i contenuti ospitati. Indica nelle condizioni d'uso che
> gli autori devono contrassegnare le immagini sensibili. L'impostazione `moderation_threshold` è nascosta nella pagina di
> amministrazione finché il modulo è spento. La moderazione di post e commenti (segnalazioni, nascondi e mostra) non è
> toccata.

### 4.10.7 Registrazione dei lettori

La registrazione dei lettori esiste solo in modalità solo. Il suo interruttore è `reader_signup_enabled` in
`/admin/impostazioni`. Viene rifiutata finché non sono impostati SMTP, il segreto Turnstile e la chiave del sito
Turnstile. Vedi [Modalità di deployment, 2.6.2](02-deployment-modes.md#262-account-lettore). I limiti sono:

| Controllo | Limite |
| --- | --- |
| Richiesta di registrazione | 10 richieste ogni 10 minuti per indirizzo IP; 3 ogni 10 minuti per email |
| Verifica del codice | 20 ogni 10 minuti per indirizzo IP; 5 ogni 10 minuti per coppia email e IP |
| Codici errati | 50 codici errati chiudono una richiesta |

Il codice è di 6 cifre ed è valido per 30 minuti. Le registrazioni in attesa si conservano al massimo per 30 minuti e
vengono eliminate ogni 15 minuti.

## 4.11 Provider di identità esterni (SSO)

Richiede il modulo `auth_sso`. Il modulo `auth_sso` offre l'accesso con Google, Microsoft, GitHub e LinkedIn. Un
provider è attivo quando è impostato il suo client ID. L'URL base del redirect e l'URL del frontend si impostano solo
nell'ambiente.

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_OAUTH_REDIRECT_BASE_URL` | `http://localhost:8000` | L'origine pubblica dell'API. È la base del `redirect_uri` che registri presso ogni provider. Esempio: `https://example.com`. |
| `NOCT_FRONTEND_URL` | `http://localhost:3000` | L'origine del frontend. L'utente torna qui dopo il login. |
| `NOCT_OAUTH_GOOGLE_CLIENT_ID`, `NOCT_OAUTH_GOOGLE_CLIENT_SECRET` | vuote | Attiva Google quando impostate. Il secondo è un **segreto**. Impostazione web: `sso_google`. |
| `NOCT_OAUTH_MICROSOFT_CLIENT_ID`, `NOCT_OAUTH_MICROSOFT_CLIENT_SECRET` | vuote | Attiva Microsoft. Impostazione web: `sso_microsoft`. |
| `NOCT_OAUTH_GITHUB_CLIENT_ID`, `NOCT_OAUTH_GITHUB_CLIENT_SECRET` | vuote | Attiva GitHub. Impostazione web: `sso_github`. |
| `NOCT_OAUTH_LINKEDIN_CLIENT_ID`, `NOCT_OAUTH_LINKEDIN_CLIENT_SECRET` | vuote | Attiva LinkedIn. Impostazione web: `sso_linkedin`. |
| `NOCT_OAUTH_ENDPOINT_BASE` | vuota | Solo test e prove locali. Ogni endpoint del provider diventa `<base>/<provider>/...`. |

Registra l'indirizzo di callback presso ogni provider. Ha la forma
`<NOCT_OAUTH_REDIRECT_BASE_URL>/api/v1/auth/sso/<provider>/callback`. Controlla il percorso esatto in
[API.md](../../../API.md) prima di registrarlo presso un provider.

La SSO in modalità solo non crea mai account. In modalità platform, un login SSO la cui email corrisponde a un account
esistente richiede il secondo fattore di quell'account, se ne ha uno, prima che il nuovo provider venga collegato.

## 4.12 Altri moduli

| Variabile | Modulo | Predefinito | Note |
| --- | --- | --- | --- |
| `NOCT_DNS_SERVER` | `custom_domains`, `federation` | resolver di sistema | Il server DNS per i controlli TXT, come `ip` o `ip:port`. Esempio: `1.1.1.1:53`. |
| `NOCT_DNS_TIMEOUT_MS` | `custom_domains` | `5000` | Il timeout di una verifica di dominio. Le ricerche della federazione usano un timeout fisso di 5 secondi. |
| `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` | `link_preview` | `false` | Consente alle anteprime dei link di raggiungere le reti private. **Disattiva la protezione SSRF**: solo sviluppo. |
| `NOCT_GIT_SYNC_ALLOW_PRIVATE` | `git_sync` | `false` | Consente repository Git su host privati, e `file://`. **Disattiva la protezione SSRF**: solo sviluppo e test. |
| `NOCT_GIT_SYNC_GIT_BIN` | `git_sync` | `git` | L'eseguibile `git`. Presente nell'immagine. |
| `NOCT_GIT_SYNC_SSH_BIN` | `git_sync` | `ssh` | Il client SSH che usa `git`. Cambialo solo per un percorso non standard. |
| `NOCT_GIT_SYNC_KEYSCAN_BIN` | `git_sync` | `ssh-keyscan` | Lo scanner che rileva la chiave host SSH, che viene fissata in fase di configurazione. Cambialo solo per un percorso non standard. |

> **Attenzione:** Gli interruttori `*_ALLOW_PRIVATE` sono strumenti di sviluppo. In produzione restano `false`.

## 4.13 Federazione e directory

Richiede il modulo `federation` (e `directory` per il ruolo di autorità). Il modulo `federation` collega un'istanza ad
altre istanze. Il modulo `directory` è un'autorità che elenca le istanze di piattaforma. Entrambi sono spenti per
impostazione predefinita. Il riferimento completo, con le variabili della directory e le azioni del proprietario per la
directory ufficiale, è in [CONFIGURATION.md, Federazione](../../../CONFIGURATION.md#federation). Il funzionamento di
entrambi i moduli è in [Federazione e directory](15-federation-and-directory.md).

### 4.13.1 Federazione

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_FEDERATION_ALLOW_PRIVATE` | `false` | Consente indirizzi privati, `http` semplice e peer `host:port`. **Disattiva la protezione SSRF**: solo sviluppo e test. |
| `NOCT_FEDERATION_MAX_FANOUT` | `25` | Il massimo di peer a cui una ricerca federata chiede. I valori sono limitati da 0 a 25. `0` non invia alcuna ricerca. |
| `NOCT_FEDERATION_MAX_LINKS` | `10` | I link aperti di una piattaforma, in entrambe le direzioni. `0` non ne consente. Un valore non valido ferma l'avvio. |
| `NOCT_FEDERATION_MAX_PLATFORM_LINKS` | `5` | I link aperti di una piattaforma con altre piattaforme. |
| `NOCT_FEDERATION_MAX_SOLO_LINKS` | `5` | I link aperti di una piattaforma con istanze solo. |
| `NOCT_FEDERATION_MAX_JOINS` | `5` | Le piattaforme a cui un'istanza solo si unisce. |

Il modulo federation richiede `NOCT_SECRETS_KEY` (la sua chiave di istanza è cifrata con essa) e `NOCT_INSTANCE_FQDN`.
Senza una chiave dei segreti utilizzabile, il documento dell'istanza e le route delle chiavi di amministrazione
rispondono `409`.

Pubblica un record `TXT` su `_notturni-federation.<NOCT_INSTANCE_FQDN>` con il valore mostrato in
`/admin/federazione` (scheda Chiavi), oppure in `GET /api/v1/admin/federation/keys`. Usa un TTL basso quando prevedi una
rotazione della chiave. Il reverse proxy deve inoltrare l'header `Host` senza modifiche. I suoi log di accesso registrano
il testo della ricerca nella query string di `GET /api/v1/federation/search`. Disattiva il log della query per quel
percorso, oppure tieni i log brevi.

### 4.13.2 Directory

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_DIRECTORY_URL` | `https://directory.notturni.eu` | L'autorità della directory per la copia e la registrazione. Vuoto disattiva entrambe. Solo piattaforma. |
| `NOCT_DIRECTORY_REGISTER` | `false` | `true` inserisce questa piattaforma nella directory. Solo piattaforma. |
| `NOCT_DIRECTORY_DESCRIPTION` | vuota | La descrizione pubblica inviata con la registrazione, al massimo 300 caratteri. |
| `NOCT_DIRECTORY_LANGUAGES` | vuota | Tag di lingua separati da virgole inviati con la registrazione, al massimo 10. Esempio: `it,en`. |
| `NOCT_DIRECTORY_AUTHORITY_KEY` | vuota | Fissa la chiave pubblica dell'autorità (base64url senza padding). Una copia firmata con un'altra chiave viene rifiutata. |
| `NOCT_DIRECTORY_MAX_PER_DOMAIN` | `5` | Il massimo di voci per dominio registrabile. Solo autorità. |

## 4.14 Monitoraggio e telemetria

| Variabile | Predefinito | Note |
| --- | --- | --- |
| `NOCT_MONITORING_TOKEN` | non impostato (monitoraggio spento) | **Segreto.** Il bearer token di `/api/v1/monitor/*` e di `/metrics` del worker. Almeno 32 caratteri; il segnaposto viene rifiutato all'avvio. Non impostato: quegli endpoint rispondono `404`. Il valore non viene mai registrato nei log. Genera con: `openssl rand -hex 32`. |
| `NOCT_MONITORING_ALLOWED_CIDRS` | non impostata (nessuna restrizione) | CIDR separati da virgole autorizzati a chiamare gli endpoint di monitoraggio. Un client fuori dalla lista riceve `403`. Esempio: `192.168.0.0/16,10.0.0.0/8`. |
| `NOCT_LOG_FORMAT` | `text` | `text` o `json`. Un valore non valido ferma l'avvio. Usa `json` per i log shipper. |
| `NOCT_OTEL_ENDPOINT` | non impostato (nessuna traccia) | L'endpoint OTLP gRPC, per esempio `http://otel-collector:4317`. Un valore non valido viene registrato, e il processo parte senza tracce. |
| `NOCT_OTEL_SERVICE_NAME` | `noct-api` oppure `noct-worker` | Il `service.name` delle tracce. |
| `NOCT_OTEL_SAMPLE_RATIO` | `0.1` | La frazione di tracce radice campionate, da `0.0` a `1.0`. Un valore non valido ferma l'avvio. |
| `NOCT_WORKER_METRICS_ADDR` | non impostato (listener spento) | L'indirizzo del listener del worker: `GET /health` (senza autenticazione) e `GET /metrics` (bearer token). Esempio: `0.0.0.0:9464`. Non pubblicarlo mai tramite un ingress. |
| `NOCT_GRAFANA_ADMIN_PASSWORD` | nessuno, obbligatoria (solo compose) | La password dell'utente `admin` di Grafana, nel profilo `observability`. Non impostata o `admin`: Grafana termina all'avvio. Genera con: `openssl rand -hex 16`. |

Gli endpoint di monitoraggio verificano prima il token, poi la allowlist. L'indirizzo del client viene dal peer TCP,
oppure da `X-Forwarded-For` quando è impostato `NOCT_TRUSTED_PROXIES`. Gli endpoint e le metriche sono in
[Monitoraggio](12-monitoring.md) e [MONITORING.md](../../../MONITORING.md).

## 4.15 Kubernetes, Helm e variabili solo per i test

Queste variabili sono lette fuori dal processo del backend, oppure solo per i test. Un'installazione normale non le richiede.

| Variabile | Letta da | Predefinito | Note |
| --- | --- | --- | --- |
| `NOCT_CLOUDFLARE_API_TOKEN` | cert-manager (`k8s/cert-manager-issuer.yaml`, il chart Helm) | nessuno | Il token API di Cloudflare per il solver DNS-01 del certificato wildcard. Vive nel Secret di Kubernetes. Il backend non lo legge. |
| `NOCT_TEST_DATABASE_URL`, `NOCT_TEST_REDIS_URL`, `NOCT_TEST_NATS_URL`, `NOCT_TEST_S3_ENDPOINT` | `cargo test` | nessuno | Endpoint dei servizi di test. Vedi [BACKEND.md](../../../BACKEND.md#development). |
| `NOCT_HELM_BIN` | `cargo test` (`helm_chart.rs`) | `helm` | Il binario Helm per i test del chart. |

Il modulo `sandbox` legge le variabili `NOCT_SANDBOX_*` solo nei test. Non sono documentate qui.

## 4.16 Impostazioni web: precedenza, segreti e operazioni

Il Super Admin può salvare alcune impostazioni dell'infrastruttura dal web, in `/admin/impostazioni`. L'ambiente resta il
valore iniziale e il ripiego per quelle impostazioni.

### 4.16.1 Cosa si può impostare dal web

<!-- SCREENSHOT: Super Admin su /admin/impostazioni, la sezione SMTP delle impostazioni web e la finestra di step-up che chiede la password (e il codice MFA quando l'MFA è attiva) -->
<!-- ![Sezione SMTP con finestra di step-up](../../images/it/04-configuration-1.png) -->

| Sezione (nome per `noct-ctl`) | Sostituisce questo gruppo per intero | Chi modifica | Solo | Platform |
| --- | --- | --- | --- | --- |
| `smtp` | `NOCT_SMTP_*` (email globale) | Super Admin | Sì | Sì |
| `storage` (solo S3) | `NOCT_STORAGE_BACKEND`, `NOCT_S3_*`, `NOCT_S3_BUCKET_*` | Super Admin | Sì | Sì |
| `turnstile` | `NOCT_TURNSTILE_SITE_KEY`, `NOCT_TURNSTILE_SECRET_KEY` | Super Admin | Sì | Sì |
| `sso_google`, `sso_microsoft`, `sso_github`, `sso_linkedin` | `NOCT_OAUTH_<PROVIDER>_CLIENT_ID` e `_CLIENT_SECRET` | Super Admin | Sì | Sì |
| `backup_s3` | `NOCT_BACKUP_S3_*` | Super Admin | Sì | Sì |
| SMTP del tenant di un blog o di un utente | nessuno (nuove tabelle `newsletter_smtp_blog`, `newsletter_smtp_user`) | Proprietario del blog, oppure l'utente | Sì | Solo se `custom_smtp_allowed` è attivo (predefinito disattivato). `security = none` solo se `custom_smtp_plaintext_allowed` è attivo (predefinito disattivato). |

Queste non si possono impostare dal web. Restano nell'ambiente:

- `NOCT_LOCAL_STORAGE_*` (il percorso sul server e l'URL pubblico dello storage locale);
- l'URL di verifica di Turnstile;
- `NOCT_OAUTH_REDIRECT_BASE_URL` e `NOCT_FRONTEND_URL`;
- gli URL pubblici e ogni variabile che il processo richiede per avviarsi.

`NOCT_SECRETS_KEY` stessa non si imposta mai dal web.

### 4.16.2 Precedenza

- **Sezioni globali.** Una riga salvata sostituisce l'intero gruppo di variabili d'ambiente. Nessun campo viene unito con
  l'ambiente. Una password salvata non viene mai inviata a un host che proviene da un'altra fonte. Eliminare la riga
  (`DELETE` nell'API, oppure `noct-ctl settings reset`) riporta ai valori d'ambiente.
- **SMTP del tenant.** L'ordine è: la riga del blog, poi la riga utente del proprietario del blog, poi l'SMTP globale
  (riga web, poi `NOCT_SMTP_*`). Il ripiego scatta solo quando una riga è assente. Una riga del blog il cui autore non è
  più il proprietario viene ignorata. Una riga che non si può leggere (per esempio una password che non si può decifrare)
  fa fallire la campagna o la conferma. In quel caso non c'è ripiego.
- **Email dell'account** (reset della password, MFA, cambio email) e il digest usano sempre l'SMTP globale. Le conferme
  degli iscritti usano l'SMTP globale in piattaforma, e la cascata sopra in modalità solo.
- **Moduli disattivati.** Le variabili d'ambiente di un modulo disattivato (per esempio `auth_sso`, `comments`, `backup`)
  non vengono lette. L'API mostra `none`. Un valore salvato si applica quando il modulo è attivo.

### 4.16.3 Segreti nelle impostazioni web

- Ogni salvataggio di un'impostazione web richiede `NOCT_SECRETS_KEY`. Senza di essa, l'API risponde `409`. Vale anche per
  una sezione senza segreti. La chiave deve avere almeno 32 caratteri e non deve essere il segnaposto.
- Le impostazioni web usano **solo** `NOCT_SECRETS_KEY`. Non ripiegano mai su una chiave derivata da `NOCT_JWT_SECRET`.
- I segreti sono cifrati nel database (`instance_settings.secrets` e `password_sealed` nelle tabelle dei tenant). L'API
  non li restituisce mai. Riporta `password_set` o `secret_set`. I segreti non compaiono mai nei log né nel registro di audit.
- Un segreto salvato resta quando un salvataggio successivo lo omette, ma solo finché non cambia l'identità del record
  (host, porta, utente, endpoint, ID della chiave di accesso o client ID). Altrimenti il salvataggio viene rifiutato. Il
  segreto dell'ambiente non viene mai copiato nel record salvato.
- I valori cifrati usano il formato `enc:v2:`, legato alla loro sezione, al loro record e ai loro campi. Un segreto si apre
  solo nella riga per cui è stato salvato. Le righe nel formato più vecchio `enc:v1:` vengono rifiutate.
- Una riga modificata a mano mostra `secrets_unreadable`. Salvala di nuovo con il suo segreto.

### 4.16.4 Cambiare le chiavi

- **Cambiare o rimuovere `NOCT_SECRETS_KEY`** rende illeggibili i segreti salvati. Le sezioni coinvolte segnalano
  `problem: secrets_unreadable`. Non esiste un comando di rotazione. Rimetti la chiave, oppure elimina la sezione e
  inserisci di nuovo i segreti con `noct-ctl settings reset <sezione>`, che non richiede la chiave.
- **Salt**: vedi [4.4.1](#441-chiavi-di-firma-e-di-cifratura) per gli effetti di `NOCT_SECRETS_SALT`.
- **Perdere la chiave** significa perdere i segreti del web. Conserva una copia fuori dal database e fuori dal cluster.

### 4.16.5 Applicazione, errori e avvio

- L'API e il worker controllano la versione delle impostazioni ogni 5 secondi. Ricostruiscono lo storage e il mailer
  quando cambia. Non serve un riavvio. Le repliche possono applicare una modifica in momenti leggermente diversi, entro
  circa 5 secondi.
- Un ricaricamento fallito mantiene lo stato precedente, scrive `last_error` in `noct_module_state`, e riprova la stessa
  versione dopo 30 secondi. Una nuova versione viene provata subito.
- **Storage** che non si può usare all'avvio (una riga salvata illeggibile o non valida): il processo si ferma. Il log
  indica `noct-ctl settings reset storage`. Esegui il reset solo dopo aver verificato a cosa punta l'ambiente.
- **SMTP** che non si può usare all'avvio: il processo parte senza posta e registra un errore. Non ripiega mai su
  `NOCT_SMTP_*`.
- **Altre sezioni** (Turnstile, SSO, backup): una riga salvata che non si può leggere disattiva quella funzione. Non blocca
  l'avvio né il ricaricamento, e non c'è ripiego sull'ambiente.

### 4.16.6 Step-up per le modifiche

Salvare o eliminare le impostazioni globali di SMTP, storage, backup e SSO richiede uno step-up: la password e, quando
l'MFA è attiva, il codice MFA. L'interfaccia di amministrazione lo chiede in una finestra. Le route e i codici di errore
sono in [API.md](../../../API.md#step-up-authentication).

La protezione non è completa. Le impostazioni Turnstile non sono protette. Attivare e disattivare i moduli (tranne
`auth_mfa`) non è protetto. Un `super_admin` senza MFA può registrare un fattore da una sessione esistente.

### 4.16.7 Protezione per il cambio dello storage

`PUT` e `DELETE` sulla sezione `storage` rispondono `409` quando il database fa riferimento a file salvati, quando un bucket
contiene oggetti, o quando i bucket non si possono elencare. La modifica viene accettata solo quando:

- il backend resta `s3`;
- i tre nomi dei bucket e gli URL pubblici non cambiano;
- un marcatore scritto con ciascuno storage si può leggere con l'altro (per esempio dopo la rotazione di una credenziale
  verso un endpoint equivalente).

Nessun oggetto viene copiato e nessun URL salvato viene riscritto. Spostare i dati su un altro storage è un'operazione manuale.

### 4.16.8 Operazioni con `noct-ctl`

Esegui questi comandi dove `NOCT_DATABASE_URL` punta all'istanza:

```bash
podman compose exec backend noct-ctl settings show               # sezioni e presenza dei segreti; mai i valori
podman compose exec backend noct-ctl settings reset smtp         # torna a NOCT_SMTP_*
podman compose exec backend noct-ctl settings reset storage      # torna a NOCT_STORAGE_BACKEND e NOCT_S3_*
```

- `settings show` elenca ogni sezione, comprese le sezioni non salvate (mostrano l'ambiente). Non stampa mai un valore.
- `settings reset <sezione>` accetta `smtp`, `storage`, `turnstile`, `sso_google`, `sso_microsoft`, `sso_github`,
  `sso_linkedin` e `backup_s3`. Non richiede `NOCT_SECRETS_KEY`. Non controlla la protezione per il cambio dello storage,
  quindi usalo con attenzione su un'istanza che ha file. Non avvisa i processi in esecuzione. Leggono la nuova versione
  entro circa 5 secondi.
- `settings reset` scrive l'azione di audit `platform.settings_reset`.

Ogni modifica a un'impostazione web viene registrata nell'audit (`platform.*_settings_updated`, `_deleted`, `_tested` e
`_refused`). Il payload di audit contiene i nomi dei campi, mai i valori.

### 4.16.9 Operazioni SMTP

- **Porta e TLS.** Per l'SMTP globale (web o ambiente), il modulo web accetta qualsiasi porta da 1 a 65535. Con
  `NOCT_SMTP_USE_TLS=true`, la porta 465 usa il TLS implicito e le altre porte richiedono STARTTLS. Per l'SMTP del tenant,
  sono accettate solo le porte 25, 465, 587 e 2525. TLS o STARTTLS è obbligatorio, e l'host deve essere un nome di dominio
  (IDN in punycode, senza punto finale).
- **Test.** `POST .../smtp/test` invia un messaggio all'indirizzo del chiamante. È limitato a 5 richieste all'ora per utente.
- **I controlli SSRF** vengono eseguiti al salvataggio e al test. Il mailer a runtime risolve di nuovo l'host salvato a ogni
  invio. Per l'SMTP globale, un nome che si risolve in un indirizzo privato dopo il controllo non viene bloccato. L'SMTP del
  tenant fissa l'indirizzo per ogni job.

## 4.17 Impostazioni che risiedono nel database

Alcuni valori arrivano dall'ambiente solo alla prima installazione. Dopo, risiedono nel database, e li cambi senza riavvio:

| Impostazione | Dove cambiarla | Variabile d'ambiente (solo prima installazione) |
| --- | --- | --- |
| Modalità di registrazione | `/admin/impostazioni` | `NOCT_REGISTRATION_MODE` |
| Lingua predefinita dell'interfaccia | `/admin/impostazioni` | `NOCT_DEFAULT_LOCALE` |
| Retention dell'audit | `/admin/impostazioni` | nessuna |
| Moduli attivi | L'API di amministrazione `POST /api/v1/admin/modules/{name}/enable` e `.../disable` (Super Admin). Nessuna pagina nella dashboard. | `NOCT_MODULES` |
| Interessi predefiniti | `/admin/impostazioni` | `NOCT_DEFAULT_INTERESTS` |

Cambiare la variabile d'ambiente dopo la prima installazione **non** ha effetto su questi valori.

Le impostazioni dell'infrastruttura web (SMTP, storage, Turnstile, SSO, backup) sono in [4.16](#416-impostazioni-web-precedenza-segreti-e-operazioni).

## 4.18 Rifiuti all'avvio

Il backend si ferma all'avvio, oppure rifiuta di eseguire una funzione, quando un valore non è sicuro o non è valido. La
tabella elenca i rifiuti. Leggi il log del processo per vedere il messaggio.

| Condizione | Risultato |
| --- | --- |
| `NOCT_JWT_SECRET` è il segnaposto di `.env.example`, oppure è più corta di 32 byte | L'avvio si ferma. |
| `NOCT_SUPER_ADMIN_PASSWORD` è il segnaposto | Il Super Admin non viene creato. |
| `NOCT_MONITORING_TOKEN` è più corto di 32 caratteri, oppure è il segnaposto | L'avvio si ferma. |
| `NOCT_LOG_FORMAT` non è `text` o `json` | L'avvio si ferma. |
| `NOCT_OTEL_SAMPLE_RATIO` è fuori da `0.0` a `1.0` | L'avvio si ferma. |
| `NOCT_EXPERIMENTAL_FEATURES` contiene un nome sconosciuto | L'avvio si ferma. |
| `NOCT_FEDERATION_MAX_LINKS` non è valido | L'avvio si ferma. |
| `NOCT_SECRETS_SALT` è impostato senza una `NOCT_SECRETS_KEY` utilizzabile | L'avvio si ferma. |
| `NOCT_OTEL_ENDPOINT` non è valido | Il processo parte senza tracce, e l'errore viene registrato. |
| Una riga `storage` salvata non è leggibile o non è valida | L'API e il worker si fermano, e il log indica `noct-ctl settings reset storage`. |
| Una riga `smtp` salvata non è utilizzabile | Il processo parte senza posta, e registra un errore. |
| Un'impostazione web viene salvata senza `NOCT_SECRETS_KEY` | Il salvataggio viene rifiutato (`409`). |

## 4.19 Esempi

### 4.19.1 Solo, lean (valori predefiniti di `.env.example`)

```dotenv
NOCT_DEPLOYMENT_MODE=solo
NOCT_SUBDOMAINS_ENABLED=false
NOCT_STORAGE_BACKEND=localstorage
NOCT_LOCAL_STORAGE_PUBLIC_URL=https://example.com/storage
# nessuna variabile di Redis, NATS, moderazione o S3
# NOCT_MODULES senza image_moderation
```

### 4.19.2 Sviluppo locale, tutto in memoria

Nessun servizio esterno è in esecuzione. L'API usa il bus e la cache in memoria.

```dotenv
NOCT_POSTGRES_USER=admin
NOCT_POSTGRES_PASSWORD=foo
NOCT_POSTGRES_DB=notturni
NOCT_JWT_SECRET=<openssl rand -base64 48>
NOCT_STORAGE_BACKEND=localstorage
NOCT_SESSION_COOKIE_SECURE=false
```

### 4.19.3 Platform su un host, pubblico

```dotenv
NOCT_DEPLOYMENT_MODE=platform
NOCT_INSTANCE_FQDN=example.com
NOCT_SUBDOMAINS_ENABLED=true
NOCT_CORS_ORIGINS=https://example.com
NOCT_CORS_ORIGIN_REGEX=https://([a-z0-9-]+[.])?example[.]com
NOCT_SESSION_COOKIE_SECURE=true
NOCT_TRUSTED_PROXIES=1
NOCT_SECRETS_KEY=<openssl rand -base64 32>
NOCT_NATS_URL=nats://nats:4222
NOCT_REDIS_URL=redis://redis:6379/0
NOCT_STORAGE_BACKEND=s3
NOCT_S3_ENDPOINT_URL=http://garage:3900
NOCT_S3_PUBLIC_URL=https://s3.example.com
NOCT_S3_REGION=garage
NOCT_SMTP_HOST=smtp.example.com
NOCT_SMTP_USE_TLS=true
NOCT_SMTP_FROM_EMAIL=no-reply@example.com
NOCT_MODERATION_SERVICE_URL=http://moderation:8100
NOCT_BACKUP_S3_BUCKET=notturni-backup
NOCT_BACKUP_S3_ENDPOINT_URL=https://s3.provider.example
NOCT_BACKUP_S3_REGION=eu-central-1
```

L'endpoint di backup deve essere un provider esterno. Sostituisci i valori di esempio con quelli reali.

### 4.19.4 Produzione su K3s

Nel Secret (`k8s/secret.yaml`): `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY`, `NOCT_POSTGRES_PASSWORD`,
`NOCT_S3_ACCESS_KEY_ID`, `NOCT_S3_SECRET_ACCESS_KEY`, `NOCT_GARAGE_RPC_SECRET`, `NOCT_GARAGE_ADMIN_TOKEN`,
`NOCT_SUPER_ADMIN_PASSWORD`, `NOCT_CLOUDFLARE_API_TOKEN`, e le credenziali SMTP e di backup.

Nella ConfigMap (`k8s/configmap.yaml`): `NOCT_INSTANCE_FQDN`, `NOCT_CORS_ORIGINS`, `NOCT_CORS_ORIGIN_REGEX`,
`NOCT_OAUTH_REDIRECT_BASE_URL`, `NOCT_S3_PUBLIC_URL`, i valori `NOCT_SMTP_*`, `NOCT_TURNSTILE_SITE_KEY` e i valori
`NOCT_BACKUP_S3_*` che puntano a un provider realmente esterno.

Applica le modifiche con `kubectl apply -k k8s/` e riavvia i Deployment che leggono i valori cambiati. Vedi
[Installazione, 3.7](03-installation.md#37-metodo-d-k3s-con-i-manifest-kustomize).

### 4.19.5 Valori in Helm

I values di Helm impostano le stesse variabili tramite il chart. Per esempio, `ingress.host`, `mode`, `smtp.host` e
`secrets.existingSecret` sono valori del chart. Il riferimento dei values è in [HELM.md, sezione 4](../../../HELM.md#4-values-reference).

## 4.20 Checklist prima del go-live

Prima di aprire l'istanza agli utenti, controlla ogni voce:

1. `NOCT_INSTANCE_FQDN` e `NOCT_SITE_URL` indicano lo stesso host pubblico.
2. `NOCT_CORS_ORIGINS` elenca l'origine del frontend. La regex corrisponde ai sottodomini dei blog, se li usi.
3. `NOCT_SESSION_COOKIE_SECURE=true` e il sito usa https.
4. `NOCT_TRUSTED_PROXIES` corrisponde al numero di proxy davanti all'API.
5. `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY` e la password del Super Admin sono casuali, e non sono i segnaposto.
6. Una copia di `NOCT_SECRETS_KEY` (e di `NOCT_SECRETS_SALT`, se impostato) è conservata fuori dal database e dal server.
7. L'SMTP funziona: un'email di prova arriva. Il dominio del mittente ha SPF, DKIM e DMARC.
8. `NOCT_BACKUP_S3_*` punta a un provider esterno, e un backup è stato eseguito.
9. La porta dell'API e la porta delle metriche del worker non sono raggiungibili da Internet. Le porte di PostgreSQL, Redis e NATS non sono pubblicate.
10. `NOCT_MONITORING_TOKEN` è impostato se usi gli endpoint di monitoraggio. `ALLOWED_CIDRS` li limita.
11. `NOCT_LOCAL_STORAGE_PUBLIC_URL` (storage locale) oppure `NOCT_S3_PUBLIC_URL` (S3) è un URL reale che il browser può raggiungere.
12. `NOCT_EXPERIMENTAL_FEATURES` è vuota, a meno che tu non abbia scelto di offrire spazi wiki o docs.
13. Ogni interruttore `*_ALLOW_PRIVATE` è `false`.
14. I moduli che ti servono sono attivi, e quelli che non ti servono sono spenti. Vedi [Moduli](08-modules.md).

---

Precedente: [3. Installazione](03-installation.md) · [Indice](../README.md) · [Successivo: 5. Primo avvio](05-first-start.md)
