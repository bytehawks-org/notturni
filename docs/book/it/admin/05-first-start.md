# 5. Primo avvio

Questo capitolo copre le prime ore di una nuova istanza. Spiega come viene creato il primo Super Admin, cosa fa e cosa
non fa la configurazione guidata, quali impostazioni di piattaforma rivedere prima di aprire il sito agli utenti, e quali
controlli mostrano che l'istanza funziona. Installa prima il software ([Installazione](03-installation.md)) e imposta le
variabili che ti servono ([Configurazione](04-configuration.md)).

Gli esempi usano `localhost` per uno stack compose locale. Su un'istanza pubblica, sostituiscilo con il tuo dominio, per
esempio `https://example.com`.

## Indice

- [5.1 Prima del primo avvio](#51-prima-del-primo-avvio)
- [5.2 Creare il primo Super Admin](#52-creare-il-primo-super-admin)
- [5.3 Primo accesso](#53-primo-accesso)
- [5.4 La configurazione guidata](#54-la-configurazione-guidata)
- [5.5 Impostazioni di piattaforma da controllare per prime](#55-impostazioni-di-piattaforma-da-controllare-per-prime)
- [5.6 Nomi riservati](#56-nomi-riservati)
- [5.7 Autenticazione a più fattori per gli amministratori](#57-autenticazione-a-più-fattori-per-gli-amministratori)
- [5.8 Primi controlli](#58-primi-controlli)
- [5.9 Problemi al primo avvio](#59-problemi-al-primo-avvio)
- [5.10 Checklist](#510-checklist)

## 5.1 Prima del primo avvio

Decidi questi valori prima del primo avvio. La maggior parte viene letta una sola volta, quando il database è vuoto.
Cambiare la variabile in seguito non cambia l'istanza.

| Decisione | Variabile | Letta a | Note |
| --- | --- | --- | --- |
| Modalità di deployment | `NOCT_DEPLOYMENT_MODE` | Ogni avvio | `platform` o `solo`. Vedi [Modalità di deployment](02-deployment-modes.md). |
| Host pubblico | `NOCT_INSTANCE_FQDN` | Ogni avvio | Usato per i link e i cookie. |
| Lingua predefinita dell'interfaccia | `NOCT_DEFAULT_LOCALE` | Solo alla prima installazione | Predefinito `it`. Le modifiche successive si fanno in **Impostazioni piattaforma**. |
| Modalità di registrazione | `NOCT_REGISTRATION_MODE` | Solo alla prima installazione | Predefinito `open`. Le modifiche successive si fanno in **Impostazioni piattaforma**. |
| Elenco dei moduli | `NOCT_MODULES` | Solo alla prima installazione | Predefinito: i moduli `default_enabled` dei manifest. Vedi [Moduli](08-modules.md). |
| Primo Super Admin | `NOCT_SUPER_ADMIN_USERNAME`, `NOCT_SUPER_ADMIN_EMAIL`, `NOCT_SUPER_ADMIN_PASSWORD` | Ogni avvio, finché l'account non esiste | Vedi [5.2](#52-creare-il-primo-super-admin). |

La fonte di ogni valore e la sua precedenza sono in [4.1](04-configuration.md#411-fonti-e-precedenza).
`NOCT_MODULES` popola la tabella dei moduli solo quando la tabella è vuota. Dopo, la tabella decide lo stato di ogni
modulo. Le regole di risoluzione sono in `crates/noct-core/src/registry.rs`.

Genera i segreti prima di avviare lo stack. Lo script `scripts/gen-env.sh` scrive un file `.env` con modalità 600 e
stampa la password del Super Admin una sola volta. Vedi [3.3](03-installation.md#33-segreti-e-primo-env).
Conserva la password stampata in un gestore di password.

> **Attenzione:** `NOCT_SUPER_ADMIN_PASSWORD` non deve essere il valore di `.env.example`. Il backend lo rifiuta e il
> Super Admin non viene creato.

## 5.2 Creare il primo Super Admin

Il backend crea il primo Super Admin all'avvio, a partire dalle tre variabili `NOCT_SUPER_ADMIN_*`. Nessuno deve accedere
al database né eseguire un comando.

### 5.2.1 Regole

- **Tutte e tre le variabili sono obbligatorie.** Se manca `NOCT_SUPER_ADMIN_USERNAME` o `NOCT_SUPER_ADMIN_EMAIL`, non viene
  creato nulla e non viene registrato alcun avviso. Se è impostata solo l'email e manca la password, il backend registra
  l'avviso `NOCT_SUPER_ADMIN_EMAIL è impostata ma manca NOCT_SUPER_ADMIN_PASSWORD` (manca la password) e non crea l'account.
- **Lo username deve rispettare le regole degli username.** Ha da 3 a 32 caratteri. Può contenere lettere minuscole, cifre,
  `-` e `_`. Un trattino o un underscore non può iniziare o finire il nome, e due di essi non possono seguirsi. I nomi
  `me`, `admin`, `api`, `www`, `root`, `system`, `notturni`, `support`, `help`, `moderator`, `moderatore`, `null`,
  `undefined`, `search` e `users` vengono rifiutati.
- **L'email viene normalizzata.** Il backend elimina gli spazi attorno all'indirizzo e lo converte in minuscolo prima di
  salvarlo e prima di cercare duplicati.
- **La password deve avere almeno 10 caratteri.** Il limite conta i caratteri, non i byte. Il massimo è 1024 byte. Il
  segnaposto di `.env.example` viene rifiutato.
- **La creazione è idempotente.** A ogni avvio, il backend controlla se lo username o l'email appartengono già a un
  account. Se sì, non fa nulla e non restituisce errori. Un riavvio non modifica mai un account esistente, anche se la
  password in `.env` è diversa.
- **I fallimenti non fermano l'avvio.** Se una regola non è rispettata, il backend registra l'errore
  `creazione del Super Admin non riuscita` (creazione del Super Admin non riuscita) e continua. L'API parte quindi senza un
  Super Admin. Leggi il log dell'API per trovare il motivo, correggi la variabile e riavvia l'API.

Quando l'account viene creato, il backend scrive l'evento di audit `auth.super_admin_bootstrap` con lo username e
l'attore `System`. L'evento compare nel registro di audit ([6.9](06-admin-dashboard.md#69-registro-di-audit-adminregistro)).

### 5.2.2 Procedura per uno stack compose Podman

1. Apri `.env` nella radice del repository. Controlla che le tre variabili siano impostate:

   ```bash
   grep -E '^NOCT_SUPER_ADMIN_(USERNAME|EMAIL|PASSWORD)=' .env | sed 's/PASSWORD=.*/PASSWORD=<nascosta>/'
   ```

2. Avvia lo stack:

   ```bash
   podman compose up -d --build
   ```

3. Leggi il log dell'API e cerca la riga `Super Admin creato da NOCT_SUPER_ADMIN_*`:

   ```bash
   podman compose logs backend | grep -i "super admin"
   ```

4. Se la riga non compare, cerca `creazione del Super Admin non riuscita` nello stesso output. Leggi il testo dell'errore
   che la segue, correggi la variabile in `.env` e riavvia il backend:

   ```bash
   podman compose up -d --force-recreate backend
   ```

### 5.2.3 Procedura per Kubernetes e Helm

- **Manifest Kustomize.** Imposta `NOCT_SUPER_ADMIN_USERNAME`, `NOCT_SUPER_ADMIN_EMAIL` e `NOCT_SUPER_ADMIN_PASSWORD` nel
  Secret (`k8s/secret.example.yaml` è il modello). Il backend le legge tramite `envFrom`. Poi controlla i log del backend
  con `kubectl logs deploy/backend`.
- **Chart Helm.** Imposta `admin.email` e, se vuoi un nome diverso, `admin.username` (predefinito `superadmin`). Il chart
  aggiunge `NOCT_SUPER_ADMIN_PASSWORD` al Secret generato `<fullname>-secrets`, dove `<fullname>` è il nome della release
  come lo rende il chart. Leggi la password con:

  ```bash
  kubectl get secret <fullname>-secrets -o jsonpath='{.data.NOCT_SUPER_ADMIN_PASSWORD}' | base64 -d; echo
  ```

  [docs/HELM.md](../../../HELM.md) descrive la convenzione dei nomi e le chiavi del Secret.
- **Secret esistente.** Con `secrets.existingSecret`, devi fornire tu la chiave `NOCT_SUPER_ADMIN_PASSWORD`. Se
  `admin.email` è impostata e la chiave manca, il backend parte normalmente, non crea alcun Super Admin e registra un
  avviso. Aggiungi la chiave e riavvia il backend, oppure registra il primo utente (vedi
  [5.3.2](#532-modalità-solo-primo-account-registrato)).

### 5.2.4 Modificare il Super Admin in seguito

Il bootstrap non aggiorna un account. Per cambiare la password del Super Admin dopo il primo avvio, usa l'interfaccia web
quando hai effettuato l'accesso, oppure il comando di recupero descritto in
[13. Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md) per un account senza accesso alla sua email.
Cambiare `NOCT_SUPER_ADMIN_PASSWORD` in `.env` non ha effetto su un account esistente.

## 5.3 Primo accesso

### 5.3.1 Il login usa l'indirizzo email

Il modulo di login chiede l'**email** e la password. La pagina di accesso dichiara che lo username non viene mai usato per
l'accesso. Usa il valore di `NOCT_SUPER_ADMIN_EMAIL`. Il backend salva gli indirizzi in minuscolo.

> **Nota:** L'endpoint API è `POST /api/v1/auth/login`, e anch'esso richiede `email`. Il corpo della richiesta è descritto
> in [docs/API.md](../../../API.md).

Apri il sito all'URL pubblico (`NOCT_SITE_URL` oppure, con compose, `http://localhost:3000`). Apri la pagina di accesso,
inserisci email e password, e seleziona **Accedi**. Dopo il primo accesso, il menu della dashboard mostra le voci di
amministrazione. Le voci visibili dipendono dal tuo ruolo. Le etichette dei ruoli sono in [6.2](06-admin-dashboard.md#62-chi-vede-cosa).

<!-- SCREENSHOT: Pagina di login con i campi email e password, vuoti, su una nuova istanza -->
<!-- ![Pagina di login su una nuova istanza](../../images/it/first-start-1.png) -->

### 5.3.2 Modalità solo: primo account registrato

> **Solo modalità solo.**

In modalità `solo`, il primo account creato su un database vuoto diventa Super Admin. Il codice è in
`crates/noct-auth/src/handlers_impl.rs`. La stessa transazione crea il blog principale per quell'account. Dopo che l'account
esiste, la registrazione restituisce un errore di conflitto (HTTP 409). Gli altri utenti non possono registrarsi.

Conseguenza: se `NOCT_SUPER_ADMIN_*` è impostata, il Super Admin esiste prima che chiunque apra la pagina di registrazione.
Il modulo di registrazione restituisce allora l'errore di conflitto. Usa le variabili di bootstrap, oppure lasciale tutte
vuote e registra tu il primo account. Non fare entrambe le cose.

> **Nota:** La guida `GETTING_STARTED.md` descrive un passaggio di registrazione che funziona solo quando le tre variabili
> sono vuote. Segui le variabili che hai impostato in `.env`.

### 5.3.3 Modalità platform: nessuna promozione automatica

> **Solo modalità platform.**

In modalità `platform`, un account registrato parte sempre con il ruolo `utente`. Solo le variabili di bootstrap, una
modifica manuale nel database, oppure un Super Admin esistente possono assegnare un ruolo superiore. Senza
`NOCT_SUPER_ADMIN_*`, il primo Super Admin va creato a mano. Non farlo su un database di produzione. Preferisci le variabili
di bootstrap, che il backend controlla e registra nell'audit.

## 5.4 La configurazione guidata

La configurazione guidata è un modulo che scrive un testo di configurazione. Non modifica l'istanza in esecuzione.

- **Indirizzo:** `/admin/setup`.
- **Chi può aprirla:** solo un Super Admin. Gli altri utenti vedono il testo di errore `Solo un Super Admin può aprire la configurazione guidata.`
- **Voce di menu:** **Configurazione guidata** compare nella sezione **Sistema**, solo in modalità **solo**.
- **Banner:** in modalità solo, un Super Admin vede un banner sulle pagine di amministrazione, con il testo
  `Primo avvio? La configurazione guidata genera .env e values Helm per la tua istanza.`. Il banner ha due pulsanti,
  **Apri la procedura** e **Chiudi**. Chiudere il banner salva un flag nel local storage del browser (chiave
  `noct.setupWizardDismissed`). Il flag vale per un solo browser. Gli altri browser mostrano ancora il banner.
- **Modalità platform:** la configurazione guidata non è nel menu. È raggiungibile allo stesso indirizzo, e la pagina
  delle impostazioni di piattaforma la collega sotto **Infrastruttura**.

La configurazione guidata non chiama mai l'API. Il suo output sono due blocchi di testo, **.env** e **Helm values.yaml**.
Ogni blocco ha un pulsante **Copia**. I segreti non vengono mai richiesti: ogni segreto è un segnaposto `<generate>` che
sostituisci con un valore tuo, oppure che conservi in un Secret esistente.

<!-- SCREENSHOT: Configurazione guidata con la scheda Domande compilata per un'installazione platform, e il blocco .env generato visibile -->
<!-- ![Output della configurazione guidata per un'installazione platform](../../images/it/first-start-2.png) -->

### 5.4.1 Domande

| Domanda | Opzioni | Predefinito in solo | Predefinito in platform | Effetto nell'output generato |
| --- | --- | --- | --- | --- |
| **Modalità di installazione** | `solo`, `platform` | `solo` | `platform` | Imposta `NOCT_DEPLOYMENT_MODE`. |
| **Host pubblico (ingress.host)** | Testo. Vuoto usa `example.com` | vuoto | vuoto | Imposta `NOCT_INSTANCE_FQDN` e l'host dell'ingress Helm. |
| **Alias del dominio (opzionale)** | Testo, separato da virgola, spazio o a capo | vuoto | vuoto | Solo Helm. Ogni alias reindirizza in modo permanente all'host pubblico. Funziona con Traefik. |
| **Storage** | **Filesystem locale**, `S3`, `Garage` | Filesystem locale | `S3` | Imposta `NOCT_STORAGE_BACKEND` e le variabili corrispondenti. |
| **Cache** | **Nessuna (in memoria)**, `Redis` | Nessuna | `Redis` | Imposta le variabili della cache. |
| **Email (SMTP)** | **Nessuna**, **Host SMTP**, **Servizio relay** | Nessuna | Host SMTP | Imposta le variabili SMTP. Con **Servizio relay** la procedura chiede anche un host upstream. |
| **Blog su sottodomini** | Attivo o disattivo | Disattivo | Attivo | Imposta `NOCT_SUBDOMAINS_ENABLED`. |
| **Servizio di moderazione immagini** | Attivo o disattivo | Disattivo | Attivo | Aggiunge `image_moderation` a `NOCT_MODULES`. |
| **Bus di messaggi NATS** | Attivo o disattivo | Disattivo | Attivo | Con NATS attivo, imposta `NOCT_NATS_URL=nats://nats:4222`. Con NATS disattivo, imposta un `NOCT_NATS_URL` vuoto e `NOCT_WORKER_INLINE=true`, quindi l'API esegue il worker nello stesso processo. |
| **Inserisci questa piattaforma nella directory pubblica** | Attivo o disattivo (solo platform) | non mostrata | Disattivo | Imposta `NOCT_DIRECTORY_REGISTER`. |
| **Descrizione per la directory** | Fino a 300 caratteri (solo platform, con l'adesione attiva) | vuoto | vuoto | Imposta `NOCT_DIRECTORY_DESCRIPTION`. |
| **Lingue per la directory** | Separate da virgola, fino a 10 tag (solo platform, con l'adesione attiva) | vuoto | vuoto | Imposta `NOCT_DIRECTORY_LANGUAGES`. |

Le domande sulla **Directory** compaiono solo in modalità platform. L'adesione è disattivata per impostazione predefinita, e
la directory non riceve nulla finché non la attivi. Il modulo `directory` e le impostazioni della federazione sono descritti
in [8. Moduli](08-modules.md) e in [15. Federazione e directory](15-federation-and-directory.md).

### 5.4.2 `.env` generato

Il blocco **.env** contiene sempre:

- `NOCT_DEPLOYMENT_MODE`, `NOCT_INSTANCE_FQDN`, `NOCT_SUBDOMAINS_ENABLED`.
- `NOCT_MODULES`, un elenco dei moduli che la procedura attiva. L'elenco di base, in `frontend/src/lib/setup-wizard.ts`,
  ha 21 nomi: `link_preview`, `gdpr`, `auth_mfa`, `auth_sso`, `pages`, `backup`, `comments`, `discovery`, `fragments`,
  `git_sync`, `graph`, `interests`, `legal`, `newsletter`, `notes`, `publications`, `reports`, `taxonomy`, `wiki`,
  `branding`, `custom_domains`. Aggiunge `image_moderation` quando la moderazione è attiva. L'elenco non include
  `federation`, `directory` o `sandbox`.
- Le variabili di storage per il backend scelto. Con **Filesystem locale**, l'output imposta
  `NOCT_STORAGE_BACKEND=localstorage` e `NOCT_LOCAL_STORAGE_PUBLIC_URL=https://<host>/storage`. Con **Garage**, imposta
  `NOCT_STORAGE_BACKEND=s3` e `NOCT_S3_ENDPOINT_URL=http://garage:3900`.
- I segnaposto dei segreti. Sostituisci ogni `<generate>` prima di avviare lo stack.

Il blocco **Helm values.yaml** riporta le stesse scelte per [docs/HELM.md](../../../HELM.md). La chiave `modules` non viene
mai scritta, quindi il chart usa il proprio elenco predefinito.

> **Attenzione:** l'output della configurazione guidata è un punto di partenza. Leggi ogni riga prima di copiarla in `.env`
> o in `values.yaml`. Un host pubblico errato rompe i link di accesso e i cookie.

### 5.4.3 Procedura

1. Accedi come Super Admin e apri `/admin/setup`.
2. Rispondi a ogni domanda. Per un'istanza pubblica, inserisci prima l'host pubblico, perché gli altri campi lo usano.
3. Fai clic su **Copia** nel blocco **.env**. Incollalo in un nuovo file `.env`, oppure uniscilo a quello esistente.
4. Sostituisci ogni valore `<generate>`. Usa un valore casuale lungo per ogni segreto, per esempio con
   `openssl rand -base64 32`.
5. Copia il blocco **Helm values.yaml** nel tuo file di values, se usi il chart.
6. Avvia lo stack oppure aggiorna il chart. I nuovi valori si applicano al successivo riavvio del processo.

La configurazione guidata non convalida il file generato rispetto all'istanza in esecuzione. Usa i controlli di
[5.8](#58-primi-controlli) dopo ogni modifica.

## 5.5 Impostazioni di piattaforma da controllare per prime

La pagina **Impostazioni piattaforma** si trova su `/admin/impostazioni` (nel menu, **Impostazioni piattaforma**, nella
sezione **Sistema**). Solo un Super Admin può aprirla. Ogni salvataggio viene scritto nel registro di audit.

Leggi la pagina dall'alto in basso prima di aprire l'istanza. La tabella elenca i controlli che influiscono su una nuova
istanza. La descrizione completa della pagina e delle altre schede di impostazioni è in
[6.8](06-admin-dashboard.md#68-impostazioni-di-piattaforma-adminimpostazioni).

| Controllo | Predefinito | Intervallo o valori | Cosa controllare su una nuova istanza |
| --- | --- | --- | --- |
| **Modalità di installazione** | Valore di `NOCT_DEPLOYMENT_MODE` | Sola lettura | La pagina indica che `solo` nasconde la gestione degli utenti. Cambia la modalità nell'ambiente, non qui. |
| **Lingua predefinita dell'interfaccia** | `it` | **Italiano**, **Inglese** | Usata per i visitatori e per i nuovi account. Ogni utente può cambiarla nel profilo. |
| **Registrazione** | `open` (da `NOCT_REGISTRATION_MODE` alla prima installazione) | **Aperta**, **Su invito**, **Chiusa** | **Su invito** e **Chiusa** bloccano le nuove registrazioni con messaggi diversi. Gli inviti non sono ancora gestiti dalla piattaforma. |
| **Provider SSO** | Tutti i provider configurati | Si possono selezionare solo i provider con client ID e segreto nell'ambiente | Senza selezione, tutti i provider configurati sono attivi. |
| **Richiedi MFA agli amministratori** | Disattivo | Attivo o disattivo | Attivalo prima di invitare amministratori. Vedi [5.7](#57-autenticazione-a-più-fattori-per-gli-amministratori). |
| **Nomi di spazi riservati** | Solo l'elenco integrato | Elenco libero, mostrato in chip | Solo modalità platform. Vedi [5.6](#56-nomi-riservati). |
| **Soglia moderazione immagini** | `0.80` | Cursore da `0.50` a `0.99`, passo `0.01` | Mostrata solo quando il modulo `image_moderation` è attivo. Sopra la soglia, l'immagine viene sfocata e messa in coda. Se il servizio di moderazione è giù, l'upload viene accettato (fail open). |
| **Spazi massimi per utente** | `5` | Da `1` a `100` | Limite al numero di spazi che un utente può possedere. In modalità solo, il blog principale non conta. |
| **Archiviazione massima per spazio (MB)** | Nessun limite (`0`) | `0` oppure fino a `1048576` | `0` significa nessun limite. Il valore conta i file multimediali e i backup Markdown di uno spazio. |
| **Conservazione registro di audit (giorni)** | `35` | Da `7` a `3650` | Gli eventi più vecchi vengono cancellati dal database dopo essere stati archiviati, se l'archiviazione è attiva. Vedi [6.9](06-admin-dashboard.md#69-registro-di-audit-adminregistro). |
| **Conservazione archivi di audit (giorni)** | `365` | Da `30` a `3650` | I file di archivio settimanali su storage vengono cancellati oltre questo limite. |
| **Commenti anonimi (consentiti a livello di piattaforma)** | Disattivo | Attivo o disattivo | Attiva l'opzione per i commenti anonimi su ogni spazio. Ogni spazio sceglie comunque la propria politica. |
| **Registrazione dei lettori** | Disattiva | Attiva o disattiva | **Solo modalità solo.** Richiede un server SMTP e un captcha Turnstile. Vedi [9.5](09-storage-and-email.md#95-configurazione-smtp). |
| **Footer** | Vuoto | Quattro campi Markdown, 5000 caratteri ciascuno | La colonna 1 e la colonna 2 possono essere sostituite da uno spazio. La colonna 3 e la barra inferiore le imposta solo la piattaforma. |
| **Verifica** | Vuoto | Liste di email, username e domini | **Solo modalità platform.** Le regole dei sigilli sono in [6.8](06-admin-dashboard.md#68-impostazioni-di-piattaforma-adminimpostazioni). |
| **Interessi utente** | Elenco predefinito da `NOCT_DEFAULT_INTERESTS` | Chiavi e traduzioni | **Solo modalità platform.** Ogni utente può sceglierne fino a 5. |

Due sezioni della pagina sono in sola lettura: **Infrastruttura** e la modalità di installazione. L'infrastruttura si
imposta con le variabili `NOCT_*` o con i values di Helm. Le uniche eccezioni sono le schede SMTP, storage, Turnstile, SSO
e backup, che si salvano dal web. I loro segreti richiedono `NOCT_SECRETS_KEY`. Vedi [9. Storage ed email](09-storage-and-email.md).

### 5.5.1 Procedura: salvare le impostazioni di base

1. Apri `/admin/impostazioni`.
2. Modifica i controlli che ti servono. Il pulsante **Salva** resta disabilitato finché il modulo non cambia.
3. Fai clic su **Salva**. Il messaggio **Impostazioni salvate** compare quando la modifica è memorizzata.
4. Se il salvataggio fallisce, leggi il messaggio sopra il modulo. Un errore di convalida lascia invariati gli altri campi.

## 5.6 Nomi riservati

I nomi riservati proteggono le rotte della piattaforma e gli host di infrastruttura, impedendo che vengano usati come nomi di
spazi. Si applicano due elenchi, e le regole cambiano secondo la modalità.

### 5.6.1 Nomi integrati

L'elenco integrato è in `crates/noct-blogs/src/rules.rs`:

- **Nomi di infrastruttura** (`INFRASTRUCTURE_SLUGS`): `www`, `mail`, `api`, `admin`, `s3`, `monitor`, `stats`, `status`.
  Nessuno può creare uno spazio con questi nomi, in nessuna modalità.
- **Nomi di piattaforma** (`RESERVED_BLOG_SLUGS`, usati per l'autoservizio): `blog`, `www`, `mail`, `journal`, `api`, `admin`,
  `monitor`, `stats`, `status`, `search`, `users`, `s3`.
- **Nomi di rotta** (`SOLO_ROUTE_COLLISIONS`, in modalità `solo`): `admin`, `api`, `archivio`, `bibliografia`, `blogs`, `cronologia`, `dashboard`,
  `forgot-password`, `link`, `login`, `mappa`, `media`, `newsletter`, `p`, `pagina`, `post`, `pub`, `register`, `search`,
  `sitemaps`, `tag`, `u`, `users`, `versioni`, `wiki`, `_next`, `storage`. Uno spazio in modalità solo non può usare uno di questi nomi, perché
  il nome nasconderebbe una rotta del sito.

### 5.6.2 Regole per uno spazio self-service

Un utente che crea uno spazio vede questi controlli:

- Il nome ha almeno 4 caratteri.
- Il nome usa solo lettere minuscole, cifre e trattini singoli tra di esse. Non può iniziare o finire con un trattino.
- Il nome non è nell'elenco dei nomi di piattaforma, e non è nell'elenco personalizzato.

### 5.6.3 Regole per uno spazio creato da un amministratore

Un amministratore (Super Admin o Amministratore) che crea uno spazio per un altro utente da `/admin/blog`, con **Crea uno
spazio per un utente**, può usare nomi brevi e riservati. I controlli sono:

- Il nome usa solo lettere minuscole, cifre e trattini, nella stessa forma descritta sopra.
- Il nome ha al massimo 63 caratteri (il limite di un'etichetta DNS).
- Il nome non è un nome di rotta e non è un nome di infrastruttura.

Il percorso dell'amministratore non controlla l'elenco personalizzato dei nomi riservati. Il commento nel codice avverte che
questa funzione non deve mai essere usata su un percorso self-service.

### 5.6.4 Nomi riservati personalizzati

In **Impostazioni piattaforma**, sezione **Spazi e moderazione**, il campo **Nomi di spazi riservati** mostra i nomi integrati
come chip grigi. Puoi aggiungere nomi tuoi. Scrivi un nome, poi fai clic su **Aggiungi**. Fai clic sulla `×` di un chip per
rimuoverlo.

- I nomi vengono convertiti in minuscolo prima del salvataggio.
- Il campo accetta qualsiasi nome. Il suggerimento dice `+ qualsiasi nome ≤ 3 caratteri`: ogni nome di 3 caratteri o meno è
  riservato, anche se non è nell'elenco.
- In modalità **solo**, questo campo è nascosto. Il backend rifiuta l'elenco in modalità solo.

## 5.7 Autenticazione a più fattori per gli amministratori

Imposta **Richiedi MFA agli amministratori** su attivo per far dipendere l'area di amministrazione da un secondo fattore.
Il commento del database dice che un amministratore senza MFA non può usare l'area di amministrazione finché il fattore non
è attivo. Il fattore è un'app TOTP o un codice via email, dal modulo `auth_mfa`. Il Super Admin richiede sempre il codice per
disattivare l'MFA. Disattivare l'MFA nel modulo può richiedere anche un codice valido, controllato da
`NOCT_MFA_DISABLE_REQUIRES_CODE` (predefinito `true`).

Prima di attivare l'impostazione:

1. Accedi con l'account Super Admin e attiva l'MFA nel tuo profilo.
2. Verifica che il modulo `auth_mfa` sia attivo. Vedi [8. Moduli](08-modules.md).
3. Chiedi a ogni amministratore di attivare l'MFA prima del successivo accesso.

> **Attenzione:** il modulo `auth_mfa` è un filtro di accesso. Spegnerlo rimuove il secondo fattore da ogni accesso. L'API
> chiede una conferma step-up prima di spegnere il modulo. Vedi [6.16](06-admin-dashboard.md#616-step-up-conferma-delle-azioni-sensibili) per lo step-up.

## 5.8 Primi controlli

Esegui questi controlli dopo il primo avvio e dopo ogni modifica all'ambiente. Ogni controllo ha un comando, il risultato
atteso e cosa fare quando fallisce.

### 5.8.1 Container e probe

Il backend espone due probe. `GET /api/v1/health` esegue `SELECT 1` su PostgreSQL e restituisce `{"status": "ok"}`.
`GET /api/v1/health/ready` controlla ogni servizio da cui dipende il traffico, e restituisce 503 se uno di essi è giù. I
dettagli dell'errore vanno nel log, non nella risposta. Compose usa la probe di readiness.

```bash
curl -fsS http://localhost:8000/api/v1/health
curl -fsS http://localhost:8000/api/v1/health/ready
```

Il frontend ha una probe superficiale che non chiama mai il backend:

```bash
curl -fsS http://localhost:3000/api/health
```

Il worker ascolta sulla porta 9464 in modalità `platform`. Il suo `GET /health` restituisce 200 finché l'heartbeat del worker
è recente, e 503 altrimenti:

```bash
curl -fsS http://localhost:9464/health
```

Controlla lo stato di ogni container:

```bash
podman compose ps
```

Un container marcato `unhealthy` ha una probe che fallisce. Leggi il suo log con `podman compose logs <servizio>`.

### 5.8.2 Configurazione pubblica

`GET /api/v1/config` è pubblico (`crates/noct-platform/api.toml`) e riporta i flag che usa il frontend.

```bash
curl -fsS http://localhost:8000/api/v1/config
```

Controlla questi campi: `deployment_mode`, `registration_mode` e i flag dei moduli. Se `deployment_mode` non è il valore che
hai impostato, l'API non sta leggendo la variabile che hai modificato. Riavvia l'API.

### 5.8.3 Controlli con accesso effettuato

Accedi come Super Admin e apri queste pagine in ordine:

1. **Panoramica** (`/admin`). La card **Servizi** mostra `ok`, `down` o `not configured` per ogni servizio che la piattaforma
   può controllare. La card **Monitoraggio** indica `Gli endpoint di monitoraggio sono spenti` quando
   `NOCT_MONITORING_TOKEN` è vuota. Vedi [6.1](06-admin-dashboard.md#61-panoramica-admin).
2. **Impostazioni piattaforma** (`/admin/impostazioni`). La card **Infrastruttura** mostra la modalità attiva, i moduli, il
   backend di storage, il bus di messaggi e la cache. Confronta ogni valore con il tuo piano.
3. **Impostazioni piattaforma**, card **Email in uscita (SMTP)**. Invia un messaggio di prova a un indirizzo che controlli. Il
   messaggio deve arrivare. Controlla il dominio del mittente con SPF, DKIM e DMARC. Vedi [9.5](09-storage-and-email.md#95-configurazione-smtp).
4. **Impostazioni piattaforma**, card **Storage dei file (S3)**. Carica un'immagine da uno spazio e apri il suo URL pubblico.
   Vedi [9.3](09-storage-and-email.md#93-storage-a-oggetti).
5. **Registro** (`/admin/registro`). L'evento `auth.super_admin_bootstrap` compare quando il Super Admin è stato creato dalle
   variabili.

### 5.8.4 Controlli da riga di comando

Lo strumento `noct-ctl` controlla i manifest e le migrazioni. I comandi sono gli stessi della pipeline CI. Eseguili dalla
radice del repository, con la stessa versione dell'API in esecuzione:

```bash
cargo run --locked -q -p noct-ctl -- validate
cargo run --locked -q -p noct-ctl -- migrate status
cargo run --locked -q -p noct-ctl -- modules
```

- `validate` controlla ogni manifest e le relazioni tra i moduli, incluse le differenze tra di essi.
- `migrate status` elenca ogni migrazione come applicata, da applicare, o modificata.
- `modules` elenca i moduli compilati con il loro stato.

Non eseguire `migrate apply` su un database di produzione durante il primo avvio senza un backup. Vedi
[13. Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md).

## 5.9 Problemi al primo avvio

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| Nessun Super Admin dopo l'avvio; riga di log `creazione del Super Admin non riuscita` | Una delle regole di [5.2.1](#521-regole) non è rispettata | Leggi l'errore dopo la riga. Correggi `.env` e riavvia il backend. |
| Riga di log `NOCT_SUPER_ADMIN_EMAIL è impostata ma manca NOCT_SUPER_ADMIN_PASSWORD` | La variabile della password è vuota o assente | Imposta `NOCT_SUPER_ADMIN_PASSWORD` e riavvia. |
| L'accesso con lo username fallisce | Il campo di login accetta l'email | Usa l'indirizzo email. |
| La registrazione restituisce un errore di conflitto (HTTP 409) in modalità solo | Il proprietario esiste già | Accedi con l'account proprietario. |
| Il menu di amministrazione non mostra **Impostazioni piattaforma** | L'account non è `super_admin` | Controlla il ruolo nel database oppure con un Super Admin esistente. |
| `/admin/setup` è vuota in modalità platform | La voce di menu è solo per la modalità solo | Scrivi l'indirizzo direttamente, oppure usa il collegamento nella pagina delle impostazioni di piattaforma. |
| La probe `/api/v1/health/ready` restituisce 503 | Una dipendenza è giù | Leggi il corpo della probe e controlla PostgreSQL, Redis e NATS. Vedi [12. Monitoraggio](12-monitoring.md). |
| Il test della posta fallisce | SMTP non impostato, oppure l'host rifiuta la connessione | Vedi [9.5](09-storage-and-email.md#95-configurazione-smtp). |
| Un'immagine caricata fallisce o non ha un URL pubblico | Variabili di storage o URL pubblico errati | Vedi [9.3](09-storage-and-email.md#93-storage-a-oggetti). |

## 5.10 Checklist

Conferma ogni voce prima di aprire l'istanza agli utenti.

1. `NOCT_DEPLOYMENT_MODE` corrisponde alla modalità che hai pianificato. Vedi [2](02-deployment-modes.md).
2. `NOCT_INSTANCE_FQDN` è l'host pubblico. Il browser lo raggiunge in HTTPS.
3. Il Super Admin accede con l'indirizzo email e la password che hai salvato.
4. Il Super Admin ha l'MFA attiva, e **Richiedi MFA agli amministratori** è attivo se hai altri amministratori.
5. **Lingua predefinita dell'interfaccia** e **Registrazione** sono impostate come hai pianificato.
6. **Nomi di spazi riservati** include i nomi che non vuoi offrire.
7. Un messaggio di prova arriva a un indirizzo esterno.
8. Un'immagine caricata si apre dal suo URL pubblico.
9. Le probe di salute rispondono OK, e la Panoramica mostra i servizi che ti aspetti.
10. I moduli che ti servono sono attivi, e quelli che non ti servono sono spenti. Vedi [8. Moduli](08-modules.md).
11. I backup sono configurati. Vedi [11. Backup e ripristino](11-backup-and-restore.md).
12. La checklist di configurazione in [4.20](04-configuration.md#420-checklist-prima-del-go-live) è completa.

---

Precedente: [4. Configurazione](04-configuration.md) · [Indice](../README.md) · [Successivo: 6. Dashboard di amministrazione](06-admin-dashboard.md)
