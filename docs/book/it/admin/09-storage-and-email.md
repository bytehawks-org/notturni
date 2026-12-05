# 9. Storage ed email

Questo capitolo descrive i servizi esterni su cui un'istanza scrive o attraverso cui invia dati: lo storage dei file
(disco locale o storage a oggetti compatibile con S3), l'email in uscita (SMTP), il captcha Cloudflare Turnstile, la
destinazione dei backup e l'invio delle newsletter.

Lo storage e l'SMTP si possono impostare in due punti: le variabili d'ambiente del deployment oppure le pagine
di impostazioni dell'amministrazione. La sezione 9.2 spiega quale dei due si applica.

## Indice

- [9.1 Scegli un backend di storage](#91-scegli-un-backend-di-storage)
- [9.2 Ambiente e impostazioni salvate](#92-ambiente-e-impostazioni-salvate)
- [9.3 Storage a oggetti](#93-storage-a-oggetti)
- [9.4 Storage locale](#94-storage-locale)
- [9.5 Configurazione SMTP](#95-configurazione-smtp)
- [9.6 Prova e cancella le impostazioni](#96-prova-e-cancella-le-impostazioni)
- [9.7 Captcha Turnstile](#97-captcha-turnstile)
- [9.8 Destinazione dei backup](#98-destinazione-dei-backup)
- [9.9 Invio newsletter e double opt-in](#99-invio-newsletter-e-double-opt-in)
- [9.10 Errori e rimedi](#910-errori-e-rimedi)

## 9.1 Scegli un backend di storage

Imposta `NOCT_STORAGE_BACKEND`:

| Valore | Comportamento |
| --- | --- |
| `localstorage` (default se non impostato) | I file vengono scritti in una directory dell'host del backend e serviti dal backend. |
| `s3` | I file vengono scritti in bucket compatibili con S3 (Garage, Cloudflare R2, AWS S3). |

Qualsiasi altro valore interrompe l'avvio del backend con il messaggio `NOCT_STORAGE_BACKEND non valido: ... (s3 | localstorage)`.

Usa `localstorage` per un'installazione `solo` su un singolo host, senza object store. Usa `s3` per un deployment
con più repliche o su Kubernetes: i file locali vengono scritti su un solo host e non sono condivisi tra i pod.

## 9.2 Ambiente e impostazioni salvate

Le pagine di amministrazione possono salvare nel database le impostazioni di storage e SMTP. La regola è la seguente:

- Una riga salvata (`source: web`) si applica quando esiste.
- Senza una riga salvata si applica l'ambiente (`source: env`). Questo vale anche subito dopo la cancellazione di una
  riga salvata, dopo che il processo l'ha ricaricata.
- `noct-ctl settings reset storage` è il comando da riga di comando da usare quando lo storage salvato e lo storage
  in uso non coincidono. In questo caso il salvataggio viene rifiutato con un conflitto, e il messaggio indica questo
  comando. Controlla l'ambiente prima di eseguirlo.

Le pagine di amministrazione non mostrano mai un segreto salvato. Mostrano solo un indicatore che dice se un segreto è
impostato. Se il segreto salvato non può essere decifrato, la vista delle impostazioni segnala il problema
`secrets_unreadable`.

## 9.3 Storage a oggetti

Imposta queste variabili quando `NOCT_STORAGE_BACKEND=s3`:

| Variabile | Uso |
| --- | --- |
| `NOCT_S3_ENDPOINT_URL` | Endpoint dell'API S3. Impostalo per Garage (per esempio `http://garage:3900` in compose) o per R2. Se non è impostato, si applica l'endpoint predefinito di AWS. |
| `NOCT_S3_REGION` | Regione. Facoltativa: se non è impostata, il client usa `us-east-1`. Impostala se il provider richiede un'altra regione. |
| `NOCT_S3_ACCESS_KEY_ID` e `NOCT_S3_SECRET_ACCESS_KEY` | Credenziali statiche. Sono usate solo se sono impostate entrambe. |
| `NOCT_S3_PUBLIC_URL` | URL base pubblico dei bucket. Se non è impostato, si usa l'URL dell'endpoint. |
| `NOCT_S3_BUCKET_AVATARS` | Bucket per gli avatar. |
| `NOCT_S3_BUCKET_CONTENT` | Bucket per i media di post e spazi. |
| `NOCT_S3_BUCKET_AUDIT` | Bucket per gli oggetti di audit. Non deve essere leggibile pubblicamente. |

Credenziali: se la access key e il secret non sono impostati entrambi, si applica la catena di credenziali predefinita di
AWS (per esempio un ruolo IAM o un instance profile).

Al salvataggio e alla prova, la verifica esegue per ciascun bucket questi passi, in quest'ordine:

1. Crea il bucket se manca.
2. Scrive un oggetto con una chiave casuale sotto il prefisso `_noct-probe/`, lo rilegge e lo cancella.
3. Rilegge lo stesso oggetto in modo anonimo tramite l'URL pubblico. Sui bucket pubblici (avatar, contenuti) la lettura
   deve riuscire. Sul bucket di audit la lettura deve fallire: se riesce, il salvataggio viene rifiutato con
   `audit_publicly_readable`. Una lettura pubblica che fallisce su un bucket pubblico fa rifiutare il salvataggio con
   `public_read_unavailable`.

Ogni operazione della verifica ha un limite di tempo di 10 secondi.
Il testo dell'errore restituito dal client viene scartato, perché può contenere le credenziali. Una verifica non
riuscita indica solo il passo e il bucket, per esempio `delete`, e il salvataggio viene rifiutato. Non viene salvato
nulla.

Note:

- Imposta l'endpoint in modo esplicito. Il codice non contiene un host fisso di un provider.
- Il cambio di backend (da locale a S3 o viceversa), dei nomi dei bucket o dell'URL pubblico viene rifiutato finché
  esistono oggetti. I motivi del rifiuto sono `backend_changed`, `buckets_changed` e `public_url_changed`. I dati non
  vengono spostati automaticamente: lo spostamento è un'operazione manuale.
- La verifica scrive e rimuove solo le proprie chiavi `_noct-probe/`.

## 9.4 Storage locale

| Variabile | Uso |
| --- | --- |
| `NOCT_LOCAL_STORAGE_BASE_PATH` | Directory in cui vengono scritti i file. L'utente del backend deve poterci scrivere. |
| `NOCT_LOCAL_STORAGE_PUBLIC_URL` | Prefisso URL con cui il backend serve i file. |

Esegui il backup di questa directory insieme al database. I file e le righe del database sono collegati tramite la
chiave: un backup di uno solo dei due non si può ripristinare in modo coerente.

Su Kubernetes, monta la directory su un volume condiviso da tutti i pod del backend, oppure usa S3.

## 9.5 Configurazione SMTP

Imposta queste variabili per abilitare l'email. Senza `NOCT_SMTP_HOST`, la piattaforma non invia email.

| Variabile | Default | Uso |
| --- | --- | --- |
| `NOCT_SMTP_HOST` | nessuno | Server SMTP. Impostarlo abilita SMTP. |
| `NOCT_SMTP_PORT` | `587` | Porta. Deve essere un numero; altrimenti il backend si interrompe all'avvio con `NOCT_SMTP_PORT non valida`. |
| `NOCT_SMTP_USER` e `NOCT_SMTP_PASSWORD` | nessuno | Credenziali di accesso. Facoltative per i relay che non le richiedono. |
| `NOCT_SMTP_USE_TLS` | `true` | Controlla la modalità TLS (vedi la tabella seguente). |
| `NOCT_SMTP_FROM_EMAIL` | `no-reply@notturni.eu` | Indirizzo del mittente. Impostalo con un indirizzo del tuo dominio. |

La modalità TLS dipende dalla porta e da `NOCT_SMTP_USE_TLS`:

| Porta | `NOCT_SMTP_USE_TLS` | Modalità |
| --- | --- | --- |
| `465` | `true` (o non impostato) | TLS implicito. |
| altra | `true` (o non impostato) | STARTTLS. |
| qualsiasi | `false` | Nessun TLS. |

Sviluppo locale: lo stack compose include un servizio `mailhog`, che cattura la posta e non la consegna, e un servizio
`smtp-relay`. Usa `mailhog` sulla porta `1025` con `NOCT_SMTP_USE_TLS=false`, come fa la configurazione di test.
L'interfaccia web di mailhog è sulla porta `8025`.

La pagina di amministrazione `/admin/impostazioni` mostra la scheda SMTP **Email in uscita (SMTP)**. Il salvataggio
delle impostazioni e la cancellazione delle impostazioni salvate richiedono la conferma dell'identità (step-up). La
cancellazione scrive la voce di audit `platform.smtp_settings_deleted`.

## 9.6 Prova e cancella le impostazioni

**Prova le impostazioni SMTP**

`POST /admin/settings/smtp/test` invia un'email di prova all'indirizzo dell'amministratore connesso.

- Con il corpo vuoto, usa le impostazioni salvate, oppure quelle di ambiente se non c'è nulla di salvato.
- Con le impostazioni nel corpo, usa quelle impostazioni e richiede la conferma dell'identità (step-up).
- L'host SMTP viene controllato prima della connessione. Gli indirizzi privati e non pubblici vengono rifiutati, a meno
  che il flag del modulo newsletter `allow_private_smtp_hosts` non sia attivo (vedi 9.9).

**Prova le impostazioni di storage**

`POST /admin/settings/storage/test` esegue la verifica descritta in 9.3. Con il corpo vuoto prova lo storage in uso
e non richiede la conferma dell'identità. Con le impostazioni nel corpo, la richiede.

**Cancella le impostazioni di storage salvate**

`DELETE /admin/settings/storage` rimuove la riga salvata, così torna ad applicarsi lo storage di ambiente. La richiesta
richiede la conferma dell'identità. Il controllo preliminare esegue questi passi:

1. Se lo storage salvato non è quello in uso, la richiesta fallisce con un conflitto.
2. Se non sono memorizzati oggetti, la riga viene cancellata.
3. Se esistono oggetti, il controllo confronta lo storage di ambiente con lo storage in uso. Devono avere lo stesso
   backend, gli stessi nomi di bucket e lo stesso URL pubblico, e un marker scritto da uno dei due deve essere leggibile
   dall'altro, in ogni bucket. Altrimenti la richiesta viene rifiutata con il motivo `different_data`, oppure con uno
   dei motivi di 9.3. Il rifiuto viene registrato nell'audit come `platform.storage_settings_refused`.

Cancella lo storage salvato solo dopo aver verificato che entrambi gli storage contengano gli stessi oggetti. La
cancellazione riuscita viene registrata nell'audit come `platform.storage_settings_deleted`.

## 9.7 Captcha Turnstile

Turnstile protegge i commenti anonimi (vedi [7.3](07-moderation.md#73-moderazione-dei-commenti-adminmoderazione-commenti)).

| Variabile | Uso |
| --- | --- |
| `NOCT_TURNSTILE_SITE_KEY` | Chiave pubblica del sito. Il frontend la usa per mostrare il widget. |
| `NOCT_TURNSTILE_SECRET_KEY` | Chiave segreta, usata dal backend per verificare i token. Un valore vuoto equivale a non impostato. Puoi anche salvarla dal web, in `/admin/settings/turnstile`. |
| `NOCT_TURNSTILE_VERIFY_URL` | Endpoint di verifica. Se vuoto, si usa l'endpoint di Cloudflare. |

Il browser ottiene un token dal widget Turnstile. Il backend invia il token all'endpoint di verifica e accetta il
commento solo se il controllo riesce. Senza una chiave segreta il controllo non può riuscire, quindi i commenti
anonimi vengono rifiutati. Imposta l'URL di verifica solo per un doppio di test.

## 9.8 Destinazione dei backup

Il modulo `backup` (attivo per default) scrive in storage una copia in Markdown di ogni post pubblicato. Una volta al
giorno scrive anche un dump di Postgres e copia i bucket in una destinazione esterna compatibile con S3. La
destinazione usa variabili proprie, separate da quelle di 9.3 (`modules/backup/module.toml`):

| Variabile | Uso |
| --- | --- |
| `NOCT_BACKUP_S3_BUCKET` | Bucket di destinazione. |
| `NOCT_BACKUP_S3_ENDPOINT_URL` | Endpoint della destinazione. Impostalo per uno store non AWS. |
| `NOCT_BACKUP_S3_REGION` | Regione. |
| `NOCT_BACKUP_S3_ACCESS_KEY_ID` e `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | Credenziali. Il secret è un valore segreto e non viene mai mostrato. |

Usa un bucket diverso dal bucket dei contenuti in produzione. Altrimenti il backup e i dati hanno lo stesso punto di
guasto.

La destinazione si può anche salvare dal web, in `/admin/settings/backup-s3`. Il salvataggio, la cancellazione e la
prova richiedono la conferma dell'identità (step-up). La prova (`POST /admin/settings/backup-s3/test`) richiede la
conferma solo quando nel corpo sono inviate le impostazioni. Il bucket di destinazione deve essere diverso dai bucket
in uso: altrimenti il salvataggio viene rifiutato.

## 9.9 Invio newsletter e double opt-in

Il modulo `newsletter` (attivo per default) invia le campagne degli spazi e il riepilogo di piattaforma. I suoi job
girano ogni minuto.

Flusso di iscrizione:

1. Un lettore chiama `POST /newsletter/subscribe`. L'indirizzo viene salvato come non confermato.
2. Il sistema invia un'email di conferma con un link a `/newsletter/confirm`.
3. Il lettore conferma. Le campagne vengono inviate solo agli iscritti con stato `confirmed`.
4. Ogni email contiene un link di annullamento dell'iscrizione (`/newsletter/unsubscribe`). Un lettore può anche
   cancellare il proprio indirizzo tramite `/newsletter/unsubscribe/delete` senza accedere.

Le campagne sono scritte dal proprietario dello spazio (`/blogs/{slug}/newsletter/campaigns`). Lo staff vede i totali
in `GET /admin/newsletter/stats`.

Ogni spazio può avere impostazioni SMTP proprie (`/blogs/{slug}/newsletter/smtp`, con una rotta di prova). Il flag del
modulo `allow_private_smtp_hosts` (variabile d'ambiente `NOCT_SMTP_ALLOW_PRIVATE_HOSTS`, default `false`) consente host
SMTP privati e non pubblici. È un'opzione di sviluppo: attivala solo su una rete che controlli.

## 9.10 Errori e rimedi

| Sintomo | Causa | Rimedio |
| --- | --- | --- |
| Salvataggio rifiutato: `La prova dello storage è fallita (STEP, bucket NAME): niente è stato salvato.` | La verifica è fallita a quel passo per quel bucket. | Controlla l'endpoint, le credenziali e la policy del bucket. Non è stato salvato nulla. |
| Salvataggio o cancellazione rifiutati: `Cambio rifiutato (<reason>)` | Esistono oggetti e il cambio li sposterebbe o li comprometterebbe. | Sposta prima i dati (operazione manuale), poi riprova. |
| `Lo storage in uso non corrisponde a quello salvato` (409) | Il backend in esecuzione non ha ancora applicato la riga salvata. | Attendi qualche secondo e riprova. Se il problema persiste, controlla l'ambiente ed esegui `noct-ctl settings reset storage`. |
| L'email di prova non arriva | Host, porta, modalità TLS o mittente errati. | Ripeti la prova, poi controlla il log del server di posta. Con `mailhog`, leggi la posta catturata sulla porta `8025`. |
| `NOCT_STORAGE_BACKEND non valido` all'avvio | Valore sconosciuto. | Usa `s3` o `localstorage` (oppure lascia non impostato). |
| `NOCT_SMTP_PORT non valida` all'avvio | La porta non è un numero. | Imposta un numero. |
| Il captcha fallisce sempre | Chiave segreta o chiave del sito mancante, oppure le chiavi appartengono a siti Turnstile diversi. | Controlla che entrambe le chiavi appartengano allo stesso sito Turnstile. |
| I commenti anonimi non compaiono mai | Attendono la moderazione. | Approvali in [7.3](07-moderation.md#73-moderazione-dei-commenti-adminmoderazione-commenti). |

---

Precedente: [8. Moduli](08-modules.md) · [Indice](../README.md) · [Successivo: 10. Sicurezza](10-security.md)
