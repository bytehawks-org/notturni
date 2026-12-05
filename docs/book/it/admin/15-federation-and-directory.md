# 15. Federazione e directory

Questo capitolo spiega come gestire la federazione tra istanze Notturni e la directory delle piattaforme. Tratta i requisiti,
la procedura di attivazione e disattivazione, la configurazione DNS, le chiavi dell'istanza e la loro rotazione, i tipi e gli
stati dei collegamenti, i limiti, i blocchi, la condivisione degli spazi, il modulo directory e il subentro nell'autorità
della directory.

La federazione nella versione 1 è **solo ricerca**. Un'istanza chiede ai peer collegati i post pubblici che corrispondono a
una query, e mostra i link alle pagine originali sul peer. Nessun contenuto remoto viene copiato nel database, e nessun
contenuto remoto passa attraverso la tua istanza come proxy. I risultati remoti restano solo in una cache di breve durata.

Il protocollo e gli endpoint sono in [docs/API.md](../../../API.md#federation-between-instances-federation-module). Le variabili
di configurazione sono in [docs/CONFIGURATION.md](../../../CONFIGURATION.md#federation). Questo capitolo descrive i compiti
dell'operatore.

## Indice

- [15.1 Concetti](#151-concetti)
- [15.2 Requisiti](#152-requisiti)
- [15.3 Attivare e disattivare il modulo federation](#153-attivare-e-disattivare-il-modulo-federation)
- [15.4 Configurazione DNS della chiave dell'istanza](#154-configurazione-dns-della-chiave-dellistanza)
- [15.5 Chiavi dell'istanza: stati e rotazione](#155-chiavi-dellistanza-stati-e-rotazione)
- [15.6 Chiave compromessa: procedura di risposta](#156-chiave-compromessa-procedura-di-risposta)
- [15.7 Tipi di collegamento e modalità](#157-tipi-di-collegamento-e-modalità)
- [15.8 Creare, accettare e rimuovere i collegamenti](#158-creare-accettare-e-rimuovere-i-collegamenti)
- [15.9 Stati dei collegamenti](#159-stati-dei-collegamenti)
- [15.10 Limiti](#1510-limiti)
- [15.11 Blocchi](#1511-blocchi)
- [15.12 Condividere uno spazio](#1512-condividere-uno-spazio)
- [15.13 Ricerca: origine, hub e cache](#1513-ricerca-origine-hub-e-cache)
- [15.14 Directory delle istanze](#1514-directory-delle-istanze)
- [15.15 Autorità della directory e subentro](#1515-autorità-della-directory-e-subentro)
- [15.16 Eventi di audit](#1516-eventi-di-audit)
- [15.17 Checklist della federazione](#1517-checklist-della-federazione)

## 15.1 Concetti

- **Istanza**: un'installazione di Notturni, identificata dal suo nome host pubblico (`NOCT_INSTANCE_FQDN`). Ogni identificativo
  federato inizia con questo nome.
- **Tipo**: `platform` (il prodotto completo, con molti spazi e utenti) oppure `solo` (un'installazione personale). Il tipo deriva
  dalla modalità di deployment (vedi [2. Modalità di deployment](02-deployment-modes.md)).
- **Collegamento**: una relazione tra due istanze. Chi richiede condivide con chi riceve. Un collegamento è a senso unico o
  bidirezionale.
- **Chiave dell'istanza**: una coppia di chiavi Ed25519. La parte pubblica è pubblicata nel DNS. La parte privata è salvata
  cifrata con `NOCT_SECRETS_KEY`.
- **Directory**: un elenco di piattaforme, pubblicato da una piattaforma che esegue il modulo `directory` (l'**autorità**). Le
  altre piattaforme conservano una copia verificata di questo elenco.

## 15.2 Requisiti

Verifica questi punti prima di attivare il modulo.

| Requisito | Perché | Cosa succede se manca |
| --- | --- | --- |
| `NOCT_SECRETS_KEY` impostata | La chiave privata dell'istanza è cifrata con essa | Il documento dell'istanza e le rotte delle chiavi di amministrazione rispondono `409` |
| `NOCT_INSTANCE_FQDN` impostata con un nome host reale | Identità e `keyid` della firma | Il modulo non funziona come peer federato |
| Nome DNS pubblico, `https` sulla porta 443 | I peer ti raggiungono solo in `https` sulla porta 443, a indirizzi pubblici, senza redirect e senza proxy di sistema | I peer non possono verificare le tue chiavi né inviare richieste |
| Reverse proxy che inoltra `Host` senza modifiche | La firma della richiesta copre `@authority` | Le richieste firmate dai peer falliscono |
| Record TXT `_notturni-federation.<host>` | I peer leggono da qui la tua chiave pubblica | I peer non possono verificare le tue firme |

In produzione usa un nome host senza porta. Cambiare `NOCT_INSTANCE_FQDN` cambia tutti gli identificativi federati. Il
progetto accetta questa rottura, quindi tratta il nome come permanente.

> **Attenzione:** `NOCT_INSTANCE_FQDN` è l'identità dell'istanza. Scegliila una sola volta. Una modifica fa puntare i collegamenti
> e i peer esistenti a un'istanza che non esiste più con quel nome.

I log di accesso di un reverse proxy possono registrare il testo di ricerca. Il testo si trova nella query string di
`GET /api/v1/federation/search` e delle rotte di ricerca dell'origine. L'applicazione non lo scrive nei log. Se il proxy conserva
i log di accesso, disattiva la registrazione delle query per questi percorsi oppure riduci la conservazione. Per la gestione dei
log, vedi [12. Monitoraggio](12-monitoring.md).

### 15.2.1 Test locale con due stack

Per provare due stack sulla stessa macchina, la configurazione richiede `NOCT_FEDERATION_ALLOW_PRIVATE=true`. Questa variabile
consente indirizzi privati, `http` semplice e nomi nella forma `host:port`. È solo per lo sviluppo. Ogni stack ha bisogno del
proprio `NOCT_INSTANCE_FQDN` e delle proprie variabili di origine. La procedura completa è in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md#federation).

> **Attenzione:** Non impostare `NOCT_FEDERATION_ALLOW_PRIVATE=true` su un'istanza di produzione. Permette ai peer di
> raggiungere indirizzi privati e rimuove il requisito HTTPS.

## 15.3 Attivare e disattivare il modulo federation

Il modulo `federation` è disattivato per default. Lo attivi con l'API. La dashboard di amministrazione non ha un interruttore per i
moduli.

```text
POST /api/v1/admin/modules/federation/enable
POST /api/v1/admin/modules/federation/disable
```

Solo un Super Admin può chiamare queste rotte. Vedi [8. Moduli](08-modules.md) per il modello dei moduli e le regole delle dipendenze.

- **Attivazione**: il modulo crea la prima chiave dell'istanza all'avvio e all'attivazione. La vista di amministrazione mostra poi
  il record TXT da pubblicare. Pubblicalo prima di collegarti a un peer.
- **Disattivazione**: i job della federazione si fermano. Le chiavi e i collegamenti salvati restano nel database. Il codice non
  documenta come i peer vedono un'istanza disattivata, quindi pianifica la disattivazione insieme ai peer collegati.
- `NOCT_MODULES` si applica solo alla prima installazione. Dopo, decide la tabella dei moduli nel database. Vedi
  [4. Configurazione](04-configuration.md).

> **Nota:** Se vuoi che i peer sappiano della rimozione, elimina i collegamenti prima di disattivare il modulo. Una rimozione
> invia un tentativo di revoca (vedi [15.8](#158-creare-accettare-e-rimuovere-i-collegamenti)).

## 15.4 Configurazione DNS della chiave dell'istanza

Pubblica un record `TXT` per `_notturni-federation.<host>`, dove `<host>` è `NOCT_INSTANCE_FQDN` senza porta. Il valore ha questa forma:

```text
v=nf1; k=ed25519; kid=<kid>; p=<public key>
```

- La vista di amministrazione mostra il valore esatto nella scheda **Chiavi dell'istanza** (`/admin/federazione`). Gli stessi dati
  sono in `GET /api/v1/admin/federation/keys`. Copia il valore da lì. Non scriverlo a mano.
- Il `kid` deve corrispondere al `kid` del documento dell'istanza (`GET /api/v1/federation/instance`).
- I tag sconosciuti vengono ignorati. Un tag che compare due volte rende il record non valido.
- Usa un TTL basso (per esempio 300 secondi) prima di una rotazione pianificata. I peer vedono così la nuova chiave in fretta.
- `NOCT_DNS_SERVER` imposta il resolver che l'istanza usa per leggere i record dei peer. Se è vuota, si usa il primo resolver di sistema.

La vista di amministrazione e il campo **dnssec** di un collegamento mostrano se il resolver ha impostato il flag AD sulla
risposta. Notturni non valida DNSSEC. Il segnale ha significato solo con un resolver che valida, su un percorso fidato. Non
cambia mai il livello di fiducia.

## 15.5 Chiavi dell'istanza: stati e rotazione

Ogni chiave ha uno di quattro stati:

| Stato | Pubblicata nel DNS | Firma le richieste | Chiave privata | Significato |
| --- | --- | --- | --- | --- |
| `pending` | No | No | Salvata | Nuova chiave, in attesa del suo record TXT |
| `active` | Sì | Sì | Salvata | Chiave corrente |
| `retiring` | Sì, fino a `not_after` (7 giorni) | No | Cancellata alla scadenza dal job `keys_maintenance` (giornaliero) | Chiave vecchia, ancora considerata valida per 7 giorni |
| `compromised` | No | No | Cancellata subito | Chiave che non deve essere considerata valida |

- Esistono al massimo 8 chiavi attive in un dato momento. Le chiavi attive sono quelle in stato `active`, `pending` e `retiring`
  non ancora scadute.
- `usable` in `GET /api/v1/admin/federation/keys` è `false` quando la chiave privata salvata non si apre con la
  `NOCT_SECRETS_KEY` attuale. Una chiave non utilizzabile non può firmare. Cambiare `NOCT_SECRETS_KEY` senza migrare i dati cifrati
  rende inutilizzabile la chiave attiva. Il codice non documenta un ripristino per questo caso. Riporta la variabile al valore
  precedente prima di fare qualsiasi altra modifica.

### 15.5.1 Rotazione pianificata

1. Abbassa il TTL del record TXT attuale. Attendi che scada il TTL vecchio.
2. Chiama `POST /api/v1/admin/federation/keys/rotate` con un token di step-up. La chiamata restituisce `201` e crea una chiave
   `pending`.
3. Pubblica il record TXT della nuova chiave accanto a quello vecchio. Il record vecchio resta al suo posto.
4. Attendi il job `reconcile` (ogni 5 minuti). Attiva la nuova chiave quando il suo record TXT è visibile. Puoi anche chiamare
   `POST /api/v1/admin/federation/keys/activate` (step-up, 10 chiamate al minuto).
5. Rimuovi il record TXT della chiave vecchia dopo il suo `not_after`.

I peer accettano la chiave vecchia per 7 giorni dopo la rotazione. Dopo, accettano solo la nuova.

Una rotazione `pending` non ha un passaggio per annullarla direttamente. Per scartare una chiave pending, segna il suo `kid` come
compromesso (vedi [15.6](#156-chiave-compromessa-procedura-di-risposta)). Scarta una chiave pending solo quando è stata creata per
errore.

## 15.6 Chiave compromessa: procedura di risposta

Usa questa procedura quando una chiave privata o la chiave di cifratura è esposta, o quando sospetti che lo sia. Fa parte della
risposta agli incidenti descritta in [14.13](14-gdpr-and-compliance.md#1413-note-nis2). L'operazione è irreversibile.

1. Chiama `POST /api/v1/admin/federation/keys/compromise` con il corpo `{"kid": "<kid>"}` e un token di step-up. La chiave viene
   cancellata subito.
2. Se la chiave compromessa era la chiave attiva, il codice scarta ogni chiave pending e crea una chiave sostitutiva. Leggi il
   `kid` sostitutivo da `GET /api/v1/admin/federation/keys`.
3. Rimuovi il record TXT della chiave compromessa.
4. Pubblica subito il record TXT della chiave sostitutiva.
5. Informa le istanze che hanno collegamenti con la tua.

Effetti sui peer:

- I peer accettano la chiave vecchia fino alla loro verifica successiva, che può richiedere fino a 1 ora.
- I peer non possono verificare la nuova chiave finché il suo record TXT non è visibile per loro. Un peer che ha aggiornato la
  chiave meno di 5 minuti fa attende il successivo aggiornamento consentito.
- Aspettati fino a circa 5 minuti senza ricerca sui peer che avevano verificato la chiave compromessa.

## 15.7 Tipi di collegamento e modalità

Entrambe le istanze devono consentire la coppia di tipi. Chi richiede è l'istanza che invia la richiesta di collegamento.

| Chi richiede | Chi riceve | Modalità consentite | Condizione |
| --- | --- | --- | --- |
| platform | platform | senso unico o bidirezionale | Nessuna |
| solo | platform | solo senso unico (l'istanza solo cerca nella piattaforma) | La piattaforma ha `accept_solo_joins` attivo |
| solo | solo | solo bidirezionale | L'istanza solo che riceve ha `accept_solo_joins` attivo |
| platform | solo | rifiutato (`kind_not_allowed`) | Non consentito |

- **Senso unico**: chi richiede cerca in chi riceve. Chi riceve non cerca in chi richiede.
- **Bidirezionale**: ciascun lato cerca nell'altro.
- Un ricevente che accetta una richiesta bidirezionale come senso unico vede `downgraded: true`. Chi ha richiesto viene avvisato e può revocare.

`accept_solo_joins` è un'impostazione della piattaforma o dell'istanza solo. È disattivata per default. La leggi e la modifichi con
`GET|PATCH /api/v1/admin/federation/settings`. Una modifica richiede un token di step-up. Il documento dell'istanza la riporta in
`accepts.solo_joins`. Un'istanza solo riporta `platform_links` come `false`.

Un'istanza solo si unisce al massimo a `NOCT_FEDERATION_MAX_JOINS` piattaforme (default 5).

L'adesione non condivide nulla. Il proprietario di ogni spazio decide se condividerlo (vedi [15.12](#1512-condividere-uno-spazio)).

## 15.8 Creare, accettare e rimuovere i collegamenti

<!-- SCREENSHOT: Pagina della federazione `/admin/federazione` con la scheda Chiavi dell'istanza e la sezione dei collegamenti -->
<!-- ![Pagina della federazione `/admin/federazione` con la scheda Chiavi dell'istanza e la sezione dei collegamenti](../../images/it/15-federation-and-directory-1.png) -->

Le richieste di collegamento si inviano e si rispondono dalla sezione dei collegamenti di `/admin/federazione`
(**Richieste ricevute** e **Richieste inviate**), oppure dalle rotte di amministrazione descritte in
[docs/API.md](../../../API.md#federation-between-instances-federation-module).

- **Richiesta**: chi richiede crea un collegamento `pending_out`. Chi riceve lo vede come `pending_in`.
- **Accettazione**: chi riceve accetta la richiesta. Il collegamento diventa `active`. Chi ha richiesto conosce la decisione alla
  sua successiva esecuzione di `reconcile`. Una richiesta accettata diventa cercabile alla prima ricerca di chi riceve.
- **Rifiuto**: chi riceve rifiuta la richiesta. Il collegamento diventa `rejected`.
- **Rimozione**: l'istanza che rimuove il collegamento invia al peer un tentativo di revoca. Il peer conosce la rimozione alla sua
  successiva esecuzione di `reconcile`. Gli avvisi di revoca si fermano dopo 5 tentativi falliti.

Note operative:

- Un collegamento nuovo può richiedere circa 5 minuti per diventare attivo e cercabile.
- Il job `reconcile` viene eseguito ogni 5 minuti. Recupera le decisioni dei peer, applica le revoche remote, fa scadere le richieste
  vecchie e ritenta gli avvisi di revoca. Gestisce fino a 20 secondi per ogni peer non raggiungibile.
- Le richieste in attesa scadono. Una richiesta scaduta ha lo stato `expired`.
- Eliminare un collegamento rimuove anche il suo periodo di attesa e il suo conteggio per il limite di 24 ore.
- Le righe dei collegamenti chiusi (`rejected`, `cancelled`, `expired`, `revoked`) non hanno un periodo di conservazione nel codice.

## 15.9 Stati dei collegamenti

| Stato | Significato |
| --- | --- |
| `pending_out` | Richiesto da questa istanza, in attesa del peer |
| `pending_in` | Ricevuto dal peer, in attesa della tua decisione |
| `active` | Entrambe le parti hanno accettato. Il collegamento è usato per la ricerca |
| `rejected` | Chi riceve ha rifiutato la richiesta |
| `cancelled` | Chi ha richiesto ha ritirato la richiesta |
| `expired` | Una richiesta in attesa non ha ricevuto risposta in tempo |
| `revoked` | Una delle parti ha rimosso il collegamento |

Solo i collegamenti `active` partecipano alla ricerca. L'errore `link_state` risponde quando un'azione non corrisponde allo stato attuale.

## 15.10 Limiti

I limiti proteggono l'istanza e i suoi peer. Le variabili sono in [docs/CONFIGURATION.md](../../../CONFIGURATION.md#federation).

| Variabile | Default | Effetto |
| --- | --- | --- |
| `NOCT_FEDERATION_MAX_LINKS` | `10` | Collegamenti aperti di una piattaforma, in qualsiasi direzione (collegamenti attivi e richieste proprie in attesa). `0` non ne consente nessuno. Un valore non valido interrompe l'avvio |
| `NOCT_FEDERATION_MAX_PLATFORM_LINKS` | `5` | Collegamenti aperti con altre piattaforme |
| `NOCT_FEDERATION_MAX_SOLO_LINKS` | `5` | Collegamenti aperti con installazioni solo |
| `NOCT_FEDERATION_MAX_JOINS` | `5` | Piattaforme a cui si unisce un'installazione solo |
| `NOCT_FEDERATION_MAX_FANOUT` | `25` | Peer interrogati da una singola ricerca federata. Il valore è limitato all'intervallo 0-25. `0` non invia alcuna ricerca |

Codici di errore per i limiti: `link_limit` (è stato raggiunto il limite), `link_exists` (esiste già un collegamento con lo stesso
peer), `link_cooldown` (una nuova richiesta allo stesso peer è bloccata per un periodo), `too_many_pending` (troppe richieste in
attesa).

## 15.11 Blocchi

Un blocco è locale all'istanza che lo crea.

- Bloccare un'istanza rimuove la sua voce dalla copia della directory. Se sei l'autorità della directory, il blocco rimuove la voce
  anche dall'elenco dell'autorità.
- I peer collegati all'istanza che blocca ricevono un **avviso di blocco**. L'avviso è salvato come `proposal`. Si applica solo dopo
  la conferma di un Super Admin (`POST .../notices/{id}/confirm`, step-up). Un avviso respinto non applica nulla.
- Le richieste da un nome bloccato vengono rifiutate con `403 federation_forbidden` prima del controllo della firma. Un chiamante che
  dichiara un nome bloccato può scoprire di essere bloccato.
- Un peer bloccato mantiene il suo collegamento `active` finché il collegamento non viene rimosso. Il tuo lato non usa il collegamento.
  Il tuo `403` non revoca il lato del peer. Solo la risposta `link_inactive` del peer cambia questo stato.
- Finché il collegamento esiste, una nuova adesione del peer bloccato riceve `link_exists`.

## 15.12 Condividere uno spazio

La condivisione è una scelta esplicita per ogni spazio, e la imposta il proprietario dello spazio.

- Endpoint: `GET /api/v1/blogs/{slug}/federation` e `PUT /api/v1/blogs/{slug}/federation` (alias `/spaces/{slug}/federation`).
  Corpo: `{"shared": true}` oppure `{"shared": false}`.
- Il default è disattivato su ogni istanza. Vale anche per lo spazio principale di un'istanza solo.
- Vengono condivisi solo i post **pubblici**. Un post con l'indicizzazione per la ricerca disattivata non viene mai condiviso. Ogni
  spazio di un portale con `noindex` non viene mai condiviso.
- La risposta contiene `effective` e `reason`. Motivi possibili: `deleted`, `suspended`, `paused`, `not_public`,
  `search_indexing_off`, `experimental_kind`, `owner_changed`, `not_enabled`.
- Attivare la condivisione per uno spazio che non può essere condiviso restituisce `409 space_not_shareable`.
- La scelta del proprietario salva l'ID utente del proprietario e l'ID dell'ultimo editor. Un passaggio di proprietà al proprietario
  registrato rende di nuovo valida la sua scelta precedente. Un account proprietario disattivato non blocca la condivisione.
- Disattivare la condivisione blocca subito i nuovi risultati. **Non** rimuove i risultati che l'hub ha già messo in cache. La cache
  scade entro al massimo 60 minuti (vedi [15.13](#1513-ricerca-origine-hub-e-cache)).

## 15.13 Ricerca: origine, hub e cache

La ricerca federata ha due lati.

**Origine** (l'istanza che contiene il contenuto). Risponde alle richieste firmate dei peer:

- `GET /api/v1/federation/search/posts?q&limit&offset`: `q` ha da 1 a 200 caratteri dopo la rimozione degli spazi. `limit` vale per
  default 20 ed è limitato a 20. `offset` è limitato a 1000. Un offset più grande restituisce una risposta vuota.
- `GET /api/v1/federation/spaces?limit&offset`: `limit` è limitato a 50, `offset` a 10000.
- Entrambe rispondono con array JSON. La query ha un limite di 1,5 secondi. Se richiede più tempo, la risposta è
  `503 federation_unavailable`.
- I campi condivisi sono: titolo, estratto in testo semplice (dai primi 20000 caratteri del post, al massimo 300 caratteri), nome
  pubblico dell'autore, lingua, data, un URL su `NOCT_INSTANCE_FQDN`, e l'ID, lo slug, il titolo e il tipo dello spazio.

**Hub** (l'istanza a cui si rivolge l'utente). Invia la query ai suoi peer attivi:

- `GET /api/v1/federation/search?q&cursor` (pubblico, su platform e solo). Restituisce `{items, next_cursor, partial}`.
- `partial` elenca le istanze che non hanno risposto o che sono state saltate. Un risultato può essere parziale senza alcun errore sul
  tuo lato.
- Ogni elemento mostra la sua istanza di origine. La risposta ha `Cache-Control: no-store`.
- L'hub consente 20 richieste al minuto per indirizzo IP.
- Su un'istanza solo il risultato è vuoto quando non esiste un collegamento attivo. Lo stato è `200`, non `404`.
- L'hub interroga al massimo `NOCT_FEDERATION_MAX_FANOUT` peer per ogni ricerca.

**Cache.** I risultati remoti sono conservati solo in memoria, per al massimo 15 minuti. Con Redis, sono conservati per al massimo 60
minuti. Un post modificato o cancellato può quindi restare nei risultati dell'hub fino alla scadenza della cache.

**Richieste firmate tra istanze.** I peer si chiamano con HTTP Message Signatures (RFC 9421) e `Content-Digest` (RFC 9530). Le regole
principali sono:

- `created` deve trovarsi entro 300 secondi dall'orologio del ricevente. `expires` deve essere al massimo 300 secondi dopo `created`.
- Il ricevente conserva ogni nonce per 602 secondi. Una richiesta riprodotta fallisce.
- Il limite del corpo è 16 KiB. Il limite della risposta è 128 KiB. Sono accettati solo i percorsi sotto `/api/v1/federation/`.
- Le chiavi dei peer sono in cache per 1 ora. Una ricerca fallita è in cache per 60 secondi.
- Per peer: 5 recuperi di chiavi al minuto. Globalmente: 60 al minuto.

Codici di errore nelle chiamate verso i peer:

| Codice | HTTP | Significato |
| --- | --- | --- |
| `federation_version` | 400 | Header `notturni-federation-version` mancante o non supportato |
| `federation_invalid` | 400 | Corpo o parametri non validi |
| `federation_unauthorized` | 401 | Firma non accettata (firma, digest, nonce o finestra temporale errati) |
| `federation_forbidden` | 403 | Rifiutata, per esempio per un peer bloccato |
| `federation_body_too_large` | 413 | Corpo oltre 16 KiB |
| `federation_rate_limited` | 429 | Limite per peer o per IP raggiunto |
| `federation_unavailable` | 503 | Temporaneamente non disponibile, per esempio Redis non raggiungibile con un peer non verificato |

> **Nota:** Con Redis non disponibile, un peer la cui chiave non è verificata, oppure la cui cache è scaduta, non può essere verificato.
> La richiesta fallisce in modo chiuso. Una GET in cache viene accettata senza controlli su nonce e limiti di frequenza. Con la cache in
> memoria, i nonce si perdono al riavvio. Una richiesta riprodotta è quindi possibile per fino a 600 secondi dopo il riavvio.

## 15.14 Directory delle istanze

La directory ha due ruoli. Entrambi funzionano solo sulle piattaforme. Su un'istanza solo sono inattivi: le rotte rispondono
`404 directory_inactive` e nessun job viene eseguito.

- **Copia e registrazione** (qualsiasi piattaforma con `federation`). La piattaforma conserva una copia verificata dello snapshot firmato
  dell'autorità della directory. Con l'adesione facoltativa, si registra anche presso quell'autorità.
- **Autorità** (modulo `directory`, disattivato per default, richiede `federation`). La piattaforma accetta le registrazioni di altre
  piattaforme e pubblica uno snapshot firmato.

### 15.14.1 Impostazioni di copia e registrazione

- `NOCT_DIRECTORY_URL` imposta l'autorità. Usa `https://host` (è accettata una `/` finale). Il default è `https://directory.notturni.eu`.
  `http` e `host:port` richiedono `NOCT_FEDERATION_ALLOW_PRIVATE`.
- Un valore non valido compare come `url_invalid` nella vista di amministrazione. Il valore salvato non cambia.
- Se l'URL indica la tua istanza, il codice segnala `url_is_local` e considera l'istanza senza autorità.
- `NOCT_DIRECTORY_REGISTER=true` è l'adesione alla registrazione. Una descrizione non valida o lingue non valide danno `config_invalid`, e
  non viene inviato nulla.
- La registrazione si rinnova ogni 24 ore. Dopo un errore, riprova dopo 1 ora.
- Disattivare l'adesione, oppure cambiare l'URL, invia una rimozione alla vecchia autorità a ogni esecuzione, finché l'autorità non
  l'accetta. Le rimozioni che la vecchia autorità non accetta mai vengono ritentate ogni 15 minuti. Restano elencate in
  `pending_removals`.
- `NOCT_DIRECTORY_AUTHORITY_KEY` fissa la chiave dell'autorità. Una copia firmata con qualsiasi altra chiave viene rifiutata
  (`key_pin_mismatch`), e la copia salvata viene mantenuta. Il pin non influisce sulla registrazione.
- La copia viene aggiornata ogni 6 ore, oppure 1 ora dopo un errore, più un jitter da 0 a 30 minuti. Un aggiornamento rifiutato mantiene
  la copia salvata. La pagina di amministrazione mostra la sua età e avvisa quando è obsoleta.

### 15.14.2 Impostazioni dell'autorità e manutenzione

- `NOCT_DIRECTORY_MAX_PER_DOMAIN` (solo autorità) limita le voci per dominio registrabile. Il conteggio usa la Public Suffix List
  compilata nel binario. L'elenco cambia solo con un aggiornamento di dipendenza.
- Con `NOCT_FEDERATION_ALLOW_PRIVATE`, gli indirizzi IP e i nomi a etichetta singola contano come domini propri.
- L'aggiornamento di una voce esistente non viene mai rifiutato dal limite.
- La manutenzione gira ogni 5 minuti sull'autorità. Controlla 20 voci che non sono state controllate da 24 ore. Una voce che fallisce per
  7 giorni viene elencata come `unreachable`. Dopo 30 giorni viene rimossa.
- Un'istanza solo, un'istanza bloccata, oppure un nome visualizzato di oltre 120 caratteri viene rimosso subito.
- Il blocco di un'istanza sull'autorità marca la sua voce tramite un trigger del database. Lo sblocco non ripristina la voce. Serve una
  nuova registrazione.

### 15.14.3 Azioni del titolare per `directory.notturni.eu`

Il codice non esegue questi passaggi. Li deve eseguire l'operatore della directory pubblica.

1. Pubblica il record TXT `_notturni-federation.directory.notturni.eu` con il valore `p=` della chiave attiva dell'autorità.
   Le piattaforme verificano l'autorità tramite questo record e il documento dell'istanza. Senza di esso, la copia viene rifiutata
   come `authority_unverified`.
2. Attiva DNSSEC sulla zona DNS che contiene `directory.notturni.eu`. Notturni legge il flag AD del resolver solo come segnale. Non
   valida DNSSEC.

## 15.15 Autorità della directory e subentro

Il ruolo di autorità della directory può passare da una piattaforma a un'altra. Usa questa procedura. Non cambiare prima
`NOCT_DIRECTORY_URL` sulle altre piattaforme.

1. Sulla nuova piattaforma, conserva una copia della directory. Attiva solo `federation`.
2. Sulla nuova piattaforma, attiva il modulo `directory`.
3. Sulla nuova piattaforma, subentra come autorità. Usa l'azione **Subentra come autorità** in `/admin/federazione`, oppure
   `POST /api/v1/admin/federation/directory/takeover`. La chiamata richiede un Super Admin e un token di step-up. Il limite di frequenza
   è di 5 chiamate al minuto per utente.
4. Su ogni altra piattaforma, imposta `NOCT_DIRECTORY_URL` sulla nuova autorità e riavvia l'istanza.

Dettagli del subentro:

- Una piattaforma avviata con `directory` attivo non ha una copia. Deve eseguire una volta con il modulo disattivato prima di poter
  subentrare.
- Il subentro importa le voci della copia nell'ordine dello snapshot. Le istanze bloccate, quelle locali e quelle già elencate vengono
  saltate.
- Quando si raggiunge il limite per dominio, il subentro mantiene le prime voci della copia. Sono le registrazioni più vecchie.
- La risposta mostra il nuovo numero di sequenza, l'autorità precedente, i conteggi di importate e saltate, e l'età della replica. Le
  risposte `409` indicano che non esiste una replica (`directory_no_replica`), che la replica non è valida
  (`directory_replica_invalid`), oppure che la directory è già stata rilevata (`already_taken_over`).

> **Attenzione:** Il subentro cambia l'autorità in cui le piattaforme si fidano. Pianifica la modifica di `NOCT_DIRECTORY_URL` su tutte
> le piattaforme nella stessa finestra di manutenzione. Una piattaforma che punta ancora alla vecchia autorità non riceve il nuovo
> snapshot.

## 15.16 Eventi di audit

Le azioni di federazione e directory scrivono record di audit. Leggili nel registro di audit (`/admin/registro`) (vedi
[6.9](06-admin-dashboard.md#69-registro-di-audit-adminregistro)). Le regole di conservazione sono in
[13.9](13-maintenance-and-upgrades.md#139-manutenzione-del-registro-di-audit).

| Ruolo dell'istanza | Eventi |
| --- | --- |
| Autorità | `directory.registered`, `directory.delisted`, `directory.removed`, `directory.takeover` |
| Piattaforma che si registra | `federation.directory_registered` (prima registrazione accettata per ogni autorità), `federation.directory_unregistered` |

Vengono registrati anche la rotazione e la compromissione delle chiavi, le richieste e le modifiche dei collegamenti, e gli avvisi di
blocco. Controlla il registro di audit dopo ogni procedura di questo capitolo.

## 15.17 Checklist della federazione

- [ ] `NOCT_SECRETS_KEY` è impostata e conservata nel tuo secret store (vedi [10.11](10-security.md#1011-segreti-cosa-sono-e-come-proteggerli)).
- [ ] `NOCT_INSTANCE_FQDN` è il nome host pubblico definitivo, senza porta.
- [ ] Il record TXT `_notturni-federation.<host>` ha il valore della vista delle chiavi di amministrazione.
- [ ] Il reverse proxy inoltra l'header `Host` e non applica redirect alle rotte della federazione.
- [ ] La registrazione delle query è disattivata, oppure breve, per `/api/v1/federation/search`.
- [ ] `NOCT_FEDERATION_ALLOW_PRIVATE` non è impostata in produzione.
- [ ] Ogni spazio è condiviso solo quando il suo proprietario l'ha scelto.
- [ ] Conosci la procedura di [15.6](#156-chiave-compromessa-procedura-di-risposta) e chi la esegue.
- [ ] Per l'autorità della directory: il record TXT e DNSSEC per l'host dell'autorità sono attivi.

Per i problemi con collegamenti, chiavi o directory, vedi [16. Risoluzione dei problemi](16-troubleshooting.md).

---

**Precedente:** [14. GDPR e conformità](14-gdpr-and-compliance.md) · **Indice:** [Manuale amministratore](../README.md#manuale-amministratore) · **Successivo:** [16. Risoluzione dei problemi](16-troubleshooting.md)
