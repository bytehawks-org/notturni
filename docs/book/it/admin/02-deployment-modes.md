# 2. Modalità di deployment

Notturni gira in una di due modalità. La modalità si imposta con `NOCT_DEPLOYMENT_MODE` e decide chi può usare
l'istanza, quali componenti girano e quali funzioni sono attive. La base di codice è la stessa in entrambe le
modalità. Il codice non viene rimosso: una modalità cambia i valori predefiniti e spegne alcune funzioni.

Questo capitolo spiega le due modalità, il profilo lean che compose e Helm avviano per impostazione predefinita, e gli
interruttori che attivano ogni componente opzionale. Leggi prima [Architettura](01-architecture.md) per i componenti.

## Indice

- [2.1 Scegliere una modalità](#21-scegliere-una-modalità)
- [2.2 Modalità platform](#22-modalità-platform)
- [2.3 Modalità solo](#23-modalità-solo)
- [2.4 Cosa cambia per modalità](#24-cosa-cambia-per-modalità)
- [2.5 Sito personale in modalità solo](#25-sito-personale-in-modalità-solo)
- [2.6 Collaboratori e lettori in modalità solo](#26-collaboratori-e-lettori-in-modalità-solo)
- [2.7 Il profilo lean](#27-il-profilo-lean)
- [2.8 Profili compose e override](#28-profili-compose-e-override)
- [2.9 Attivare un componente](#29-attivare-un-componente)
- [2.10 Cambiare la modalità di un'istanza esistente](#210-cambiare-la-modalità-di-unistanza-esistente)
- [2.11 Scalare per modalità](#211-scalare-per-modalità)

## 2.1 Scegliere una modalità

Scegli la modalità prima di installare. Cambiarla in seguito è possibile, ma ha effetti collaterali (vedi
[2.10](#210-cambiare-la-modalità-di-unistanza-esistente)).

| Scegli | Quando |
| --- | --- |
| `solo` | Un solo proprietario pubblica su un sito personale. Il proprietario può invitare alcuni collaboratori. L'installazione gira su un host con poche risorse, senza amministrazione di object storage o di un message bus. |
| `platform` | Molti utenti hanno un blog proprio, con registrazione aperta o solo su invito, e l'istanza richiede un worker separato, una cache condivisa e object storage. |

Il valore è letto dal backend, dal worker e dal frontend. Imposta lo stesso valore in tutti e tre. Il frontend legge
`NOCT_DEPLOYMENT_MODE` a runtime, quindi l'interfaccia di amministrazione segue la modalità senza una nuova build.

Il valore predefinito dipende dal file che usi:

| Fonte | Predefinito di `NOCT_DEPLOYMENT_MODE` |
| --- | --- |
| Codice (`auth.deployment_mode` nel codice) | `platform` |
| `.env.example` (copiato da `scripts/gen-env.sh`) | `solo` |
| Chart Helm (`mode` in `values.yaml`) | `solo` |
| Manifest Kustomize di `k8s/` | Riferimento platform (vedi [2.7](#27-il-profilo-lean)) |

> **Attenzione:** Il valore predefinito del codice non coincide con quello di `.env.example` o del chart Helm. Se la
> variabile manca, il backend gira in modalità `platform`. Impostala in modo esplicito in ogni installazione.

## 2.2 Modalità platform

**Solo modalità platform.** La modalità platform è la modalità multiutente. Ogni utente può possedere fino a cinque blog
(impostazione di piattaforma `max_blogs_per_user`), e ogni blog ha un proprio indirizzo, propri membri e proprie
impostazioni.

La modalità platform offre:

- **Registrazione.** Tre modalità, impostate in `/admin/impostazioni` (il primo valore arriva da
  `NOCT_REGISTRATION_MODE`):
  - `open`: chiunque abbia il link può creare un account.
  - `invite`: gli account si creano solo tramite un invito.
  - `closed`: nessun nuovo account.
- **Indirizzi dei blog.** Ogni blog è servito su `https://<slug>.<domain>` quando i sottodomini sono attivi
  (`NOCT_SUBDOMAINS_ENABLED=true`), e sempre su `/<slug>`.
- **Ruoli di piattaforma.** Super Admin, Amministratore, Moderatore e Utente. I ruoli nei blog sono separati.
- **Infrastruttura condivisa.** Redis per cache e rate limit, NATS JetStream per il bus, un `noct-worker` separato e
  storage compatibile S3 (Garage, AWS S3, Cloudflare R2 o un altro provider).
- **Moderazione delle immagini.** Il modulo `image_moderation` e il suo servizio sono disponibili e di norma attivi.
- **Sigilli di verifica.** Viene mostrata la verifica dei profili (bronzo da un record DNS, e le liste argento, oro e
  blu). Le liste si modificano in `/admin/impostazioni`.
- **Federazione e directory.** Il modulo `federation` può collegare l'istanza ad altre installazioni. Il modulo
  `directory` può rendere l'istanza un'autorità per la directory delle piattaforme. Entrambi sono descritti in
  [Federazione e directory](15-federation-and-directory.md).
- **SMTP del tenant.** Un proprietario di blog può configurare un proprio server SMTP per le newsletter, se il Super
  Admin lo consente (`custom_smtp_allowed`, predefinito disattivato).

La modalità platform richiede almeno questi servizi: PostgreSQL, l'API, il worker, il frontend, Redis, NATS e uno
storage compatibile S3. La configurazione di riferimento è in [Installazione](03-installation.md).

## 2.3 Modalità solo

**Solo modalità solo.** La modalità solo è la modalità a proprietario unico. L'istanza diventa un sito personale.

- **Il primo utente è il proprietario.** La prima registrazione crea l'account proprietario. Il proprietario diventa
  Super Admin. Dopo, la registrazione si chiude. Il Super Admin può comunque creare account direttamente, e la
  registrazione dei lettori si può attivare (vedi [2.6](#26-collaboratori-e-lettori-in-modalità-solo)).
- **Un blog principale.** La prima registrazione crea anche il blog principale. Il suo titolo è `NOCT_SITE_NAME`, oppure
  lo username del proprietario quando la variabile è vuota. Il blog è la home page `/`. Vedi [2.5](#25-sito-personale-in-modalità-solo).
- **Solo indirizzi per percorso.** `NOCT_SUBDOMAINS_ENABLED=false` è il valore predefinito di `.env.example`. Gli altri
  blog, quando esistono, sono su `/<slug>`.
- **Servizi in memoria.** La cache è in memoria, il bus è in memoria e i consumer girano dentro il processo dell'API
  (`NOCT_WORKER_INLINE` vale `true` quando NATS non è impostato). Per le conseguenze, vedi
  [Architettura, 1.5.2](01-architecture.md#152-bus-in-memoria-solo).
- **Storage locale.** `NOCT_STORAGE_BACKEND=localstorage` scrive i file in una directory servita dall'API.
- **Moderazione delle immagini spenta.** Le immagini sensibili si contrassegnano a mano. Vedi
  [Configurazione](04-configuration.md#4106-moderazione-delle-immagini-spenta).
- **Set di funzioni ridotto.** Alcune funzioni sono spente in modalità solo. L'elenco è in [2.4](#24-cosa-cambia-per-modalità).

La modalità solo va bene per un sito personale o per una pubblicazione piccola gestita da un team su un solo host. Non
va bene per una comunità condivisa con molti blog, perché il bus e la cache sono per processo e lo storage è locale.

## 2.4 Cosa cambia per modalità

La tabella elenca il comportamento di ciascuna modalità. Le voci contrassegnate **Solo modalità solo** o **Solo
modalità platform** sono le sole che differiscono.

| Area | Platform | Solo |
| --- | --- | --- |
| Creazione account | `NOCT_REGISTRATION_MODE` (`open`, `invite`, `closed`) in `/admin/impostazioni` | Chiusa dopo il primo utente. Il Super Admin crea i collaboratori. La registrazione dei lettori è opzionale e disattivata per impostazione predefinita. |
| Creazione di blog da parte degli utenti | Ogni utente crea blog, fino a `max_blogs_per_user` (predefinito 5) | Creare spazi per altri utenti è rifiutato (`POST /api/v1/admin/blogs` risponde `400`, e il modulo di amministrazione è nascosto). |
| Blog principale | Nessuno | Un blog principale, creato automaticamente. |
| Indirizzo del blog | `<slug>.<domain>` (con sottodomini) e `/<slug>` | Solo `/<slug>`. Il blog principale è `/`. |
| Nomi di blog riservati | Applicati (`reserved_blog_names`, modificabile in `/admin/impostazioni`) | Non applicati. |
| Lunghezza minima dello slug | Applicata | Non applicata. |
| Interessi degli utenti | Attivi (modulo `interests`) | Spenti: nessun selettore, nessun filtro, nessun valore nel profilo. I valori salvati restano nel database. |
| Frammenti (evidenziazioni dei lettori) | Attivi (modulo `fragments`) | Spenti. |
| Modifica dei testi del sito | `PUT /api/v1/admin/site-texts/{locale}` funziona | Risponde `403`; la pagina di amministrazione è nascosta. I testi del footer restano modificabili in `/admin/impostazioni`. |
| Sigilli di verifica ed etichette dei ruoli | Mostrati nell'interfaccia | Nascosti nell'interfaccia. L'API restituisce ancora `verification_tier` e i ruoli. I permessi non cambiano. |
| Sezione **Verifica** del profilo e card **Dominio personalizzato** dello spazio | Mostrate | Nascoste nell'interfaccia. L'API `custom_domains` non cambia e risponde ancora. Nascondere non è un controllo di accesso. |
| Pagine pubbliche Bibliografia, Media e Link di uno spazio | Mostrate, salvo disattivazione del proprietario | Uguale. Gli interruttori del proprietario (`public_bibliography_enabled`, `public_media_enabled`, `public_links_enabled`) valgono in entrambe le modalità. |
| Pannello infrastruttura | Blocco in sola lettura in `/admin/impostazioni` | Stesso blocco. L'interfaccia non modifica mai l'infrastruttura. |
| Configurazione guidata | Non mostrata | `/admin/setup` per il Super Admin: stampa uno snippet di `.env` e un `values.yaml` di Helm per la configurazione scelta. Non applica nulla. |
| Account collaboratore | Creati dalla registrazione normale | Creati dal Super Admin (`/admin/utenti/nuovo`, o `noct-ctl user create`). |
| Account lettore | Non disponibili (le rotte di registrazione rispondono `404`) | Opzionali (`reader_signup_enabled`, disattivato per impostazione predefinita). |
| Message bus | NATS JetStream, almeno una volta | In memoria |
| Cache e rate limit | Redis, condiviso da tutte le repliche | In memoria, per processo |
| Object storage | Compatibile S3 | Filesystem locale |
| Worker | `noct-worker` separato | Inline nell'API |
| Moderazione delle immagini | Disponibile (di norma attiva) | Spenta per impostazione predefinita |
| Repliche | Più repliche di API e worker | Una replica dell'API |
| SMTP del tenant | Solo se il Super Admin lo consente | Sempre disponibile per il proprietario |
| Federazione | Disponibile | Disponibile; le istanze solo possono collegarsi tra loro in due modi e alle piattaforme in uno |
| Directory | Disponibile (autorità e copia) | Inattiva: le rotte rispondono `404 directory_inactive` e nessun job viene eseguito |

Vale anche in entrambe le modalità:

- I moduli attivi sono memorizzati nel database e si possono cambiare con l'API di amministrazione (vedi
  [Architettura, 1.7.1](01-architecture.md#171-stato-dei-moduli)).
- I commenti ai post, le segnalazioni, le newsletter, le pagine legali e le rotte GDPR sono disponibili. Le loro
  impostazioni sono condivise.

## 2.5 Sito personale in modalità solo

**Solo modalità solo.** In modalità solo, l'istanza è un sito personale. Il blog principale è il suo contenuto
principale. Le regole seguenti derivano dal codice (`crates/noct-blogs/src/primary.rs` e le regole dei permalink in
`crates/noct-posts`).

- **Creazione.** Il blog principale viene creato nella stessa transazione della prima registrazione. Viene creato
  anche all'avvio dell'API, dopo il bootstrap di `NOCT_SUPER_ADMIN_*`, per il Super Admin attivo più vecchio. La
  creazione è idempotente: un secondo avvio non crea un secondo blog.
- **Titolo e slug.** Il titolo è il nome del sito salvato in **Amministrazione → SEO** (`/admin/seo`), poi
  `NOCT_SITE_NAME`, oppure lo username del proprietario quando entrambi sono vuoti o contengono solo spazi. Lo slug deriva dal titolo. In caso di collisione, lo slug riceve un suffisso (`-2`, `-3` e così via).
- **Dove vive il contenuto.**
  - La radice del sito `/` mostra il blog principale.
  - I post si trovano su `/post/<slug>`.
  - Le sottopagine si trovano alla radice: `/pagina/...`, `/pub/...`, `/bibliografia`, `/media`, `/link`, `/archivio` e `/search`.
  - I file del feed `/feed.xml` e `/atom.xml` si trovano alla radice.
  - Gli altri blog, se esistono, si trovano su `/<slug>/`.
- **Cambio del nome.** Cambiare `NOCT_SITE_NAME` o il nome del sito in SEO dopo che il blog principale esiste non lo
  rinomina: il nome si legge solo quando il blog viene creato (o ricreato dopo una cancellazione definitiva).
  Rinomina il blog dalle sue impostazioni.
- **Blog principale eliminato.** La cancellazione di un account conserva i blog di cui il proprietario è titolare, quindi
  il marcatore resta valido. Un blog nel suo periodo di tolleranza di 30 giorni mantiene il marcatore. La
  configurazione pubblica restituisce poi `primary_blog_slug` come `null` finché il blog non viene ripristinato. Dopo
  che il job di pulizia rimuove il blog, il successivo avvio ricrea il blog principale. Il proprietario non può eliminare il
  blog principale in modalità solo: `DELETE /api/v1/blogs/{slug}` risponde `409` e non scrive nulla.

<!-- SCREENSHOT: Super Admin su /admin/setup in un'istanza solo, con le risposte della configurazione guidata, lo snippet .env generato e i values Helm -->
<!-- ![Configurazione guidata in un'istanza solo](../../images/it/02-deployment-modes-1.png) -->

> **Nota:** I nomi di rotta della modalità solo sono un elenco fisso (`SOLO_ROUTE_COLLISIONS`). Uno slug che corrisponde a
> uno di questi nomi viene rifiutato, perché il frontend ha già una rotta statica con quel nome.

## 2.6 Collaboratori e lettori in modalità solo

In modalità solo, oltre al proprietario ci sono due gruppi di utenti.

### 2.6.1 Collaboratori

La registrazione si chiude dopo il primo utente. Gli inviti richiedono un account già esistente. Il Super Admin quindi
crea prima l'account, poi lo invita.

1. Crea l'account in uno dei tre modi:
   - il modulo di amministrazione `/admin/utenti/nuovo` (la voce di menu **Collaboratori** è mostrata in modalità solo);
   - l'API di amministrazione `POST /api/v1/admin/users` (solo Super Admin, limite di richieste 20 ogni 5 minuti);
   - la shell: `printf '%s\n' "$PW" | noct-ctl user create --email bob@example.com --username bob`.
2. L'account è attivo subito. In modalità solo non esiste la verifica dell'email.
3. Invia la password attraverso un canale sicuro. La password è facoltativa nel modulo e nell'API.
   Se la ometti, il server ne genera una e la restituisce una sola volta. Al primo login non è previsto un cambio obbligatorio.
4. Invita l'utente dalla scheda **Collaboratori** del blog, per nome utente, con il ruolo `co_autore` (coautore) o
   `mediatore` (mediatore). L'utente accetta l'invito dalla dashboard.

La SSO non aggira questa regola. In modalità solo, la SSO non crea mai account. Le sole origini degli account sono il
bootstrap del Super Admin e i percorsi sopra.

| Ruolo nel blog | Può | Non può |
| --- | --- | --- |
| `co_autore` (coautore) | Creare, modificare, inviare, pubblicare, rendere non pubblici ed eliminare post. Gestire file multimediali, pagine, categorie, note, pubblicazioni, la newsletter e la struttura della wiki. | Modificare le impostazioni del blog. Gestire membri o inviti (solo proprietario). Moderare i commenti. |
| `mediatore` (mediatore) | Moderare i commenti: elencare quelli in attesa, approvarli, rifiutarli, bloccare gli autori, vedere l'elenco dei bloccati. Vedere i blog riservati ai membri. | Scrivere nel blog. |

> **Nota:** L'interfaccia della modalità solo non mostra questi ruoli. La frase di invito nella dashboard riporta comunque il
> nome del ruolo.

### 2.6.2 Account lettore

**Solo modalità solo.** I lettori sono visitatori che si registrano su un'istanza solo. Possono commentare, segnalare
contenuti, seguire persone e blog, e gestire il proprio profilo. La registrazione dei lettori è **disattivata per
impostazione predefinita**.

Per attivarla, l'istanza richiede tutti questi elementi:

- SMTP. La registrazione invia un codice di 6 cifre via email, valido per 30 minuti.
- Una chiave segreta di Cloudflare Turnstile (`NOCT_TURNSTILE_SECRET_KEY`, oppure l'impostazione web `turnstile`).
- Una chiave del sito Turnstile (`NOCT_TURNSTILE_SITE_KEY`, oppure l'impostazione web), per il widget nel browser.

Poi il Super Admin attiva **Registrazione dei lettori** in `/admin/impostazioni`. L'attivazione viene rifiutata se manca
uno dei tre elementi. L'interfaccia mostra un avviso quando mancano SMTP o il captcha.

Regole per i lettori:

- L'accesso è negato per impostazione predefinita su ogni rotta autenticata. Una rotta si apre ai lettori solo quando il
  suo manifest dichiara `reader = true`.
- I lettori non compaiono nella directory degli utenti.
- I lettori possono eliminare il proprio account ed esportare i propri dati.
- I commenti di un lettore attendono la moderazione finché tre di essi non vengono approvati.

Gli account lettore non esistono su una piattaforma. Lì le rotte di registrazione rispondono `404`.

## 2.7 Il profilo lean

Il **profilo lean** è l'installazione funzionante più piccola. È il predefinito di `.env.example`, di `compose.yaml` e del
chart Helm. Avvia:

- PostgreSQL 16;
- l'API con il worker inline (nessun processo worker separato);
- il frontend;
- lo storage su filesystem locale, su un volume con nome (compose) o su un PersistentVolumeClaim (Helm).

Non avvia Redis, NATS, Garage, il servizio di moderazione delle immagini, il relay SMTP o MailHog. Il file
`.env.example` imposta `NOCT_MODULES` a 26 moduli: `link_preview`, `gdpr`, `auth_mfa`, `auth_sso`, `pages`,
`backup`, `comments`, `discovery`, `fragments`, `git_sync`, `graph`, `import`, `export`, `interests`, `legal`,
`newsletter`, `notes`, `publications`, `reports`, `taxonomy`, `wiki`, `branding`, `custom_domains`,
`custom_fields`, `snippets` e `layouts`.

I moduli **non** presenti in quell'elenco sono: `image_moderation`, `federation`, `directory` e `sandbox`. Attivali tramite
l'API di amministrazione quando ti servono.

> **Nota:** `NOCT_MODULES` si applica solo alla prima installazione. Dopo, vale lo stato nel database, e l'elenco
> sopra è solo il punto di partenza.

### 2.7.1 Manifest Kubernetes (riferimento platform)

I manifest Kustomize in `k8s/` sono il riferimento per il deployment **platform**. Includono Redis, NATS, il worker,
Garage, il servizio di moderazione e i sottodomini per blog. Puntano prima a K3s su un solo nodo. Il chart Helm in
`helm/notturni/` è l'alternativa: ha un valore predefinito solo e gli stessi componenti dietro ai values.

## 2.8 Profili compose e override

`compose.yaml` definisce l'intero stack locale. I servizi che appartengono a un profilo si avviano solo se ne indichi il
nome. La tabella li elenca.

| Profilo | Servizi | Scopo |
| --- | --- | --- |
| (nessuno) | `postgres`, `backend`, `frontend` | Stack solo lean. |
| `platform` | `redis`, `nats`, `garage`, `garage-bootstrap`, `s3-public`, `moderation`, `worker` | Componenti di piattaforma. |
| `mail-relay` | `smtp-relay` | Container smarthost Postfix. |
| `dev-mail` | `mailhog` | Cattura di email di test (solo sviluppo). |
| `observability` | `otel-collector`, `prometheus`, `grafana` | Tracce e dashboard (sviluppo e prove di monitoraggio). |

Il profilo `platform` richiede un secondo file. `compose.platform.yaml` punta il backend ai servizi di piattaforma: storage
S3, Redis, NATS e l'URL della moderazione. Aggiunge anche le dipendenze del backend e del worker. Il motivo è un limite
di `podman-compose` 1.6: fallisce su un `depends_on` con una `condition` che punta a un servizio di un profilo non attivo.

Il comando corretto per lo stack di piattaforma:

```bash
podman compose -f compose.yaml -f compose.platform.yaml --profile platform up -d --build
```

`--profile platform` da solo avvia i container, ma lascia il backend nella sua forma solo.

Imposta anche la modalità in `.env`: `NOCT_DEPLOYMENT_MODE=platform`, `NOCT_SUBDOMAINS_ENABLED=true` e
`NOCT_STORAGE_BACKEND=s3`. `scripts/gen-env.sh --platform` genera i segreti di S3 e Garage. Vedi
[Installazione](03-installation.md#34-metodo-a-compose-solo-lean).

> **Attenzione:** Il file compose pubblica porte sull'host (PostgreSQL `5432`, Redis `6379`, NATS `4222`, MailHog `1025` e
> `8025`, il servizio di moderazione `8100`, il frontend `3000` e il backend `127.0.0.1:8000`). È un file di sviluppo. Per
> un'istanza pubblica, rimuovi le porte o legarle a `127.0.0.1`, come descritto in
> [Installazione](03-installation.md#36-metodo-c-compose-su-un-host-pubblico).

## 2.9 Attivare un componente

Ogni componente opzionale ha un proprio interruttore. La tabella elenca la variabile o il valore che lo attiva in ogni
configurazione.

| Componente | Ambiente (`.env`, `k8s/configmap.yaml`) | Compose | Values Helm |
| --- | --- | --- | --- |
| Redis | `NOCT_REDIS_URL` oppure `NOCT_REDIS_HOST` | `--profile platform` più il file di override | `redis.enabled=true` |
| NATS e worker separato | `NOCT_NATS_URL`; l'API poi gira senza il worker inline | `--profile platform` più il file di override | `nats.enabled=true` (distribuisce anche il `worker`) |
| Storage S3 | `NOCT_STORAGE_BACKEND=s3` e le variabili `NOCT_S3_*` | `--profile platform` (Garage) | `storage.type=s3` con `storage.s3.*`, oppure `storage.s3.garage.enabled=true` |
| Sottodomini | `NOCT_SUBDOMAINS_ENABLED=true`, `NOCT_CORS_ORIGIN_REGEX`, un record DNS wildcard e un certificato | solo `.env` | `subdomains.enabled=true` (richiede `mode=platform`) |
| Moderazione delle immagini | `NOCT_MODERATION_SERVICE_URL` e `image_moderation` nei moduli attivi | `--profile platform` più il file di override | `moderation.enabled=true` |
| SMTP | `NOCT_SMTP_HOST` e le variabili correlate | `.env`; `--profile mail-relay` per `smtp-relay`; `--profile dev-mail` per MailHog | `smtp.host`, oppure `smtp.relay.enabled=true` |

Due regole valgono per tutti questi casi:

- Attivare un componente non attiva il modulo che lo usa. Attiva il modulo nell'API di amministrazione (oppure in
  `NOCT_MODULES` per una prima installazione). Per esempio, la moderazione delle immagini richiede sia l'URL sia il
  modulo `image_moderation`.
- Il chart Helm rifiuta alcune combinazioni al momento del rendering. Per esempio, rifiuta più di una replica del
  backend con storage locale, oppure più di una replica senza NATS.

## 2.10 Cambiare la modalità di un'istanza esistente

La modalità viene letta da `NOCT_DEPLOYMENT_MODE` all'avvio del processo. Il database conserva i propri dati dopo un
cambio. Il repository non documenta alcuno strumento che converta i dati di una modalità nell'altra. Prima di un cambio,
decidi cosa succede agli utenti e ai blog esistenti, ed esporta i loro dati.

- **Lo stato dei moduli** è memorizzato nel database e sopravvive a un cambio di modalità. `image_moderation` resta attivo
  dopo un passaggio da platform a solo, finché non lo disattivi nell'API di amministrazione, qualunque cosa dica
  `NOCT_MODULES`.
- **I componenti** (Redis, NATS, storage S3, sottodomini) seguono l'ambiente della nuova configurazione. Vedi
  [2.9](#29-attivare-un-componente).

> **Attenzione:** Prima di qualsiasi cambio di modalità, esegui un dump del database e una copia dello storage. Vedi
> [Backup e ripristino](11-backup-and-restore.md).

## 2.11 Scalare per modalità

| Modalità | Repliche | Requisito |
| --- | --- | --- |
| Solo, storage locale | Una replica dell'API | Lo storage locale è un unico volume in lettura e scrittura. |
| Solo, storage S3 e NATS | Possibili più repliche dell'API | Redis per i rate limit condivisi. Tieni il worker separato o inline, secondo la configurazione. |
| Platform | Più repliche di API e worker | Redis, NATS e storage S3. Il worker usa l'elezione atomica del leader per i job periodici, quindi più repliche non eseguono due volte lo stesso job. |

I manifest Kubernetes si scalano con `kubectl scale`. Il chart Helm usa `strategy: Recreate` per il backend con storage
locale, perché il volume è montato da un solo pod. Un aggiornamento causa quindi un breve downtime. Con storage S3, il
backend usa un aggiornamento progressivo (rolling update).

---

Precedente: [1. Architettura](01-architecture.md) · [Indice](../README.md) · [Successivo: 3. Installazione](03-installation.md)
