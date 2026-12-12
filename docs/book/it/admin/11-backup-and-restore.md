# 11. Backup e ripristino

Questo capitolo spiega cosa salva il modulo `backup`, dove lo salva, con quale frequenza, e come ripristinare
un'istanza da un backup. Tratta anche le parti che il modulo non salva, e un test di ripristino da eseguire prima
di averne bisogno.

Un'istanza Notturni ha tre tipi di dati, e ciascuno richiede un backup:

| Dato | Dove si trova | Salvato dal modulo `backup` | Note |
| --- | --- | --- | --- |
| Database (account, spazi, post, impostazioni, registro di audit, code) | PostgreSQL | Sì, come `pg_dump` giornaliero nel bucket S3 esterno | Richiede `NOCT_BACKUP_S3_BUCKET`. |
| File (immagini, avatar, archivi di audit, media) | Storage a oggetti (S3 o disco locale) | Sì, copiati nel bucket S3 esterno | Richiede `NOCT_BACKUP_S3_BUCKET`. Il disco locale non viene copiato; vedi [11.5](#115-storage-locale-e-dati-non-coperti). |
| Copia in Markdown di ogni post pubblicato | Bucket dei contenuti dello storage | Sì, scritta alla pubblicazione | Sempre attiva finché il modulo è abilitato. Privata: non viene servita pubblicamente. |

Per ripristinare un'istanza funzionante servono due valori che non fanno parte del backup: il valore di
`NOCT_SECRETS_KEY` e il valore di `NOCT_JWT_SECRET` usati quando il backup è stato eseguito. Vedi
[11.6](#116-segreti-necessari-per-il-ripristino).

## Indice

- [11.1 Il modulo di backup](#111-il-modulo-di-backup)
- [11.2 Configurare la destinazione esterna](#112-configurare-la-destinazione-esterna)
- [11.3 Cosa scrive un'esecuzione del backup](#113-cosa-scrive-unesecuzione-del-backup)
- [11.4 Verificare i backup](#114-verificare-i-backup)
- [11.5 Storage locale e dati non coperti](#115-storage-locale-e-dati-non-coperti)
- [11.6 Segreti necessari per il ripristino](#116-segreti-necessari-per-il-ripristino)
- [11.7 Dump manuale del database](#117-dump-manuale-del-database)
- [11.8 Procedura di ripristino](#118-procedura-di-ripristino)
- [11.9 Ripristinare i file](#119-ripristinare-i-file)
- [11.10 Ripristinare l'archivio di audit](#1110-ripristinare-larchivio-di-audit)
- [11.11 Test di ripristino](#1111-test-di-ripristino)
- [11.12 Conservazione e cancellazione](#1112-conservazione-e-cancellazione)
- [11.13 Errori e relative cause](#1113-errori-e-relative-cause)

## 11.1 Il modulo di backup

Il modulo `backup` è facoltativo e attivo per default. Il suo manifest è `modules/backup/module.toml`. Richiede i moduli
`users`, `blogs`, `posts` ed `events`.

Ha due parti:

1. **Copia Markdown dei post.** Il modulo si iscrive all'evento `posts.post.published`. Quando gestisce l'evento, legge
   il post dal database e scrive il suo Markdown nel bucket dei contenuti, con questa chiave:

   ```text
   {site}/userdata/{author-id}/{blog-id}/posts/{post-id}.md
   ```

   La parte `{site}` è lo slug del sito dell'istanza. L'oggetto ha il content type `text/markdown; charset=utf-8`.
   Questa copia non viene servita pubblicamente. Se il post è stato cancellato prima che l'evento venisse gestito, non
   viene scritto nulla.

2. **Backup dell'infrastruttura.** Un job pianificato, `backup.run`, viene eseguito una volta al giorno. Gira nel
   processo worker. Il job scrive un dump di PostgreSQL e copia i tre bucket dell'applicazione nella destinazione
   esterna ([11.3](#113-cosa-scrive-unesecuzione-del-backup)).

Il job è un job periodico dello scheduler. Lo scheduler registra l'ultima esecuzione nel database. Quando lo scheduler
avvia un nuovo intervallo, accoda subito il job, poi di nuovo ogni 24 ore.

### 11.1.1 Ritentativi del job

| Impostazione | Valore |
| --- | --- |
| Pianificazione | ogni `1d` |
| Consegne massime | 2 |
| Attesa prima del nuovo tentativo | 30 minuti |

Un'esecuzione fallita viene ritentata una volta dopo 30 minuti. Se anche il nuovo tentativo fallisce, il messaggio va
nella coda dead-letter (vedi [13. Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md#137-dead-letter)).

### 11.1.2 Modalità solo e modalità piattaforma

Il modulo funziona in entrambe le modalità. La copia Markdown richiede uno storage funzionante. Il backup
dell'infrastruttura richiede una destinazione esterna. Il job `backup.run` gira nel processo che esegue i job
pianificati (il worker, oppure il processo API quando il worker gira in linea; la pagina di amministrazione lo mostra
come "Worker integrato").

## 11.2 Configurare la destinazione esterna

<!-- SCREENSHOT: Impostazioni della destinazione dei backup in `/admin/impostazioni` con il pulsante di prova -->
<!-- ![Impostazioni della destinazione dei backup in `/admin/impostazioni` con il pulsante di prova](../../images/it/11-backup-and-restore-1.png) -->

La destinazione è un bucket compatibile con S3, esterno all'istanza. Si può impostare in due modi:

- **Variabili d'ambiente** (all'avvio del processo):

  | Variabile | Obbligatoria | Esempio |
  | --- | --- | --- |
  | `NOCT_BACKUP_S3_BUCKET` | Sì, altrimenti il backup resta disattivato | `notturni-backup` |
  | `NOCT_BACKUP_S3_ENDPOINT_URL` | Sì per i provider non AWS | `https://s3.example.com` |
  | `NOCT_BACKUP_S3_REGION` | Dipende dal provider | `eu-central-1` |
  | `NOCT_BACKUP_S3_ACCESS_KEY_ID` | Sì, insieme al secret | `<key id>` |
  | `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | Sì, insieme all'access key ID | `<secret>` |

- **Impostazioni di amministrazione** (sezione `backup_s3`, in **Impostazioni piattaforma**). Una sezione salvata
  sostituisce in blocco tutte le variabili `NOCT_BACKUP_S3_*`. Il secret salvato viene cifrato con `NOCT_SECRETS_KEY`.
  Il salvataggio e la cancellazione della sezione richiedono uno step-up (vedi
  [11.2.2](#1122-step-up-per-la-destinazione)). I dettagli sono in
  [docs/CONFIGURATION.md](../../../CONFIGURATION.md#web-settings-precedence-secrets-and-operations).

Regole valide per entrambi i casi:

- Senza bucket, il modulo non scrive il backup dell'infrastruttura. A ogni esecuzione viene scritta la riga di log
  `NOCT_BACKUP_S3_BUCKET non configurato: backup infrastrutturale disattivato`. La copia Markdown continua.
- La destinazione salvata richiede un access key ID e un secret. Il ruolo AWS dell'ambiente non viene usato per una
  destinazione salvata.
- Il bucket deve essere diverso dai bucket dell'applicazione. L'API rifiuta un bucket di backup con lo stesso nome di un
  bucket dei contenuti, degli avatar o dell'audit.
- La destinazione deve essere **esterna**: un provider diverso o, almeno, un account diverso dallo storage dei contenuti.
  Un backup nello stesso storage dei dati non protegge dalla perdita di quello storage.
- Il backup contiene tutti i dati personali dell'istanza. Registra la destinazione nel registro dei trattamenti. Per
  gli aspetti GDPR, vedi [14. GDPR e conformità](14-gdpr-and-compliance.md).

### 11.2.1 Provare la destinazione

Chiama `POST /api/v1/admin/settings/backup-s3/test` con corpo vuoto per provare la destinazione salvata (oppure quella
di ambiente, se non c'è nulla di salvato). Un corpo con `bucket`, `access_key_id` e il secret prova invece quella
destinazione, senza salvare nulla. La prova scrive e poi cancella un oggetto casuale. Non crea il bucket.
La prova è limitata a 10 esecuzioni all'ora per utente. Una prova con corpo vuoto non richiede step-up. Una prova il cui
corpo contiene qualsiasi valore richiede un token di step-up (vedi [11.2.2](#1122-step-up-per-la-destinazione)).

### 11.2.2 Step-up per la destinazione

Queste operazioni richiedono un token di step-up, inviato nell'header `X-Noct-Step-Up`:

| Operazione | Endpoint | Step-up |
| --- | --- | --- |
| Salvare la destinazione | `PUT /api/v1/admin/settings/backup-s3` | Sempre |
| Cancellare la destinazione salvata | `DELETE /api/v1/admin/settings/backup-s3` | Sempre |
| Prova con valori nel corpo | `POST /api/v1/admin/settings/backup-s3/test` | Solo se il corpo non è vuoto |
| Prova con corpo vuoto | `POST /api/v1/admin/settings/backup-s3/test` | No |

Per ottenere il token, segui la procedura di [10.7](10-security.md#107-conferma-step-up):

1. Chiama `POST /api/v1/admin/step-up` con la password del Super Admin (e il `code`, se l'MFA è attiva).
2. Leggi `step_up_token` dalla risposta `200`.
3. Invia la richiesta di salvataggio o di prova con l'header `X-Noct-Step-Up: <step_up_token>`. Il token è valido per
   5 minuti.

Esempio, con `$TOKEN` che contiene il token di accesso di un Super Admin e `$STEP` il token di step-up:

```bash
curl -s -X POST https://notturni.example.com/api/v1/admin/settings/backup-s3/test \
  -H "Authorization: Bearer $TOKEN" -H "X-Noct-Step-Up: $STEP" \
  -H "Content-Type: application/json" \
  -d '{"bucket":"notturni-backup","endpoint_url":"https://s3.example.com","access_key_id":"<key id>","secret_access_key":"<secret>"}'
```

Senza un token valido, l'API risponde `403` con `code: step_up_required`.

La risposta contiene `ok`. Quando `ok` è `false`, il campo `error` assume uno di questi valori:

| `error` | Significato |
| --- | --- |
| `dns` | L'host dell'endpoint non si risolve. |
| `write` | Non è stato possibile scrivere l'oggetto. Controlla le credenziali e i permessi del bucket. |
| `delete` | L'oggetto è stato scritto ma non cancellato. Il permesso di scrittura c'è; controlla il permesso di cancellazione. |
| `timeout` | L'endpoint non ha risposto in tempo. |

Il testo del server di storage non viene mai restituito. Se l'errore non basta, leggi il log del server.

## 11.3 Cosa scrive un'esecuzione del backup

Un'esecuzione fa le operazioni seguenti, in quest'ordine.

1. **Garantire il bucket.** Il modulo chiama `ensure_bucket` sulla destinazione. Un errore viene scritto nel log come
   avviso, e l'esecuzione continua. Alcuni provider non concedono la creazione di bucket a una chiave con permessi
   limitati, quindi il bucket deve già esistere.
2. **Eseguire il dump del database.** Il modulo avvia `pg_dump` con `--format custom` (il formato di archivio custom di
   PostgreSQL) sul database indicato in `NOCT_DATABASE_URL`. La password viene passata nella variabile d'ambiente
   `PGPASSWORD`, non sulla riga di comando. Il dump viene tenuto in memoria e poi caricato.
3. **Caricare il dump.** La chiave dell'oggetto è:

   ```text
   postgres/{database}-{YYYYMMDDTHHMMSSZ}.dump
   ```

   Per esempio `postgres/notturni-20261205T020000Z.dump`. L'ora è UTC.
4. **Copiare i bucket.** Il modulo copia ogni oggetto di tre bucket, in quest'ordine: il bucket dei contenuti
   (`NOCT_S3_BUCKET_CONTENT`, default `notturni-content`), il bucket degli avatar (default `avatars`) e il bucket di
   audit (default `notturni-audit`). Ogni oggetto viene scritto con la chiave:

   ```text
   s3/{source-bucket}/{object-key}
   ```

   Il content type di ogni oggetto viene mantenuto. Gli oggetti esistenti con la stessa chiave vengono sovrascritti.

L'esecuzione riesce quando il caricamento e tutte le copie riescono. Un errore in un passo qualsiasi interrompe
l'esecuzione, e il job viene ritentato. Un'esecuzione interrotta può lasciare un insieme parziale di oggetti copiati.
L'esecuzione successiva li riscrive.

Il worker scrive nel log `backup completato`, con la chiave del dump e il numero di oggetti copiati.

> **Nota:** La copia passa dal processo worker, un oggetto alla volta, e carica ogni oggetto in memoria. Dimensiona la
> memoria del worker in base all'oggetto più grande.
>
> **Nota:** La copia usa chiavi fisse, quindi un'esecuzione successiva sovrascrive la copia precedente di un oggetto.
> Solo il dump del database ha un timestamp nel nome. Attiva il versionamento degli oggetti nella destinazione se ti
> servono copie più vecchie dei file.

## 11.4 Verificare i backup

Controlla la destinazione dopo la prima esecuzione, e poi una volta al mese.

1. Apri la destinazione con un client S3 a tua scelta (per esempio `aws s3`, `rclone` o la console del provider).
2. Verifica che esista un file sotto `postgres/`, con un timestamp delle ultime 24 ore.
3. Verifica che esistano oggetti sotto `s3/notturni-content/`, `s3/avatars/` e `s3/notturni-audit/`.
4. Controlla nel log del worker la riga `backup completato`:

   ```bash
   podman compose logs worker | grep -i "backup"
   ```

   Su Kubernetes usa `kubectl logs deploy/worker`.

5. Se usi l'endpoint di monitoraggio, controlla il numero di errori. Il risultato del job `backup.run` compare in
   `noct_worker_jobs_total`. Vedi [12. Monitoraggio](12-monitoring.md).

Esegui anche il test di ripristino di [11.11](#1111-test-di-ripristino), secondo una pianificazione. Un backup che non è
mai stato ripristinato non è verificato.

## 11.5 Storage locale e dati non coperti

Con `NOCT_STORAGE_BACKEND=localstorage`, i file si trovano sul disco del server. Il modulo `backup` copia solo lo storage a
oggetti. Non copia i file locali. Il contenuto quindi non è nella destinazione, a meno che tu non lo copi a mano.

- **Compose:** i file si trovano nel volume `storage_data`, montato su `/data/storage` nel container del backend.
- **Kubernetes:** i file si trovano nel volume del backend, in `/data/storage`.
- **VM senza container:** i file si trovano in `/var/lib/notturni/storage`.

Esegui il backup della directory con uno strumento a livello di file, per esempio `restic` o `rsync`. Lo stesso
strumento deve copiare la directory in un luogo esterno all'host. Per la procedura su VM, vedi
[docs/INSTALL.md](../../../INSTALL.md).

I dati seguenti non sono affatto nel modulo di backup:

- Il file `.env`, il Secret di Kubernetes e i valori Helm. Conservane una copia nel tuo secret store.
- I dati di Garage, se usi Garage. Garage richiede una propria procedura di backup.
- I dati di NATS JetStream. Il flusso degli eventi conserva i messaggi per 7 giorni, il flusso dei job per 14 giorni e il
  flusso dead-letter per 30 giorni. Un ripristino non li riporta indietro. I messaggi in attesa al momento del guasto
  vanno persi, quindi verifica l'effetto sul servizio delle notifiche accodate.
- I dati di Redis. Redis contiene la cache e i contatori dei limiti di frequenza. Un ripristino non li richiede.
- Le immagini dei container e il codice sorgente. Ricostruiscili dalla release con tag.

## 11.6 Segreti necessari per il ripristino

Un dump contiene i dati, ma per leggerli servono alcuni valori. Conserva questi valori fuori dal database e fuori dal
cluster.

| Valore | Perché serve |
| --- | --- |
| `NOCT_SECRETS_KEY` (e `NOCT_SECRETS_SALT`, se impostato) | Decifra i segreti TOTP, le credenziali di sync Git, i segreti salvati dal web e le password SMTP dei blog contenute nel dump. Senza di essa questi valori non sono leggibili. |
| `NOCT_JWT_SECRET` | Firma i token di accesso, i link firmati e i codici derivati. I token di accesso sono di breve durata, quindi un nuovo valore obbliga solo a riaccedere. I valori TOTP e Git cifrati con la chiave derivata ne hanno bisogno finché `NOCT_SECRETS_KEY` non è impostato. |
| Chiavi dello storage a oggetti | Servono per leggere il bucket dei contenuti e per scrivere nella destinazione. |
| `NOCT_BACKUP_S3_*` | Servono per leggere il backup stesso. Conserva una copia delle credenziali della destinazione nel secret store. |

Un dump del database contiene i segreti cifrati, non la chiave. Conserva la chiave separatamente.

## 11.7 Dump manuale del database

Fai un dump manuale prima di un aggiornamento, prima di una migrazione e prima di una modifica che non puoi annullare.
La documentazione del chart consiglia anche un dump prima di ogni `helm upgrade` verso una nuova versione dell'app.

Compose:

```bash
podman compose exec postgres sh -c 'pg_dump -U "$POSTGRES_USER" -Fc "$POSTGRES_DB"' > notturni-$(date +%F).dump
```

Kubernetes:

```bash
kubectl -n notturni exec deploy/notturni-postgres -- \
  sh -c 'pg_dump -U "$POSTGRES_USER" -Fc "$POSTGRES_DB"' > notturni-$(date +%F).dump
```

Su una VM con PostgreSQL installato sull'host:

```bash
sudo -u postgres pg_dump -Fc notturni > notturni-$(date +%F).dump
```

`-Fc` scrive il formato custom. Solo questo formato funziona con `pg_restore`. Il file contiene dati personali: conservalo
cifrato, e cancellalo quando scade il periodo di conservazione che hai definito.

Verifica che il dump sia leggibile:

```bash
pg_restore --list notturni-2026-12-05.dump | head -20
```

Il comando elenca l'indice del contenuto senza ripristinare nulla.

## 11.8 Procedura di ripristino

Usa questa procedura per ricostruire un'istanza sulla stessa versione di Notturni. Usa un database nuovo e vuoto. Non
ripristinare sopra un database in uso.

> **Attenzione:** Ripristinare in un database che contiene dati lo sostituisce. Se devi conservare lo stato attuale, fai
> prima un nuovo dump. Ripristinare un dump vecchio riporta anche dati personali che gli utenti potrebbero aver chiesto di
> cancellare. Vedi [11.12](#1112-conservazione-e-cancellazione).

### 11.8.1 Preparare l'istanza

1. Installa la stessa release di Notturni con cui è stato creato il backup. Usa gli stessi `NOCT_SECRETS_KEY`,
   `NOCT_SECRETS_SALT` e `NOCT_JWT_SECRET` di prima del guasto.
2. Ferma i servizi che scrivono nel database. Su Compose:

   ```bash
   podman compose stop backend worker frontend
   ```

   Su Kubernetes:

   ```bash
   kubectl -n notturni scale deploy/backend deploy/worker deploy/frontend --replicas=0
   ```

3. Avvia solo PostgreSQL e verifica che il database sia vuoto. Uno stack Compose nuovo crea un database vuoto:

   ```bash
   podman compose up -d postgres
   ```

### 11.8.2 Ripristinare il dump

1. Scarica il dump dalla destinazione in una posizione sicura sull'host.
2. Ripristinalo con lo stesso nome di database e utente. Il flag `-i` inoltra lo standard input nel container, e `sh -c`
   fa leggere al container `POSTGRES_USER` e `POSTGRES_DB`:

   ```bash
   podman compose exec -i postgres sh -c 'pg_restore -U "$POSTGRES_USER" -d "$POSTGRES_DB" --clean --if-exists --no-owner' < notturni-2026-12-05.dump
   ```

   `--clean --if-exists` elimina gli oggetti contenuti nel dump prima di ricrearli. `--no-owner` salta le istruzioni di
   proprietà, che fanno riferimento all'utente originale del database.

   Su Kubernetes, usa `kubectl -n notturni exec -i deploy/notturni-postgres -- sh -c '...' < notturni-2026-12-05.dump`
   con lo stesso comando `sh -c`.

3. Leggi l'output e cerca errori. `pg_restore` restituisce un errore per ogni oggetto che non riesce a creare. Analizza
   ogni errore prima di avviare i servizi.

### 11.8.3 Avvio e verifica

1. Avvia i servizi:

   ```bash
   podman compose up -d backend worker frontend
   ```

   Su Kubernetes, riporta i deployment a una replica o al numero precedente.

2. Controlla le migrazioni. L'output deve mostrare ogni migrazione come applicata:

   ```bash
   podman compose exec backend noct-ctl migrate status
   podman compose exec backend noct-ctl migrate verify
   ```

   `migrate status` mostra lo stato di ogni migrazione. `migrate verify` confronta i manifest con il database.

3. Controlla gli endpoint di salute:

   ```bash
   curl -s http://localhost:8000/api/v1/health
   ```

4. Accedi con un account amministratore. Verifica che la pagina delle impostazioni mostri le sezioni salvate e che
   `noct-ctl settings show` le elenchi. Una sezione con il problema `secrets_unreadable` significa che la chiave è diversa
   da quella usata al momento del backup ([11.6](#116-segreti-necessari-per-il-ripristino)).

5. Ripristina i file ([11.9](#119-ripristinare-i-file)) prima di far accedere gli utenti. Altrimenti mancano le immagini e i
   media dei post.

## 11.9 Ripristinare i file

Il modulo di backup non fornisce un comando di ripristino. La copia salva gli oggetti sotto `s3/{bucket}/`. Riportali nei
bucket con un client S3:

1. Elenca gli oggetti copiati sotto `s3/notturni-content/`, `s3/avatars/` e `s3/notturni-audit/` nella destinazione.
2. Copia ogni prefisso nel bucket con lo stesso nome, senza la parte iniziale `s3/{bucket}/` della chiave. Usa l'endpoint e
   le credenziali dello storage **di destinazione del ripristino**, non quelle della destinazione del backup.
3. Verifica il risultato: apri un post con un'immagine e un avatar.

I nomi dei bucket provengono da `NOCT_S3_BUCKET_CONTENT`, `NOCT_S3_BUCKET_AVATARS` e `NOCT_S3_BUCKET_AUDIT` (default
`notturni-content`, `avatars` e `notturni-audit`). Se l'istanza di destinazione usa altri nomi, copia ogni prefisso sul
nuovo nome, e imposta le variabili con i nuovi nomi prima di avviare i servizi.

Con lo storage locale, copia nella directory `/data/storage` (Compose o Kubernetes) oppure in `/var/lib/notturni/storage`
(VM) la directory che hai salvato con lo strumento a livello di file.

## 11.10 Ripristinare l'archivio di audit

Quando l'archiviazione è attiva (`NOCT_AUDIT_ARCHIVE_ENABLED=true`, default), il job di manutenzione dell'audit viene
eseguito una volta al giorno. Archivia ogni settimana ISO completata nel bucket privato di audit, e poi cancella gli
eventi più vecchi della finestra di conservazione. Non cancella mai eventi più recenti dell'ultima settimana archiviata.
Il comando di ripristino riporta nel database gli eventi di una settimana archiviata:

```bash
podman compose exec backend noct-ctl audit restore 2026w36
```

L'argomento è la settimana ISO, nel formato `YYYYwWW`.

Per eseguire subito la manutenzione, senza attendere il job giornaliero, usa:

```bash
podman compose exec backend noct-ctl audit maintain
```

La conservazione si imposta in **Impostazioni piattaforma** (default 35 giorni, minimo 7; archivi 365 giorni per default). Gli eventi più vecchi della
finestra non compaiono nella pagina del registro di audit. Vedi [6.9](06-admin-dashboard.md#69-registro-di-audit-adminregistro).

## 11.11 Test di ripristino

Un test di ripristino dimostra che il dump, le chiavi e la procedura funzionano. Eseguilo almeno ogni trimestre, e dopo
ogni cambio di versione del database o di destinazione del backup.

Regole per il test:

- Usa un host separato, oppure un progetto Compose separato con i propri volumi. Non ripristinare mai il test sul database
  di produzione.
- Usa la stessa release di Notturni e gli stessi segreti della produzione. Usa una copia della chiave, non il file della
  chiave di produzione.
- Non inviare email dall'istanza di test. Rimuovi o disattiva le impostazioni SMTP e la destinazione dei backup
  sull'istanza di test, così non può scrivere nella destinazione di produzione.
- Per ogni test che registri nei documenti, usa dati sintetici. Il dump contiene dati personali, quindi non condividerlo.

Procedura:

1. Scarica l'oggetto `postgres/*.dump` più recente.
2. Esegui `pg_restore --list` su di esso.
3. Ripristinalo in un database vuoto dell'istanza di test ([11.8.2](#1182-ripristinare-il-dump)).
4. Esegui `migrate status` e `migrate verify`.
5. Avvia i servizi e accedi con un account amministratore.
6. Verifica un post pubblicato, un'immagine, una sezione di impostazioni salvate e il registro di audit.
7. Annota nel registro delle operazioni la data, il nome del dump, il risultato e il tempo impiegato dal ripristino.

## 11.12 Conservazione e cancellazione

- **Il modulo non cancella mai un dump.** Ogni esecuzione aggiunge un nuovo oggetto `postgres/*.dump`, e nessuna operazione
  rimuove quelli vecchi. Imposta una regola di ciclo di vita nella destinazione, per esempio per cancellare gli oggetti con
  prefisso `postgres/` dopo 30 giorni. Scegli la conservazione in base al registro dei trattamenti.
- **Gli oggetti copiati vengono sovrascritti, non versionati.** Attiva il versionamento degli oggetti nella destinazione se
  devi ripristinare una copia più vecchia di un file.
- **I dati personali cancellati tornano con un dump vecchio.** Quando un utente chiede la cancellazione, questa si applica
  all'istanza in esercizio. Un ripristino da un dump più vecchio riporta l'utente finché la cancellazione non viene eseguita
  di nuovo. Dopo un ripristino, controlla le richieste GDPR dell'ultimo periodo di conservazione, e ripeti le cancellazioni
  dovute. Vedi [14. GDPR e conformità](14-gdpr-and-compliance.md).
- **L'archivio di audit ha una conservazione propria.** L'archivio viene scritto nel bucket di audit. Imposta la sua
  conservazione in base al periodo di conservazione dell'audit indicato nel registro.

## 11.13 Errori e relative cause

| Sintomo | Causa probabile | Azione |
| --- | --- | --- |
| Log: `NOCT_BACKUP_S3_BUCKET non configurato` a ogni esecuzione | Nessuna destinazione è impostata. | Imposta le variabili oppure la sezione `backup_s3`. |
| Log: `pg_dump non eseguibile` | Il binario `pg_dump` manca nell'immagine del worker. L'immagine installa `postgresql-client`. | Ricostruisci l'immagine del worker. Controlla il tag dell'immagine su Kubernetes. |
| Log: `pg_dump fallito:` seguito dal messaggio del server | `pg_dump` ha restituito un errore. Il testo dopo i due punti è la causa. | Leggi il messaggio. Ricostruisci l'immagine del worker se il client è più vecchio del server. |
| Log: `URL del database non valido` | `NOCT_DATABASE_URL` non può essere letto. | Controlla l'URL. Codifica in percent-encoding i caratteri speciali della password. |
| Log: `bucket di backup non verificato: proseguo` | Il bucket non è stato creato né verificato. L'esecuzione continua. | Crea il bucket una volta dalla console del provider. |
| Il job finisce nella coda dead-letter | Entrambi i tentativi sono falliti. | Leggi il motivo con `noct-ctl dead-letters`, risolvi la causa e attendi l'esecuzione giornaliera successiva. |
| Il caricamento fallisce con un errore di credenziali | Chiave, secret o endpoint errati. | Esegui la prova della destinazione ([11.2.1](#1121-provare-la-destinazione)). |
| Una sezione `backup_s3` salvata mostra `secrets_unreadable` | `NOCT_SECRETS_KEY` è cambiata dopo il salvataggio della sezione. | Ripristina la chiave originale, oppure cancella la sezione e inserisci di nuovo la destinazione. |
| La copia Markdown manca per un post | La copia viene scritta quando viene gestito l'evento `posts.post.published`. Un post cancellato non produce copia. Un errore dello storage fa ritentare l'evento. | Controlla il log del worker e la coda dead-letter per l'evento. |

---

**Precedente:** [10. Sicurezza](10-security.md) · **Indice:** [Manuale amministratore](../README.md#manuale-amministratore) · **Successivo:** [12. Monitoraggio](12-monitoring.md)
