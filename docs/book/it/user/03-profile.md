# 3. Profilo

Il tuo profilo ha due facce. Il lato **privato** è la pagina delle impostazioni nella tua dashboard, dove
modifichi la tua identità, le lingue, i link, l'email, la verifica e la sicurezza. Il lato **pubblico** è la
pagina che i lettori aprono su `/u/<username>`, e la voce nella directory degli utenti su `/users`.

Questo capitolo descrive ogni impostazione, i suoi limiti e ciò che vedono i lettori. La sicurezza
dell'account (accesso, autenticazione a due fattori, sessioni e token API) è nel [capitolo 2](02-account.md).
L'esportazione dei dati e l'eliminazione dell'account sono nel [capitolo 11](11-privacy-and-data.md).

<!-- SCREENSHOT: Pagina del profilo /dashboard/profile in alto, con la navigazione delle sezioni (Identità, Lingue, Link social, Email, Verifica, Sicurezza · MFA, Privacy e dati) e i campi avatar, username e alias pubblico -->
<!-- ![Pagina del profilo, sezione identità](../../images/it/03-profile-1.png) -->

## Indice

- [3.1 Apri le impostazioni del profilo](#31-apri-le-impostazioni-del-profilo)
- [3.2 Username](#32-username)
- [3.3 Immagine del profilo (avatar)](#33-immagine-del-profilo-avatar)
- [3.4 Campi identità](#34-campi-identità)
- [3.5 Firma i tuoi post come](#35-firma-i-tuoi-post-come)
- [3.6 Lingue](#36-lingue)
- [3.7 Lingua interfaccia](#37-lingua-interfaccia)
- [3.8 Interessi (solo in modalità piattaforma)](#38-interessi-solo-in-modalità-piattaforma)
- [3.9 Link social](#39-link-social)
- [3.10 Indirizzo email](#310-indirizzo-email)
- [3.11 Verifica: sigillo e dominio personalizzato](#311-verifica-sigillo-e-dominio-personalizzato)
- [3.12 Riepilogo dei follower](#312-riepilogo-dei-follower)
- [3.13 Impostazioni di sicurezza e privacy](#313-impostazioni-di-sicurezza-e-privacy)
- [3.14 Il tuo profilo pubblico](#314-il-tuo-profilo-pubblico)
- [3.15 La directory degli utenti](#315-la-directory-degli-utenti)
- [3.16 Seguire persone](#316-seguire-persone)
- [3.17 Problemi con il profilo](#317-problemi-con-il-profilo)

## 3.1 Apri le impostazioni del profilo

1. Accedi.
2. Apri `/dashboard/profile`, oppure fai clic su **Profilo** nel menu della dashboard. I lettori vedono la
   voce **Il mio profilo**, che apre la stessa pagina.
3. La colonna a sinistra elenca le sezioni. Fai clic su un nome per andare alla sezione:

| Nome della sezione | Ancora | Contenuto |
| --- | --- | --- |
| **Identità** | `#identita` | Avatar, username, alias pubblico, nome, cognome, paese, bio, scelta della firma, interessi. |
| **Lingue** | `#lingue` | Lingua madre, lingue di fallback e lingua dell'interfaccia. |
| **Link social** | `#social` | Fino a 5 link ad altri profili o siti. |
| **Email** | `#email` | L'email attuale, il flusso di cambio email e la scheda SMTP personale per le newsletter. |
| **Verifica** | `#verifica` | Il sigillo di verifica e il dominio personalizzato. |
| **Sicurezza · MFA** | `#sicurezza` | Autenticazione a due fattori e cambio password. |
| **Privacy e dati** | `#privacy` | L'interruttore della directory, l'esportazione dei dati e l'eliminazione dell'account. |

Le sezioni **Identità** e **Lingue** condividono un solo pulsante **Salva**, in fondo alla sezione **Lingue**.
Un clic salva tutti i campi di entrambe le sezioni. Le altre sezioni si salvano con i propri pulsanti.

> **Nota:** La lingua dell'interfaccia è salvata appena la cambi. Non attende il pulsante **Salva**.

## 3.2 Username

Il tuo username è il tuo identificativo unico. I lettori e gli altri utenti lo scrivono come `@username` nelle
menzioni, e forma l'indirizzo del tuo profilo pubblico: `/u/<username>`.

### 3.2.1 Regole

- Da 3 a 32 caratteri.
- Lettere minuscole (da `a` a `z`) e cifre (da `0` a `9`). Il modulo converte in minuscolo le lettere maiuscole
  mentre scrivi.
- Un singolo `-` o `_` può separare due parti, per esempio `ada-lovelace` o `ada_2`. Due separatori di seguito,
  oppure un separatore all'inizio o alla fine, sono rifiutati.
- I nomi riservati sono rifiutati: `me`, `admin`, `api`, `www`, `root`, `system`, `notturni`, `support`,
  `help`, `moderator`, `moderatore`, `null`, `undefined`, `search` e `users`.
- L'username deve essere unico nell'istanza.

### 3.2.2 Regola di cambio

Puoi cambiare il tuo username al massimo **una volta ogni 5 giorni**. Durante l'attesa il campo **Username** è
disabilitato, e il testo di aiuto sotto il campo mostra la data del prossimo cambio consentito, per esempio
*Prossimo cambio possibile dal 12/12/2026.*

- Il primo cambio non è mai bloccato. L'attesa di 5 giorni inizia dopo ogni cambio.
- Se provi a salvare un cambio durante l'attesa, la piattaforma lo rifiuta con il messaggio *Puoi cambiare
  username al massimo una volta ogni 5 giorni. Prossimo cambio consentito dal ...*

Cosa cambia quando rinomini il tuo account:

- I tuoi post, i commenti, i follow e le appartenenze continuano a funzionare. La piattaforma identifica il tuo
  account con il suo identificativo interno, non con l'username.
- Il vecchio indirizzo del profilo `/u/<vecchio-username>` smette di funzionare.
- **Eccezione:** una menzione come `@vecchio-nome` che hai già scritto nel testo di un post o di una pagina
  resta come l'hai scritta. Punta al vecchio nome e non porta più a un profilo.

> **Suggerimento:** Scegli un username che puoi mantenere. È il nome con cui i lettori ti trovano.

## 3.3 Immagine del profilo (avatar)

1. Nella sezione **Identità**, fai clic su **Cambia** sotto l'immagine rotonda.
2. Scegli un file in formato PNG, JPEG o WebP. La dimensione massima è **2 MiB**.
3. Facoltativo: spunta **Mantieni metadati** prima di scegliere il file. Vedi la nota sotto.
4. L'immagine è caricata subito. Mentre si carica, il link mostra **Caricamento…**.

Per rimuovere l'immagine, fai clic su **Rimuovi**. Senza immagine, la piattaforma mostra la prima lettera del
tuo username su un cerchio colorato.

> **Nota:** L'opzione **Mantieni metadati** è disattiva per impostazione predefinita. Senza di essa, i metadati
> dell'immagine sono rimossi, compresa la posizione GPS. Attivala solo se ti servono i metadati originali.

Se il caricamento non riesce, il messaggio compare sotto l'immagine.

## 3.4 Campi identità

| Campo | Etichetta | Regola | Visibile ai lettori |
| --- | --- | --- | --- |
| Username | **Username** | Vedi [3.2](#32-username). | Sì, come `@username` e nell'indirizzo. |
| Alias pubblico | **Alias pubblico** | Fino a 255 caratteri. Il segnaposto è *Lascia vuoto per usare lo username*. | Solo quando **Firma i miei post come** è impostato su **Alias** (vedi [3.5](#35-firma-i-tuoi-post-come)). Altrimenti l'alias non è usato nell'intestazione. |
| Nome | **Nome** | Testo libero. Se è vuoto, il campo viene svuotato. | Solo quando **Firma i miei post come** è impostato su **Nome e cognome**, nell'intestazione del profilo. Altrimenti non è mostrato, anche nell'API pubblica (vedi [API.md](../../../API.md#user-profile-and-follow)). |
| Cognome | **Cognome** | Testo libero. Se è vuoto, il campo viene svuotato. | Solo quando **Firma i miei post come** è impostato su **Nome e cognome**, nell'intestazione del profilo. Altrimenti non è mostrato, anche nell'API pubblica (vedi [API.md](../../../API.md#user-profile-and-follow)). |
| Paese | **Paese** | Due lettere, ISO 3166-1 alpha-2, per esempio `IT`, `FR` o `DE`. Il campo converte le lettere in maiuscolo. Se è vuoto, il campo viene svuotato. | Sì, come nome del paese nel tuo profilo pubblico. |
| Bio | **Bio** | Testo libero. Il segnaposto è *Racconta qualcosa di te…*. Se è vuota, il campo viene svuotato. | Sì, nel tuo profilo pubblico. |

> **Nota:** Nome, cognome e paese sono dati personali. Inserisci solo i dati che vuoi conservare. Vedi il
> [capitolo 11](11-privacy-and-data.md).

Il testo di aiuto sotto **Username** e la nota sulle menzioni mostrano come i lettori scriveranno il tuo nome:
*Citabile come @username nei post; cambiarlo si riflette subito su tutta la piattaforma (le @menzioni già scritte
nel testo restano invariate).*

## 3.5 Firma i tuoi post come

Sotto i campi, la sezione **Firma i miei post come** ti permette di scegliere il nome che compare sui post che
scrivi. Le quattro scelte sono mostrate con un'anteprima.

| Scelta | Nome mostrato |
| --- | --- |
| **Username** | Il tuo username. |
| **Nome e cognome** | Il tuo nome e il tuo cognome. |
| **Alias** (`display_name`) | Il tuo alias pubblico. |
| **Nome utente verificato** (`verified_domain`) | Il tuo dominio verificato. Disponibile solo quando un dominio personalizzato è verificato. Altrimenti l'opzione è disabilitata e il suggerimento dice *Disponibile solo con un nome utente verificato tramite dominio attivo.* |

Il nome nell'intestazione del tuo profilo pubblico segue questa scelta. Il tuo `@username` è sempre mostrato
sotto l'intestazione.

La nota sotto le scelte dice: *Un alias impostato da un blog (o dal tuo ruolo su quel blog) prevale sempre su
questa scelta.* Uno spazio può impostare un nome predefinito per i suoi autori, e un collaboratore può impostare
un alias su quello spazio. In entrambi i casi si usa l'impostazione dello spazio. Vedi il
[capitolo 4](04-blogs.md#45-nome-predefinito-dellautore-e-tuo-alias-nello-spazio).

## 3.6 Lingue

La sezione **Lingue** ha tre impostazioni. Il pulsante **Salva** in fondo alla sezione salva insieme le
impostazioni delle lingue e i campi identità.

| Impostazione | Controllo | Regola |
| --- | --- | --- |
| **Lingua madre** | Menu a tendina, con la prima opzione **Non impostata** | La lingua in cui scrivi. È salvata come codice di due lettere. Usata dal filtro della directory e mostrata sul tuo profilo come *scrive in ...*. |
| **Lingue di fallback** | Chip con un controllo di aggiunta | Fino a **5** lingue. I duplicati sono rimossi. Sono anche le lingue in cui puoi tradurre i tuoi contenuti. |
| **Lingua dell'interfaccia** | Menu a tendina | **Italiano** o **English**. Cambia solo etichette e menu. Vedi [3.7](#37-lingua-interfaccia). |

Per rimuovere una lingua di fallback, fai clic sul suo chip. Per aggiungerne una, scegli la lingua nell'elenco.
Quando sono impostate cinque lingue, il controllo di aggiunta è disabilitato.

Le lingue che elenchi compaiono anche nel tuo profilo pubblico, nella riga *scrive in ...*, dopo la tua lingua madre.

> **Nota:** La lingua madre e le lingue di fallback non cambiano la lingua dell'interfaccia. Descrivono i tuoi
> contenuti.

## 3.7 Lingua interfaccia

Il controllo **Lingua dell'interfaccia** cambia la lingua di etichette, menu e messaggi dell'interfaccia. Non
cambia mai il testo dei tuoi post.

- La scelta è salvata subito. Non attende il pulsante **Salva**.
- Quando hai effettuato l'accesso, la scelta è salvata anche sul tuo account, quindi vale sugli altri dispositivi
  su cui accedi.
- Il campo mostra la nota *Solo etichette e menu, non i tuoi post. Salvata sul tuo account: vale su tutti i dispositivi.*

## 3.8 Interessi (solo in modalità piattaforma)

> **Solo in modalità piattaforma.** In modalità solo il selettore degli interessi non è mostrato.

Gli interessi sono tag di un elenco fisso scelto dalla piattaforma. Aiutano i lettori a trovare, nella directory,
persone con gli stessi interessi. Non puoi scrivere un nuovo interesse.

- La sezione mostra il contatore **N interessi su 5**.
- Fai clic su un interesse per selezionarlo. Fai di nuovo clic per rimuoverlo.
- Puoi selezionare al massimo **5** interessi. Quando ne raggiungi cinque, le altre opzioni sono disabilitate.
- Le etichette sono mostrate nella lingua dell'interfaccia.

L'elenco degli interessi è impostato dall'amministratore. Se l'elenco è vuoto, non vedi alcuna opzione.

## 3.9 Link social

La sezione **Link social** elenca i link che compaiono sul tuo profilo pubblico.

- Puoi aggiungere al massimo **5** link.
- **Piattaforma** è un menu a tendina con questi valori: **Mastodon**, **Bluesky**, **X (Twitter)**, **GitHub**,
  **LinkedIn**, **Instagram**, **YouTube**, **Sito web**, **Email**, **RSS**.
- **URL** deve iniziare con `http://` o `https://`, non può contenere spazi e non può essere vuoto dopo lo schema.
  Gli altri link sono rifiutati con il messaggio *Il link deve essere un URL http:// o https:// valido.*
- Per aggiungere un link, scegli la **Piattaforma**, digita l'**URL** e fai clic su **Aggiungi**.
- Per rimuovere un link, fai clic su **Rimuovi** nella sua riga. La riga scompare subito.
- Senza link, la sezione mostra **Nessun link aggiunto.**

I link sul profilo pubblico sono marcati con `rel="nofollow ugc noopener noreferrer"`.

## 3.10 Indirizzo email

La sezione **Email** mostra **Indirizzo attuale** e il pulsante **Cambia email**. Il cambio dell'indirizzo email è
un processo in due passaggi che verifica entrambe le caselle di posta.

1. Fai clic su **Cambia email**.
2. Inserisci il **Nuovo indirizzo email** e fai clic su **Invia codice**. Il nuovo indirizzo deve essere valido e
   diverso da quello attuale. Non deve appartenere a un altro account.
3. La pagina indica che un codice è stato inviato al tuo indirizzo **attuale** (*Codice inviato alla tua email
   attuale. Inseriscilo per continuare.*). Apri quell'email e inserisci il **Codice**. Fai clic su **Conferma**.
4. La pagina indica che un codice è stato inviato al **nuovo** indirizzo (*Codice inviato al nuovo indirizzo.
   Inseriscilo per confermare il cambio.*). Apri quell'email e inserisci il codice. Fai clic su **Conferma**.
5. La pagina mostra **Email aggiornata.** Il nuovo indirizzo è usato per l'accesso e per le email dell'account.

Per interrompere il processo, fai clic su **Annulla** in qualsiasi passaggio. I codici sono validi per **10 minuti**.

> **Nota:** Il cambio di indirizzo non cambia il tuo username e non chiude le tue sessioni.

La stessa sezione contiene la scheda **SMTP personale per le newsletter**. Usala solo se invii le newsletter tramite il
tuo fornitore di email. Vedi il [capitolo 9](09-newsletter.md). La scheda è disabilitata quando l'amministratore
disattiva l'SMTP personalizzato.

## 3.11 Verifica: sigillo e dominio personalizzato

La sezione **Verifica** mostra lo stato della tua verifica.

> **Modalità solo.** Su un'istanza solo la sezione **Verifica** e il suo link nel menu del profilo sono nascosti, e con loro i sigilli. L'API continua a funzionare.

### 3.11.1 Sigillo di verifica

Un sigillo è un distintivo accanto al tuo nome. Ha quattro livelli:

| Livello | Etichetta nell'interfaccia | Come viene assegnato |
| --- | --- | --- |
| **Bronzo** | *Verificato — dominio personalizzato* | Verifichi un dominio di tua proprietà (vedi [3.11.2](#3112-verifica-un-dominio-personalizzato)). |
| **Argento** | *Verificato — argento* | Assegnato dalla piattaforma, da un elenco di account o domini tenuto dall'amministratore. |
| **Oro** | *Verificato — oro* | Assegnato dalla piattaforma, da un elenco di account o domini tenuto dall'amministratore. |
| **Blu** | *Verificato — blu* | Assegnato quando il dominio della tua email è il dominio dell'istanza, o è nell'elenco dei domini blu. |

Quando non hai un sigillo, la sezione mostra *Nessun sigillo di verifica.* Quando ne hai uno, mostra *Il tuo profilo
è verificato.*

Il sigillo è nascosto in modalità solo.

### 3.11.2 Verifica un dominio personalizzato

> **Richiede il modulo `custom_domains`.** Il modulo è attivo per impostazione predefinita.

Verificare un dominio ti dà un sigillo di bronzo e ti permette di firmare i post con il dominio verificato.

1. Nella sezione **Verifica**, digita il dominio nel campo **Dominio**. Il segnaposto è `tuodominio.it`.
2. Fai clic su **Salva dominio**.
3. La pagina mostra lo stato **In attesa di verifica** e l'istruzione: *Aggiungi questo record TXT al DNS del tuo
   dominio, poi premi "Verifica":*. Sotto il testo sono mostrati il nome e il valore del record.
4. Nelle impostazioni DNS del dominio, aggiungi un record TXT con il nome e il valore mostrati. Il nome ha la forma
   `_notturni-challenge.<dominio>`.
5. Attendi che la modifica DNS si propaghi. Poi fai clic su **Verifica**.
6. Se il record è corretto, la pagina mostra **Dominio verificato.** e il tuo sigillo diventa di bronzo.

Se il controllo fallisce, lo stato cambia in **Verifica non riuscita — controlla il record DNS e riprova**. Correggi
il record e fai di nuovo clic su **Verifica**. Per rinunciare, fai clic su **Rimuovi dominio**.

Regole:

- Puoi collegare un dominio per account.
- L'username della piattaforma resta l'identificativo predefinito. Il dominio è un'aggiunta, non una sostituzione.
- Rimuovere il dominio cancella il sigillo che il dominio ti aveva dato e l'opzione **Nome utente verificato** nella
  scelta della firma.

### 3.11.3 Identificativi fediverse

La sezione **Identificativi per il fediverse** mostra due identificativi: **AT Protocol (DID)** e **ActivityPub**.
Sono calcolati a partire dall'indirizzo dell'istanza e dall'identificativo del tuo account. Non sono ancora usati:
con questi identificativi non avviene alcuna federazione. Una nota nella sezione dice *Riservati per un'eventuale
federazione futura*.

## 3.12 Riepilogo dei follower

Il blocco **Follower** compare nella pagina del profilo, sotto il modulo che contiene le sezioni **Identità** e
**Lingue**. È visibile solo a te.

- **Follower totali** conta ogni persona una sola volta. Somma i follower del tuo username e i follower dei tuoi spazi,
  e una persona che segue sia il tuo username sia uno spazio è contata una volta.
- L'elenco mostra il conteggio per il tuo username e il conteggio per ogni spazio, con l'alias dello spazio tra
  parentesi quando lo spazio ne ha uno.

Il testo sotto il blocco dice *Visibile solo a te*. I lettori vedono solo i conteggi di ogni spazio e del tuo
profilo, mostrati separatamente nelle pagine degli spazi e nel tuo profilo.

## 3.13 Impostazioni di sicurezza e privacy

La sezione **Sicurezza · MFA** contiene l'autenticazione a due fattori e il modulo della password. Le procedure sono
nel [capitolo 2](02-account.md#26-autenticazione-a-due-fattori) e in [2.5](02-account.md#25-cambia-la-password).

La sezione **Privacy e dati** contiene quattro voci.

| Voce | Etichetta | Cosa fa |
| --- | --- | --- |
| Directory | **Elencato nella directory utenti** | Interruttore. Quando è disattivo, il tuo profilo non è elencato in `/users` e non può essere trovato dalla ricerca nella directory. Il profilo resta raggiungibile con il suo indirizzo diretto. |
| Elenchi di follower | **Mantieni privati i miei elenchi di follower e seguiti** | Interruttore, disattivo per impostazione predefinita. Quando è attivo, gli altri non possono vedere chi ti segue né chi segui. Gli altri visitatori vedono *Questo utente mantiene privati questi elenchi.* sul tuo profilo. Il conteggio dei follower resta visibile. Sei nascosto anche dagli elenchi dei follower dei tuoi spazi. Tu vedi sempre gli elenchi completi. Vedi [3.16](#316-seguire-persone). |
| Esportazione | **Scarica i miei dati** (pulsante **Scarica**) | Avvia l'esportazione dei tuoi dati. Il pulsante mostra **Preparazione…** mentre l'esportazione è in corso. Vedi il [capitolo 11](11-privacy-and-data.md). |
| Eliminazione | **Elimina il mio account** (pulsante **Elimina**) | Apre una conferma. Digiti il tuo username per confermare e fai clic su **Conferma eliminazione**. L'account è anonimizzato. Vedi il [capitolo 11](11-privacy-and-data.md). |

> **Nota:** L'account Super Admin è sempre escluso dalla directory. L'interruttore è mostrato disabilitato per quell'account,
> con il testo *L'account Super Admin è sempre escluso dalla directory pubblica, per sicurezza — non è un'opzione modificabile.*

## 3.14 Il tuo profilo pubblico

L'indirizzo del tuo profilo pubblico è `/u/<username>`. La pagina è visibile a tutti, comprese le persone che non
hanno effettuato l'accesso. Anche un dominio verificato può aprire il profilo: l'indirizzo può essere il dominio al
posto dell'username.

La pagina mostra:

- Il tuo avatar.
- Il nome scelto in **Firma i miei post come** (vedi [3.5](#35-firma-i-tuoi-post-come)). È il tuo username quando la scelta
  non ha un valore da mostrare.
- Il tuo `@username` e il nome del tuo paese, se lo hai impostato.
- La tua bio.
- La riga *scrive in ...* con le tue lingue madre e di fallback.
- La data *su Notturni da ...*.
- Il numero di follower e il pulsante **Segui** o **Non seguire più** (vedi [3.16](#316-seguire-persone)).
- I tuoi link social, con il nome della piattaforma.
- Tre schede: **Post**, **Blog** e **Commenti**.

Le schede mostrano solo ciò che hai scelto di rendere pubblico:

- **Post** elenca i post pubblici che hai firmato con il tuo username, sugli spazi pubblici. Se non ce ne sono, la
  pagina dice *Nessun post pubblico*.
- **Blog** elenca i tuoi spazi pubblici che non usano un alias. Se non ce ne sono, la pagina dice *Nessun blog
  pubblico*.
- **Commenti** elenca i tuoi commenti approvati che hai firmato con il tuo username.

La nota in fondo alla pagina dice: *I conteggi mostrano solo ciò che l'autore ha scelto di rendere pubblico. I
follower anonimi non sono mai elencati.*

## 3.15 La directory degli utenti

La directory è su `/users`. Il link nell'intestazione è **Persone**.

- Elenca i profili pubblici degli account attivi, con l'interruttore della directory attivo e che non sono account
  lettore. L'account Super Admin non è mai elencato.
- Il titolo è **Persone su Notturni**. Il sottotitolo mostra il numero di profili.
- L'elenco mostra per primi i profili più recenti. Ogni scheda mostra l'avatar, l'alias, la bio e il numero di
  follower. Il link **Segui** su una scheda apre il profilo, dove puoi seguire la persona.
- **Cerca persone** cerca il testo nello username, nell'alias pubblico e nella bio. Non distingue maiuscole e minuscole.
- I chip delle lingue filtrano per lingua madre dell'account. **Tutte** rimuove il filtro.
- Nella modalità piattaforma, un chip di interesse filtra per un interesse. La pagina mostra **Rimuovi filtro** mentre un
  filtro è attivo.
- Una ricerca senza risultati mostra *Nessun utente trovato.*

La pagina carica subito i 100 profili più recenti che corrispondono. Non ha link di pagina, quindi una ricerca restringe
l'elenco quando i profili sono più numerosi.

## 3.16 Seguire persone

Puoi seguire una persona per vedere i suoi post nel tuo feed. Il feed è descritto nel [capitolo 10](10-reading-and-discovery.md).

1. Apri il profilo pubblico `/u/<username>`, oppure trova la persona in `/users`.
2. Fai clic su **Segui**. Il pulsante cambia in **Non seguire più**.
3. Fai clic su **Non seguire più** per smettere di seguire. Il conteggio si aggiorna.

Quando non hai effettuato l'accesso, il pulsante mostra **Segui** e apre la pagina di accesso (`/login`). Sul tuo
profilo non compare alcun pulsante di follow.

I follower non sono elencati nella pagina del profilo né nella directory. Il profilo mostra solo il numero di follower.

Gli elenchi pubblici di follower e di persone seguite (sul profilo, e l'elenco dei follower di uno spazio) mostrano
solo le persone che possono essere elencate. Sono esclusi gli account lettori, gli account fuori dalla directory e gli
account il cui titolare ha attivato **Mantieni privati i miei elenchi di follower e seguiti**. Il titolare di un profilo,
o di uno spazio, vede l'elenco completo.

Il pulsante **Segui** o **Non seguire più** mostra il tuo stato di follow, anche quando l'altra persona nasconde gli elenchi.

## 3.17 Problemi con il profilo

| Messaggio o sintomo | Causa e soluzione |
| --- | --- |
| *Puoi cambiare username al massimo una volta ogni 5 giorni.* | Hai cambiato lo username meno di 5 giorni fa. Attendi la data mostrata. |
| *Username già in uso.* | Un altro account ha quello username. Scegline un altro. |
| *Lo username può contenere solo ...* oppure *Questo username è riservato.* | Lo username non rispetta le regole di formato oppure è un nome riservato. Vedi [3.2](#32-username). |
| *Massimo 5 lingue di fallback.* | Hai scelto più di cinque lingue di fallback. Rimuovine una. |
| *Massimo 5 link social per profilo.* | Rimuovi un link prima di aggiungerne un altro. |
| *Il codice paese deve essere ISO 3166-1 di 2 lettere maiuscole.* | Il campo paese richiede due lettere, per esempio `IT`. |
| Il mio profilo non compare in `/users` | L'interruttore della directory è disattivo, oppure l'account è un account lettore. Attiva l'interruttore. |
| Una menzione in un vecchio post mostra ancora il vecchio nome | La menzione è testo. Non segue un cambio di nome. Modifica il post per aggiornarla. |
| Il sigillo non compare dopo la verifica | Controlla che lo stato mostri **Dominio verificato.** Se non lo mostra, controlla il record DNS e fai di nuovo clic su **Verifica**. |

---

[Precedente: 2. Account](02-account.md) · [Indice](../README.md) · [Successivo: 4. Blog](04-blogs.md)
