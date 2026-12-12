# 10. Lettura e scoperta

Questo capitolo spiega come i lettori trovano i contenuti su Notturni e come conservano ciò che leggono. Tratta il feed della home
e i suoi filtri, la lista **Di tendenza questa settimana**, le pagine dei tag, la ricerca (la casella di ricerca, la pagina dei
risultati, la ricerca dentro uno spazio e i risultati di altre istanze), le directory di spazi e utenti, gli interessi che gli
utenti scelgono, il seguire spazi e utenti, i frammenti personali (testo che un lettore salva da un post) e la mappa delle connessioni.

Il capitolo descrive ciò che vede un lettore. La scrittura dei post è nel [capitolo 5](05-writing-posts.md).
Gli spazi e la loro visibilità sono nel [capitolo 4](04-blogs.md). Il tuo profilo e gli interessi che scegli sono nel
[capitolo 3](03-profile.md). I commenti sono nel [capitolo 8](08-comments-and-moderation.md). La modalità solo, in cui
l'URL radice mostra lo spazio del proprietario invece della home della piattaforma, è nel [capitolo 12](12-solo-personal-site.md).

> **Nota:** Alcune funzioni di questo capitolo appartengono a moduli facoltativi: `discovery`, `interests`, `fragments`, `graph`,
> `taxonomy` e `federation`. Ogni sezione indica quale modulo è richiesto. Un amministratore può disattivare un modulo.
> Una funzione che dipende da un modulo disattivato non viene mostrata.

## Indice

- [10.1 La home](#101-la-home)
- [10.2 Filtra il feed](#102-filtra-il-feed)
- [10.3 Di tendenza questa settimana](#103-di-tendenza-questa-settimana)
- [10.4 Pagine dei tag](#104-pagine-dei-tag)
- [10.5 Cerca con la casella di ricerca](#105-cerca-con-la-casella-di-ricerca)
- [10.6 La pagina dei risultati](#106-la-pagina-dei-risultati)
- [10.7 Cerca in uno spazio](#107-cerca-in-uno-spazio)
- [10.8 Risultati da altre istanze](#108-risultati-da-altre-istanze)
- [10.9 Sfoglia la directory degli spazi](#109-sfoglia-la-directory-degli-spazi)
- [10.10 Sfoglia la directory degli utenti](#1010-sfoglia-la-directory-degli-utenti)
- [10.11 Interessi](#1011-interessi)
- [10.12 Segui spazi e utenti](#1012-segui-spazi-e-utenti)
- [10.13 La scheda Seguiti](#1013-la-scheda-seguiti)
- [10.14 Letture](#1014-letture)
- [10.15 Frammenti: salva un passaggio di un post](#1015-frammenti-salva-un-passaggio-di-un-post)
- [10.16 I miei frammenti](#1016-i-miei-frammenti)
- [10.17 La mappa delle connessioni](#1017-la-mappa-delle-connessioni)
- [10.18 La mappa pubblica di uno spazio](#1018-la-mappa-pubblica-di-uno-spazio)
- [10.19 Limiti e regole](#1019-limiti-e-regole)
- [10.20 Problemi con lettura e scoperta](#1020-problemi-con-lettura-e-scoperta)

<!-- SCREENSHOT: Home della piattaforma con il manifesto, la lista Di tendenza questa settimana, i chip delle lingue, il feed degli ultimi post e la directory degli spazi nella barra laterale -->
<!-- ![Home con feed, tag di tendenza e directory degli spazi](../../images/it/10-reading-and-discovery-1.png) -->

## 10.1 La home

In modalità piattaforma, la home è `/`. Mostra queste parti:

1. Il testo del manifesto e i link **Apri un blog** ed **Esplora i blog**. Sotto compare il testo **Fino a 5 blog per account**.
2. **Di tendenza questa settimana**, una lista di tag (vedi [10.3](#103-di-tendenza-questa-settimana)).
3. I chip dei filtri per lingua (vedi [10.2](#102-filtra-il-feed)).
4. Il feed, con il titolo **Ultimi da tutti i blog**. Mostra i post pubblicati più recenti di tutti gli spazi pubblici.
   Il feed mostra **Mostrati N** con il numero di post nella pagina.
5. Una barra laterale con la directory degli spazi (i sei spazi pubblici più attivi di recente, con il link **Tutti i blog →** verso `/blogs`)
   e il riquadro di iscrizione alla newsletter della piattaforma (vedi il [capitolo 9](09-newsletter.md)).
6. Il link RSS **RSS ↗** nell'intestazione del feed. Punta a `/feed.xml`.

Il feed mostra solo i post pubblicati, non nascosti, il cui orario di pubblicazione è passato. Mostra solo i post di spazi pubblici
e non sospesi, in pausa o in eliminazione. Il feed mostra solo gli spazi di tipo **blog**: gli spazi wiki e documentazione non
sono nel feed. Le loro pagine sono nei risultati di ricerca e nei rispettivi spazi.

Il feed non ha paginazione. Mostra i 20 post più recenti che corrispondono ai filtri attuali.

Se nessun post corrisponde, la pagina mostra **Nessun post trovato.** quando un filtro è attivo, oppure **Ancora nessun post pubblicato.**
quando il feed è vuoto.

Se la pagina radice mostra uno spazio principale invece del feed (vedi il [capitolo 12](12-solo-personal-site.md)), il feed descritto
in questa sezione non viene mostrato.

## 10.2 Filtra il feed

La home ha due tipi di filtro. Entrambi funzionano con la barra degli indirizzi, quindi puoi condividere una pagina filtrata.

| Filtro | Dove | Parametro nell'URL | Cosa fa |
| --- | --- | --- | --- |
| Tag | Pillole **Di tendenza questa settimana**, oppure un link a un tag in un post | `/?tag=<nome>` | Mostra i post con quel tag. Il titolo è **Post con il tag** seguito dal tag. |
| Categoria | Un link di categoria (vedi il [capitolo 5](05-writing-posts.md)) | `/?category=<slug>` | Mostra i post di quella categoria. Il titolo è **Post nella categoria** seguito dalla categoria. Richiede il modulo `taxonomy`. Senza di esso, nessun post corrisponde. |
| Lingua | I chip nell'intestazione del feed | `/?locale=<codice>` | Mostra i post in una lingua. Il chip **Tutti** rimuove il filtro. |

Regole:

- Ogni filtro è una corrispondenza esatta: il nome di un tag o di una categoria deve corrispondere esattamente.
- Una categoria è propria di ogni spazio. Due spazi possono avere ciascuno una categoria con lo stesso slug; il feed mostra i post di entrambi.
- I chip delle lingue elencano fino a **5** lingue. La lista è ordinata per numero di post pubblicati in ogni lingua, dal più usato.
- Per rimuovere un filtro di tag o di categoria, clicca **Rimuovi filtro**, oppure apri `/`.

## 10.3 Di tendenza questa settimana

La lista **Di tendenza questa settimana** mostra i tag dei post pubblicati negli ultimi **7 giorni**. La lista mostra fino a **8** tag.
Ogni tag è una pillola che porta a `/?tag=<nome>`.

L'ordine dipende dal numero di post pubblicati con il tag in quel periodo, dal più usato. A parità di conteggio, l'ordine è per nome del tag.
Contano solo i post visibili nel feed.

## 10.4 Pagine dei tag

Ogni tag ha una pagina a `/tag/[tag]`, dove `[tag]` è il nome del tag. Il titolo è **Post con il tag** seguito dal nome del tag.

1. Apri un tag da un post, dalla lista **Di tendenza questa settimana**, oppure scrivi `/tag/<nome>` nella barra degli indirizzi.
2. La pagina elenca i post con il tag, dal più recente, 20 per pagina.
3. Usa **← Più recenti** e **Più vecchi →** per spostarti tra le pagine. Il numero di pagina è mostrato come **Pagina N**.
4. Se il tag non ha post, la pagina mostra **Nessun post con questo tag.**
5. Il link **Tutti i post** torna al feed.

La pagina del tag cerca in tutti gli spazi pubblici di tipo **blog**. Non separa i post per spazio.

## 10.5 Cerca con la casella di ricerca

La casella di ricerca è nell'intestazione del sito. La ricerca si applica ai post di ogni tipo di spazio (blog, wiki e documentazione).

Come funziona la casella di ricerca:

1. Scrivi almeno **2 caratteri**. Con meno di 2 caratteri, il riquadro dei suggerimenti mostra **Scrivi almeno 2 caratteri.**
2. La ricerca parte circa 300 ms dopo l'ultimo tasto premuto.
3. Il riquadro dei suggerimenti mostra fino a **8** post, sotto il titolo **Suggerimenti**, con il conteggio **N suggerimenti**.
4. Usa i tasti freccia **↑** e **↓** per muoverti nella lista, e **Invio** per aprire il post selezionato. Senza una selezione, **Invio** apre la pagina completa dei risultati.
5. Il testo è limitato a **100 caratteri**. Il testo più lungo viene troncato.
6. Se la ricerca non è disponibile, la casella mostra **Ricerca non disponibile. Riprova.** Quando si fanno troppe ricerche in poco tempo, mostra
   **Troppe richieste. Attendi un momento e riprova.**

La ricerca confronta il testo in due campi di ogni post:

- il **titolo**, e
- il **corpo**, così come è salvato (la sintassi Markdown fa parte del testo).

Il confronto non distingue maiuscole e minuscole, ed è una corrispondenza parziale: una parola contenuta in un'altra parola corrisponde anch'essa.
La ricerca non guarda tag, categorie o nomi degli autori. Non filtra per tipo di spazio, quindi i post di wiki e documentazione possono comparire nei risultati.

I risultati sono elencati dal più recente. La ricerca non ordina per pertinenza.

Solo i post visibili nel feed possono comparire nei risultati. Valgono le stesse regole di [10.1](#101-la-home).

## 10.6 La pagina dei risultati

La pagina dei risultati è `/search?q=<testo>`. Si apre quando premi **Invio** senza un suggerimento selezionato, oppure quando invii il modulo di ricerca.

La pagina mostra:

- il titolo **Ricerca** e il campo di ricerca, con il segnaposto **Cerca articoli su Notturni…**,
- il conteggio **N risultati per «\<testo\>»**, oppure l'intervallo **Risultati X–Y per «\<testo\>»** nelle pagine dopo la prima,
- l'elenco dei post, 20 per pagina,
- la paginazione con **← Precedenti** e **Successivi →**, e il numero di pagina **Pagina N**,
- uno stato vuoto: **Scrivi qualcosa da cercare.** quando il testo è vuoto, e **Nessun risultato per «\<testo\>».** quando nulla corrisponde,
- sotto i risultati locali, la sezione **Da altre istanze** (vedi [10.8](#108-risultati-da-altre-istanze)), quando la ricerca ha un testo.

La pagina dei risultati usa le stesse regole di corrispondenza della casella di ricerca.

## 10.7 Cerca in uno spazio

Ogni spazio ha una propria pagina di ricerca a `/[blogSlug]/search?q=<testo>`. Il titolo è **Ricerca** seguito dal nome dello spazio.

- La ricerca guarda solo in quello spazio.
- Cerca negli stessi due campi (titolo e corpo), e restituisce i post pubblicati dello spazio.
- La pagina non è indicizzata dai motori di ricerca.
- Il campo di ricerca ha il segnaposto **Cerca in questo blog…**.
- La paginazione e i messaggi sono gli stessi della pagina dei risultati.

I risultati di ricerca in uno spazio portano ai post di quello spazio.

## 10.8 Risultati da altre istanze

> **Richiede il modulo `federation`.** Questo modulo è disattivato per impostazione predefinita. Un amministratore lo attiva e collega
> altre istanze.

La pagina dei risultati mostra la sezione **Da altre istanze** sotto i risultati locali. Mostra i post che le altre istanze collegate pubblicano.

- La sezione ha il suggerimento **Il testo di ricerca viene inviato anche alle istanze collegate.** Il testo della tua ricerca lascia la tua istanza.
- Ogni risultato mostra la fonte (**Fonte: \<istanza\>**) e l'autore (**di \<autore\>**).
- Se alcune istanze non rispondono, la sezione mostra **Alcune istanze non hanno risposto: \<istanze\>**.
- Il pulsante **Carica altri** carica la pagina successiva dei risultati remoti. Se il caricamento fallisce, la sezione mostra
  **Impossibile caricare altri risultati.**

## 10.9 Sfoglia la directory degli spazi

La directory degli spazi è a `/blogs`. Il titolo è **Blog su Notturni** seguito dal conteggio totale.

- La directory elenca gli spazi pubblici che permettono ai motori di ricerca di indicizzarli, e che non sono sospesi, in pausa o in eliminazione.
- La casella di ricerca confronta lo slug, il titolo e il sottotitolo dello spazio.
- Il filtro per lingua confronta la lingua predefinita dello spazio.
- L'ordine è per ultimo post pubblicato, dal più recente.
- Ogni scheda mostra il numero di post, il numero di follower e il pulsante **Segui**.
- La directory mostra fino a **100** spazi. La pagina non ha paginatore.
- Il testo **Nessun blog trovato.** compare quando la ricerca non trova nulla.

Uno spazio privato, nascosto ai motori di ricerca, sospeso o in pausa non compare nella directory.

## 10.10 Sfoglia la directory degli utenti

La directory degli utenti è a `/users`. Elenca le persone che hanno scelto di comparire nella directory.

Regole:

- Un utente compare solo quando è attivo e ha attivato nel profilo l'opzione per comparire nella directory (vedi il [capitolo 3](03-profile.md)).
- I lettori (account che solo leggono) e il super amministratore non compaiono.
- La casella di ricerca confronta lo username, il nome visualizzato e la bio.
- Il filtro per lingua confronta la lingua madre dell'utente.
- La lista mostra fino a **100** utenti. È ordinata per data di registrazione, dalla più recente.
- Ogni scheda mostra il numero di follower e il pulsante **Segui**.
- Il testo **Nessun utente trovato.** compare quando la ricerca non trova nulla.

### 10.10.1 Filtra per interesse

> **Richiede il modulo `interests`.** In modalità solo gli interessi non sono mostrati.

Ogni scheda utente può mostrare gli interessi di quell'utente, come link. Un link apre `/users?interest=<chiave>`. La pagina
mostra poi solo gli utenti con quell'interesse, sotto il testo **con l'interesse** seguito dal nome dell'interesse. Rimuovi il filtro per vedere tutti gli utenti.

## 10.11 Interessi

> **Richiede il modulo `interests`.** In modalità solo gli interessi non sono mostrati.

Gli interessi sono argomenti che l'amministratore della piattaforma definisce. Un utente li sceglie nel profilo.

1. Apri **Profilo** (`/dashboard/profile`).
2. Trova il campo degli interessi, che mostra il contatore **N interessi su 5**.
3. Clicca un interesse per selezionarlo. Cliccalo di nuovo per rimuoverlo.
4. Puoi scegliere fino a **5** interessi. Non è possibile selezionarne un sesto.
5. Salva il profilo.

Gli interessi scelti compaiono nel tuo profilo pubblico e nella directory degli utenti. Sono il filtro della directory degli utenti
(vedi [10.10.1](#10101-filtra-per-interesse)).

L'elenco degli interessi è impostato dall'amministratore della piattaforma. L'amministratore può definire fino a **200** interessi.

## 10.12 Segui spazi e utenti

Puoi seguire uno spazio o un utente. Seguire mantiene un elenco degli spazi e degli utenti che scegli, e alimenta la scheda **Seguiti**
(vedi [10.13](#1013-la-scheda-seguiti)).

Per seguire uno spazio, clicca **Segui** sulla scheda dello spazio nella directory degli spazi, oppure nella pagina dello spazio. Il pulsante
mostra **Seguito** mentre segui lo spazio. Cliccalo di nuovo per smettere di seguirlo.

Per seguire un utente, clicca **Segui** sulla scheda dell'utente nella directory degli utenti. Nel profilo pubblico dell'utente, il pulsante è **Segui**,
e diventa **Non seguire più** quando segui l'utente.

Altre regole:

- Seguire richiede l'accesso.
- Un utente che mantiene privati i propri elenchi non li mostra agli altri. Il pulsante mostra comunque il tuo stato di follow.
- I contatori dei follower compaiono sulle schede e nelle pagine dei profili.

> **Nota:** La funzione di seguire fa parte del modulo `discovery`. Se il modulo è disattivato, i pulsanti **Segui** e la scheda **Seguiti** non vengono mostrati.

## 10.13 La scheda Seguiti

La home ha due schede: quella predefinita (**Ultimi da tutti i blog**) e **Seguiti**. La scheda **Seguiti** è a `/?tab=following`.

- La scheda mostra i post degli spazi che segui, e i post degli utenti che segui, quando quei post sono firmati con lo username di quell'utente.
- Un post firmato con uno pseudonimo (alias) non compare nei seguiti dell'utente. Il feed non rivela ai follower l'autore di un post del genere.
- Se non hai effettuato l'accesso, la scheda mostra **Accedi per vedere i seguiti** con il pulsante **Accedi**.
- Se non segui nessuno, la scheda mostra **Non segui ancora nessuno**, con il pulsante **Esplora i blog**.

## 10.14 Letture

La pagina di un post registra una lettura quando la pagina viene aperta. La registrazione viene inviata in background con il beacon del browser.
La registrazione non usa cookie. Il sistema conta una lettura ripetuta dallo stesso indirizzo IP e dallo stesso post una sola volta in una finestra di 6 ore.

Il proprietario e gli autori di uno spazio vedono il numero di letture per giorno nella scheda **Panoramica** dello spazio
(vedi il [capitolo 4](04-blogs.md)).

## 10.15 Frammenti: salva un passaggio di un post

> **Richiede il modulo `fragments`.** I frammenti non esistono in modalità solo. In modalità solo l'opzione di salvataggio non viene mostrata.

Un frammento è un passaggio di un post che selezioni e salvi. Puoi rivedere i passaggi salvati quando leggi di nuovo il post.
I frammenti sono sempre privati: li vedi solo tu.

Per salvare un frammento:

1. Apri un post pubblicato.
2. Seleziona il testo che vuoi salvare con il mouse o con lo schermo touch.
3. Compare un piccolo menu vicino alla selezione. Ha queste azioni:
   - **Salva frammento**,
   - **Copia link**, che copia l'indirizzo del post,
   - **Cita**, che copia il testo selezionato, l'autore e l'indirizzo del post.
4. Per salvare il frammento, clicca **Salva frammento**. Il pulsante mostra **Salvo…** mentre la richiesta è in corso.
5. Il messaggio **Frammento salvato nel tuo scaffale** conferma il salvataggio. Il testo è evidenziato nel post la volta successiva che lo apri.

Se non hai effettuato l'accesso, il menu mostra **Accedi per salvare i frammenti** al posto dell'azione di salvataggio.

Regole per un frammento:

- Un frammento non può essere vuoto. Gli spazi all'inizio e alla fine, e gli spazi ripetuti tra le parole, vengono rimossi.
- Un frammento non può superare il **15%** del testo del post. Il limite si misura in caratteri del post così come è salvato. Una selezione più lunga del 15% non può essere salvata.
- Un post con pochissimi caratteri accetta comunque un carattere.
- Un passaggio che salvi di nuovo nello stesso post non viene duplicato. Il sistema restituisce il frammento che avevi già salvato.
- Puoi salvare frammenti solo su post pubblicati e visibili, e solo su post che ti è consentito leggere.

Quando il testo di un frammento non può essere salvato, il menu mostra **Impossibile salvare il frammento.** Il messaggio
**Impossibile rimuovere il frammento.** compare quando la rimozione fallisce.

Per rimuovere un frammento da un post:

1. Seleziona il testo evidenziato nel post.
2. Clicca **Rimuovi frammento**, oppure **Rimuovi**.
3. L'evidenziazione scompare. La rimozione è definitiva.

I frammenti di un post sono elencati nella riga **I tuoi frammenti qui**, con il conteggio **N salvati da questo post**. Clicca
**apri lo scaffale** per aprire il tuo scaffale (vedi [10.16](#1016-i-miei-frammenti)).

> **Nota:** I frammenti non hanno un'impostazione di visibilità. Nessuna pagina mostra un frammento a chi non l'ha salvato.

## 10.16 I miei frammenti

Lo scaffale dei tuoi frammenti è a `/dashboard/frammenti`. Il titolo è **Frammenti**.

- La riga di riepilogo mostra **N salvati · N autori**.
- Usa i gruppi **Tutti**, **Per post** e **Per autore** per organizzare la lista.
- Ogni frammento mostra il suo testo, il titolo del post e l'autore.
- **Apri nel post** apre il post sul frammento.
- Clicca **Rimuovi frammento** per eliminare un frammento. Il messaggio **Impossibile rimuovere il frammento.** compare quando la rimozione fallisce.
- Lo stato vuoto dice **Ancora nessun frammento** e descrive come salvare un passaggio. Il pulsante **Esplora il feed** apre la home.

<!-- SCREENSHOT: Scaffale dei frammenti a /dashboard/frammenti con il selettore dei gruppi Tutti, Per post e Per autore, e una scheda frammento con Apri nel post e l'etichetta di visibilità Privato -->
<!-- ![Scaffale dei frammenti con gruppi e controlli di visibilità](../../images/it/10-reading-and-discovery-2.png) -->

I frammenti che salvi sono dati personali. L'esportazione dei dati li include, e l'eliminazione del tuo account li rimuove. Vedi il [capitolo 11](11-privacy-and-data.md).

## 10.17 La mappa delle connessioni

> **Richiede il modulo `graph`.** La mappa è disponibile agli utenti registrati.

La mappa delle connessioni è un grafo dei contenuti che pubblichi. Ha questi tipi di nodo:

- **Spazio** (blog),
- **Post**,
- **Tag**,
- **Categoria**.

Ha link tra i nodi, e link tra post che si citano a vicenda. Un post che usa un'immagine con tag è collegato anche a ciascuno di quei tag. Questi link appartengono al livello **Tag**. Il titolo della mappa è **Mappa delle connessioni**.

Apri la mappa dalla dashboard, a `/dashboard/mappa`. Usa i controlli:

| Controllo | Opzioni | Cosa fa |
| --- | --- | --- |
| Vista | **Mappa**, **Elenco** | **Mappa** mostra il grafo. **Elenco** mostra gli stessi dati come testo. |
| Livelli | **Spazi**, **Tag**, **Categorie**, **Link tra post** | Mostra o nasconde ogni tipo di nodo e di link. |
| Spazio | **Tutti gli spazi** oppure uno spazio | Mostra solo i contenuti di uno spazio. |
| Ricerca | **Cerca nella mappa** | Trova i nodi per nome. Il conteggio mostra **N risultati**. |
| Bozze | **Includi bozze e pagine non pubblicate** | Aggiunge alla mappa post e pagine non pubblicati. |
| Solo collegati | **Solo post collegati a qualcosa** | Nasconde i post che non hanno link. |
| Ambito | **Intera piattaforma (solo contenuti pubblici)** | Mostra i contenuti pubblici dell'intera piattaforma. Solo gli amministratori possono usare questo ambito. |

Clicca un nodo per vedere le sue connessioni. Il pannello mostra **Connessioni (N)**, con le righe **collegato a** (il nodo punta a) e
**citato da** (il nodo è collegato da altri). Il pannello ha anche i pulsanti **Apri**, **Modifica** e **Gestisci**. Un nodo senza connessioni mostra
**Non collegato a nessun altro elemento visibile.**

La mappa mostra i post più recenti fino al limite di **300** post. Se ce ne sono di più, compare il messaggio **Mostro gli N post più recenti: restringi con i filtri per vedere gli altri.**
Restringi la mappa con i filtri per vedere gli altri post. Il limite massimo è di **800** post.

Se nessun contenuto può essere mappato, la pagina mostra **Nulla da mappare**.

Per l'accessibilità, la mappa ha un riepilogo testuale: **Grafo delle connessioni: N nodi e N connessioni.** Usa la vista **Elenco** per leggere gli stessi dati come testo.

## 10.18 La mappa pubblica di uno spazio

> **Richiede il modulo `graph`.**

Ogni spazio ha una mappa pubblica a `/[blogSlug]/mappa`. La mappa ha il titolo **Mappa delle connessioni** e la riga **N elementi ·
N connessioni**.

- La mappa pubblica mostra solo i contenuti pubblicati dello spazio. Bozze e pagine non pubblicate non sono mostrate.
- Mostra i nodi **Spazio**, **Post**, **Tag** e **Categoria**, con lo stesso significato della mappa della dashboard.
- Clicca **Apri** per andare al post o al tag.
- La mappa pubblica mostra fino a **300** post. La mappa è vuota quando lo spazio non ha contenuti da mappare, e la pagina mostra **Nulla da mappare ancora.**

## 10.19 Limiti e regole

| Voce | Regola |
| --- | --- |
| Feed della home | 20 post. Nessuna paginazione. |
| Lingue del feed | Fino a 5 lingue nei chip delle lingue. |
| Tag di tendenza | Tag degli ultimi 7 giorni. Fino a 8 tag. |
| Pagina di un tag | 20 post per pagina. |
| Testo di ricerca | Almeno 2 caratteri. Fino a 100 caratteri nella casella di ricerca. L'API di ricerca accetta fino a 200 caratteri. |
| Suggerimenti di ricerca | Fino a 8 post. |
| Pagina dei risultati | 20 post per pagina. |
| Corrispondenza della ricerca | Corrispondenza parziale, senza distinzione di maiuscole, nel titolo e nel corpo. Dal più recente. |
| Directory degli spazi | Fino a 100 spazi. |
| Directory degli utenti | Fino a 100 utenti. |
| Interessi per utente | Fino a 5. |
| Interessi della piattaforma | Fino a 200. |
| Frammento | Da 1 al 15% del testo del post. I passaggi duplicati non vengono salvati due volte. |
| Letture | Un conteggio per indirizzo del visitatore ogni 6 ore per post. |
| Mappa delle connessioni | 300 post per impostazione predefinita, 800 al massimo. |

## 10.20 Problemi con lettura e scoperta

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| Un post manca nel feed | Il post non è ancora pubblicato, è nascosto, è pianificato per più tardi, oppure appartiene a uno spazio privato, sospeso o in pausa | Controlla lo stato del post e dello spazio. |
| Una pagina wiki o di documentazione non è nel feed | Il feed mostra solo gli spazi di tipo **blog** | Cerca la pagina, oppure apri il suo spazio. |
| Il filtro per categoria non mostra nulla | Il modulo `taxonomy` è disattivato, oppure nessun post ha quella categoria | Controlla il nome della categoria, e che il modulo sia attivo. |
| **Nessun post con questo tag.** | Il tag non ha post visibili | Controlla la grafia del tag. |
| *Scrivi almeno 2 caratteri.* | Il testo di ricerca è troppo corto | Scrivi almeno 2 caratteri. |
| *Troppe richieste.* | Troppe ricerche in poco tempo | Attendi un momento e cerca di nuovo. |
| La ricerca non trova una parola che è in un post | La parola non è nel titolo o nel corpo, oppure è in un tag | Cerca una parola del titolo o del testo. |
| I risultati di ricerca da altre istanze non si caricano | L'altra istanza non ha risposto | Clicca di nuovo **Carica altri** più tardi. |
| La scheda **Seguiti** non mostra nulla | Non segui nessuno, oppure i post sono firmati con uno pseudonimo | Segui uno spazio o un utente, vedi [10.12](#1012-segui-spazi-e-utenti). |
| Manca l'azione **Salva frammento** | Il modulo `fragments` è disattivato, sei in modalità solo, oppure non hai effettuato l'accesso | Accedi. In modalità solo i frammenti non sono disponibili. |
| *Accedi per salvare i frammenti* | Non hai effettuato l'accesso | Accedi e seleziona di nuovo il testo. |
| *Impossibile salvare il frammento.* | La selezione supera il 15% del post, oppure la rete ha fallito | Seleziona un passaggio più corto e riprova. |
| La mappa dice **Nulla da mappare** | Il contenuto non ha tag, categorie o link, oppure i filtri lo nascondono | Rimuovi i filtri, oppure pubblica post con tag o link. |
| La mappa non mostra una bozza | **Includi bozze e pagine non pubblicate** è disattivato | Attiva l'opzione nella mappa della dashboard. |
| Gli interessi mancano nella directory degli utenti | Il modulo `interests` è disattivato, oppure sei in modalità solo | Chiedi all'amministratore. |

---

[Precedente: 9. Newsletter](09-newsletter.md) · [Indice](../README.md) · [Successivo: 11. Privacy e dati](11-privacy-and-data.md)
