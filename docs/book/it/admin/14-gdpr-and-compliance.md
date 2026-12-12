# 14. GDPR e conformità

Questo capitolo spiega come Notturni supporta gli obblighi del gestore ai sensi del Regolamento generale sulla protezione
dei dati (GDPR, Regolamento (UE) 2016/679) e della direttiva NIS2 ((UE) 2022/2555). Tratta i diritti degli interessati che
la piattaforma implementa, il processo delle richieste nelle pagine di amministrazione, i periodi di conservazione nel codice,
i dati personali contenuti in un'istanza, i responsabili del trattamento da registrare e le misure tecniche fornite dalla
piattaforma.

Questo capitolo è una descrizione tecnica. Non è una consulenza legale. Il gestore decide la base giuridica, i periodi di
conservazione e i contratti con i responsabili del trattamento. Fai rivedere l'informativa sulla privacy e il registro dei
trattamenti dal tuo responsabile della protezione dei dati (DPO) o da un avvocato.

## Indice

- [14.1 Ruoli: titolare e responsabile](#141-ruoli-titolare-e-responsabile)
- [14.2 Dati personali in un'istanza](#142-dati-personali-in-unistanza)
- [14.3 Diritti degli interessati nella piattaforma](#143-diritti-degli-interessati-nella-piattaforma)
- [14.4 Accesso e portabilità: esportazione dei dati](#144-accesso-e-portabilità-esportazione-dei-dati)
- [14.5 Cancellazione: eliminazione dell'account](#145-cancellazione-eliminazione-dellaccount)
- [14.6 Richieste ricevute fuori dalla piattaforma](#146-richieste-ricevute-fuori-dalla-piattaforma)
- [14.7 Procedura amministrativa per una richiesta](#147-procedura-amministrativa-per-una-richiesta)
- [14.8 Periodi di conservazione nel codice](#148-periodi-di-conservazione-nel-codice)
- [14.9 Informativa sulla privacy e cookie policy](#149-informativa-sulla-privacy-e-cookie-policy)
- [14.10 Responsabili del trattamento e trasferimenti](#1410-responsabili-del-trattamento-e-trasferimenti)
- [14.11 Misure tecniche](#1411-misure-tecniche)
- [14.12 Registro di audit come prova](#1412-registro-di-audit-come-prova)
- [14.13 Note NIS2](#1413-note-nis2)
- [14.14 Checklist di conformità](#1414-checklist-di-conformità)

## 14.1 Ruoli: titolare e responsabile

In un'istanza Notturni, il gestore che fa funzionare la piattaforma è di norma il **titolare** dei dati personali dei suoi
utenti. Il gestore decide perché e come i dati vengono trattati. I proprietari di spazi che scrivono contenuti sono utenti,
non titolari, a meno che il gestore non deleghi loro questo ruolo per contratto.

Imposta i dati del titolare in **Privacy e cookie** (`/admin/legale`). I campi sono descritti in
[6.11.1](06-admin-dashboard.md#6111-dati-del-titolare). L'informativa sulla privacy li mostra in ogni lingua.

I soggetti terzi che trattano dati per conto del gestore sono **responsabili del trattamento**. La sezione
[14.10](#1410-responsabili-del-trattamento-e-trasferimenti) li elenca. Ogni responsabile richiede un accordo per il
trattamento dei dati.

## 14.2 Dati personali in un'istanza

La tabella elenca i dati personali che un'istanza conserva. La colonna **Dove** indica la tabella o il modulo che li contiene.

| Categoria | Esempi | Dove |
| --- | --- | --- |
| Account | Username, indirizzo email, hash della password (Argon2), ruolo di piattaforma, flag di attivo, stato MFA | `users` (core) |
| Accesso | Sessioni di refresh (hash del token, scadenza), ultimo utilizzo, tentativi falliti | `user_sessions` (core), contatori dei limiti di frequenza (Redis o memoria) |
| Secondo fattore | Segreto TOTP (cifrato), codici via email (con hash, validità di 10 minuti) | `auth_mfa` |
| Identità esterna | Provider e ID utente del provider, collegati all'account | `auth_sso` |
| Profilo | Nome visualizzato, nome d'arte, biografia, avatar, lingue, interessi, seguiti | `profiles`, `interests`, `users` |
| Contenuti | Spazi, post, bozze, commenti, frammenti, media caricati, bibliografia, link | `blogs`, `posts`, `comments`, `fragments`, storage dei media |
| Audit | Attore, indirizzo IP, azione, bersaglio, payload | `audit` (core), archivio di audit |
| Newsletter | Indirizzo email dell'iscritto, stato di conferma, consegna delle campagne | `newsletter` |
| SMTP personale | Nome utente SMTP, indirizzo del mittente, host, porta, password cifrata | `newsletter_smtp_user`, `newsletter_smtp_blog` |
| Segnalazioni | Segnalatore, motivo, nota su un post o un commento | `reports` |
| Monitoraggio | Indirizzo IP del client nel log dei fallimenti di autenticazione del monitoraggio | Output dei log |
| Backup | Tutto il contenuto del database, e gli oggetti copiati | La destinazione dei backup ([11](11-backup-and-restore.md)) |

Una registrazione di lettore in attesa conserva un indirizzo email per 30 minuti. Il job di pulizia lo rimuove (vedi
[14.8](#148-periodi-di-conservazione-nel-codice)).

Il modulo `gdpr` si appoggia a ogni modulo che contiene dati personali. I manifest di questi moduli dichiarano i dati che
contengono, in modo che esportazione e cancellazione li raggiungano: `auth_mfa`, `auth_sso`, `comments`, `newsletter`,
`fragments`, `discovery`, `reports`, `git_sync`, `wiki`, `custom_domains`, e i crate core per utenti, blog, post, audit e
autenticazione.

## 14.3 Diritti degli interessati nella piattaforma

| Diritto | Articolo | Come lo supporta la piattaforma |
| --- | --- | --- |
| Accesso e portabilità | Art. 15 e 20 | L'utente scarica un'esportazione JSON dal profilo, oppure l'amministratore esegue un'esportazione. Vedi [14.4](#144-accesso-e-portabilità-esportazione-dei-dati). |
| Rettifica | Art. 16 | L'utente modifica il profilo, lo username (una volta ogni 5 giorni, vedi [manuale utente](../user/03-profile.md)) e l'indirizzo email con una modifica verificata. |
| Cancellazione | Art. 17 | L'utente elimina l'account, oppure l'amministratore esegue una cancellazione dopo una seconda approvazione. L'account viene anonimizzato. Vedi [14.5](#145-cancellazione-eliminazione-dellaccount). |
| Limitazione e opposizione | Art. 18 e 21 | L'amministratore può sospendere o disattivare un account. L'utente può eliminare contenuti o lasciare uno spazio. |
| Revoca del consenso | Art. 7 | L'iscritto alla newsletter annulla l'iscrizione. Cookie e consenso sono descritti nella cookie policy ([14.9](#149-informativa-sulla-privacy-e-cookie-policy)). |

Il termine di legge per una richiesta è di **30 giorni** dalla ricezione (Art. 12). La coda delle richieste mostra la scadenza
e segnala le richieste in ritardo.

## 14.4 Accesso e portabilità: esportazione dei dati

### 14.4.1 Contenuto dell'esportazione

L'esportazione è un'istantanea in JSON di tutti i dati collegati all'account. Include:

- il profilo;
- gli spazi di cui l'utente è proprietario;
- i post e i commenti scritti dall'utente, ovunque nell'istanza, perché restano suo testo;
- i frammenti salvati;
- i seguiti in entrambe le direzioni, solo come ID;
- l'impostazione di privacy degli elenchi di follower (`follow_lists_private`);
- i token API: nome, prefisso e date. Il segreto e il suo hash non sono mai inclusi;
- gli eventi di audit in cui l'utente è l'attore, fino a 1000, dal più recente;
- ogni rivendicazione di dominio personalizzato, incluse quelle ancora in attesa o fallite.

Il `verification_token` di un dominio personalizzato non viene mai incluso. È un segreto operativo, non un dato personale.

Il formato è libero. Ogni modulo aggiunge una propria sezione, quindi l'oggetto cambia in base ai moduli attivi.

Per le righe della newsletter e dell'SMTP dei tenant, l'esportazione include i dati salvati ma non la password SMTP.

### 14.4.2 Esportazione self-service

Un utente connesso chiama `GET /api/v1/users/me/export-data`. La richiesta viene registrata nella coda come completata, con la
nota `self-service`.

### 14.4.3 Esportazione da parte dell'amministratore

1. Apri **Richieste GDPR** (`/admin/gdpr`). La tabella richiede il modulo `gdpr`.
2. Registra la richiesta, se non è arrivata tramite la piattaforma ([14.6](#146-richieste-ricevute-fuori-dalla-piattaforma)).
3. Apri la richiesta e clicca **Esegui export**. L'esportazione viene scaricata subito, e la richiesta viene chiusa come
   completata. Compare il messaggio **Export scaricato e richiesta chiusa**.

Un'esportazione non richiede una seconda approvazione.

## 14.5 Cancellazione: eliminazione dell'account

### 14.5.1 Cosa fa la cancellazione

Notturni cancella l'account tramite **anonimizzazione**. Non elimina la riga `users`. Il motivo è che un utente può essere
proprietario di uno spazio pubblico con collaboratori, oppure può aver commentato negli spazi di altri. Eliminare la riga
bloccherebbe l'operazione oppure rimuoverebbe contenuti di terzi.

Quando un account viene cancellato:

- **Eliminato del tutto:** le sessioni (l'utente viene disconnesso ovunque), i token API, i codici MFA via email in attesa, le
  identità SSO, i link social, i frammenti salvati, i seguiti in entrambe le direzioni e le appartenenze come collaboratore
  negli spazi di altri.
- **Sostituito:** lo username e l'indirizzo email vengono sostituiti con valori anonimi univoci. Il nome visualizzato diventa
  `Utente eliminato`.
- **Bloccato:** `is_active` viene impostato su `false`. L'account non può accedere, e i token e le sessioni esistenti smettono
  di funzionare subito.
- **Mantenuto, ma anonimo:** gli spazi, i post e i commenti di cui è proprietario restano. Ognuno viene mostrato con il nome
  anonimo dell'autore, perché il nome visualizzato viene risolto dall'account al momento della lettura.
- **Registrato:** l'evento `user.account_deleted` viene scritto nel registro di audit **prima** dell'anonimizzazione, quindi
  l'etichetta dell'attore conserva ancora lo username e l'email originali.

La cancellazione di un Super Admin viene rifiutata (`400`).

### 14.5.2 Cancellazione self-service

Un utente connesso chiama `DELETE /api/v1/users/me` con il corpo `{"confirm_username": "<own username>"}`. Il server risponde
`204`. Lo username deve coincidere esattamente con quello attuale, altrimenti la risposta è `400`. Questa rotta non verifica
la password. Il modulo della dashboard è il punto in cui l'utente conferma l'operazione.

### 14.5.3 Cancellazione richiesta da un amministratore

L'amministratore registra la richiesta, poi un **secondo amministratore** la approva. L'amministratore che ha registrato la
richiesta non può approvarla. Poi la richiesta viene eseguita. Vedi [14.7](#147-procedura-amministrativa-per-una-richiesta).

### 14.5.4 Oggetti dello storage

Quando un account viene cancellato, i suoi oggetti archiviati (per esempio avatar e media) vengono eliminati dallo storage. Se
una cancellazione fallisce, il job `gdpr.retry_objects` viene eseguito ogni 5 minuti e la ritenta, fino a 3 consegne. Controlla
i dead letter se un oggetto resta dopo diverse ore ([13.7](13-maintenance-and-upgrades.md#137-dead-letter)).

Il ripristino da un backup non annulla una cancellazione. Un dump più vecchio riporta l'account finché la cancellazione non
viene eseguita di nuovo. Controlla le richieste del periodo successivo a un ripristino ([11.12](11-backup-and-restore.md#1112-conservazione-e-cancellazione)).

## 14.6 Richieste ricevute fuori dalla piattaforma

Un interessato può chiedere per email, per lettera o di persona. La piattaforma non può ricevere queste richieste, quindi
l'amministratore le registra:

1. In **Richieste GDPR**, clicca **Nuova richiesta (arrivata fuori banda)**.
2. Inserisci lo username dell'account, il tipo (esportazione o cancellazione) e una nota. La nota è obbligatoria. Scrivi chi ha
   chiesto, come e quando, per esempio `email del 2026-12-03 dall'interessato`.
3. Salva. La richiesta viene registrata con il nome dell'amministratore che l'ha creata, e la scadenza parte dalla data di
   ricezione.

La rotta API è `POST /api/v1/admin/gdpr`, con il corpo `{username, type, note}`.

Il modulo accetta lo username di un account esistente. Una richiesta di una persona senza account non può essere registrata
nella coda. Gestiscila a mano, e conserva la risposta scritta nel registro.

## 14.7 Procedura amministrativa per una richiesta

<!-- SCREENSHOT: Pagina delle richieste privacy `/admin/gdpr` con una richiesta aperta -->
<!-- ![Pagina delle richieste privacy `/admin/gdpr` con una richiesta aperta](../../images/it/14-gdpr-and-compliance-1.png) -->

La coda GDPR si trova in `/admin/gdpr`. Gli stati sono **Aperte**, **Approvate**, **Completate** e **Rifiutate**. L'elenco mostra
prima le richieste aperte, ordinate per scadenza.

| Tipo | Passaggi |
| --- | --- |
| Export | 1. Apri la richiesta. 2. Clicca **Esegui export**. 3. Conserva il download in un luogo sicuro e invialo all'interessato tramite un canale sicuro. |
| Cancellazione | 1. L'amministratore che ha registrato la richiesta attende. 2. Un secondo amministratore apre la richiesta e clicca **Approva**. 3. Un amministratore clicca **Esegui cancellazione**. 4. Il messaggio **Account anonimizzato** conferma il risultato. |
| Rifiuto | 1. Clicca **Rifiuta**. 2. Inserisci il motivo. Il motivo è obbligatorio. 3. Conferma. La richiesta viene chiusa come rifiutata. |

Regole:

- Una cancellazione richiede un approvatore diverso da chi l'ha registrata. Altrimenti l'API risponde `403`.
- Una cancellazione può essere eseguita solo dopo l'approvazione.
- La cancellazione è irreversibile.
- Ogni passaggio scrive un evento di audit: `gdpr.request_created`, `gdpr.request_approved`, `gdpr.request_rejected`,
  `gdpr.export_executed` e `gdpr.deletion_executed`.
- Le richieste inviate dagli utenti stessi compaiono come completate, con la nota `self-service`.

Conserva la richiesta, la nota, la risposta e la data nel registro, per il periodo definito dal gestore.

> **Nota:** Il modulo `gdpr` deve essere attivo perché funzionino la coda delle richieste e la rotta di esportazione. Vedi
> [8. Moduli](08-modules.md).

## 14.8 Periodi di conservazione nel codice

Questi periodi sono nel codice. Alcuni si possono cambiare nelle impostazioni di amministrazione. Gli altri sono fissi.

| Dato | Periodo | Dove è impostato | Cosa succede alla scadenza |
| --- | --- | --- | --- |
| Registro di audit | 35 giorni per default, minimo 7, massimo 3650 | **Impostazioni piattaforma** (`audit_retention_days`) o `NOCT_AUDIT_RETENTION_DAYS` | Il job di manutenzione giornaliero archivia le settimane ISO completate nel bucket di audit e cancella gli eventi più vecchi della finestra. Vedi [13.9](13-maintenance-and-upgrades.md#139-manutenzione-del-registro-di-audit). |
| Archivi di audit (file settimanali con indirizzi IP) | 365 giorni per default, minimo 30, massimo 3650, mai meno del registro | **Impostazioni piattaforma** (`audit_archive_retention_days`) o `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS` | Il job di manutenzione giornaliero cancella i file di archivio la cui settimana è terminata prima della finestra. Una settimana cancellata non si ripristina. |
| Sessione di refresh | 30 giorni | `NOCT_JWT_REFRESH_TOKEN_TTL_DAYS` | La sessione scade. L'utente accede di nuovo. |
| Token di accesso | 15 minuti | `NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES` | Il token scade. Il frontend lo rinnova. |
| Registrazione di lettore in attesa | 30 minuti | Fisso nel codice | Il job di pulizia `auth.reader_signup.purge` elimina le registrazioni scadute ogni 15 minuti. |
| Email di un commentatore anonimo | Non salvata in chiaro: resta un hash con chiave, per i blocchi | Fisso nel codice | Dalla 0.3.16 la colonna in chiaro è eliminata. Un aggiornamento da una versione precedente alla 0.3.2 deve passare prima da una release tra la 0.3.2 e la 0.3.15: il suo job orario converte le email salvate, e la migrazione della 0.3.16 si ferma se resta una email in chiaro. |
| Codice di reimpostazione password | 10 minuti | Fisso nel codice | Il codice non è più valido dopo la scadenza. |
| Codice MFA via email | 10 minuti | Fisso nel codice | Il codice non è più valido dopo la scadenza. |
| Sfida MFA all'accesso | 5 minuti | Fisso nel codice | L'utente accede di nuovo. |
| Token di step-up | 5 minuti | Fisso nel codice | L'azione protetta richiede un nuovo step-up. |
| Conferma della newsletter | 48 ore | Fisso nel codice | L'iscrizione in attesa scade. |
| Spazio eliminato | 30 giorni di periodo di tolleranza | Fisso nel codice | Il job `blogs.purge_deleted` elimina lo spazio e i suoi dati una volta al giorno, dopo il periodo di tolleranza. |
| Scadenza della richiesta di cancellazione | 30 giorni dalla ricezione | Fisso nel codice | La coda segnala la richiesta come in ritardo. |
| Cache della federazione per i risultati remoti | 15 minuti in memoria, 60 minuti con Redis | Fisso nel codice | La cache scade. |
| Dead letter | 30 giorni | Configurazione dello stream NATS | Lo stream elimina il messaggio. |
| Stream degli eventi | 7 giorni | Configurazione dello stream NATS | Lo stream elimina il messaggio. |
| Stream dei job | 14 giorni | Configurazione dello stream NATS | Lo stream elimina il messaggio. |
| Dump dei backup | Nessun limite nel codice | Regola di ciclo di vita nella destinazione | Notturni non elimina nulla. Imposta una regola di ciclo di vita ([11.12](11-backup-and-restore.md#1112-conservazione-e-cancellazione)). |
| Log di monitoraggio con indirizzi IP | Nessun limite nel codice | Sistema di log | Imposta la regola nel tuo sistema di log. Un periodo di 30 giorni è una scelta comune. |

Registra i periodi che scegli nel registro dei trattamenti. L'informativa sulla privacy legge dalle impostazioni il periodo di
audit e il periodo di sessione, quindi allineali al testo che pubblichi.

## 14.9 Informativa sulla privacy e cookie policy

Il modulo **legal** pubblica due pagine: l'informativa sulla privacy in `/p/privacy`, e la cookie policy in `/p/cookie-policy`. I
testi sono modelli in italiano e in inglese. La pagina li adatta alle funzioni che l'istanza usa. Per esempio, le sezioni sulla
federazione e sulla newsletter compaiono solo quando quelle funzioni sono attive.

I testi indicano i periodi di conservazione e i responsabili del trattamento che si applicano alla tua istanza. Controllali dopo
ogni modifica a moduli, storage, email o provider di identità.

I testi sono modelli. Non sono una consulenza legale. Fatli rivedere da un avvocato, in particolare l'elenco dei fornitori, i
trasferimenti extra-UE e i periodi di conservazione. La procedura è in [6.11](06-admin-dashboard.md#611-privacy-e-cookie-adminlegale).

Il frontend non ha un banner dei cookie. Il testo del consenso è la casella della registrazione alla newsletter, che rimanda
all'informativa sulla privacy. Confronta la cookie policy con i cookie che la tua installazione imposta. I cookie di sessione
della piattaforma sono `noct_refresh_token` e `noct_csrf_token`. Entrambi servono per l'accesso e per la protezione dalle
richieste cross-site ([10.3](10-security.md#103-sessioni-token-e-cookie)).

## 14.10 Responsabili del trattamento e trasferimenti

Un responsabile del trattamento tratta dati personali per conto del gestore. Ogni responsabile richiede un accordo per il
trattamento dei dati (Art. 28), una voce nel registro e una riga nell'informativa sulla privacy. Un trasferimento al di fuori
dell'UE richiede una valutazione ai sensi del Capo V del GDPR.

Verifica questi servizi quando li scegli. L'elenco dipende dalla configurazione.

| Servizio | Dati personali | Quando è responsabile | Note |
| --- | --- | --- | --- |
| Provider di hosting | Tutti i dati | Sempre | Scegli un provider nell'UE e registra la sede. |
| Provider SMTP (globale) | Indirizzo email, contenuto dei messaggi | Quando SMTP è configurato | Posta transazionale: reimpostazione password, codici MFA, newsletter. |
| Provider SMTP (tenant) | Indirizzi degli iscritti, contenuto delle campagne, e in `solo` i token di conferma | Quando uno spazio o un utente configura un proprio SMTP | Il gestore deve consentirlo (`custom_smtp_allowed`, default disattivato). |
| Storage a oggetti S3 | Media, avatar, copia dei post, archivio di audit | Quando si usa S3 | Scegli il provider e la regione. Garage sul tuo host non è un terzo. |
| Destinazione dei backup | Dump completo del database e oggetti | Quando è impostato `NOCT_BACKUP_S3_*` | Deve essere esterna. Registrala, preferibilmente nell'UE. |
| Cloudflare Turnstile | Dati dei visitatori per il captcha | Quando Turnstile è configurato | Il widget carica script da `challenges.cloudflare.com`. |
| Provider SSO (Google, Microsoft, GitHub, LinkedIn) | Dati dell'account presso il provider | Quando il provider è attivo | Ogni provider è un titolare distinto per il proprio servizio. |
| Servizio di moderazione | Immagini caricate | Quando `image_moderation` è attivo | Lo stack compose lo esegue come servizio del tuo stack. |
| Peer di federazione | Post pubblici degli spazi condivisi, query di ricerca | Quando `federation` è attivo | Ogni peer è un'istanza distinta. Vedi [14.13](#1413-note-nis2) e [15. Federazione e directory](15-federation-and-directory.md). |

Le impostazioni web aggiungono responsabili. Un provider SMTP personalizzato, uno storage S3 esterno impostato dal web, o un
account Turnstile o SSO sono responsabili del trattamento. Registrane ciascuno quando salvi le sue impostazioni. L'esportazione
include le righe SMTP dei tenant, senza la password, così un utente può vedere quale provider gestisce la sua newsletter.

## 14.11 Misure tecniche

La piattaforma fornisce queste misure. Supportano i principi GDPR di sicurezza e di protezione dei dati fin dalla progettazione.

- **Cifratura in transito.** API e frontend girano in HTTPS in produzione. Il cookie di sessione ha il flag `Secure`
  (`NOCT_SESSION_COOKIE_SECURE=true`). HSTS è impostato sull'ingress ([10.10.3](10-security.md#10103-altri-header)).
- **Cifratura a riposo dei segreti.** I segreti TOTP, le credenziali Git e i segreti salvati dal web sono cifrati con
  `NOCT_SECRETS_KEY` ([10.11](10-security.md#1011-segreti-cosa-sono-e-come-proteggerli)). La cifratura dei dischi e del volume
  del database è di tua responsabilità. Usa le opzioni della tua storage class o del tuo provider di hosting.
- **Conservazione delle password.** Le password sono salvate con hash Argon2. Il valore in chiaro non viene mai salvato né
  scritto nei log.
- **Controllo degli accessi.** I ruoli limitano le pagine di amministrazione e l'API. Lo step-up protegge le azioni più
  sensibili ([10.7](10-security.md#107-conferma-step-up)).
- **Secondo fattore.** L'MFA è disponibile a ogni utente, e l'account Super Admin può richiederla ([10.5](10-security.md#105-autenticazione-a-più-fattori)).
- **Limiti di frequenza.** Accesso, registrazione e reimpostazione sono limitati per IP e per email ([10.4](10-security.md#104-limiti-di-frequenza)).
- **Registro di audit.** Le azioni sensibili vengono registrate con attore, ora e indirizzo IP ([14.12](#1412-registro-di-audit-come-prova)).
- **Log essenziali.** I log non contengono password, codici o token. Il log di monitoraggio contiene indirizzi IP, e la sua
  conservazione la imposti tu.
- **Minimizzazione dei dati nell'esportazione e nella cancellazione.** L'esportazione esclude i segreti. La cancellazione rimuove
  i dati personali che non appartengono ad altri.

## 14.12 Registro di audit come prova

Il registro di audit è la prova di cosa hanno fatto la piattaforma e i suoi amministratori. Usalo per rispondere a domande come:

- Chi ha cambiato un ruolo, quando, e da quale indirizzo?
- Chi ha approvato una cancellazione, e chi l'ha eseguita?
- Quando un Super Admin ha acceduto, e l'accesso è fallito?
- Quale modulo è stato disattivato, e quando?
- Quali impostazioni sono state salvate, e quali sono state provate?

Ogni evento contiene l'attore, il canale (Web, API o Sistema), il bersaglio, l'alias dello spazio, l'indirizzo IP e un payload.
Gli eventi di step-up registrano il motivo di un fallimento, non la password né il codice. Gli eventi di impostazioni registrano
i nomi dei campi, non i valori.

Conserva l'archivio. L'archivio di audit viene scritto nel bucket di audit prima che gli eventi lascino il database. Imposta una
conservazione per il bucket che corrisponda al periodo indicato nel registro. Vedi [6.9](06-admin-dashboard.md#69-registro-di-audit-adminregistro) e
[11.10](11-backup-and-restore.md#1110-ripristinare-larchivio-di-audit).

## 14.13 Note NIS2

La direttiva NIS2 richiede ai gestori di servizi essenziali e importanti di gestire il rischio cyber, di segnalare gli incidenti
significativi e di tenere registrazioni. I punti seguenti sono fatti tecnici sulla piattaforma. Non sono una valutazione di
conformità.

- **Rilevamento degli incidenti.** Il monitoraggio, il report di stato, il contatore dei fallimenti di autenticazione e il
  registro di audit supportano il rilevamento di un incidente ([12](12-monitoring.md)).
- **Accesso e identità.** MFA, step-up e le regole del Super Admin riducono il rischio di furto di account ([10.5](10-security.md#105-autenticazione-a-più-fattori),
  [10.8](10-security.md#108-protezioni-dellaccount-super-admin)).
- **Continuità operativa.** Backup, un ripristino testato e una procedura di rollback supportano il recupero ([11](11-backup-and-restore.md),
  [13.13](13-maintenance-and-upgrades.md#1313-rollback)).
- **Catena di fornitura.** Ogni responsabile del trattamento e ogni peer di federazione è una dipendenza. Mantieni aggiornato
  l'elenco in [14.10](#1410-responsabili-del-trattamento-e-trasferimenti).
- **Segnalazione.** La piattaforma non invia notifiche di incidente all'autorità. La tua procedura per gli incidenti deve definire
  chi segnala, a chi, e entro quali tempi. I log e gli eventi di audit sono l'input per quella segnalazione.

Alcuni obblighi NIS2 sono organizzativi: politiche, formazione e responsabilità della direzione. La piattaforma non può fornirli.

La federazione è una scelta del gestore. Un peer riceve ciò che la tua istanza condivide con esso. Leggi
[15. Federazione e directory](15-federation-and-directory.md) prima di attivarla.

## 14.14 Checklist di conformità

Usa questa checklist prima di aprire l'istanza agli utenti, e una volta all'anno.

1. [ ] I dati del titolare sono impostati in **Privacy e cookie** ([14.1](#141-ruoli-titolare-e-responsabile)).
2. [ ] L'informativa sulla privacy e la cookie policy sono pubblicate e riviste da un avvocato o dal DPO ([14.9](#149-informativa-sulla-privacy-e-cookie-policy)).
3. [ ] Ogni responsabile in [14.10](#1410-responsabili-del-trattamento-e-trasferimenti) ha un contratto, una voce nel registro e una riga nell'informativa sulla privacy.
4. [ ] I periodi di conservazione in [14.8](#148-periodi-di-conservazione-nel-codice) corrispondono al registro, e la conservazione dell'audit è impostata.
5. [ ] La destinazione dei backup è esterna, registra la sua ubicazione, e ha una regola di ciclo di vita ([11.2](11-backup-and-restore.md#112-configurare-la-destinazione-esterna)).
6. [ ] Dischi, volume del database e storage sono cifrati, se il tuo hosting lo consente.
7. [ ] Ogni Super Admin e Amministratore ha l'MFA ([10.8](10-security.md#108-protezioni-dellaccount-super-admin)).
8. [ ] La coda delle richieste GDPR viene controllata ogni settimana, e nessuna richiesta è in ritardo.
9. [ ] Sono indicati due amministratori per l'approvazione delle richieste di cancellazione.
10. [ ] La procedura per una violazione dei dati personali è scritta, e indica chi segnala all'autorità e entro quali tempi.
11. [ ] Un'esportazione di prova e una cancellazione di prova sono state eseguite su un account di prova, e il risultato è stato registrato.
12. [ ] La copia di `NOCT_SECRETS_KEY` è conservata fuori dal database e dal cluster ([10.11.2](10-security.md#10112-ruolo-critico-di-noct_secrets_key)).

---

**Precedente:** [13. Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md) · **Indice:** [Manuale amministratore](../README.md#manuale-amministratore) · **Successivo:** [15. Federazione e directory](15-federation-and-directory.md)
