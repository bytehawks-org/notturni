# 8. Moduli

Notturni è diviso in crate core e moduli opzionali. I crate core sono sempre attivi. Ogni modulo opzionale
aggiunge una funzione: route, job schedulati, consumer di eventi, tabelle del database e impostazioni. Un
amministratore può spegnere un modulo. L'istanza smette allora di servire le sue route e di eseguire i suoi job,
e i suoi dati restano nel database.

Questo capitolo elenca i moduli e spiega come funziona l'interruttore. Per ogni modulo opzionale fornisce lo scopo, lo stato
predefinito, le dipendenze, le impostazioni, le route principali e l'effetto dello spegnimento. Il Super Admin attiva e
disattiva i moduli dalla pagina `/admin/moduli` o con l'API di amministrazione (vedi 8.3).

La matrice dei moduli (core e opzionali, dipendenze, letture tra moduli, schermate nascoste) è in
[docs/MODULES.md](../../../MODULES.md) (in inglese). La priorità proposta di ogni modulo per il primo rilascio è in
[docs/RELEASE_PLAN.md](../../../RELEASE_PLAN.md).

## Indice

- [8.1 Moduli core e opzionali](#81-moduli-core-e-opzionali)
- [8.2 Come si decide l'insieme attivo](#82-come-si-decide-linsieme-attivo)
- [8.3 Attiva o disattiva un modulo](#83-attiva-o-disattiva-un-modulo)
- [8.4 Dipendenze](#84-dipendenze)
- [8.5 Effetti dello spegnimento di un modulo](#85-effetti-dello-spegnimento-di-un-modulo)
- [8.6 Riferimento dei moduli](#86-riferimento-dei-moduli)
  - [8.6.1 `auth_mfa`](#861-auth_mfa) · [8.6.2 `auth_sso`](#862-auth_sso) · [8.6.3 `backup`](#863-backup)
  - [8.6.4 `branding`](#864-branding) · [8.6.5 `comments`](#865-comments) · [8.6.6 `custom_domains`](#866-custom_domains)
  - [8.6.7 `custom_fields`](#867-custom_fields)
  - [8.6.8 `directory`](#868-directory) · [8.6.9 `discovery`](#869-discovery) · [8.6.10 `export`](#8610-export) · [8.6.11 `federation`](#8611-federation)
  - [8.6.12 `fragments`](#8612-fragments) · [8.6.13 `gdpr`](#8613-gdpr) · [8.6.14 `git_sync`](#8614-git_sync)
  - [8.6.15 `graph`](#8615-graph) · [8.6.16 `image_moderation`](#8616-image_moderation) · [8.6.17 `import`](#8617-import) · [8.6.18 `interests`](#8618-interests)
  - [8.6.19 `layouts`](#8619-layouts) · [8.6.20 `legal`](#8620-legal) · [8.6.21 `link_preview`](#8621-link_preview) · [8.6.22 `newsletter`](#8622-newsletter)
  - [8.6.23 `notes`](#8623-notes) · [8.6.24 `pages`](#8624-pages) · [8.6.25 `publications`](#8625-publications)
  - [8.6.26 `reports`](#8626-reports) · [8.6.27 `sandbox`](#8627-sandbox) · [8.6.28 `snippets`](#8628-snippets)
  - [8.6.29 `taxonomy`](#8629-taxonomy) · [8.6.30 `wiki`](#8630-wiki)
- [8.7 Attività comuni](#87-attività-comuni)

## 8.1 Moduli core e opzionali

I **crate core** sono sempre attivi. Non si possono spegnere. Una richiesta di disattivazione di uno di essi restituisce HTTP 400
con il messaggio `Un modulo core è sempre attivo e non si può disattivare.`

| Crate core | Ruolo |
| --- | --- |
| `admin` | API di amministrazione e sezioni dell'area admin |
| `audit` | Registro di audit e la sua conservazione |
| `auth` | Accesso, sessioni, registrazione e bootstrap del Super Admin |
| `blogs` | Spazi |
| `events` | Invio degli eventi e coda dei job |
| `media` | Caricamento e storage dei file |
| `platform` | Impostazioni di piattaforma (`platform_config`) |
| `posts` | Post |
| `profiles` | Profili pubblici |
| `users` | Account e ruoli |

I **moduli opzionali** si trovano sotto `modules/`. Sono 30 (29 moduli di prodotto e il banco di prova `sandbox`), tutti alla versione 0.3.31. Ognuno ha un file
`module.toml`. Il file dichiara il nome del modulo, `kind = "optional"`, `default_enabled`, la lista `requires`,
le chiavi di configurazione (con le loro variabili d'ambiente), i job, gli eventi e gli hook di ciclo di vita. Il modulo
`modules/sandbox` è un banco di prova e non è una funzione del prodotto.

Tre moduli opzionali sono spenti di default: `directory`, `federation` e `sandbox`. Gli altri 27 moduli opzionali sono
accesi di default.

## 8.2 Come si decide l'insieme attivo

Quattro fonti determinano l'insieme attivo. Le liste fissate dall'operatore (punto 0) hanno sempre la precedenza.
Per gli altri moduli, dopo il primo avvio, vale la tabella del database.

0. **`NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED` a ogni avvio** (Helm: `modulesEnabled` / `modulesDisabled`).
   Sono due liste di moduli opzionali, separati da virgola. A ogni avvio il backend scrive questi moduli in
   `noct_modules`, sopra il valore salvato dal web, e le altre repliche si allineano entro pochi secondi. Le dipendenze
   seguono le liste. Un modulo richiesto da un modulo della prima lista si attiva. Un modulo che richiede un modulo della
   seconda lista si spegne. Questi moduli risultano `locked: true` in `GET /api/v1/admin/modules`. In `/admin/moduli` il
   loro interruttore è disattivato, e `enable`/`disable` risponde `409`. Questi casi bloccano l'avvio con un messaggio chiaro:
   un nome presente in entrambe le liste, un nome sconosciuto, un modulo core in `NOCT_MODULES_DISABLED`, oppure due liste
   che le dipendenze rendono incompatibili. Togli un nome dalla lista per restituire il modulo alla gestione web: il modulo
   mantiene l'ultimo stato. Dettagli e tabella delle dipendenze:
   [CONFIGURATION](../../../CONFIGURATION.md#modules-fixed-by-the-operator).

1. **Stato desiderato nel database.** La tabella `noct_modules` contiene il flag `enabled` di ogni modulo opzionale.
   L'API di amministrazione scrive in questa tabella. Ogni repliche (API e worker) la legge e applica la modifica.
2. **`NOCT_MODULES` all'avvio.** La variabile è una lista di nomi di moduli separati da virgola. All'avvio il backend
   controlla ogni nome. Un nome sconosciuto blocca l'avvio, e l'errore elenca i moduli noti.
   Il backend verifica poi che ogni modulo opzionale abbia una riga in `noct_modules`. Per un modulo senza riga, il valore è `true`
   se il modulo è in `NOCT_MODULES`, altrimenti `false`. Un modulo che ha già una riga mantiene il valore salvato.
   Cambiare `NOCT_MODULES` in seguito, quindi, non attiva né disattiva un modulo che ha già una riga. Usa l'API di amministrazione
   per cambiare un modulo dopo il primo avvio.
3. **`default_enabled` in ogni `module.toml`.** Usato quando `NOCT_MODULES` non è impostato e un modulo non ha ancora una riga.

I moduli core sono sempre nell'insieme attivo. Un modulo che risulta attivo nel database, ma che ha un modulo richiesto spento,
blocca l'avvio, con il messaggio `moduli non attivabili`. L'API non può produrre questo stato, perché controlla le dipendenze
prima di scrivere (vedi 8.4).

Una riga in `noct_modules` per un modulo che il binario non contiene viene ignorata, e viene scritto un avviso nel log.

Leggi il risultato con `GET /api/v1/admin/modules` (8.3). Ogni voce ha due stati:

- `enabled`: lo stato desiderato, come è salvato nel database.
- `active`: se questa replica esegue il modulo in questo momento.
- `pending`: `true` mentre `enabled` e `active` differiscono.
- `error`: l'ultimo errore della modifica del modulo, se ne è registrato uno. Viene mostrato solo mentre `pending` è `true`.

Ogni replica controlla lo stato desiderato ogni 5 secondi. La replica API che riceve la richiesta viene avvisata subito. Una modifica
ricostruisce il router e i consumer della replica. Applica anche le migrazioni del database che il modulo richiede. Se una replica
non può applicare una modifica, lo stato del modulo registra l'errore, e la voce lo mostra in `error` mentre `pending` è `true`.

## 8.3 Attiva o disattiva un modulo

Entrambe le route richiedono un token di un utente con il ruolo di piattaforma `super_admin`. Gli amministratori con il ruolo
`amministratore` non possono attivare o disattivare moduli. Le route sono chiamate sotto il prefisso API `/api/v1`.

| Metodo | Route | Effetto |
| --- | --- | --- |
| `GET` | `/api/v1/admin/modules` | Elenca tutti i moduli (core e opzionali) con il loro stato |
| `POST` | `/api/v1/admin/modules/{name}/enable` | Imposta `enabled` a `true` |
| `POST` | `/api/v1/admin/modules/{name}/disable` | Imposta `enabled` a `false` |

Dall'interfaccia web: **Amministrazione → Moduli** (`/admin/moduli`, solo `super_admin`). Ogni modulo opzionale ha un
interruttore. Un interruttore bloccato mostra il motivo (manca un modulo richiesto, oppure un modulo attivo lo richiede).
I moduli core sono solo in lettura. Mentre una modifica è in applicazione, la pagina si aggiorna ogni 3 secondi.
La sezione **Funzioni sperimentali** in alto elenca `wiki` e `docs` (i tipi di Spazio). È solo in lettura: una funzione
sperimentale spenta è opacizzata e indica come attivarla, con `NOCT_EXPERIMENTAL_FEATURES` (Helm
`site.experimentalFeatures`, per esempio `"wiki,docs"`) e il riavvio di backend e worker. Gli Spazi wiki e docs
richiedono anche il modulo `wiki`.

Ogni voce dell'elenco ha questi campi: `name`, `version`, `kind`, `description`, `requires`,
`default_enabled`, `enabled`, `active`, `pending`, `error` e `required_by`. `required_by` elenca i moduli attivi che richiedono questo modulo.

Una modifica scrive una voce di audit: `module.enabled` o `module.disabled`, con il nome del modulo. Una chiamata che
non cambia lo stato (per esempio `enable` su un modulo già attivo) restituisce lo stato attuale e non scrive alcuna voce di audit.

Errori:

| Stato | Quando |
| --- | --- |
| 400 | Il modulo è core, un modulo richiesto è spento (enable), oppure un modulo attivo richiede questo (disable) |
| 401 | La richiesta non ha un token valido |
| 404 | Il nome del modulo non esiste |
| 403 | È richiesto uno step-up e manca (`step_up_required`), oppure chi chiama non ha il ruolo `super_admin` |

> **Nota:** spegnere `auth_mfa` richiede uno step-up. Nessun altro interruttore ne richiede uno. Lo step-up è descritto in
> [6.16](06-admin-dashboard.md#616-step-up-conferma-delle-azioni-sensibili). Il token di step-up va nell'intestazione
> `X-Noct-Step-Up`. È valido per 300 secondi.

Esempio: attiva il modulo `newsletter`. Sostituisci i valori dei token con i tuoi.

```bash
curl -s -X POST "https://notturni.example.com/api/v1/admin/modules/newsletter/enable" \
  -H "Authorization: Bearer $TOKEN"
```

Esempio: disattiva `auth_mfa`, che richiede prima un token di step-up:

```bash
# 1. Ottieni un token di step-up con la password (e il codice MFA, se la MFA è attiva)
curl -s -X POST "https://notturni.example.com/api/v1/admin/step-up" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"password": "<your-password>", "code": "123456"}'

# 2. Disattiva il modulo, con il token nell'intestazione
curl -s -X POST "https://notturni.example.com/api/v1/admin/modules/auth_mfa/disable" \
  -H "Authorization: Bearer $TOKEN" \
  -H "X-Noct-Step-Up: $STEP_UP_TOKEN"
```

La risposta del passo 1 contiene il campo `step_up_token`. Usa il suo valore come `$STEP_UP_TOKEN`.

Il modulo `auth_mfa` fornisce il secondo fattore all'accesso. Spegnerlo rimuove questo controllo dall'accesso,
quindi gli account con MFA non hanno più bisogno di un secondo fattore. Per questo motivo l'interruttore richiede uno step-up. La sua impostazione
`NOCT_MFA_DISABLE_REQUIRES_CODE` controlla un'azione diversa: la disattivazione della MFA su un singolo account (vedi 8.6.1).

## 8.4 Dipendenze

Ogni modulo opzionale elenca in `requires` i moduli di cui ha bisogno. I moduli core sono sempre attivi, quindi una dipendenza
da un modulo core è sempre soddisfatta.

L'API di amministrazione applica queste regole quando cambia lo stato:

- **Enable** è rifiutato se un modulo richiesto è spento. L'errore indica i moduli mancanti e dice
  `` `<name>` richiede i moduli <list>: attivali prima. `` Attiva prima i moduli richiesti.
- **Disable** è rifiutato se un modulo attivo richiede il modulo. L'errore elenca i moduli dipendenti e dice
  `` `<name>` serve ai moduli attivi <list>: disattivali prima. `` Disattiva prima i moduli dipendenti.

Le dipendenze di tutti i moduli opzionali, dai rispettivi file `module.toml`:

| Modulo | Richiede |
| --- | --- |
| `auth_mfa` | `users`, `audit`, `auth` |
| `auth_sso` | `users`, `audit`, `auth` |
| `backup` | `users`, `blogs`, `posts`, `events` |
| `branding` | `users`, `audit`, `platform`, `media` |
| `comments` | `users`, `blogs`, `posts`, `audit` |
| `custom_domains` | `users`, `profiles`, `blogs`, `audit` |
| `custom_fields` | `users`, `blogs`, `posts`, `audit` |
| `directory` | `federation` (che richiede `users`, `blogs`, `posts`, `audit`, `platform`, `events`) |
| `discovery` | `users`, `blogs`, `posts` |
| `export` | `users`, `blogs`, `posts`, `media`, `audit`, `events` |
| `federation` | `users`, `blogs`, `posts`, `audit`, `platform`, `events` |
| `fragments` | `users`, `blogs`, `posts` |
| `gdpr` | `users`, `audit` |
| `git_sync` | `users`, `blogs`, `posts`, `audit`, `events` |
| `graph` | `users`, `blogs`, `posts` |
| `image_moderation` | `media`, `platform` |
| `import` | `users`, `blogs`, `posts`, `media`, `audit`, `events` |
| `interests` | nessuno |
| `layouts` | `users`, `blogs`, `audit` |
| `legal` | `users`, `audit`, `platform`, `blogs`, `pages` |
| `link_preview` | nessuno |
| `newsletter` | `users`, `blogs`, `posts`, `events`, `audit` |
| `notes` | `users`, `blogs`, `posts` |
| `pages` | `users`, `blogs`, `audit` |
| `publications` | `blogs`, `posts` |
| `reports` | `users`, `blogs`, `posts`, `audit` |
| `sandbox` | `blogs`, `posts`, `events` |
| `snippets` | `users`, `blogs`, `posts`, `audit` |
| `taxonomy` | `blogs`, `posts` |
| `wiki` | `users`, `blogs`, `posts`, `audit` |

Il modulo `directory` richiede `federation`. Attivare `directory` richiede quindi prima `federation` attivo.
Disattivare `federation` richiede prima `directory` spento.

`legal` richiede `pages`. Attivare `legal` richiede prima `pages` attivo, e disattivare `pages` richiede prima `legal` spento.

## 8.5 Effetti dello spegnimento di un modulo

Gli effetti descritti sotto derivano dal framework dei moduli e dai test dell'API di amministrazione.

- **Route.** Le route del modulo vengono rimosse dal router al ricaricamento successivo. Una richiesta a una route rimossa
  restituisce 404. Per esempio, con `pages` spento, `GET /api/v1/pages` restituisce 404.
- **Menu e pagine.** `GET /api/v1/config` elenca i moduli opzionali attivi (`modules`). L'interfaccia nasconde le voci
  dei moduli spenti: menu di amministrazione e della dashboard, schede della dashboard dello Spazio, voci della
  navigazione pubblica dello Spazio (wiki, pubblicazioni, bibliografia, mappa). Le pagine pubbliche di un modulo spento
  (per esempio `/{spazio}/mappa` o `/p/{pagina}`) rispondono 404. Con `discovery` spento, la dashboard dello Spazio
  si apre sulla prima scheda disponibile invece che sulla Panoramica.
- **Contenuti di altri moduli.** Sitemap, mappa dei collegamenti e snippet non leggono più i dati di un modulo spento
  (pagine, pubblicazioni, categorie, campi personalizzati, link wiki). Esportazione, backup e controlli d'uso dei media
  continuano a leggerli, così niente viene perso o cancellato mentre il modulo è spento.
- **Job e consumer.** I job schedulati e i consumer di eventi del modulo si fermano.
- **Dati.** Le tabelle del modulo restano nel database. Riattivare il modulo usa gli stessi dati.
  I test verificano che le tabelle di `pages` restino dopo una disattivazione.
- **Hook di ciclo di vita.** Un modulo contribuisce alla piattaforma solo tramite gli hook in `[lifecycle]`:
  - `extensions`: campi su blog e post (per esempio `category_id` per `taxonomy`). Vengono collegati solo mentre il modulo è attivo.
  - `login_gates`: un controllo all'accesso (solo `auth_mfa` fornisce un secondo fattore).
  - `personal_data`: la parte del modulo nell'esportazione e nella cancellazione GDPR. **Esportazione e cancellazione
    agiscono solo sui moduli attivi.** I dati di un modulo spento non sono inclusi in un'esportazione o in una cancellazione.
    Controlla questo prima di spegnere un modulo che contiene dati personali (vedi
    [14. GDPR e conformità](14-gdpr-and-compliance.md)).
  - `admin_sections`: la sezione del modulo nelle impostazioni e nella panoramica di amministrazione.
  - `startup`: un hook eseguito all'avvio del modulo (per esempio `interests`, `federation`, `directory`).
- **Controlli sulle immagini.** Con `image_moderation` spento, i caricamenti non vengono classificati. Sono salvati come non sensibili.

## 8.6 Riferimento dei moduli

Ogni sottosezione descrive un modulo opzionale. Le tabelle elencano le impostazioni che il modulo legge. Le variabili d'ambiente sono i nomi
del campo `env` di ogni `module.toml`. I segreti vanno nell'ambiente o nel secret store del deployment, non nel database. Le sezioni usano queste etichette:

- **Predefinito**: il valore di `default_enabled`.
- **Richiede**: il valore di `requires` (vedi 8.4).
- **Modalità**: **Solo modalità platform** oppure **Solo modalità solo** indica un modulo o una funzione che funziona in una sola modalità.
  La modalità è impostata da `NOCT_DEPLOYMENT_MODE`.

### 8.6.1 `auth_mfa`

**Scopo.** Accesso a due fattori. L'utente può aggiungere come secondo fattore un'app TOTP o un codice via email. Il modulo
fornisce la verifica di accesso.

**Predefinito:** attivo. **Richiede:** `users`, `audit`, `auth`. **Modalità:** entrambe.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `secrets_key` | `NOCT_SECRETS_KEY` | non impostato | Chiave che cifra i segreti TOTP a riposo. Se non è impostata, la chiave deriva dal segreto JWT. Cambiare il segreto JWT rende quindi illeggibili i segreti TOTP salvati. Usa un valore casuale lungo, per esempio generato con `openssl rand -base64 32`. |
| `disable_requires_code` | `NOCT_MFA_DISABLE_REQUIRES_CODE` | `true` | Disattivare la MFA su un account richiede un codice valido (TOTP o email). `false` ripristina il comportamento v1, in cui non serve alcun codice. I Super Admin richiedono sempre un codice. |

**Route.** `POST /auth/mfa/verify` (completa l'accesso), `POST /auth/mfa/totp/setup`,
`POST /auth/mfa/totp/confirm`, `POST /auth/mfa/email/setup`, `POST /auth/mfa/email/confirm`,
`POST /auth/mfa/disable`. La route di disattivazione restituisce 202 senza `code`. Con il metodo email, invia il
codice. Restituisce 204 con un `code` valido.

**Job.** `send_mfa_email` invia il codice via email. Riprova fino a 5 volte, con attese di 10 secondi,
1 minuto e 5 minuti.

**Ciclo di vita.** `login_gates`, `personal_data`.

**Quando spento.** Il modulo non fornisce più la verifica all'accesso, e le route `/auth/mfa/*` restituiscono 404. Lo
spegnimento richiede uno step-up (8.3).

**Correlati.** [10. Sicurezza](10-security.md).

### 8.6.2 `auth_sso`

**Scopo.** Accesso con provider esterni: Google, Microsoft, GitHub e LinkedIn. Un account viene collegato tramite il suo indirizzo email. Se l'email
corrisponde a un account esistente, il callback chiede il secondo fattore di quell'account (`auth_mfa`) prima di collegare gli account.

**Predefinito:** attivo. **Richiede:** `users`, `audit`, `auth`. **Modalità:** entrambe.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `redirect_base_url` | `NOCT_OAUTH_REDIRECT_BASE_URL` | `http://localhost:8000` | Origine pubblica del backend. Registra `<origine>/api/v1/auth/sso/{provider}/callback` presso ogni provider. |
| `frontend_url` | `NOCT_FRONTEND_URL` | `http://localhost:3000` | Dove termina il flusso di accesso. |
| `google_client_id` / `google_client_secret` | `NOCT_OAUTH_GOOGLE_CLIENT_ID` / `NOCT_OAUTH_GOOGLE_CLIENT_SECRET` | vuoto | Credenziali Google. |
| `microsoft_client_id` / `microsoft_client_secret` | `NOCT_OAUTH_MICROSOFT_CLIENT_ID` / `NOCT_OAUTH_MICROSOFT_CLIENT_SECRET` | vuoto | Credenziali Microsoft. |
| `github_client_id` / `github_client_secret` | `NOCT_OAUTH_GITHUB_CLIENT_ID` / `NOCT_OAUTH_GITHUB_CLIENT_SECRET` | vuoto | Credenziali GitHub. |
| `linkedin_client_id` / `linkedin_client_secret` | `NOCT_OAUTH_LINKEDIN_CLIENT_ID` / `NOCT_OAUTH_LINKEDIN_CLIENT_SECRET` | vuoto | Credenziali LinkedIn. |
| `endpoint_base` | `NOCT_OAUTH_ENDPOINT_BASE` | vuoto | Solo test. Sostituisce gli endpoint dei provider con `<base>/<provider>/...`. In produzione lascialo vuoto. |

Le impostazioni di amministrazione possono anche memorizzare le credenziali dei provider (`PUT /api/v1/admin/settings/sso/{provider}`, che
richiede uno step-up).

**Route.** `GET /auth/sso/{provider}/login` avvia il flusso. Reindirizza al provider e salva lo state e il verificatore PKCE in un cookie
httpOnly. `GET /auth/sso/{provider}/callback` completa il flusso.
Avvia una sessione e reindirizza al frontend, oppure avvia la sfida del secondo fattore.

**Ciclo di vita.** `admin_sections`, `personal_data`, `login_gates`.

**Quando spento.** Le route `/auth/sso/*` restituiscono 404. I pulsanti dei provider non funzionano. Gli account collegati a un
provider mantengono la password e gli altri metodi di accesso.

**Correlati.** [10. Sicurezza](10-security.md).

### 8.6.3 `backup`

**Scopo.** Due tipi di backup:

- Una copia del Markdown di ogni post, scritta nel bucket dei contenuti quando il post viene pubblicato (evento
  `posts.post.published`). La copia non è servita pubblicamente.
- Un backup giornaliero dell'infrastruttura: un dump Postgres (`pg_dump`, incluso nell'immagine) e uno specchio del
  bucket, scritti su una destinazione S3-compatibile esterna.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `events`. **Modalità:** entrambe.

| Impostazione | Variabile d'ambiente | Significato |
| --- | --- | --- |
| `s3_bucket` | `NOCT_BACKUP_S3_BUCKET` | Bucket della destinazione esterna. Senza di esso, il backup dell'infrastruttura è spento. Le copie dei post vengono comunque create. |
| `s3_endpoint_url` | `NOCT_BACKUP_S3_ENDPOINT_URL` | Endpoint della destinazione. Impostalo per qualsiasi servizio S3-compatibile. |
| `s3_region` | `NOCT_BACKUP_S3_REGION` | Regione della destinazione. |
| `s3_access_key_id` | `NOCT_BACKUP_S3_ACCESS_KEY_ID` | Chiave di accesso della destinazione. |
| `s3_secret_access_key` | `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | Chiave segreta della destinazione. Segreto. |

La destinazione si può salvare anche dal web, in `/admin/settings/backup-s3`. Salvarla, eliminarla e testarla
richiedono uno step-up. La destinazione salvata è memorizzata nel database. Il backup contiene tutti i dati personali, quindi proteggi la destinazione.
Vedi [11. Backup e ripristino](11-backup-and-restore.md).

**Job.** `run` viene eseguito una volta al giorno. Riprova una volta, dopo 30 minuti.

**Ciclo di vita.** Nessuno.

**Quando spento.** Non vengono create copie dei post e il job giornaliero si ferma. Le copie già presenti nel bucket restano.

### 8.6.4 `branding`

**Scopo.** L'identità del portale e i suoi metadati per motori di ricerca e condivisione: nome del sito, icona e
favicon, immagine di condivisione, titolo e descrizione per lingua, codici di verifica per i motori di ricerca, meta tag extra
e il blocco dell'indicizzazione.

**Predefinito:** attivo. **Richiede:** `users`, `audit`, `platform`, `media`. **Modalità:** entrambe.

Il modulo non ha variabili d'ambiente. Le sue impostazioni sono nella pagina di amministrazione `/admin/seo`. Vedi
[6.10](06-admin-dashboard.md#610-identità-e-seo-adminseo).

| Caricamento | Limiti |
| --- | --- |
| Icona (`POST /admin/branding/icon`) | Una immagine quadrata, PNG, JPEG o WEBP, al massimo 2 MiB, almeno 128 px. Il modulo ricava le dimensioni 16, 32, 48, 180, 192 e 512 px. |
| Immagine di condivisione (`POST /admin/branding/social`) | PNG, JPEG o WEBP, al massimo 2 MiB, larga almeno 600 px. Consigliato 1200×630. I metadati vengono rimossi, salvo `keep_metadata=true`. |

`PUT /admin/seo` sostituisce l'intero insieme delle impostazioni. Un campo non inviato viene svuotato.

**Route.** `GET /seo/site` (pubblica, nella lingua indicata da `?locale=`), `GET /admin/seo`,
`PUT /admin/seo`, `POST` e `DELETE` di `/admin/branding/icon` e `/admin/branding/social`.

**Ciclo di vita.** Nessuno.

**Quando spento.** `/seo/site` restituisce 404. Il portale usa il titolo, la descrizione e le icone predefiniti.

### 8.6.5 `comments`

**Scopo.** Commenti sui post. Un lettore può commentare, rispondere, segnalare un commento e bloccare un autore in uno spazio.
I visitatori anonimi possono commentare dopo un captcha, e i loro commenti sono moderati.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `audit`. **Modalità:** entrambe.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `turnstile_secret_key` | `NOCT_TURNSTILE_SECRET_KEY` | vuoto | Segreto Cloudflare Turnstile per il captcha. Senza di esso, non si possono attivare i commenti dei visitatori anonimi. |
| `turnstile_verify_url` | `NOCT_TURNSTILE_VERIFY_URL` | URL `siteverify` di Cloudflare | Endpoint di verifica del captcha. |

**Chi viene pubblicato subito.** Un account registrato (non un account lettore) pubblica subito il suo commento. Un
account lettore (`is_reader`) ha i commenti trattenuti come `pending` finché non ha 3 commenti approvati. Un account lettore
è anche limitato a 5 commenti per finestra, in aggiunta al limite per IP. I commenti dei visitatori anonimi
vanno in moderazione.

**Route.** Creazione con `POST /posts/{post_id}/comments`. Leggi i commenti approvati con
`GET /posts/{post_id}/comments` e `GET /users/{username}/comments`. Modera con
`POST /comments/{comment_id}/approve`, `.../reject`, `.../report` e `.../block-author`. L'elenco dei commenti dello spazio è
`GET /blogs/{slug}/comments` (predefinito `status=pending`, `?reported=true`). Gli autori bloccati di uno spazio sono
`GET /blogs/{slug}/blocked`, e un autore si sblocca con `DELETE /blogs/{slug}/blocked/{block_id}`. Il pannello
trasversale agli spazi è `GET /admin/comments`, per `moderatore` e ruoli superiori.

**Ciclo di vita.** `admin_sections`, `personal_data`, `extensions`.

**Quando spento.** Le route dei commenti restituiscono 404. I commenti di un post non vengono mostrati. Il pannello di moderazione
(vedi [7](07-moderation.md)) non ha commenti da mostrare.

### 8.6.6 `custom_domains`

**Scopo.** Un utente può collegare al proprio profilo un dominio personale. Il proprietario dimostra il controllo del dominio con un
record TXT nel DNS. Un dominio verificato dà il sigillo di verifica "bronzo", e il profilo è raggiungibile anche
da quel dominio. Il proprietario di uno Spazio può inoltre servire lo Spazio su un proprio dominio (solo in modalità
`platform`): verificato con lo stesso record TXT, il dominio diventa l'indirizzo canonico dello Spazio pubblico, e gli
indirizzi della piattaforma rispondono `308` verso il dominio.

**Predefinito:** attivo. **Richiede:** `users`, `profiles`, `blogs`, `audit`. **Modalità:** entrambe (domini degli Spazi: solo `platform`).

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `dns_server` | `NOCT_DNS_SERVER` | vuoto (resolver di sistema) | Server DNS da interrogare, come `ip` o `ip:port`. Usalo quando l'istanza ha un resolver interno. |
| `dns_timeout_ms` | `NOCT_DNS_TIMEOUT_MS` | `5000` | Tempo massimo per una verifica, in millisecondi. |
| `k8s_enabled` | `NOCT_CUSTOM_DOMAINS_K8S_ENABLED` | `false` | Su Kubernetes, il job `custom_domains.tls` crea un Ingress con certificato cert-manager (HTTP-01) per ogni dominio di Spazio attivo e rimuove quelli non più attivi. |
| `k8s_namespace` | `NOCT_CUSTOM_DOMAINS_K8S_NAMESPACE` | vuoto (namespace del pod) | Namespace degli Ingress. |
| `k8s_cluster_issuer` | `NOCT_CUSTOM_DOMAINS_K8S_CLUSTER_ISSUER` | `letsencrypt-prod` | ClusterIssuer di cert-manager. |
| `k8s_ingress_class` | `NOCT_CUSTOM_DOMAINS_K8S_INGRESS_CLASS` | `traefik` | IngressClass degli Ingress generati. |
| `k8s_service`, `k8s_service_port` | `NOCT_CUSTOM_DOMAINS_K8S_SERVICE`, `..._SERVICE_PORT` | `frontend`, `3000` | Service del frontend. |
| `k8s_api_service`, `k8s_api_service_port` | `NOCT_CUSTOM_DOMAINS_K8S_API_SERVICE`, `..._API_SERVICE_PORT` | `backend`, `8000` | Service del backend che risponde a `/api` sui domini (accesso sul dominio). |
| `k8s_middlewares` | `NOCT_CUSTOM_DOMAINS_K8S_MIDDLEWARES` | vuoto | Middleware Traefik degli Ingress generati. |
| `apex_ipv4`, `apex_ipv6` | `NOCT_CUSTOM_DOMAINS_APEX_IPV4`, `..._APEX_IPV6` | vuoto | Indirizzi pubblici dell'ingress, separati da virgola: i record A/AAAA mostrati al proprietario di un dominio apex (`example.com`). |

**Route.** `POST /users/me/domain` registra o sostituisce il dominio (in attesa) e restituisce il record TXT da pubblicare.
`POST /users/me/domain/verify` interroga il DNS e verifica il dominio se il record corrisponde.
`DELETE /users/me/domain` rimuove il dominio, anche quando è verificato.
`GET`, `PUT`, `DELETE /blogs/{slug}/domain` e `POST /blogs/{slug}/domain/verify` gestiscono il dominio di uno Spazio (solo il proprietario).
`GET /domains` elenca i domini attivi con lo slug dello Spazio (pubblica: la legge il proxy del frontend).
`GET /admin/blog-domains` e `DELETE /admin/blog-domains/{id}` (super admin, amministratore; pagina **Domini** della
dashboard di amministrazione) elencano i domini di tutti gli Spazi e ne rimuovono uno. L'accesso sul dominio di uno
Spazio usa `POST /auth/domain-handoff` e `/auth/domain-handoff/redeem` (core `auth`): con Podman o un altro reverse
proxy instrada a mano `/api` di ogni dominio al backend, come fa l'Ingress generato.

**Job.** `custom_domains.tls` (ogni minuto): riconcilia gli Ingress dei domini degli Spazi. Non fa nulla con `k8s_enabled` spento.
Il pod che esegue i job (il worker, oppure l'API senza NATS) ha bisogno della ServiceAccount di `k8s/custom-domains-rbac.yaml`
(Helm: `customDomains.ingress.enabled`). Fuori da Kubernetes rotta e certificato di ogni dominio si configurano a mano.

**Ciclo di vita.** `startup` (carica l'elenco dei domini attivi accettati dal CORS dell'API e lo aggiorna ogni 30 secondi), `personal_data` (il modulo partecipa all'esportazione e alla cancellazione GDPR), `extensions` (aggiunge lo stato del dominio
in attesa al profilo privato in `GET /users/me` e il campo `custom_domain` agli Spazi).

**Quando spento.** Le route dei domini restituiscono 404. I dati del dominio salvati restano nel database.

### 8.6.7 `custom_fields`

**Scopo.** Campi personalizzati per spazio. Il proprietario definisce campi tipizzati (testo breve, testo lungo, numero,
data, link, sì/no, scelta) nella scheda **Campi** dello spazio; chi scrive li compila nell'editor dei post. I campi
pubblici compaiono sotto il post e nella lista `custom_fields` della risposta del post; quelli privati sono visibili solo
al proprietario e ai membri.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `audit`. **Modalità:** entrambe. Nessuna impostazione.

Uno spazio ha al massimo 30 campi. La chiave di un campo (`^[a-z][a-z0-9_]*$`, max 40 caratteri) è stabile: etichetta,
aiuto, scelte, visibilità e posizione si possono cambiare, chiave e tipo no. Rimuovere una scelta svuota i post con quel
valore; eliminare un campo elimina i suoi valori in tutti i post.

**Route.** `GET /blogs/{slug}/custom-fields` (proprietario e membri), `POST /blogs/{slug}/custom-fields`,
`PATCH` e `DELETE /blogs/{slug}/custom-fields/{field_id}` (proprietario, con audit), `GET /posts/{post_id}/custom-fields`
(tutti i campi e i valori di un post, proprietario e membri). I valori si scrivono con l'oggetto `custom_fields` di
`POST /blogs/{slug}/posts`, `PATCH /posts/{post_id}` e `POST /posts/{post_id}/translations`; una traduzione eredita i
valori dell'originale.

**Ciclo di vita.** `extensions` (il campo `custom_fields` dei post), `admin_sections` (le definizioni nell'export
completo dello spazio).

**Quando è spento.** Le route rispondono 404, le risposte dei post non hanno il campo `custom_fields` e l'editor
nasconde il pannello. Definizioni e valori salvati restano nel database.

### 8.6.8 `directory`

**Scopo.** L'autorità di directory di una rete di piattaforme Notturni. L'autorità accetta le registrazioni
delle istanze di piattaforma e pubblica uno snapshot firmato dell'elenco. Le altre istanze copiano lo snapshot.

**Predefinito:** **spento**. **Richiede:** `federation`. **Modalità:** **Solo modalità platform**. Su un'istanza solo il modulo
è inattivo, e le sue route riservate alle piattaforme restituiscono 404 con il codice `directory_inactive`.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `max_per_domain` | `NOCT_DIRECTORY_MAX_PER_DOMAIN` | `5` | Numero massimo di istanze elencate sotto un dominio registrabile. |

**Job.**

- `snapshot` viene eseguito ogni 5 minuti. Pubblica un nuovo snapshot quando le voci sono cambiate, oppure quando l'ultimo
  snapshot ha più di un'ora. Riprova fino a 3 volte.
- `housekeeping` viene eseguito ogni 5 minuti. Ricontrolla le voci che non sono state controllate per un giorno, a piccoli lotti. Riprova fino a 3 volte.

**Route.** `POST /admin/federation/directory/takeover` (l'istanza diventa autorità dalla sua copia verificata; step-up; 409 `directory_no_replica` senza copia).
`POST /federation/authority/registrations` e `DELETE /federation/authority/registrations/self` (richieste firmate dalle istanze di piattaforma).
`GET /federation/authority/snapshot` (l'ultimo snapshot firmato).

**Ciclo di vita.** `startup`.

**Quando spento.** Le route dell'autorità restituiscono 404 e i job si fermano. Le istanze che hanno copiato lo snapshot mantengono la
copia finché non si sincronizzano di nuovo. Vedi [15. Federazione e directory](15-federation-and-directory.md).

### 8.6.9 `discovery`

**Scopo.** Trovare i contenuti: il feed del portale, le tendenze, la ricerca globale, la directory degli spazi, i seguiti di spazi e
utenti, la panoramica di uno spazio, i conteggi di lettura e le menzioni.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`. **Modalità:** entrambe. Nessuna variabile d'ambiente.

**Route.**

- Feed e ricerca: `GET /feed/posts` (per impostazione predefinita solo i post degli spazi `blog`; `kind`, `locale`, `tag`,
  `category`, `following=true`, `limit` fino a 50), `GET /feed/locales`, `GET /feed/trending` (`days` fino a 90),
  `GET /search/posts` (`q` fino a 200 caratteri).
- Spazi: `GET /blogs` (`kind` = `blog`, `wiki` o `docs`; `sort` = `active`, `new` o `followers`).
- Seguiti: `POST` e `DELETE` di `/blogs/{slug}/follow` e `/users/{username}/follow`. Gli elenchi sono
  `GET /blogs/{slug}/followers`, `GET /users/{username}/followers` e `GET /users/{username}/following`.
  `GET /users/me/follow-stats` conta le persone che seguono l'utente e i follower degli spazi dell'utente.
- Panoramica dello spazio: `GET /blogs/{slug}/overview` (conteggi, letture degli ultimi 30 giorni; proprietario e membri).
- Menzioni: `GET /blogs/{slug}/mentionable-users`.
- Letture: `POST /posts/{post_id}/read` conta una lettura. Le letture sono aggregate per giorno. Il modulo non memorizza dati dei lettori.

**Ciclo di vita.** `personal_data` (seguiti e menzioni dell'utente vengono rimossi alla cancellazione).

**Quando spento.** Le route di feed, ricerca, directory, seguiti e panoramica restituiscono 404.

### 8.6.10 `export`

**Scopo.** Esporta i post e le immagini di uno spazio in un archivio ZIP: WordPress (WXR), Ghost (JSON), Drupal e Joomla
(JSON con i loro nomi di campo), e file CSV, JSON e XML generici. Solo il proprietario dello spazio può esportare, dalla
scheda **Backup** → **Esporta** dello spazio nella dashboard. Ogni formato si può importare di nuovo con `import`.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `media`, `audit`, `events`. **Modalità:** entrambe.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `max_media_bytes` | `NOCT_EXPORT_MAX_MEDIA_BYTES` | `268435456` | Byte massimi di file immagine in un archivio. Il worker costruisce l'archivio in memoria: dimensiona di conseguenza la memoria del worker. Le altre immagini restano come URL. |
| `retention_days` | `NOCT_EXPORT_RETENTION_DAYS` | `7` | Giorni in cui un archivio resta scaricabile. |

Gli archivi restano nel bucket privato di audit fino alla scadenza. L'export ZIP sincrono dello spazio
(`GET /blogs/{slug}/export`, vedi 4.11.3 nel manuale utente) è una funzione diversa e non richiede questo modulo.

**Route.** Proprietario: `POST /blogs/{slug}/exports` (avvia un'esportazione; una alla volta per spazio),
`GET /blogs/{slug}/exports`, `GET /blogs/{slug}/exports/{export_id}` e `GET /blogs/{slug}/exports/{export_id}/download`.

**Job.** `run` prepara un archivio. Riprova una volta, dopo 1 minuto. `purge` viene eseguito ogni ora e cancella gli
archivi scaduti.

**Ciclo di vita.** `personal_data`.

**Quando è spento.** Le route di esportazione rispondono 404 e la scheda della dashboard indica che l'esportazione non è
attiva. Gli archivi già salvati restano finché il modulo non viene riattivato e la pulizia non viene eseguita.

### 8.6.11 `federation`

**Scopo.** Collegamenti tra installazioni Notturni. Ogni istanza ha una chiave Ed25519, custodita cifrata, e un documento pubblico
dell'istanza. Due istanze possono collegarsi, condividere i post pubblici di uno spazio e cercare nei post condivisi l'una dell'altra. Su una piattaforma, il modulo
legge anche la copia della directory e può registrarsi nella directory.

**Predefinito:** **spento**. **Richiede:** `users`, `blogs`, `posts`, `audit`, `platform`, `events`. **Modalità:** entrambe.
La parte di directory è **Solo modalità platform**. La chiave dell'istanza richiede `NOCT_SECRETS_KEY`. Senza di essa,
`GET /federation/instance` restituisce 409.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `allow_private` | `NOCT_FEDERATION_ALLOW_PRIVATE` | `false` | Solo sviluppo e test. Consente indirizzi privati, HTTP in chiaro e peer `host:port`. In produzione lascialo `false`. |
| `max_fanout` | `NOCT_FEDERATION_MAX_FANOUT` | `25` | Numero massimo di peer interrogati da una ricerca federata (da 0 a 25). |
| `directory_url` | `NOCT_DIRECTORY_URL` | `https://directory.notturni.eu` | Solo piattaforma. Autorità di directory di cui si copia lo snapshot. Un valore vuoto disattiva la copia e la registrazione. |
| `directory_register` | `NOCT_DIRECTORY_REGISTER` | `false` | Solo piattaforma. Adesione volontaria: elenca questa piattaforma nella directory. |
| `directory_description` | `NOCT_DIRECTORY_DESCRIPTION` | vuoto | Solo piattaforma. Descrizione pubblica inviata con la registrazione, al massimo 300 caratteri. |
| `directory_languages` | `NOCT_DIRECTORY_LANGUAGES` | vuoto | Solo piattaforma. Tag di lingua separati da virgola inviati con la registrazione, al massimo 10. |
| `directory_authority_key` | `NOCT_DIRECTORY_AUTHORITY_KEY` | vuoto | Solo piattaforma. Fissa l'unica chiave pubblica dell'autorità (base64url senza padding) accettata per la copia. |

**Job.**

- `reconcile` viene eseguito ogni 5 minuti. Legge le decisioni e le revoche remote, fa scadere le richieste in attesa e riprova gli avvisi di revoca.
- `keys_maintenance` viene eseguito ogni giorno. Cancella la parte privata delle chiavi ritirate dopo la fine della loro sovrapposizione.
- `directory_sync` viene eseguito ogni 15 minuti. All'interno del job, la registrazione si rinnova una volta al giorno, la copia dello snapshot si aggiorna ogni 6 ore, e un tentativo fallito riprova dopo 1 ora.

**Route.** Pubbliche e firmate: `GET /federation/instance`, `GET /federation/search`,
`GET /federation/search/posts`, `GET /federation/spaces`, `POST /federation/links`,
`GET /federation/links/{id}`, `POST /federation/links/{id}/revoke`, `POST /federation/notices/block`.
Per spazio: `GET` e `PUT /blogs/{slug}/federation` (solo il proprietario; condividere uno spazio che non può essere condiviso
restituisce 409 `space_not_shareable`). Amministrazione (`super_admin`): le route sotto
`/admin/federation/*`, per chiavi, collegamenti, blocchi, avvisi e impostazioni. Alcune modifiche richiedono uno step-up, per esempio la rotazione delle chiavi, i blocchi e le impostazioni.

**Ciclo di vita.** `startup`, `admin_sections`.

**Quando spento.** Le route di federazione restituiscono 404, e il menu di amministrazione nasconde **Federazione**. Vedi [15. Federazione e directory](15-federation-and-directory.md).

### 8.6.12 `fragments`

**Scopo.** Un lettore salva un passaggio di un post pubblicato come frammento, e lo conserva in una raccolta personale.
Il frammento può essere privato o visibile (la visibilità si cambia con `PATCH`).

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`. **Modalità:** **Solo modalità platform**. In modalità solo ogni route dei frammenti
restituisce 404 (`Frammenti non disponibili in modalità solo.`). I dati salvati prima che l'istanza passasse a solo restano in `post_fragments`, e
l'esportazione e la cancellazione GDPR li includono ancora.

**Route.** `POST /posts/{post_id}/fragments` (salva), `GET /posts/{post_id}/fragments` (i frammenti dell'utente sul post),
`GET /users/me/fragments` (la raccolta, dal più recente), `DELETE /fragments/{fragment_id}`. `PATCH /fragments/{fragment_id}` risponde `405`.

**Ciclo di vita.** `personal_data`.

**Quando spento.** Le route dei frammenti restituiscono 404. La pagina della raccolta `/dashboard/frammenti` non mostra frammenti.

### 8.6.13 `gdpr`

**Scopo.** I diritti degli interessati: una copia dei dati dell'utente (GDPR art. 20), la cancellazione dell'account (art. 17)
e la coda delle richieste con la sua scadenza di legge. Gli amministratori registrano le richieste che arrivano fuori dalla piattaforma, e le approvano o le rifiutano. Una cancellazione è approvata da un amministratore diverso da quello che l'ha registrata.

**Predefinito:** attivo. **Richiede:** `users`, `audit`. **Modalità:** entrambe. Nessuna variabile d'ambiente.

**Route.** Utente: `GET /users/me/export-data` (copia in JSON), `DELETE /users/me` (cancellazione). Amministrazione (`super_admin`
e `amministratore`): `GET /admin/gdpr` (il registro, per `status`), `POST /admin/gdpr` (registra una richiesta),
`POST /admin/gdpr/{request_id}/approve`, `.../reject` (con un motivo), `.../execute`. L'esecuzione di un'esportazione
restituisce il JSON. L'esecuzione di una cancellazione approvata anonimizza l'account.

**Job.** `retry_objects` viene eseguito ogni 5 minuti. Cancella di nuovo gli oggetti di storage degli account cancellati il cui primo tentativo è fallito.
Riprova fino a 3 volte.

**Ciclo di vita.** Nessuno proprio. Il modulo è il consumer degli hook `personal_data` di tutti i moduli attivi.

**Quando spento.** Le route GDPR restituiscono 404. L'utente non può esportare o cancellare l'account dalla piattaforma, e il registro
di amministrazione non è disponibile. Per la procedura usa [14. GDPR e conformità](14-gdpr-and-compliance.md).

> **Attenzione:** l'esportazione e la cancellazione coprono solo i moduli attivi (vedi 8.5). Spegni `gdpr` solo quando hai
> un'altra procedura per le richieste.

### 8.6.14 `git_sync`

**Scopo.** Esporta i testi di uno spazio su un branch di un repository Git remoto (GitHub, GitLab, Forgejo e altri). La
sincronizzazione è a senso unico: la piattaforma scrive nel repository e non legge mai indietro le modifiche. Il proprietario sceglie il repository, il branch e il metodo di accesso:

- **HTTPS** con un token di accesso personale, che il proprietario fornisce alla piattaforma.
- **SSH** con una deploy key che la piattaforma genera. La chiave dell'host è fissata.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `audit`, `events`. **Modalità:** entrambe.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `allow_private_hosts` | `NOCT_GIT_SYNC_ALLOW_PRIVATE` | `false` | Solo sviluppo e test. Consente host nelle reti private e URL `file://`. In produzione lascialo `false` (protezione SSRF). |
| `git_bin` | `NOCT_GIT_SYNC_GIT_BIN` | `git` | Eseguibile Git. È nell'immagine. |
| `ssh_bin` | `NOCT_GIT_SYNC_SSH_BIN` | `ssh` | Client SSH usato da Git. È nell'immagine (`openssh-client`). |
| `keyscan_bin` | `NOCT_GIT_SYNC_KEYSCAN_BIN` | `ssh-keyscan` | Scanner delle chiavi dell'host. È nell'immagine. |

Le chiavi SSH dell'host note sono gestite dall'amministratore in `/admin/git-sync` (vedi 6.14). Per un host presente nell'elenco, la piattaforma fissa
la chiave rilevata solo se la chiave corrisponde all'impronta attesa. Per un host non presente nell'elenco, la piattaforma si fida della chiave al primo uso, a meno che l'utente non fornisca un'impronta attesa.

**Route.** Proprietario: `GET`, `PUT` e `DELETE` di `/blogs/{slug}/git-sync` (il token non viene mai restituito),
`POST /blogs/{slug}/git-sync/run` (accoda una sincronizzazione subito; l'esito è in `last_status`). Amministrazione (`super_admin`):
`GET` e `PUT /admin/git-sync/known-hosts`, `DELETE /admin/git-sync/known-hosts/{host}/{port}`.

**Job.** `dispatch` viene eseguito ogni ora. Accoda una sincronizzazione per ogni configurazione attiva il cui contenuto è cambiato. `run` esegue
una sincronizzazione. Riprova una volta, dopo 1 minuto. Una sincronizzazione fallita viene registrata sulla configurazione. Dopo questo non viene riprovata, e il dispatch successivo la riprende.

**Ciclo di vita.** `personal_data`.

**Quando spento.** Le route di git sync restituiscono 404 e nessuna sincronizzazione viene eseguita. Spegnere il modulo non modifica il repository remoto.

### 8.6.15 `graph`

**Scopo.** Una mappa dei collegamenti tra post, spazi, tag, categorie e i collegamenti tra i post. Un utente vede la mappa dei propri
spazi. Un amministratore vede la mappa di tutto ciò che è pubblico.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`. **Modalità:** entrambe. Nessuna variabile d'ambiente.

**Route.**

- `GET /graph` (utente): `scope=mine` restituisce gli spazi dell'utente. Le bozze compaiono solo negli spazi in cui l'utente può scrivere, e solo con `drafts=true`. `scope=platform` (amministratori) restituisce tutto ciò che è pubblico.
- `GET /blogs/{slug}/graph` (pubblica): la mappa di uno spazio. Il proprietario deve abilitarla, altrimenti la route restituisce 404.
  Mostra solo i post pubblicati che non sono nascosti. `limit` è al massimo 800.

**Ciclo di vita.** Nessuno.

**Quando spento.** Le route del grafo restituiscono 404. Le pagine della mappa `/dashboard/mappa` e `/[blogSlug]/mappa` non possono caricare i loro dati.

### 8.6.16 `image_moderation`

**Scopo.** Classificazione automatica delle immagini caricate (nudità e contenuti sensibili). `media` invia ogni nuova immagine al
servizio `moderation/`. Un'immagine sopra la soglia viene contrassegnata come sensibile. I lettori la vedono sfocata, e un
moderatore la esamina (vedi [7. Moderazione](07-moderation.md)).

**Predefinito:** attivo. **Richiede:** `media`, `platform`. **Modalità:** entrambe. Il modulo non ha impostazioni in `module.toml`. Legge:

| Impostazione | Variabile d'ambiente o campo | Predefinito | Significato |
| --- | --- | --- | --- |
| URL del servizio | `NOCT_MODERATION_SERVICE_URL` | non impostato | URL del servizio `moderation/`. Senza di esso, nessuna immagine viene classificata. I file Compose e Helm lo impostano per i loro stack. |
| Soglia | `platform_config.moderation_threshold` (impostazioni di amministrazione) | `0.80` | Punteggio da `0.50` a `0.99`. Sopra di esso, l'immagine è sensibile. Si imposta in `/admin/impostazioni` (vedi 6.8.2). |

**Fail open.** Il client fallisce sempre in modo aperto. Se il servizio non risponde, il caricamento viene accettato e non viene contrassegnato
come sensibile.

**Ciclo di vita.** Nessuno.

**Quando spento, o senza URL del servizio.** I caricamenti non vengono classificati e sono salvati come non sensibili.

### 8.6.17 `import`

**Scopo.** Importa in uno spazio esistente i contenuti di un altro sito, dal suo file di esportazione: WordPress (WXR),
Ghost (JSON), Drupal e Joomla (preset sui loro export CSV, JSON o XML), e file CSV, JSON e XML generici con
un'associazione dei campi. Solo il proprietario dello spazio può importare, dalla scheda **Backup** → **Importa** dello spazio nella
dashboard.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `media`, `audit`, `events`. **Modalità:** entrambe.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `allow_private_hosts` | `NOCT_IMPORT_ALLOW_PRIVATE` | `false` | Solo sviluppo e test. Consente di scaricare immagini da host nelle reti private. In produzione lascialo `false` (protezione SSRF). |
| `max_media` | `NOCT_IMPORT_MAX_MEDIA` | `500` | Numero massimo di immagini scaricate da un'importazione. Le altre immagini mantengono l'URL originale. |

Il file inviato (al massimo 50 MiB e 10.000 elementi) resta nel bucket privato di audit solo fino alla fine
dell'importazione. I post importati non inviano la newsletter.

**Route.** Proprietario: `POST /blogs/{slug}/imports/preview` (legge il file, non salva nulla), `POST /blogs/{slug}/imports`
(avvia un'importazione; una alla volta per spazio), `GET /blogs/{slug}/imports` e `GET /blogs/{slug}/imports/{import_id}`.

**Job.** `run` importa un file. Riprova due volte (dopo 1 e 5 minuti) e riprende dal primo elemento non salvato.

**Ciclo di vita.** `personal_data`.

**Quando è spento.** Le route di importazione rispondono 404 e la scheda della dashboard indica che l'importazione non è
attiva. I post già importati restano.

### 8.6.18 `interests`

**Scopo.** Un elenco pubblico di interessi che un utente può scegliere nel profilo. L'elenco serve a filtrare la
directory degli utenti.

**Predefinito:** attivo. **Richiede:** nessuno. **Modalità:** entrambe. In modalità solo l'elenco è sempre vuoto.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `default_interests` | `NOCT_DEFAULT_INTERESTS` | vuoto (elenco predefinito) | Array JSON per il primo avvio, per esempio `[{"key": "music", "translations": {"it": "Musica"}}]`. |

L'elenco è salvato in `interests_settings`. Si modifica in `/admin/impostazioni` (vedi 6.8.3). Senza una riga (una nuova installazione), l'elenco è vuoto.

**Route.** `GET /interests` (pubblica).

**Ciclo di vita.** `startup`, `admin_sections`.

**Quando spento.** `GET /interests` restituisce 404.

### 8.6.19 `layouts`

**Scopo.** Visual builder: impaginazione a blocchi delle pagine di uno Spazio (home, home filtrata per categoria e cornice
della newsletter; le crea il proprietario nella scheda **Aspetto** → **Layout** della dashboard) e delle pagine della piattaforma (home, elenco
degli Spazi, elenco degli utenti, pagina di un tag, home filtrata per categoria e cornice del digest; le creano gli
amministratori in **Admin → Home page**). La pagina ha una
colonna principale e una colonna laterale facoltativa; i blocchi si aggiungono, si trascinano o si spostano con le frecce, si
duplicano e si rimuovono. Senza impaginazione salvata la home resta quella predefinita; **Ripristina predefinita** torna a quella.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `audit`. **Modalità:** entrambe. Nessuna impostazione.

Blocchi comuni: testo Markdown (con gli snippet, se il modulo `snippets` è attivo), post (viste e filtri), immagine, pulsante,
colonne (2 o 3, un solo livello), iscrizione alla newsletter, separatore. Solo negli Spazi: intestazione, categorie, archivio,
informazioni, pubblicazioni. Solo nella piattaforma: manifesto, tag di tendenza, feed, elenco degli Spazi, invito a registrarsi.
Ogni pagina tranne la home contiene una volta il blocco **Contenuto della pagina**, che colloca il contenuto proprio della
pagina (l'elenco con ricerca e filtri, i post del tag o della categoria, il corpo dell'email). Il blocco **Indice** (solo Spazi)
colloca l'indice delle sezioni degli Spazi wiki e documentazione. La cornice della newsletter accetta solo testo, post,
immagine, pulsante, separatore e contenuto, in una colonna: il backend la rende in HTML adatto alle email e in testo semplice
attorno a ogni campagna e a ogni avviso di nuovo articolo, e aggiunge sempre il piè di pagina con il link di disiscrizione.
L'**anteprima live** del builder salva la bozza per 10 minuti sotto un token casuale e mostra la pagina (o l'email) con la
bozza, senza salvarla. Il backend valida e normalizza l'impaginazione: chiavi sconosciute rifiutate, valori predefiniti completati, indirizzi solo
`http(s)://`, `mailto:` o percorsi che iniziano con `/`. Limiti: 30 blocchi nella colonna principale, 15 nella laterale, 40 in
tutto, 60.000 caratteri di testo.

In modalità `solo` con un blog principale la home `/` è quella del blog: la pagina **Admin → Home page** non compare e si usa la
scheda **Aspetto** → **Layout** dello Spazio. Gli Spazi wiki e documentazione mostrano come home l'indice delle pagine finché non salvano
un'impaginazione della home (con il blocco **Indice**).

**Route.** `GET /blogs/{slug}/layouts/{page}` (pubblica; 404 se lo Spazio non è visibile), `PUT` e `DELETE
/blogs/{slug}/layouts/{page}` (proprietario), `GET /layouts/{page}` (pubblica), `PUT` e `DELETE /admin/layouts/{page}`
(super admin, amministratore), `POST /blogs/{slug}/layouts/{page}/preview` e `POST /admin/layouts/{page}/preview` (bozza per
l'anteprima), `GET /layouts/previews/{token}` (pubblica). `{page}` vale `home`, `category`, `newsletter` per gli Spazi e anche
`blogs`, `users`, `tag` per la piattaforma. Le modifiche sono registrate nell'audit (`layout.updated`, `layout.reset`)
e invalidano la cache del frontend.

**Ciclo di vita.** `admin_sections` (le impaginazioni nell'export completo dello Spazio, `layouts.json`).

**Quando spento.** Le route restituiscono 404, le pagine tornano a quelle predefinite e le email della newsletter escono senza
cornice. Le impaginazioni salvate restano nel
database.

### 8.6.20 `legal`

**Scopo.** L'informativa sulla privacy e la policy sui cookie. Il modulo fornisce modelli multilingua. I modelli si adattano
alle funzioni attive sull'istanza (per esempio la registrazione dei lettori o la federazione). L'amministratore imposta i dati del titolare, modifica i testi e li pubblica come pagine del sito in `/p/privacy` e
`/p/cookie-policy`.

**Predefinito:** attivo. **Richiede:** `users`, `audit`, `platform`, `blogs`, `pages`. **Modalità:** entrambe. I modelli usano la modalità:
il testo sulla federazione è diverso tra istanze solo e platform. Nessuna variabile d'ambiente.

**Route.** Pubbliche: `GET /legal/public` (i documenti pubblicati, nella lingua indicata da `?locale=`, o la migliore disponibile). Amministrazione (`super_admin` e `amministratore`): `GET /admin/legal`, `PUT /admin/legal/settings`
(dati del titolare), `GET`, `PUT`, `DELETE` di `/admin/legal/{doc}/{locale}` (`doc` è `privacy` o `cookie`),
`POST /admin/legal/{doc}/{locale}/reset`, `.../publish`, `.../unpublish`.

**Regole.**

- Il salvataggio non pubblica. La pubblicazione richiede i dati del titolare e un modello valido. L'API rifiuta la pubblicazione se un
  campo obbligatorio è vuoto o il modello contiene errori.
- Cambiare i dati del titolare riscrive i documenti pubblicati con i nuovi valori. L'API rifiuta una modifica che lascerebbe vuoto un
  campo usato da un documento.
- Le lingue `it` e `en` provengono dal modello. Un ripristino le riporta allo stato originale. Una lingua che aggiungi viene eliminata dalla
  route di eliminazione. Un ripristino di un'altra lingua ne copia il testo, per iniziare una traduzione.

**Ciclo di vita.** Nessuno.

**Quando spento.** `/legal/public` restituisce 404, quindi i link del footer ai documenti pubblicati non si possono caricare. Le pagine del sito che
il modulo ha già pubblicato sono salvate nel modulo `pages` e restano lì. Vedi [6.11](06-admin-dashboard.md#611-privacy-e-cookie-adminlegale).

### 8.6.21 `link_preview`

**Scopo.** Anteprime dei link incollati nell'editor e delle schede dei link nei post. Il backend scarica la pagina e
legge i suoi tag Open Graph.

**Predefinito:** attivo. **Richiede:** nessuno. **Modalità:** entrambe.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `allow_private_hosts` | `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` | `false` | Solo test locali. Consente anteprime da indirizzi privati e di loopback. In produzione lascialo `false` (protezione SSRF). |

**Route.** `GET /link-preview?url=` (pubblica).

**Quando spento.** `GET /link-preview` restituisce 404.

### 8.6.22 `newsletter`

**Scopo.** Una newsletter per ogni spazio e un riepilogo di piattaforma. Un lettore si iscrive con doppio opt-in: l'iscritto conferma tramite un link in una email. L'iscritto può annullare l'iscrizione o eliminare i propri dati senza accedere, con un link firmato. Le notifiche dei nuovi post vengono inviate automaticamente. Il proprietario può anche creare campagne manuali, subito o pianificate.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `events`, `audit`. **Modalità:** entrambe. Il mittente può variare per modalità,
vedi le regole SMTP sotto.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `allow_private_smtp_hosts` | `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` | `false` | Solo sviluppo e test. Consente host SMTP che sono indirizzi IP letterali o nelle reti private. Porte e TLS restano obbligatori. In produzione lascialo `false` (protezione SSRF). |

**Eventi e job.**

- Alla pubblicazione di un post (`posts.post.published`), il modulo crea una campagna di notifica per gli iscritti.
  La crea una sola volta per ogni post.
- `send_confirmation` invia l'email di doppio opt-in. Riprova fino a 5 volte, con attese di 10 secondi, 1 minuto e
  5 minuti.
- `send_campaign` invia una campagna. Riprova fino a 5 volte, con attese di 30 secondi, 5 minuti e 30 minuti.
- `dispatch_due` viene eseguito ogni minuto. Avvia le campagne pianificate che sono scadute.

**Mittente e SMTP.**

- L'SMTP di piattaforma è il mittente predefinito. Le impostazioni di amministrazione lo configurano (vedi [9.5](09-storage-and-email.md#95-configurazione-smtp)).
- Uno spazio può usare un proprio SMTP (`/blogs/{slug}/newsletter/smtp`, solo proprietario). Un utente può usare un proprio SMTP
  (`/me/newsletter/smtp`). La password non viene mai restituita. Un'email di prova è limitata a 3 all'ora per utente.
- **Modalità solo:** l'SMTP dello spazio è sempre consentito. **Modalità platform:** l'SMTP dello spazio è consentito solo quando il super admin lo abilita
  (l'interruttore di piattaforma in `newsletter_platform_settings`, `custom_smtp_allowed`).
- Le campagne di uno spazio usano l'SMTP dello spazio quando è consentito. Le email di conferma usano l'SMTP dello spazio solo in
  modalità solo. In modalità platform usano sempre l'SMTP di piattaforma. Il riepilogo usa l'SMTP di piattaforma.

**Route.** Pubbliche: `POST /newsletter/subscribe` (risposta sempre uguale, così gli indirizzi non possono essere elencati),
`GET /newsletter/confirm?token=` (idempotente), `POST /newsletter/unsubscribe`, `POST /newsletter/unsubscribe/delete`
(GDPR art. 17). Spazio (proprietario e autori): `GET /blogs/{slug}/newsletter/stats`, `.../campaigns` (`GET`, `POST`,
`PATCH`, `DELETE`), `.../settings` (`GET`, `PATCH`), `.../smtp` (`GET`, `PUT`, `DELETE`, `.../test`). Utente: `/me/newsletter/smtp`.
Riepilogo (`super_admin` e `amministratore`): `GET /admin/newsletter/stats`, `GET` e `PATCH /admin/newsletter/settings`,
`GET` e `POST /admin/newsletter/campaigns`, `PATCH` e `DELETE /admin/newsletter/campaigns/{campaign_id}`.

**Ciclo di vita.** `personal_data`.

**Quando spento.** Le route della newsletter restituiscono 404. Nessuna conferma o campagna viene inviata, e le campagne in coda si fermano. Gli
elenchi degli iscritti restano nel database. Vedi [6.12](06-admin-dashboard.md#612-newsletter-adminnewsletter).

### 8.6.23 `notes`

**Scopo.** Tre funzioni per la scrittura scientifica: note a piè di pagina di un post, una biblioteca di note per ogni spazio (con rilevamento dei duplicati, unione e importazione ed esportazione BibTeX) e bibliografie costruite dalle note dei post.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`. **Modalità:** entrambe. Nessuna variabile d'ambiente.

**Route.** `GET` e `POST /blogs/{slug}/notes` (biblioteca; `GET` mostra le note e i duplicati; `?q=` filtra il testo),
`PATCH` e `DELETE /blogs/{slug}/notes/{note_id}` (una nota usata da un post non può essere eliminata: 409),
`POST /blogs/{slug}/notes/{note_id}/merge` (le citazioni passano alla nota di destinazione),
`GET /blogs/{slug}/notes/export.bib` (BibTeX), `POST /blogs/{slug}/notes/import` (BibTeX; le voci esistenti vengono saltate),
`GET /blogs/{slug}/bibliography` (pubblica, raggruppata per testo identico), `GET /users/me/bibliography` (tutte le note degli spazi dell'utente).

**Ciclo di vita.** `admin_sections`, `extensions`.

**Quando spento.** Le route delle note restituiscono 404, e le pagine della bibliografia (`/dashboard/bibliografia`, `/[blogSlug]/bibliografia`)
non possono caricare i loro dati. I dati delle note restano nel database.

### 8.6.24 `pages`

**Scopo.** Pagine statiche, in due ambiti:

- **Pagine del sito** (`/p/{slug}`), per l'intera piattaforma. Le creano solo gli amministratori.
- **Pagine dello spazio** (`/[blogSlug]/pagina/{slug}`), per ogni spazio che le abilita. Il campo dello spazio `static_pages_enabled`
  controlla questa funzione.

Le pagine hanno una traduzione per lingua.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `audit`. **Modalità:** entrambe.

**Route.** Pagine del sito: `GET /pages?locale=` (`q` cerca nel titolo e nello slug), `GET /pages/{key}`,
`GET /pages/{key}/translations` (pubbliche); `POST /pages`, `POST /pages/{key}/translations`, `PATCH /pages/{key}`
(`super_admin` e `amministratore`). Pagine dello spazio: `GET /blogs/{slug}/pages?locale=`, `GET /blogs/{slug}/pages/{key}`
(pubbliche); `GET /blogs/{slug}/pages/by-id/{page_id}` (include le bozze), `POST /blogs/{slug}/pages`,
`POST`, `GET`, `PATCH` e `DELETE /blogs/{slug}/pages/{key}` (`blog_write`).

**Ciclo di vita.** `admin_sections`, `extensions`.

**Quando spento.** Le route delle pagine restituiscono 404. L'elenco delle pagine del sito in `/admin/pagine` non si carica. Il modulo `legal`
pubblica i suoi documenti come pagine del sito, quindi `legal` richiede `pages`.

### 8.6.25 `publications`

**Scopo.** Una pubblicazione è una raccolta di post usati come capitoli. Ha un indice pubblico e un ordine esplicito dei capitoli.
Un post appartiene a una pubblicazione tramite i campi `publication_id` e `chapter_order`.

**Predefinito:** attivo. **Richiede:** `blogs`, `posts`. **Modalità:** entrambe.

**Route.** Pubbliche: `GET /blogs/{slug}/publications` (con il conteggio dei capitoli), `GET /blogs/{slug}/publications/{ref}` (l'indice).
Spazio (`blog_write`): `POST /blogs/{slug}/publications`, `PATCH /blogs/{slug}/publications/{ref}`,
`PUT /blogs/{slug}/publications/{ref}/order`, `DELETE /blogs/{slug}/publications/{ref}` (i post restano, senza pubblicazione).
Utente: `GET /users/me/publications`.

**Ciclo di vita.** `extensions`.

**Quando spento.** Le route delle pubblicazioni restituiscono 404, e le pagine dell'indice `/[blogSlug]/pub` e `/dashboard/pubblicazioni`
non possono caricare i loro dati.

### 8.6.26 `reports`

**Scopo.** Un lettore registrato segnala uno spazio o un post pubblicato. Una segnalazione si fa una volta per ogni bersaglio. Gli
amministratori chiudono le segnalazioni dal pannello di amministrazione.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `audit`. **Modalità:** entrambe.

**Route.** `POST /blogs/{slug}/report` (non il proprio spazio), `POST /posts/{post_id}/report` (un post pubblicato, non il proprio).
Amministrazione (`super_admin` e `amministratore`): `GET /admin/blogs/{blog_id}/reports` (le segnalazioni aperte di uno spazio e dei suoi
post, con motivo, nota e segnalatore), `POST /admin/blogs/{blog_id}/action` (un'azione con nota obbligatoria;
chiude le segnalazioni aperte dello spazio).

**Ciclo di vita.** `admin_sections`, `personal_data`.

**Quando spento.** Le route delle segnalazioni restituiscono 404. Vedi [7. Moderazione](07-moderation.md).

> **Nota:** una segnalazione non invia alcuna email al proprietario del contenuto segnalato.

### 8.6.27 `sandbox`

**Scopo.** Un modulo di riferimento e banco di prova per il sistema dei moduli. Mostra come un modulo dichiara route, tipi, eventi, job e hook di ciclo di vita.
Non è una funzione del prodotto.

**Predefinito:** **spento**. **Richiede:** `blogs`, `posts`, `events`. **Modalità:** entrambe. Non attivarlo in produzione.

| Impostazione | Variabile d'ambiente | Predefinito | Significato |
| --- | --- | --- | --- |
| `greeting` | `NOCT_SANDBOX_GREETING` | `ciao` | Testo della route di saluto. |
| `max_title` | `NOCT_SANDBOX_MAX_TITLE` | `80` | Lunghezza massima del titolo di una nota. |

**Route.** Note di esempio sotto `/blogs/{slug}/sandbox/notes` (lettura pubblica, scrittura `blog_write`), `GET /sandbox/echo/{word}`
(utente), `GET /sandbox/admin-ping` (amministratori), `GET /blogs/{slug}/sandbox/request`.

**Ciclo di vita.** `extensions`. Eventi `sandbox.note.created` e `sandbox.note.deleted`. Job `cleanup`.

**Quando spento.** Le route del sandbox restituiscono 404.

### 8.6.28 `snippets`

**Scopo.** Snippet e short-tag nel testo. Un autore scrive `[[noct:nome]]`, `[[noct:nome:valore]]` (parametro posizionale)
o `[[noct:nome:k1=v1,k2=v2]]` (parametri con nome) in un post o in una pagina; il backend espande il tag in HTML e in testo.
Ci sono tre livelli: gli snippet **di base** (nel codice: `field`, `latest_posts`, `latest_media`, `latest_links`, `button`,
`divider`), gli snippet **dello spazio** (li crea il proprietario nella scheda **Snippet**) e gli snippet **della piattaforma**
(li creano gli amministratori in **Admin → Snippet**). Se due livelli hanno lo stesso nome, vince quello di base, poi quello dello
spazio, poi quello della piattaforma. I nomi di base sono riservati.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `audit`. **Modalità:** entrambe. Nessuna impostazione.

I modelli usano minijinja in sandbox: niente `include`/`import`, nessun accesso a file o rete, limite di calcolo (fuel), output
massimo 64 KiB, 20 letture di dati per documento, 5 secondi per documento. I dati disponibili sono solo pubblici: post pubblicati
e non protetti dello spazio, media, link, campi personalizzati pubblici. Il risultato passa sempre dal sanitizer HTML. Limiti: 20 tag
per documento (gli altri restano testo), nessuna ricorsione (un tag nel risultato di uno snippet non viene espanso), 50 snippet per
spazio, 100 per la piattaforma. Il risultato resta in cache per 60 secondi; una modifica a uno snippet svuota la cache.

Nelle newsletter (campagne) i tag sono espansi in entrambe le parti del messaggio (`multipart/alternative`): la parte HTML ha gli
stili in linea per i client di posta, la parte testo usa il modello testo dello snippet. Le notifiche dei nuovi post e gli estratti
tolgono i tag. I collegamenti wiki `[[pagina]]` ignorano i tag `noct:`.

**Route.** `GET`, `POST /blogs/{slug}/snippets`, `PATCH` e `DELETE /blogs/{slug}/snippets/{snippet_id}` (proprietario; il `GET` anche
per i membri), `POST /blogs/{slug}/snippets/preview` (anteprima di un testo e di una bozza di snippet; 60 al minuto).
Le stesse route sotto `/admin/snippets` per gli snippet della piattaforma (super admin, amministratore). Le modifiche sono
registrate nell'audit (`snippet.created`, `snippet.updated`, `snippet.deleted`).

**Ciclo di vita.** `extensions` (il campo `snippets` dei post), `admin_sections` (gli snippet nell'export completo dello spazio).

**Quando spento.** Le route restituiscono 404, i post e le pagine non hanno il campo `snippets`, le newsletter tolgono i tag. I tag
restano nel testo e il frontend li mostra come testo.

### 8.6.29 `taxonomy`

**Scopo.** Categorie per ogni spazio. Un post di uno spazio può avere una categoria. I campi del post sono `category_id` e `category`.

**Predefinito:** attivo. **Richiede:** `blogs`, `posts`. **Modalità:** entrambe.

**Route.** `GET /blogs/{slug}/categories` (pubblica), `POST /blogs/{slug}/categories`, `PATCH` e `DELETE
/blogs/{slug}/categories/{category_id}` (`blog_write`).

**Ciclo di vita.** `admin_sections`, `extensions`.

**Quando spento.** Le route delle categorie restituiscono 404. I campi `category_id` e `category` vengono collegati solo mentre il
modulo è attivo (vedi 8.5).

### 8.6.30 `wiki`

**Scopo.** Spazi wiki e di documentazione (`kind` = `wiki` o `docs`). Un albero di pagine, collegamenti interni `[[pagina]]` con
backlink, e uno storico delle revisioni con i confronti.

**Predefinito:** attivo. **Richiede:** `users`, `blogs`, `posts`, `audit`. **Modalità:** entrambe.

**Route.** `GET /blogs/{slug}/outline` (pubblica; i lettori vedono i post pubblicati, gli autori li vedono tutti).
`PUT /blogs/{slug}/outline` (riordina e sposta le pagine; solo negli spazi `wiki` e `docs`; 409 se l'elenco non corrisponde ai post dello spazio).
`GET /posts/{post_id}/revisions` (dalla più recente), `GET /posts/{post_id}/revisions/{revision}` (contenuto completo),
`GET /posts/{post_id}/revisions/{revision}/diff` (`against=` sceglie la revisione da confrontare; il predefinito è quella precedente).
`GET /posts/{post_id}/backlinks` (pubblica; solo le pagine che il chiamante può vedere).

**Ciclo di vita.** `extensions`, `personal_data`.

**Quando spento.** Le route dell'indice, delle revisioni e dei backlink restituiscono 404. I collegamenti `[[pagina]]` restano nel testo dei post.

## 8.7 Attività comuni

**Elenca i moduli e il loro stato**

```bash
curl -s "https://notturni.example.com/api/v1/admin/modules" \
  -H "Authorization: Bearer $TOKEN"
```

Leggi i campi `enabled` e `active`. Una voce con `pending: true` significa che una replica non ha ancora applicato la modifica. Il campo
`error` mostra allora il motivo.

**Attiva la newsletter**

1. Controlla le dipendenze in 8.4. `users`, `blogs`, `posts`, `events` e `audit` sono moduli core, quindi non serve alcuna azione.
2. Configura l'SMTP di piattaforma nelle impostazioni di amministrazione (vedi [9.5](09-storage-and-email.md#95-configurazione-smtp)).
3. Chiama `POST /api/v1/admin/modules/newsletter/enable` con un token `super_admin`.
4. Controlla lo stato con `GET /api/v1/admin/modules`. Attendi che `pending` sia `false`.

**Disattiva un modulo che altri moduli richiedono**

1. Leggi il campo `required_by` del modulo, oppure la tabella delle dipendenze in 8.4.
2. Disattiva prima i moduli dipendenti. Per esempio, disattiva `legal` prima di `pages`, e `directory` prima di `federation`.
3. Poi disattiva il modulo che vuoi.

**Controlla la configurazione prima di un avvio**

```bash
cargo run --locked -q -p noct-ctl -- validate
```

Eseguilo nel repository. Stampa il numero di moduli, dei moduli attivi, delle route e delle tabelle, e fallisce in caso di drift dello schema.
Usa `cargo run --locked -q -p noct-ctl -- modules` per elencare i moduli con il loro stato di attivazione.

---

Precedente: [7. Moderazione](07-moderation.md) · [Indice](../README.md) · [Successivo: 9. Storage ed email](09-storage-and-email.md)
