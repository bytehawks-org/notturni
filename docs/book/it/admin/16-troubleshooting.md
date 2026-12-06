# 16. Risoluzione dei problemi

Questo capitolo elenca i problemi che l'amministratore incontra più spesso, con i sintomi, le cause nel codice e i passaggi per
risolverli. Ogni problema parte dal sintomo che vedi: uno stato HTTP, un codice di errore, un messaggio nelle pagine di
amministrazione o una riga di log.

Per quasi ogni problema, inizia con tre verifiche:

1. Leggi lo stato dei servizi: `podman compose ps` (sviluppo) oppure `kubectl -n notturni get pods` (Kubernetes).
2. Leggi i log del servizio che fallisce. Per il backend: `podman compose logs --tail=200 backend`.
3. Controlla gli endpoint di salute e di monitoraggio (vedi [12. Monitoraggio](12-monitoring.md)). La rotta di salute è `GET /api/v1/health`.

Le sezioni sono raggruppate per area. La tabella in [16.1](#161-riferimento-rapido) è l'indice.

## Indice

- [16.1 Riferimento rapido](#161-riferimento-rapido)
- [16.2 Accesso e account](#162-accesso-e-account)
- [16.3 Limiti di frequenza e risposte 429](#163-limiti-di-frequenza-e-risposte-429)
- [16.4 Conferma step-up](#164-conferma-step-up)
- [16.5 Avvio e primo avvio](#165-avvio-e-primo-avvio)
- [16.6 Moduli](#166-moduli)
- [16.7 Segreti e impostazioni web](#167-segreti-e-impostazioni-web)
- [16.8 Storage e S3](#168-storage-e-s3)
- [16.9 Email e newsletter](#169-email-e-newsletter)
- [16.10 Media e immagini sensibili](#1610-media-e-immagini-sensibili)
- [16.11 Worker, job e dead letter](#1611-worker-job-e-dead-letter)
- [16.12 Accesso al monitoraggio](#1612-accesso-al-monitoraggio)
- [16.13 Backup e ripristino](#1613-backup-e-ripristino)
- [16.14 Migrazioni del database](#1614-migrazioni-del-database)
- [16.15 Federazione e directory](#1615-federazione-e-directory)
- [16.16 Comportamento dell'API che sembra un bug](#1616-comportamento-dellapi-che-sembra-un-bug)
- [16.17 Raccogliere informazioni per il supporto](#1617-raccogliere-informazioni-per-il-supporto)

## 16.1 Riferimento rapido

<!-- SCREENSHOT: Pagina delle impostazioni di amministrazione con un'impostazione nello stato `secrets_unreadable` -->
<!-- ![Pagina delle impostazioni di amministrazione con un'impostazione nello stato `secrets_unreadable`](../../images/it/16-troubleshooting-1.png) -->

| Sintomo | Causa probabile | Sezione |
| --- | --- | --- |
| `401` al login con un nome utente | Il login usa l'**indirizzo email**, non il nome utente | [16.2](#162-accesso-e-account) |
| `429` con un header `Retry-After` | Limite di frequenza raggiunto | [16.3](#163-limiti-di-frequenza-e-risposte-429) |
| `403` con `step_up_required` | L'azione sensibile richiede una nuova conferma | [16.4](#164-conferma-step-up) |
| Una modifica a `NOCT_MODULES` non ha effetto | Il database contiene lo stato dei moduli dopo il primo avvio | [16.6](#166-moduli) |
| `409` sulle impostazioni web o sulle chiavi di federazione | `NOCT_SECRETS_KEY` mancante | [16.7](#167-segreti-e-impostazioni-web) |
| Il blocco di un commentatore anonimo non blocca più | `NOCT_SECRETS_KEY` (o `NOCT_JWT_SECRET`, se la chiave non è impostata) è cambiata; l'hash salvato non corrisponde più | [16.7.3](#1673-il-blocco-di-un-commentatore-anonimo-non-funziona-più) |
| La scheda Impostazioni mostra `secrets_unreadable` | Il valore cifrato non si apre con la chiave attuale | [16.7](#167-segreti-e-impostazioni-web) |
| L'avvio fallisce sull'endpoint S3 | `NOCT_S3_ENDPOINT_URL` mancante o errato | [16.8](#168-storage-e-s3) |
| Immagini o file non si caricano | URL pubblico o policy del bucket errati | [16.8](#168-storage-e-s3) |
| Email non recapitata | Impostazioni SMTP o relay | [16.9](#169-email-e-newsletter) |
| Il lavoro in background non viene eseguito | Worker non attivo, oppure il job è disattivato | [16.11](#1611-worker-job-e-dead-letter) |
| Messaggi nello stream dei dead letter | Un job ha fallito tutti i tentativi | [16.11](#1611-worker-job-e-dead-letter) |
| `403` su `/api/v1/monitor/*` | Client fuori da `NOCT_MONITORING_ALLOWED_CIDRS`, oppure token errato | [16.12](#1612-accesso-al-monitoraggio) |
| Migrazione rifiutata | Il file di migrazione è cambiato dopo l'applicazione | [16.14](#1614-migrazioni-del-database) |
| I peer non verificano le tue firme di federazione | Record TXT DNS mancante o errato | [16.15](#1615-federazione-e-directory) |

## 16.2 Accesso e account

### 16.2.1 Il login fallisce con un nome utente corretto

**Sintomo:** `POST /api/v1/auth/login` risponde `401`, oppure il modulo di accesso rifiuta l'account.

**Causa:** il campo di login accetta solo l'**indirizzo email**. Il nome utente non funziona come identificativo di login.

**Rimedio:** usa l'indirizzo email dell'account. Se non lo conosci, leggilo nell'elenco utenti della dashboard di amministrazione
(vedi [6. Dashboard di amministrazione](06-admin-dashboard.md)).

### 16.2.2 Bloccati dopo più tentativi

**Sintomo:** `429` al login, oppure l'account riesce ad accedere solo dopo diversi minuti.

**Causa:** il login ha un limite per indirizzo IP (20 tentativi ogni 5 minuti) e per indirizzo email (5 tentativi ogni 5
minuti). Il limite è descritto in [10.4](10-security.md#104-limiti-di-frequenza). Il contatore scade da solo.

**Rimedio:** attendi il tempo indicato da `Retry-After`. Se devi accedere subito, un Super Admin può reimpostare la password
da riga di comando (vedi [10.2](10-security.md#102-password-username-e-indirizzi-email)).

### 16.2.3 Il reset della password non arriva

**Sintomo:** l'utente non riceve l'email di reset.

**Causa e rimedio:**

- L'email di reset usa le impostazioni SMTP dell'istanza. Prova le impostazioni nelle impostazioni di amministrazione (vedi
  [16.9](#169-email-e-newsletter)).
- La richiesta di reset ha un limite (20 per indirizzo IP e 5 per indirizzo email ogni 5 minuti). Un utente che chiede molte
  volte riceve `429` e nessuna nuova email.
- Un reset completato revoca tutte le sessioni attive dell'utente. La sola richiesta di reset non le revoca.

### 16.2.4 Il codice a due fattori viene rifiutato

**Sintomo:** il codice TOTP o il codice email viene rifiutato. Il messaggio indica che la sfida è scaduta.

**Causa:** la sfida MFA è valida per 5 minuti. Il codice email è valido per 10 minuti. I tentativi MFA sono limitati a 8 per
account ogni 5 minuti.

**Rimedio:** avvia di nuovo l'accesso per ottenere una nuova sfida. Controlla che l'orologio del dispositivo sia corretto, perché
TOTP dipende dall'ora. Un utente che ha perso il secondo fattore ha bisogno di un Super Admin che reimposti MFA secondo la tua
procedura.

### 16.2.5 La sessione finisce troppo presto

**Sintomo:** l'utente viene disconnesso dopo poco tempo.

**Causa:** il token di accesso dura 15 minuti e il browser lo rinnova con il cookie di refresh (`noct_refresh_token`). La
chiamata di refresh fallisce quando:

- il browser non invia il cookie di refresh (dominio errato, oppure un proxy che cambia il percorso);
- l'header `X-CSRF-Token` non corrisponde al cookie `noct_csrf_token` (`403`);
- il token di refresh è già stato usato (il riuso dà `401`).

Verifica che l'URL pubblico e il dominio dei cookie indichino lo stesso host. Vedi [10.3](10-security.md#103-sessioni-token-e-cookie).

### 16.2.6 L'accesso SSO fallisce

**Sintomo:** il provider torna al sito con un errore, oppure il callback fallisce.

**Causa e rimedio:**

- Il cookie di stato SSO (`noct_sso_state`) dura 600 secondi. Un flusso di accesso lento lo fa scadere. Ricomincia.
- L'URL di callback nelle impostazioni del provider deve corrispondere all'URL pubblico dell'istanza.
- Un provider che ha ruotato le sue chiavi richiede una nuova configurazione (vedi [10.6](10-security.md#106-accesso-esterno-sso)).

## 16.3 Limiti di frequenza e risposte 429

**Sintomo:** `429 Too Many Requests` con un header `Retry-After` in secondi.

Il limitatore usa una finestra fissa. Ogni limite in [10.4](10-security.md#104-limiti-di-frequenza) ha la sua finestra e la sua
chiave (indirizzo IP, indirizzo email o utente). Il valore di `Retry-After` è il tempo che resta nella finestra.

**Verifiche sulla causa:**

- Molti utenti dietro lo stesso proxy sembrano un solo indirizzo IP. Controlla `NOCT_TRUSTED_PROXIES` (default `1`). Un valore
  errato dà a ogni client l'indirizzo del proxy, oppure permette ai client di impostare il proprio indirizzo.
- Uno script o un monitor che interroga un endpoint può esaurire un limite per tutti gli utenti dello stesso indirizzo.

**Comportamento del limitatore quando Redis non è disponibile:** il comportamento dipende dalla chiamata. `check` fallisce in
modo aperto (la richiesta passa). `check_closed` fallisce in modo chiuso (la richiesta viene rifiutata). Cerca l'errore Redis nei
log del backend. Correggi prima la connessione (vedi [16.5](#165-avvio-e-primo-avvio)).

## 16.4 Conferma step-up

**Sintomo:** un'azione sensibile restituisce `403` con il codice `step_up_required`.

**Causa:** l'azione richiede un token step-up. Il token si invia nell'header `X-Noct-Step-Up` ed è valido per 300 secondi. La
finestra di amministrazione chiede la password e, quando MFA è attivo, il secondo fattore.

**Rimedio:**

- Nella dashboard, ripeti l'azione. La finestra si apre e chiede la password.
- Tramite API, ottieni un token con la rotta step-up (vedi [docs/API.md](../../../API.md)). Invialo nell'header.
- Un token smette di funzionare quando la password cambia. Smette di funzionare anche quando MFA viene attivato dopo l'emissione
  del token.
- Un token step-up è un bearer token. Chiunque lo possieda può usarlo per 5 minuti. Il logout non lo revoca.

Se la chiamata step-up restituisce `429`, è stato raggiunto il limite step-up (10 per utente e 20 per indirizzo IP ogni 5
minuti).

## 16.5 Avvio e primo avvio

### 16.5.1 Il backend si ferma all'avvio

**Sintomo:** il container `backend` termina, oppure il processo stampa un errore di configurazione.

**Causa:** il controllo della configurazione fallisce prima che il server parta. Cause tipiche:

- `NOCT_MONITORING_TOKEN` è impostato ed è più corto di 32 caratteri, oppure è il valore segnaposto. L'avvio si ferma (vedi
  [12.3](12-monitoring.md#123-abilitare-gli-endpoint-di-monitoraggio)).
- Manca una variabile richiesta dal backend di storage scelto (vedi [16.8](#168-storage-e-s3)).
- `NOCT_FEDERATION_MAX_LINKS` ha un valore non valido. L'avvio si ferma.
- Il database o NATS non sono raggiungibili. Il backend attende il servizio che il file compose dichiara come dipendenza.

**Rimedio:** leggi la prima riga di errore nel log. Indica la variabile o il servizio. Correggi il valore nel file di ambiente e
ricrea il servizio con `podman compose up -d --force-recreate backend`.

### 16.5.2 Errore di bootstrap al primo avvio

**Sintomo:** il primo avvio non crea il primo Super Admin, oppure il passaggio di bootstrap si ferma con un errore.

**Causa e rimedio:**

- La procedura del primo avvio viene eseguita una sola volta. Se si è interrotta a metà, leggi [5. Primo avvio](05-first-start.md)
  e controlla lo stato del database prima di rieseguirla.
- Su un database che contiene dati, ripristina un backup invece di reimpostarlo (vedi [11. Backup e ripristino](11-backup-and-restore.md)).

### 16.5.3 Il frontend non raggiunge l'API

**Sintomo:** il sito si carica, ma ogni chiamata fallisce con un errore di rete o un errore CORS nella console del browser.

**Causa:** l'URL pubblico dell'API e l'origine del frontend non corrispondono ai valori della configurazione. `NOCT_CORS_ORIGINS`
deve contenere l'origine del frontend. `NOCT_API_PUBLIC_URL` deve essere l'URL che usa il browser.

**Rimedio:** correggi le variabili in [docs/CONFIGURATION.md](../../../CONFIGURATION.md), poi ricrea i container di backend e
frontend.

## 16.6 Moduli

**Sintomo:** cambi `NOCT_MODULES`, ma lo stato del modulo non cambia. Oppure un modulo resta attivo dopo che lo hai rimosso dalla
variabile.

**Causa:** `NOCT_MODULES` si applica solo alla prima installazione. Dopo, decide la tabella dei moduli nel database. La variabile
non viene letta di nuovo.

**Rimedio:** cambia lo stato del modulo con l'API. La dashboard di amministrazione non ha un interruttore per i moduli.

```text
POST /api/v1/admin/modules/{name}/enable
POST /api/v1/admin/modules/{name}/disable
```

Solo un Super Admin può chiamare queste rotte. Un modulo da cui dipende un altro modulo non può essere disattivato prima del
modulo che ne dipende. Leggi la tabella delle dipendenze in [8. Moduli](08-modules.md). I suoi dati restano nel database.

## 16.7 Segreti e impostazioni web

### 16.7.1 Le impostazioni web o le chiavi di federazione rispondono 409

**Sintomo:** il salvataggio di un'impostazione segreta nelle impostazioni di amministrazione, oppure l'apertura delle chiavi di
federazione, restituisce `409`.

**Causa:** `NOCT_SECRETS_KEY` non è impostata. La chiave di cifratura è richiesta per salvare i segreti che arrivano dalle
impostazioni web. Anche la chiave dell'istanza di federazione è cifrata con la stessa chiave.

**Rimedio:** imposta `NOCT_SECRETS_KEY` nell'ambiente, conserva il valore nel tuo secret store (vedi
[10.11](10-security.md#1011-segreti-cosa-sono-e-come-proteggerli)) e riavvia il backend.

### 16.7.2 Impostazione mostra `secrets_unreadable`

**Sintomo:** un'impostazione nelle impostazioni di amministrazione mostra lo stato di problema `secrets_unreadable`. Il modulo che
la usa non funziona.

**Causa:** il valore salvato non si apre con la `NOCT_SECRETS_KEY` attuale. Cause tipiche: la chiave è stata cambiata, oppure il
database è stato ripristinato con una chiave diversa.

**Rimedio:**

1. Ripristina il valore precedente di `NOCT_SECRETS_KEY`, se lo hai.
2. Se la vecchia chiave è perduta, inserisci di nuovo il valore nelle impostazioni di amministrazione dopo aver impostato la
   nuova chiave.
3. Per svuotare una sezione che non puoi recuperare, esegui:

```text
podman compose exec backend noct-ctl settings reset <section>
```

Usa `settings reset` solo quando i valori devono essere inseriti di nuovo. Controlla il nome della sezione con `noct-ctl --help`.

> **Attenzione:** la chiave dell'istanza di federazione usa la stessa chiave di cifratura. Una `NOCT_SECRETS_KEY` cambiata rende
> inutilizzabile la chiave dell'istanza. Le chiavi di federazione mostrano allora `usable: false` (vedi
> [15.5](15-federation-and-directory.md#155-chiavi-dellistanza-stati-e-rotazione)).

### 16.7.3 Il blocco di un commentatore anonimo non funziona più

**Sintomo:** un commentatore anonimo bloccato può di nuovo commentare.

**Causa:** il blocco salva un hash con chiave dell'email. La chiave deriva da `NOCT_SECRETS_KEY`, oppure da `NOCT_JWT_SECRET`
se la chiave dedicata non è impostata. Una chiave cambiata fa smettere di corrispondere l'hash salvato. I blocchi degli account
registrati non sono interessati.

**Soluzione:** ripristina la chiave precedente, se la hai. Altrimenti blocca di nuovo il commentatore, da uno dei suoi commenti
nella coda di moderazione.

## 16.8 Storage e S3

### 16.8.1 L'avvio fallisce su S3

**Sintomo:** il backend si ferma all'avvio, con un errore sul backend di storage o sull'endpoint.

**Causa:** l'endpoint S3 non è configurato. Il codice non usa un endpoint predefinito né `localhost`. `NOCT_S3_ENDPOINT_URL` deve
essere impostato per ogni servizio compatibile con S3, incluso Garage.

**Rimedio:** imposta `NOCT_S3_ENDPOINT_URL` con l'indirizzo che il backend può raggiungere. Imposta la chiave di accesso e la chiave
segreta con `NOCT_S3_ACCESS_KEY_ID` e `NOCT_S3_SECRET_ACCESS_KEY`. Se sono vuote, si usa la catena di credenziali predefinita di
AWS. Imposta `NOCT_S3_REGION` quando il servizio lo richiede. Elenco completo: [docs/CONFIGURATION.md](../../../CONFIGURATION.md).

### 16.8.2 Immagini o file non si caricano nel browser

**Sintomo:** il media manca, oppure il browser mostra un'immagine non valida.

**Causa e rimedio:**

- L'URL pubblico nella configurazione non corrisponde all'URL che usa il browser.
- Con `NOCT_STORAGE_BACKEND=localstorage`, i file sono serviti dal backend. Controlla `NOCT_LOCAL_STORAGE_PUBLIC_URL`.
- Con S3, controlla che il bucket o l'endpoint pubblico consentano la lettura per l'URL pubblico. Controlla i nomi dei bucket
  `NOCT_S3_BUCKET_CONTENT`, `NOCT_S3_BUCKET_AVATARS` e `NOCT_S3_BUCKET_AUDIT`.

### 16.8.3 Lo storage non corrisponde dopo un ripristino

**Sintomo:** il database elenca file che non esistono nel bucket.

**Causa:** il database e gli oggetti sono stati salvati in momenti diversi, oppure la copia degli oggetti è fallita. Il modulo di
backup copia gli oggetti nella destinazione di backup, ma il ripristino dei file è un passaggio manuale (vedi
[11.9](11-backup-and-restore.md#119-ripristinare-i-file)).

**Rimedio:** ripristina i file degli oggetti dallo stesso punto di backup. Confronta le chiavi degli oggetti con le righe del
database prima di riaprire l'istanza agli utenti.

## 16.9 Email e newsletter

**Sintomo:** le email non vengono recapitate, oppure il test SMTP fallisce.

**Verifiche:**

1. Usa il test SMTP nelle impostazioni di amministrazione. La rotta di test è limitata a 5 chiamate all'ora.
2. Leggi nel log del backend l'errore SMTP. Controlla host, porta e modalità TLS del relay.
3. Per lo sviluppo, lo stack compose include `mailhog` e `smtp-relay`. Le email inviate lì non escono dallo stack.
4. Per una newsletter, controlla le impostazioni SMTP personalizzate dello spazio, se lo spazio le usa (vedi
   [09. Storage ed email](09-storage-and-email.md)).

## 16.10 Media e immagini sensibili

### 16.10.1 L'immagine sensibile è sfocata per tutti

**Sintomo:** un'immagine appare sfocata, e non c'è un pulsante per mostrarla.

**Causa:** la sfocatura deriva dalla regola CSS `.sensitive-image-wrapper img` in `frontend/src/app/globals.css`. La regola sfoca
ogni immagine nel wrapper. Il controllo di rivelazione (checkbox e overlay) esiste solo quando il componente `SensitiveImage.tsx`
renderizza il wrapper. Un wrapper senza il controllo di rivelazione lascia l'immagine sfocata senza modo di mostrarla.

**Rimedio:** segnala il problema come difetto. Il wrapper deve essere usato solo per le immagini segnalate come sensibili.

### 16.10.2 Il flag sensibile non ha effetto sulla copertina

**Sintomo:** invii `cover_image_is_sensitive` in una PATCH su un post, e non cambia nulla.

**Causa:** il flag ha effetto solo se la stessa PATCH invia anche un nuovo `cover_image_url`. È un comportamento voluto. Invia
entrambi i valori nella stessa richiesta.

### 16.10.3 Gli aggiornamenti parziali cancellano un campo

**Sintomo:** una PATCH imposta un booleano a `false` o lo cancella, anche se non lo hai inviato.

**Causa e rimedio:** gli endpoint PATCH dei post leggono la mappa JSON grezza. Distinguono una chiave assente, un `null` esplicito e
un valore (vedi `tristate_bool` in `crates/noct-posts/src/handlers_impl.rs`). Invia una chiave solo quando vuoi cambiarla. Invia
`null` solo quando vuoi svuotare il campo. Una chiave omessa mantiene il valore attuale.

### 16.10.4 La moderazione non viene eseguita

**Sintomo:** le immagini caricate non vengono controllate.

**Causa:** il servizio di moderazione delle immagini è spento, oppure l'URL è errato. Il modulo `image_moderation` richiede
`NOCT_MODERATION_SERVICE_URL` (vedi [7. Moderazione](07-moderation.md)).

## 16.11 Worker, job e dead letter

### 16.11.1 Il lavoro in background non viene eseguito

**Sintomo:** il lavoro programmato non parte. Per esempio, il backup giornaliero o l'archiviazione dell'audit non viene eseguito.

**Verifiche:**

1. Controlla che il servizio `worker` sia attivo: `podman compose ps worker`.
2. Controlla che il modulo del job sia attivo. Un modulo disattivato non esegue alcun job.
3. Controlla nel log del worker la presenza di errori all'avvio. Controlla che il worker raggiunga NATS e il database.

### 16.11.2 Dead letter

**Sintomo:** lo stream dei dead letter contiene messaggi, oppure l'amministrazione mostra job falliti.

**Causa:** un job ha fallito tutti i tentativi. Il valore `max_deliver` del job nel suo `module.toml` limita i tentativi. Il backoff
imposta il tempo tra i tentativi.

**Rimedio:**

1. Leggi il messaggio e il job che ha fallito nella vista di amministrazione. Trova la causa nel log del worker.
2. Correggi la causa (per esempio, un endpoint S3 non raggiungibile oppure un segreto mancante).
3. Il codice non ha un comando di redrive per i dead letter. Riesegui il lavoro dalla funzione che lo ha avviato, quando è possibile.

Vedi [13.7](13-maintenance-and-upgrades.md#137-dead-letter) per la conservazione dello stream dei dead letter e il loro monitoraggio.

## 16.12 Accesso al monitoraggio

**Sintomo:** `/api/v1/monitor/status` oppure `/metrics` risponde `401` o `403`.

**Causa:**

- `401`: il bearer token manca o è errato. Il token è `NOCT_MONITORING_TOKEN`. Il confronto elimina gli spazi iniziali e finali.
- `403`: il token è corretto, ma l'indirizzo del client non è in `NOCT_MONITORING_ALLOWED_CIDRS`. Il controllo avviene dopo quello sul
  token.
- `NOCT_TRUSTED_PROXIES` cambia l'indirizzo del client. Un valore errato fa usare al controllo CIDR l'indirizzo del proxy.

**Rimedio:** invia il token come `Authorization: Bearer <token>`. Aggiungi l'indirizzo del tuo sistema di monitoraggio alla lista
CIDR. Imposta `NOCT_TRUSTED_PROXIES` al numero di proxy davanti all'API. Vedi [12. Monitoraggio](12-monitoring.md).

## 16.13 Backup e ripristino

**Sintomo:** il job di backup fallisce, oppure l'oggetto di backup manca.

**Verifiche:**

1. Leggi nel log del worker il job `backup.run`. Il job ha `max_deliver` 2 e riprova dopo 30 minuti.
2. Controlla le impostazioni della destinazione: bucket, endpoint e credenziali della destinazione di backup (vedi
   [11. Backup e ripristino](11-backup-and-restore.md)).
3. Controlla che il modulo di backup sia attivo.
4. Il codice non cancella i backup vecchi. Controlla la conservazione nella tua policy di storage.

**Ripristino:** il ripristino è una procedura manuale. Esegui `pg_restore` sul database con il file di dump (vedi
[11.8](11-backup-and-restore.md#118-procedura-di-ripristino)). Prova il ripristino su un database separato prima di usarlo in
produzione.

## 16.14 Migrazioni del database

**Sintomo:** `noct-ctl migrate verify` oppure `apply` segnala un problema con le migrazioni.

**Causa:** un file di migrazione già applicato è stato modificato. Controlla l'output per il nome del file.

**Rimedio:**

- Ripristina il file di migrazione originale dal controllo di versione. Scrivi una nuova migrazione per la nuova modifica.
- Esegui i comandi di migrazione solo sul database locale o effimero. Non eseguirli mai su staging o produzione senza la procedura
  di approvazione descritta nella documentazione del progetto.

Per i comandi e i loro ruoli, vedi [13.3](13-maintenance-and-upgrades.md#133-migrazioni-dello-schema).

## 16.15 Federazione e directory

**Sintomo:** i peer segnalano `federation_unauthorized` (`401`), oppure la tua istanza non riesce a verificare un peer.

**Verifiche:**

1. Controlla il record TXT `_notturni-federation.<host>` con il valore di `GET /api/v1/admin/federation/keys`. Il `kid` deve
   corrispondere al documento dell'istanza.
2. Controlla che `NOCT_INSTANCE_FQDN` sia il nome host pubblico. Controlla che il reverse proxy inoltri l'header `Host` senza
   modifiche.
3. Controlla l'orologio. Una richiesta viene rifiutata quando `created` è distante più di 300 secondi dall'orologio del ricevente.
4. Controlla `usable` nella vista delle chiavi. Una chiave che non si apre con `NOCT_SECRETS_KEY` non può firmare.

**Sintomo:** la ricerca non restituisce risultati da un peer, oppure il risultato contiene voci in `partial`.

**Verifiche:**

- Un collegamento nuovo può richiedere circa 5 minuti per diventare attivo.
- Controlla che il peer abbia condiviso lo spazio. La condivisione è disattivata per default su ogni spazio.
- La risposta `federation_rate_limited` (`429`) indica che è stato raggiunto il limite per peer o per IP. La risposta
  `federation_unavailable` (`503`) indica che il peer o una sua dipendenza, come Redis, non è disponibile.
- Con Redis non disponibile, un peer non verificato non può essere verificato. La richiesta fallisce in modo chiuso.

**Sintomo:** la copia della directory è obsoleta, oppure la pagina di amministrazione ne segnala l'obsolescenza.

**Verifiche:** la copia viene aggiornata ogni 6 ore, oppure 1 ora dopo un errore. Un aggiornamento rifiutato mantiene la copia
salvata. Controlla `NOCT_DIRECTORY_URL`, `key_pin_mismatch` (la chiave fissata non corrisponde) e `authority_unverified` (il record
TXT dell'autorità manca). Vedi [15.14](15-federation-and-directory.md#1514-directory-delle-istanze).

Per la rotazione delle chiavi e la procedura in caso di compromissione, vedi [15.5](15-federation-and-directory.md#155-chiavi-dellistanza-stati-e-rotazione)
e [15.6](15-federation-and-directory.md#156-chiave-compromessa-procedura-di-risposta).

## 16.16 Comportamento dell'API che sembra un bug

Alcuni comportamenti sono voluti. Verificali prima di segnalare un difetto.

- **La ricerca per un'istanza solo senza collegamenti** restituisce `200` con un risultato vuoto. Non restituisce `404`.
- **Un'istanza `solo` non compare nella directory.** È un comportamento voluto.
- **`cover_image_is_sensitive` da solo non fa nulla.** Invialo insieme a un nuovo `cover_image_url`.
- **Un collegamento rimosso può restare nella cache dei risultati del peer** fino alla scadenza della cache (al massimo 60 minuti
  con Redis).

## 16.17 Raccogliere informazioni per il supporto

Quando chiedi aiuto, invia le informazioni seguenti. Rimuovi prima tutti i segreti. Non inviare password, token, chiavi o il
contenuto del file di ambiente.

- La versione dell'istanza (mostrata nella dashboard di amministrazione e in `GET /api/v1/health`).
- La modalità di deployment (`platform` o `solo`) e l'elenco dei moduli attivi.
- Il codice di errore esatto e lo stato HTTP.
- L'orario dell'evento, in UTC, e le righe di log intorno ad esso.
- L'output di `podman compose ps` oppure `kubectl -n notturni get pods`.
- Il risultato delle verifiche nella sezione che corrisponde al sintomo.

Non inviare dati personali degli utenti in una richiesta di supporto. Sostituisci nomi e indirizzi email con segnaposto. Vedi
[14. GDPR e conformità](14-gdpr-and-compliance.md).

---

**Precedente:** [15. Federazione e directory](15-federation-and-directory.md) · **Indice:** [Manuale amministratore](../README.md#manuale-amministratore) · **Successivo:** nessuno
