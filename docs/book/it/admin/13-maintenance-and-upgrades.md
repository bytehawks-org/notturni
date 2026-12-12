# 13. Manutenzione e aggiornamenti

Questo capitolo tratta il lavoro di routine per la gestione di un'istanza: lo strumento da riga di comando `noct-ctl`, le
migrazioni dello schema, le modifiche ai moduli, i dead letter e l'outbox, il recupero degli account e la procedura di
aggiornamento. Spiega anche il versionamento delle release e cosa un rollback può e non può annullare.

La maggior parte dei comandi di questo capitolo si esegue dentro il container del backend. Gli esempi usano Podman Compose.
Su Kubernetes, esegui lo stesso comando con `kubectl -n notturni exec deploy/backend -- noct-ctl ...`. Su una macchina
virtuale senza container, esegui il binario installato tramite `systemd-run`, come mostrato in
[docs/INSTALL.md](../../../INSTALL.md#412-backup-update-diagnostics).

## Indice

- [13.1 Attività di routine](#131-attività-di-routine)
- [13.2 Il comando noct-ctl](#132-il-comando-noct-ctl)
- [13.3 Migrazioni dello schema](#133-migrazioni-dello-schema)
- [13.4 Modifiche ai moduli](#134-modifiche-ai-moduli)
- [13.5 Account e password da riga di comando](#135-account-e-password-da-riga-di-comando)
- [13.6 Bootstrap dello storage a oggetti](#136-bootstrap-dello-storage-a-oggetti)
- [13.7 Dead letter](#137-dead-letter)
- [13.8 Outbox](#138-outbox)
- [13.9 Manutenzione del registro di audit](#139-manutenzione-del-registro-di-audit)
- [13.10 Impostazioni web da riga di comando](#1310-impostazioni-web-da-riga-di-comando)
- [13.11 Versioni e tag di rilascio](#1311-versioni-e-tag-di-rilascio)
- [13.12 Procedura di aggiornamento](#1312-procedura-di-aggiornamento)
- [13.13 Rollback](#1313-rollback)
- [13.14 Checklist di manutenzione](#1314-checklist-di-manutenzione)

## 13.1 Attività di routine

| Attività | Frequenza | Dove leggere di più |
| --- | --- | --- |
| Controllare gli endpoint di salute e il report di stato | Ogni giorno, o tramite avviso | [12. Monitoraggio](12-monitoring.md) |
| Controllare la destinazione dei backup ed eseguire un test di ripristino | Controllo giornaliero, test trimestrale | [11. Backup e ripristino](11-backup-and-restore.md) |
| Controllare i dead letter e l'outbox | Ogni giorno, o tramite avviso | [13.7](#137-dead-letter), [13.8](#138-outbox) |
| Controllare le code di moderazione e le segnalazioni aperte | Secondo la tua policy | [7. Moderazione](07-moderation.md) |
| Controllare il registro di audit e le richieste GDPR | Ogni settimana | [6.9](06-admin-dashboard.md#69-registro-di-audit-adminregistro), [6.13](06-admin-dashboard.md#613-richieste-gdpr-admingdpr) |
| Controllare l'elenco degli account Super Admin e Amministratore | Ogni mese | [6.3](06-admin-dashboard.md#63-utenti-adminutenti) |
| Controllare i token API in uso | Ogni trimestre | [10.9](10-security.md#109-token-api) |
| Applicare gli aggiornamenti della release | Con ogni release | [13.12](#1312-procedura-di-aggiornamento) |
| Ruotare i segreti richiesti dalla tua policy | Ogni anno, o dopo un incidente | [10.11.4](10-security.md#10114-rotazione-di-un-segreto) |

## 13.2 Il comando noct-ctl

`noct-ctl` è lo strumento di amministrazione. È incluso nell'immagine del backend e nel binario `noct-ctl` della release. Legge
le stesse variabili d'ambiente dell'API. Quando il database è raggiungibile, legge anche le impostazioni salvate dal web,
come fa l'API.

| Comando | Azione | Modifica i dati |
| --- | --- | --- |
| `validate` | Controlla tutti i manifest e le relazioni tra i moduli, incluso il drift. Pensato per la CI. | No |
| `modules` | Elenca i moduli compilati e il loro stato. | No |
| `openapi` | Stampa il documento OpenAPI dei moduli attivi. | No |
| `migrate plan` | Mostra cosa scriverebbe `generate`, senza scriverlo. | No |
| `migrate generate` | Scrive la migrazione SQL successiva e aggiorna `schema.lock.json`. Comando per sviluppatori. | Scrive file |
| `migrate lock` | Aggiorna solo `schema.lock.json`, dopo che hai scritto una migrazione a mano. Comando per sviluppatori. | Scrive file |
| `migrate apply` | Applica le migrazioni del binario che mancano nel database. | Sì |
| `migrate status` | Mostra lo stato di ogni migrazione: applicata, da applicare o modificata. | No |
| `migrate verify` | Confronta i manifest con il database reale. | No |
| `migrate dev` | Comando per sviluppatori. Genera le migrazioni di tutti i moduli e applica i file presenti su disco. | Sì |
| `outbox` | Mostra l'outbox: messaggi in attesa e pubblicati, per tipo e soggetto, e l'ultimo errore bloccato. | No |
| `dead-letters` | Elenca i messaggi nel flusso dead-letter, con motivo e payload. | No |
| `token create --name <name>` | Crea un token API core e lo stampa una sola volta. | Sì |
| `audit maintain` | Esegue subito la manutenzione dell'audit. | Sì |
| `audit restore <week>` | Ripristina gli eventi di una settimana ISO archiviata (per esempio `2026w36`). | Sì |
| `user create --email <e> --username <u>` | Crea un account attivo con ruolo `utente`. La password viene letta dallo standard input. | Sì |
| `user reset-password --email <e>` | Imposta una nuova password, revoca le sessioni e scrive una voce di audit. La password viene letta dallo standard input. | Sì |
| `garage-bootstrap` | Porta Garage allo stato atteso: layout dei nodi, chiave dell'applicazione e bucket. È idempotente. | Sì |
| `settings show` | Elenca le impostazioni salvate dal web, con la data di modifica e l'indicazione della presenza di un segreto. Nessun valore. | No |
| `settings reset <section>` | Cancella una sezione salvata, così i valori tornano all'ambiente. Non richiede `NOCT_SECRETS_KEY`. | Sì |

L'opzione globale `--modules` (o `NOCT_MODULES`) seleziona l'insieme di moduli usato dal comando.

Esempi:

```bash
podman compose exec backend noct-ctl validate
podman compose exec backend noct-ctl migrate status
podman compose exec backend noct-ctl modules
```

> **Nota:** I comandi che scrivono file (`migrate generate`, `migrate lock`, `migrate dev`) servono agli sviluppatori che
> lavorano sul codice sorgente. Non vanno eseguiti su un'istanza in esercizio.

## 13.3 Migrazioni dello schema

### 13.3.1 Migrazioni automatiche

Per default l'API applica le migrazioni all'avvio (`NOCT_AUTO_MIGRATE=true`). Lo fa in due passi:

1. Migra il core, che contiene la tabella dello stato dei moduli.
2. Legge l'insieme dei moduli attivi e migra ciascuno di essi.

Un advisory lock di PostgreSQL rende sicuro questo passaggio quando più repliche dell'API partono insieme. Ogni migrazione
applicata viene scritta nel log come `migrazione applicata`, con il modulo, la versione e il nome.

Il worker non esegue mai migrazioni: `NOCT_AUTO_MIGRATE` è `false` per il worker nei manifest e nel chart Helm. Il worker
si affida all'API per questo. In una nuova installazione, avvia prima l'API.

### 13.3.2 Migrazioni manuali

Imposta `NOCT_AUTO_MIGRATE=false` quando vuoi applicare le migrazioni in un momento che scegli tu. L'API parte quindi su un
database che può mancare di migrazioni in sospeso, perciò esegui `migrate apply` prima di inviare traffico.

```bash
podman compose exec backend noct-ctl migrate status
podman compose exec backend noct-ctl migrate apply
podman compose exec backend noct-ctl migrate verify
```

Leggi l'output di ogni comando:

- `migrate status`: ogni riga deve mostrare `applied`. Una riga marcata `modified` significa che il file SQL contenuto nel
  binario è diverso dal file che è stato applicato. Non proseguire. Trova la release che corrisponde al database, e
  interrompi l'aggiornamento.
- `migrate verify`: i manifest devono corrispondere al database. Una differenza indica che lo schema è andato in drift, e il
  drift va spiegato prima di proseguire.

### 13.3.3 Regole per le migrazioni

- Una migrazione può eliminare dati o modificare una colonna. Fai un dump del database prima di ogni aggiornamento
  ([11.7](11-backup-and-restore.md#117-dump-manuale-del-database)).
- Le migrazioni hanno un checksum. Non modificare un file di migrazione già applicato. Un file modificato fa comparire la
  migrazione come `modified` in `migrate status`.
- Non eseguire `migrate apply` su un database che serve utenti, a meno che le note di rilascio non lo richiedano. Prova
  prima la migrazione su una copia.
- Le migrazioni di un modulo disattivato restano nel database. Disattivare un modulo non elimina le sue tabelle.

## 13.4 Modifiche ai moduli

I moduli facoltativi si attivano e si disattivano a runtime. Una modifica non richiede un riavvio. L'API scrive lo stato
desiderato nel database, e ogni replica lo applica entro pochi secondi. L'elenco completo dei moduli, le loro dipendenze e
gli effetti della disattivazione di uno di essi sono in [8. Moduli](08-modules.md).

Solo un Super Admin può modificare i moduli. Non esiste un interruttore nella dashboard. Usa l'API:

| Metodo | Rotta | Effetto |
| --- | --- | --- |
| `GET` | `/api/v1/admin/modules` | Elenca tutti i moduli: `enabled` (desiderato), `active` (in esecuzione nella replica che risponde), `pending`, `error`, `requires` e `required_by`. |
| `POST` | `/api/v1/admin/modules/{name}/enable` | Attiva il modulo. Idempotente. |
| `POST` | `/api/v1/admin/modules/{name}/disable` | Disattiva il modulo. Idempotente. La disattivazione conserva i dati e le tabelle. |

Ogni modifica scrive una voce di audit: `module.enabled` o `module.disabled`.

Le risposte seguono queste regole:

- `404` per un modulo sconosciuto.
- `400` per un modulo core. I moduli core sono sempre attivi.
- `400` quando attivi un modulo la cui dipendenza è disattivata. L'errore indica i moduli mancanti.
- `400` quando disattivi un modulo richiesto da un modulo attivo.
- La disattivazione di `auth_mfa` richiede un token di step-up nell'header `X-Noct-Step-Up` ([10.7](10-security.md#107-conferma-step-up)).

Esempio, da una shell che contiene un token di Super Admin:

```bash
curl -s -H "Authorization: Bearer $TOKEN" http://localhost:8000/api/v1/admin/modules
curl -s -X POST -H "Authorization: Bearer $TOKEN" http://localhost:8000/api/v1/admin/modules/newsletter/enable
```

Controlla lo stato dopo una modifica. Un modulo con `pending: true` ha uno stato desiderato che la replica in esecuzione non
ha ancora applicato. Un modulo con un campo `error` non è riuscito ad applicarsi, per esempio dopo una migrazione fallita. Il
sistema lo ritenta ogni 30 secondi. Leggi l'errore, risolvi la causa e controlla di nuovo il modulo.

Per vedere lo stesso stato senza token, usa `noct-ctl modules` sul server.

> **Nota:** `NOCT_MODULES` popola la tabella dei moduli solo quando il database è vuoto. Cambiarla su un'istanza già installata
> non ha effetto. Vedi [4.1](04-configuration.md#411-fonti-e-precedenza) e [8.2](08-modules.md).

## 13.5 Account e password da riga di comando

Usa questi comandi quando i normali percorsi di recupero non funzionano, per esempio quando non si può inviare email.

### 13.5.1 Creare un account

```bash
printf '%s\n' 'new-password-of-at-least-10-characters' | \
  podman compose exec -i backend noct-ctl user create --email editor@example.com --username editor
```

L'account è attivo e ha il ruolo `utente`. Il comando stampa l'ID del nuovo account e nient'altro. La password viene letta
dallo standard input e non è mai un argomento. Non conservare la password in un file o nella cronologia della shell. Per
assegnare all'account un ruolo superiore, usa le pagine di amministrazione o l'API.

### 13.5.2 Reimpostare una password

```bash
podman compose exec backend noct-ctl user reset-password --email admin@example.com
```

In un terminale il comando chiede la password senza visualizzarla. Poi revoca tutte le sessioni dell'account e scrive una
voce di audit. Il titolare dell'account deve accedere di nuovo. È il percorso di recupero per la modalità `solo` senza SMTP
([10.2.2](10-security.md#1022-cambio-e-reimpostazione-della-password)).

### 13.5.3 Password del Super Admin

Per cambiare la password di un Super Admin esistente, usa l'interfaccia web mentre sei connesso, oppure il comando
`user reset-password` descritto sopra. Cambiare `NOCT_SUPER_ADMIN_PASSWORD` nell'ambiente non modifica un account
esistente ([5.2.4](05-first-start.md#524-modificare-il-super-admin-in-seguito)).

## 13.6 Bootstrap dello storage a oggetti

`noct-ctl garage-bootstrap` porta un deployment di Garage allo stato atteso da Notturni: il layout dei nodi, la chiave
dell'applicazione e i bucket. Il comando è idempotente, quindi puoi rieseguirlo dopo una modifica.

```bash
podman compose exec backend noct-ctl garage-bootstrap
```

Lo stack Compose esegue questo passo nel servizio `garage-bootstrap`. Eseguilo a mano solo quando quel servizio è fallito,
oppure quando hai cambiato la configurazione di Garage.

Per lo storage S3 e lo storage locale, le impostazioni sono in [9. Storage ed email](09-storage-and-email.md). Il cambio del
backend di storage o dei suoi bucket è protetto: l'API rifiuta la modifica finché il database fa riferimento a file
archiviati. Vedi [docs/CONFIGURATION.md](../../../CONFIGURATION.md#storage-change-guard).

## 13.7 Dead letter

<!-- SCREENSHOT: Sezione dei dead letter e dei job falliti nelle pagine di amministrazione, con un job fallito aperto -->
<!-- ![Sezione dei dead letter e dei job falliti nelle pagine di amministrazione, con un job fallito aperto](../../images/it/13-maintenance-and-upgrades-1.png) -->

Quando un job in background fallisce in modo definitivo, o quando i suoi tentativi sono esauriti, il messaggio va nel flusso
dead-letter. Il flusso conserva i messaggi per 30 giorni.

Leggi i dead letter:

```bash
podman compose exec backend noct-ctl dead-letters
```

Per ogni messaggio, il comando stampa:

- il tipo di messaggio (evento o job) e il soggetto, per esempio `backup.run`;
- l'ID del messaggio e il consumer che è fallito;
- il numero di consegne;
- il motivo e il payload.

In questa release nessun comando reinvia il messaggio. Il dead letter resta nel flusso fino alla scadenza della conservazione.
Segui questa procedura:

1. Leggi il motivo e il payload. Il motivo è l'errore restituito dall'ultima consegna.
2. Risolvi la causa. Per esempio, correggi le impostazioni SMTP o le credenziali del backup.
3. Decidi se l'azione è ancora necessaria. Un'email dovuta una settimana fa potrebbe non avere più senso.
4. Se l'azione è ancora necessaria, ripetila a mano dalle pagine di amministrazione, oppure crea di nuovo il record. Per un
   job pianificato, attendi la successiva esecuzione programmata.

La panoramica dello stato mostra il numero di dead letter in `backlog.dlq_messages`, e l'avviso di
[12.13](12-monitoring.md#1213-avvisi) scatta quando il valore è superiore a zero.

## 13.8 Outbox

L'outbox transazionale contiene gli eventi e i job prodotti da una modifica, finché il relay non li pubblica su NATS. La
modifica e la sua riga nell'outbox vengono scritte nella stessa transazione del database, quindi un evento non va mai perso
nello spazio tra la modifica e la pubblicazione.

Controlla l'outbox:

```bash
podman compose exec backend noct-ctl outbox
```

L'output ha una riga per ogni tipo e soggetto, con il numero di messaggi in attesa (`in attesa`) e il numero di messaggi
pubblicati (`pubblicati`). Se un messaggio è bloccato, l'ultima riga indica il soggetto e l'ultimo errore.

Indicatori:

- `noct_outbox_pending` e `noct_outbox_oldest_age_seconds` nell'endpoint di monitoraggio ([12.5](12-monitoring.md#125-metriche)).
  Il template Zabbix usa 500 messaggi in attesa e 300 secondi come soglie.
- `noct_outbox_relay_failed_total`: tentativi falliti del relay. Un valore in crescita indica che il relay non riesce a
  raggiungere NATS.

Se il backlog cresce, controlla prima NATS. Poi controlla il worker, che esegue i consumer.

## 13.9 Manutenzione del registro di audit

Il job di manutenzione dell'audit viene eseguito una volta al giorno. Archivia le settimane ISO completate nel bucket
privato di audit, e cancella gli eventi più vecchi della finestra di conservazione. Puoi anche eseguirlo subito:

```bash
podman compose exec backend noct-ctl audit maintain
```

Ripristina una settimana archiviata con `audit restore <week>`. La procedura completa è in
[11.10](11-backup-and-restore.md#1110-ripristinare-larchivio-di-audit).

La conservazione si imposta in **Impostazioni piattaforma** (default 35 giorni, minimo 7 giorni; gli archivi scadono dopo 365 giorni per default). Una conservazione inferiore
a 7 giorni fa saltare la cancellazione al job, che scrive un avviso nel log.

## 13.10 Impostazioni web da riga di comando

Alcune impostazioni di infrastruttura si salvano dal web: SMTP, storage, Turnstile, i quattro provider SSO e la destinazione
dei backup. Ogni sezione salvata sostituisce i valori di ambiente del proprio gruppo. Usa i comandi seguenti per vedere lo
stato e per riportare una sezione all'ambiente:

```bash
podman compose exec backend noct-ctl settings show
podman compose exec backend noct-ctl settings reset smtp
```

`settings show` non stampa mai un valore. `settings reset <section>` accetta `smtp`, `storage`, `turnstile`, `sso_google`,
`sso_microsoft`, `sso_github`, `sso_linkedin` e `backup_s3`. Il reset non controlla la protezione di cambio dello storage,
quindi usalo con cautela su un'istanza che contiene file. Il comando scrive l'azione di audit `platform.settings_reset`.

Usa `settings reset` quando una sezione non può essere letta, per esempio dopo un cambio di `NOCT_SECRETS_KEY`. Le regole
complete sono in [docs/CONFIGURATION.md](../../../CONFIGURATION.md#web-settings-precedence-secrets-and-operations) e in
[10.11](10-security.md#1011-segreti-cosa-sono-e-come-proteggerli).

## 13.11 Versioni e tag di rilascio

Notturni usa un unico numero di versione per tutto il progetto: backend, moduli, frontend, chart Helm e immagini dei container
hanno lo stesso numero. La versione compare in `GET /api/v1/monitor/status` (`version`) e nella metrica `noct_build_info`.

Ogni release è registrata nel [CHANGELOG](../../../../CHANGELOG.md). La voce elenca cosa è stato aggiunto, modificato,
corretto e lasciato come limite noto. Leggi la voce prima di aggiornare attraverso più di una versione.

Le immagini dei container usano la versione come tag. In produzione fissa un tag. Il chart Helm ha anche build `develop`, il
cui tag cambia nel tempo. Non usarle in produzione (vedi [docs/HELM.md](../../../HELM.md)).

## 13.12 Procedura di aggiornamento

Segui gli stessi passaggi con ogni metodo. I comandi specifici di ciascun metodo sono elencati dopo i passaggi.

1. **Leggi le note di rilascio.** Controlla la voce del CHANGELOG per la nuova versione, i limiti noti e ogni passaggio
   indicato come manuale.
2. **Fai un dump del database.** Usa il dump manuale di [11.7](11-backup-and-restore.md#117-dump-manuale-del-database).
   Conserva una copia del file fuori dall'host.
3. **Controlla lo stato attuale.** Esegui `migrate status` e `migrate verify` sull'istanza in esecuzione. Annota ogni riga
   `modified` o ogni drift.
4. **Distribuisci la nuova versione.** Usa il metodo indicato nella tabella seguente.
5. **Controlla le migrazioni.** Esegui `migrate status`. Ogni riga deve mostrare `applied`.
6. **Controlla lo stato di salute.** Chiama `GET /api/v1/health/ready` e il report di stato. Lo `status` deve essere `ok`, oppure
   `degraded` per un motivo noto.
7. **Controlla i moduli.** Confronta `GET /api/v1/admin/modules` con l'elenco che hai annotato prima dell'aggiornamento.
   Controlla i campi `enabled`, `pending` ed `error` di ogni modulo.
8. **Prova i flussi principali.** Accedi, apri uno spazio, pubblica un post di prova e controlla il job di backup alla
   successiva esecuzione.

| Metodo | Comando |
| --- | --- |
| Compose (host singolo) | `cd ~/notturni && git pull`, poi `podman compose up -d --build backend worker frontend` (ometti `worker` in modalità `solo`). |
| Kubernetes con i manifest | Imposta il nuovo `newTag` in `k8s/kustomization.yaml`, poi `kubectl apply -k .`. Le migrazioni vengono eseguite all'avvio dell'API. |
| Helm | `helm upgrade notturni helm/notturni -n notturni -f <your values file>`. Usa lo stesso file `-f` della release precedente. |
| VM senza container | Compila i nuovi binari, installali, riavvia i servizi. Vedi [docs/INSTALL.md](../../../INSTALL.md#412-backup-update-diagnostics). |

> **Attenzione:** Un aggiornamento Helm con storage locale riavvia il pod, quindi l'istanza è indisponibile per un breve
> periodo. Pianifica una finestra di manutenzione.

## 13.13 Rollback

Un rollback ha due parti: il software e i dati. Ripristinare il software è semplice. Ripristinare i dati no.

- **Software.** Ridistribuisci il tag d'immagine precedente, oppure i binari precedenti. Con Helm, `helm rollback notturni <revision> -n notturni`
  ripristina gli oggetti del chart.
- **Dati.** Una migrazione eseguita resta applicata dopo un rollback. Il rollback di Helm non la annulla. Se la release
  precedente non può girare sul database migrato, ripristina il database dal dump che hai fatto al passo 2 della procedura di
  aggiornamento ([11.8](11-backup-and-restore.md#118-procedura-di-ripristino)). Il ripristino del dump riporta anche i dati scritti
  dopo il dump, quindi decidi con il responsabile cosa fare di quelle modifiche.

Dopo un rollback, controlla lo stato con `migrate status`, e controlla l'endpoint di salute.

## 13.14 Checklist di manutenzione

Usa questa checklist dopo ogni aggiornamento e una volta al trimestre.

1. [ ] Il report di stato è `ok`, e l'endpoint di readiness risponde.
2. [ ] `migrate status` mostra ogni migrazione come `applied`, e `migrate verify` non mostra drift.
3. [ ] Il job di backup è stato eseguito nelle ultime 24 ore, e il dump è nella destinazione ([11.4](11-backup-and-restore.md#114-verificare-i-backup)).
4. [ ] Il test di ripristino è riuscito nell'ultimo trimestre ([11.11](11-backup-and-restore.md#1111-test-di-ripristino)).
5. [ ] I dead letter e l'outbox sono vuoti, oppure ogni elemento ha un responsabile ([13.7](#137-dead-letter), [13.8](#138-outbox)).
6. [ ] I moduli corrispondono all'elenco che hai documentato ([13.4](#134-modifiche-ai-moduli)).
7. [ ] Gli account Super Admin e Amministratore sono quelli attesi, e ciascuno ha l'MFA ([10.8](10-security.md#108-protezioni-dellaccount-super-admin)).
8. [ ] I token API in uso hanno ancora un titolare ([10.9](10-security.md#109-token-api)).
9. [ ] L'archivio di audit viene scritto ogni settimana ([13.9](#139-manutenzione-del-registro-di-audit)).
10. [ ] I segreti sono dove prevede la tua policy, e la copia di `NOCT_SECRETS_KEY` è ancora leggibile ([10.11.2](10-security.md#10112-ruolo-critico-di-noct_secrets_key)).

---

**Precedente:** [12. Monitoraggio](12-monitoring.md) · **Indice:** [Manuale amministratore](../README.md#manuale-amministratore) · **Successivo:** [14. GDPR e conformità](14-gdpr-and-compliance.md)
