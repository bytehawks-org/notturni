# 5. Scrivere post

Un **post** è un testo scritto in uno spazio: un articolo, una nota, una pagina di una wiki o un capitolo di uno
spazio di documentazione. Questo capitolo spiega come creare un post, come funziona l'editor, come aggiungere
immagini, link, note a piè di pagina, tag e categorie, e come un post passa da bozza a pubblicato. Tratta anche la
pianificazione, le traduzioni, l'elenco dei post e l'eliminazione.

Gli spazi, i loro nomi e le loro impostazioni sono nel [capitolo 4](04-blogs.md). I file multimediali nella libreria dei
media, la bibliografia e l'indice dei link sono nel [capitolo 6](06-media-and-references.md). Le pagine statiche, le
pubblicazioni e le pagine wiki sono nel [capitolo 7](07-pages-publications-wiki.md). I commenti e la loro moderazione
sono nel [capitolo 8](08-comments-and-moderation.md).

> **Nota:** Il proprietario, un autore e un coautore possono scrivere post. Un revisore approva i post in revisione.
> Un mediatore modera i commenti e non può scrivere post (vedi [4.8](04-blogs.md#48-ruoli-e-cosa-possono-fare)).

<!-- SCREENSHOT: Dashboard dello spazio /dashboard/blogs/<slug> sulla scheda Post, con il pulsante Nuovo post e i filtri Tutti, Bozze, In revisione, Pianificati e Pubblicati -->
<!-- ![Scheda Post di uno spazio con i filtri](../../images/it/05-writing-posts-1.png) -->

## Indice

- [5.1 Crea un post](#51-crea-un-post)
- [5.2 La schermata editor](#52-la-schermata-editor)
- [5.3 Barra degli strumenti di formattazione](#53-barra-degli-strumenti-di-formattazione)
- [5.4 Link e anteprime dei link](#54-link-e-anteprime-dei-link)
- [5.5 Immagini](#55-immagini)
- [5.6 Galleria di immagini](#56-galleria-di-immagini)
- [5.7 Avvisi sul contenuto per immagini e copertine](#57-avvisi-sul-contenuto-per-immagini-e-copertine)
- [5.8 Immagine di copertina](#58-immagine-di-copertina)
- [5.9 Note a piè di pagina](#59-note-a-piè-di-pagina)
- [5.10 Menzioni](#510-menzioni)
- [5.11 Tag e hashtag](#511-tag-e-hashtag)
- [5.12 Categoria](#512-categoria)
- [5.13 Pubblicazione](#513-pubblicazione)
- [5.14 Commenti, motori di ricerca e crawler IA per un post](#514-commenti-motori-di-ricerca-e-crawler-ia-per-un-post)
- [5.15 Stato: bozza, in revisione, pubblicato, pianificato](#515-stato-bozza-in-revisione-pubblicato-pianificato)
- [5.16 Salvataggio](#516-salvataggio)
- [5.17 Traduzioni](#517-traduzioni)
- [5.18 Elenco dei post](#518-elenco-dei-post)
- [5.19 Elimina un post](#519-elimina-un-post)
- [5.20 Problemi con la scrittura dei post](#520-problemi-con-la-scrittura-dei-post)

## 5.1 Crea un post

> **Nota:** Possono creare un post solo gli utenti con accesso effettuato e con permesso di scrittura sullo spazio.

Procedura:

1. Apri la dashboard dello spazio su `/dashboard/blogs/<slug>` e seleziona la scheda **Contenuti** → **Post**.
2. Fai clic su **Nuovo post**. Si apre la pagina `/dashboard/blogs/<slug>/posts/new`.
3. Scrivi il **Titolo** nel campo grande in alto. Il titolo è obbligatorio.
4. Controlla lo **slug** sotto il titolo. Viene compilato dal titolo mentre scrivi. Quando modifichi lo slug a mano, non segue più il titolo.
5. Scrivi il corpo nell'editor (vedi [5.2](#52-la-schermata-editor) e [5.3](#53-barra-degli-strumenti-di-formattazione)).
   Il pulsante **Salva** resta disabilitato finché il corpo non contiene testo.
6. Scegli le opzioni nella colonna di destra (vedi da [5.6](#56-galleria-di-immagini) a [5.15](#515-stato-bozza-in-revisione-pubblicato-pianificato)).
7. Fai clic su **Salva** in alto a destra della pagina.

La piattaforma crea il post, applica le opzioni impostate e poi applica lo stato scelto.
Al termine, la pagina apre l'editor del nuovo post su `/dashboard/blogs/<slug>/posts/<postId>`.

> **Nota:** Un nuovo post viene sempre creato prima come bozza. Il controllo dello stato sulla pagina del nuovo post
> invia il post in revisione oppure lo pubblica subito dopo la creazione della bozza.

Il modulo del nuovo post salva, in quest'ordine:

1. Crea il post con titolo, slug, corpo, immagine di copertina, avviso della copertina, testo alternativo della copertina,
   tag, categoria, pubblicazione, note a piè di pagina e, sugli spazi wiki e documentazione, la pagina padre.
2. Se hai cambiato **Commenti**, **Motori di ricerca** o **Crawler IA/LLM**, aggiorna il post con questi valori.
3. Se lo stato è **In revisione**, invia il post in revisione. Se lo stato è **Pubblica ora**, pubblica il post.
4. Apre l'editor del post.

> **Attenzione:** Se un passaggio dopo il primo fallisce, la bozza esiste già. Il modulo mostra l'errore e resta
> aperto, senza reindirizzare. Apri l'elenco dei post prima di riprovare, per evitare due bozze con lo stesso
> contenuto (vedi [5.20](#520-problemi-con-la-scrittura-dei-post)).

### 5.1.1 Slug del post

Lo slug è l'ultima parte dell'indirizzo del post. L'indirizzo è `/<slug dello spazio>/<slug del post>`, per esempio
`/il-mio-diario/primi-passi`. Le regole sono:

| Regola | Valore |
| --- | --- |
| Caratteri ammessi | Lettere, cifre e i caratteri `.`, `_`, `~` e `-`. Il primo carattere deve essere una lettera o una cifra. |
| Lunghezza massima | 255 caratteri. |
| Unicità | Lo slug deve essere unico nello spazio per ogni lingua. Due post dello stesso spazio possono avere lo stesso slug solo se le lingue sono diverse. |
| Slug riservati | `archivio`, `bibliografia`, `cronologia`, `link`, `mappa`, `media`, `pagina`, `pub`, `search`, `versioni`, `wiki`, `feed.xml` e `atom.xml`. Sono percorsi del sito pubblico. Un post con uno di questi slug è rifiutato con il messaggio *'\<slug\>' è riservato dal frontend (bibliografia/mappa/media/link/pagina) e non può essere usato come slug di un post.* |

> **Nota:** Lo slug di un post pubblicato fa parte del suo indirizzo pubblico. Cambiare lo slug cambia il link.
> L'editor mostra lo slug nella colonna sotto **Slug**, ma il campo è modificabile solo quando crei il post.

## 5.2 La schermata editor

Su schermi grandi, l'editor ha due colonne. Su schermi piccoli la colonna di destra passa sotto il corpo.

**Colonna principale:**

- **Titolo**: un campo grande. È obbligatorio. La lunghezza massima è di 255 caratteri.
- **Slug** (solo nuovo post): mostrato dopo lo slug dello spazio, come `<slug dello spazio>/<slug del post>`.
- **Immagine di copertina**: un blocco 16:9 sopra il corpo (vedi [5.8](#58-immagine-di-copertina)).
- **Corpo**: l'editor di testo formattato. Il segnaposto è *Scrivi qualcosa...* quando il corpo è vuoto.
- **Note a piè di pagina**: un elenco sotto il corpo, mostrato quando il post ha note (vedi [5.9](#59-note-a-piè-di-pagina)).

**Intestazione dell'editor (post esistente):**

- Un link **‹ `<slug dello spazio>`** torna alla dashboard dello spazio.
- L'etichetta dello stato e lo stato del salvataggio, per esempio *Bozza · salvato*. Mentre un salvataggio è in corso, la
  seconda parte mostra *salvataggio…*.
- **Anteprima ↗**: compare quando il post è in bozza, in revisione o pianificato. Apre in una nuova scheda l'ultima
  versione salvata, come la vedranno i lettori, con una barra che indica lo stato. Commenti, condivisione e
  segnalazioni non compaiono. Il link vale 2 ore e funziona anche per chi non ha un account: puoi mandarlo a un
  revisore. Salva prima di aprirla: le modifiche non salvate non compaiono.
- **Visualizza ↗**: sostituisce **Anteprima ↗** quando il post è pubblicato. Apre la pagina pubblica del post.
- **Salva**: salva il post (vedi [5.16](#516-salvataggio)).

> **Nota:** Lo stato del salvataggio mostra *salvato* quando non è in corso alcun salvataggio. Non indica che ci sono
> modifiche non salvate. Fai clic su **Salva** dopo ogni modifica che vuoi conservare.

**Colonna di destra, scheda Post:**

| Controllo | Etichetta nell'interfaccia | Dove è descritto |
| --- | --- | --- |
| Stato | **Stato** | [5.15](#515-stato-bozza-in-revisione-pubblicato-pianificato) |
| Slug | **Slug** | [5.1.1](#511-slug-del-post) (in sola lettura sul post esistente) |
| Categoria | **Categoria** | [5.12](#512-categoria) |
| Pubblicazione | **Pubblicazione** | [5.13](#513-pubblicazione) |
| Pagina padre | Selettore della pagina (solo spazi wiki e documentazione) | [capitolo 7](07-pages-publications-wiki.md) |
| Nota sulla modifica | **Nota sulla modifica** (solo spazi wiki e documentazione) | [capitolo 7](07-pages-publications-wiki.md) |
| Tag | **Tag** | [5.11](#511-tag-e-hashtag) |
| Commenti | **Commenti** | [5.14](#514-commenti-motori-di-ricerca-e-crawler-ia-per-un-post) |
| Motori di ricerca | **Motori di ricerca** | [5.14](#514-commenti-motori-di-ricerca-e-crawler-ia-per-un-post) |
| Crawler IA/LLM | **Crawler IA/LLM** | [5.14](#514-commenti-motori-di-ricerca-e-crawler-ia-per-un-post) |

> **Nota:** Il selettore della pagina padre, la nota sulla modifica e la scheda **Cronologia** richiedono il modulo `wiki`
> e uno spazio wiki o documentazione.

Sugli spazi wiki e documentazione, la colonna di destra ha anche le schede **Cronologia** (revisioni, vedi il
[capitolo 7](07-pages-publications-wiki.md)) e **Traduzioni** (vedi [5.17](#517-traduzioni)). Su un blog, la colonna ha la
scheda **Post** e la scheda **Traduzioni**.

> **Nota:** La pagina del nuovo post ha solo la scheda **Post**. Le schede di traduzione e cronologia compaiono
> nell'editor di un post esistente.

<!-- SCREENSHOT: Editor del post /dashboard/blogs/<slug>/posts/<postId> su un blog, con titolo, blocco copertina, barra degli strumenti, corpo e colonna di destra con Stato, Slug, Categoria, Tag e i tre selettori -->
<!-- ![Editor del post con la colonna di destra](../../images/it/05-writing-posts-2.png) -->

## 5.3 Barra degli strumenti di formattazione

La barra degli strumenti si trova sopra il corpo. Ha una prima riga con gli strumenti più usati. Il pulsante **Altri strumenti**
apre una seconda riga. Il pulsante **Nascondi altri strumenti** la chiude. La barra resta in alto nello schermo mentre scorri
un corpo lungo.

Ogni pulsante mostra il suo nome come suggerimento. Il testo del suggerimento è il nome nella tabella sotto.

### 5.3.1 Prima riga

| Pulsante (suggerimento) | Effetto |
| --- | --- |
| **Annulla** | Annulla l'ultima modifica nel corpo. |
| **Ripeti** | Ripete la modifica che hai annullato. |
| **Titolo 1**, **Titolo 2**, **Titolo 3**, **Titolo 4** (mostrati come H1 - H4) | Trasforma il paragrafo corrente in un titolo di quel livello. Fai di nuovo clic sullo stesso titolo per tornare a un paragrafo. |
| **Grassetto** (B) | Testo in grassetto. |
| **Corsivo** (I) | Testo in corsivo. |
| **Sottolineato** | Testo sottolineato. |
| **Barrato** (S) | Testo barrato. |
| **Allinea a sinistra**, **Allinea al centro**, **Allinea a destra** | Allinea il paragrafo o il titolo corrente. |
| **Citazione** | Trasforma il paragrafo in una citazione a blocco. |
| **Codice** (`</>`) | Codice in linea nel testo corrente. |
| **Link** | Apre la finestra del link (vedi [5.4](#54-link-e-anteprime-dei-link)). |
| **Immagine** | Apre la finestra dell'immagine (vedi [5.5](#55-immagini)). Compare solo in uno spazio. |
| **Altri strumenti** | Mostra la seconda riga. |

> **Suggerimento:** L'editor supporta le scorciatoie da tastiera abituali del suo motore di modifica, per esempio Ctrl+B
> (Cmd+B su macOS) per il grassetto. L'elenco delle scorciatoie non è documentato nell'interfaccia.

### 5.3.2 Seconda riga

| Pulsante (suggerimento) | Effetto |
| --- | --- |
| **Elenco numerato** | Elenco numerato. |
| **Elenco puntato** | Elenco puntato. |
| **Tabella** | Inserisce una tabella con 3 colonne e 3 righe. La prima riga è l'intestazione. |
| **Aggiungi colonna** (mostrato come `+col`) | Compare solo mentre il cursore è in una tabella. Aggiunge una colonna dopo quella corrente. |
| **Aggiungi riga** (mostrato come `+row`) | Compare solo mentre il cursore è in una tabella. Aggiunge una riga dopo quella corrente. |
| **Elimina tabella** (mostrato come `✕tab`) | Compare solo mentre il cursore è in una tabella. Elimina l'intera tabella. |
| **Nota a piè di pagina** | Inserisce un segno di nota e apre la finestra della nota (vedi [5.9](#59-note-a-piè-di-pagina)). |
| **Blocco di codice** (`{ }`) | Trasforma il paragrafo corrente in un blocco di codice. |
| Barra del blocco di codice | Compare in alto dentro ogni blocco di codice. Il campo del linguaggio (segnaposto *linguaggio…*) imposta il linguaggio per l'evidenziazione della sintassi: scegli un suggerimento (per esempio `bash`, `sql`, `python`) o scrivi un altro nome. Il valore è salvato in minuscolo e senza spazi quando premi Invio o esci dal campo; Invio riporta il cursore nel codice, Esc annulla. **`#`** attiva o disattiva la numerazione delle righe. **Copia** copia tutto il blocco negli appunti. Nelle pagine pubbliche ogni blocco di codice ha il pulsante **Copia** e ogni codice in linea (`` `...` ``, fuori da link e titoli) mostra un'icona di copia al passaggio del mouse o con il focus da tastiera. |
| **Tab** / **Maiusc+Tab** in un blocco di codice | Rientra la riga di due spazi / toglie il rientro. Fuori da un blocco di codice Tab sposta il focus fuori dall'editor, come di consueto. |
| **Diagramma (Mermaid)** | Inserisce un blocco di codice con linguaggio `mermaid` e un diagramma di flusso di esempio. Mentre il cursore è in un blocco `mermaid`, sopra il testo compare l'anteprima del diagramma, con l'errore se la sintassi non è valida. Le pagine pubbliche disegnano il diagramma (flussi, sequenze, Gantt, classi, stati, torte e gli altri tipi [Mermaid](https://mermaid.js.org)) nel tema chiaro o scuro del lettore. Senza JavaScript, nelle newsletter e nei feed il lettore vede il sorgente. |

> **Nota:** La tabella è salvata come Markdown. Non si può ridimensionare la larghezza delle colonne. L'editor non conserva
> la larghezza di una colonna.

### 5.3.3 Output Markdown

L'editor salva il corpo come Markdown. La piattaforma non salva l'HTML prodotto dall'editor. Questo ha tre effetti:

- Tutto ciò che scrivi è salvato come testo Markdown. Il lettore vede il risultato renderizzato.
- L'HTML grezzo non viene conservato. L'editor è configurato senza supporto HTML.
- Un link digitato come indirizzo completo (per esempio `https://example.com`) diventa automaticamente un link.

### 5.3.4 Snippet e short-tag

> **Nota:** Richiede il modulo `snippets`.

Uno snippet è un blocco di contenuto riusabile. Nel testo scrivi uno short-tag; il lettore vede il contenuto espanso.

| Forma | Esempio |
| --- | --- |
| Senza parametri | `[[noct:divider]]` |
| Un parametro (posizionale) | `[[noct:latest_posts:5]]` |
| Parametri con nome | `[[noct:button:url=https://example.com,label=Leggi]]` |

- Il pannello **Snippet** nella colonna di destra dell'editor elenca gli snippet disponibili con i parametri e un esempio da copiare.
- Gli snippet di base sono `field`, `latest_posts`, `latest_media`, `latest_links`, `button` e `divider`. Il proprietario dello spazio
  crea altri snippet nella scheda **Snippet** dello spazio; gli amministratori creano snippet per tutta la piattaforma.
- Un tag da solo in un paragrafo diventa un blocco; un tag dentro una frase resta nella riga.
- Al massimo 20 tag per post. Un tag dentro il codice (`` `...` `` o un blocco di codice) non viene espanso.
- Se un tag non è valido (nome sconosciuto, parametri errati) il lettore vede il tag come testo.
- Negli estratti e nelle notifiche dei nuovi post i tag vengono tolti. Nelle newsletter vengono espansi.
- I collegamenti wiki `[[pagina]]` non includono i tag `[[noct:...]]`.

## 5.4 Link e anteprime dei link

### 5.4.1 Inserisci un link con la finestra

1. Seleziona il testo che diventa il link, oppure posiziona il cursore dove vuoi il link.
2. Fai clic su **Link**. Si apre la finestra **Link**.
3. Compila i campi (vedi la tabella sotto).
4. Fai clic su **Fatto**. Fai clic su **Annulla** per chiudere la finestra senza modifiche.

| Campo | Etichetta | Regola |
| --- | --- | --- |
| Indirizzo | **Indirizzo (URL)** | Obbligatorio. Accetta indirizzi `http://`, `https://`, `mailto:` e un percorso del sito, per esempio `/il-mio-diario/primi-passi`. Ogni altro valore è rifiutato con *Indirizzo non valido: usa http(s), mailto o un percorso del sito.* |
| Testo | **Testo da mostrare** | Facoltativo. Se lo lasci vuoto, l'indirizzo è mostrato come testo del link. Segnaposto: *Per esempio la guida all'installazione*. |
| Ricerca | **Cerca nella piattaforma** | Cerca post, spazi e utenti dell'istanza. Fai clic su un risultato per compilare l'indirizzo. I tipi di risultato sono **Post**, **Spazio** e **Utente**. Il segnaposto del campo è *Un post, uno spazio, un @utente…*. |

Se il cursore è su un link esistente, la finestra si apre con l'indirizzo e il testo di quel link. Fai clic su **Rimuovi link**
per eliminare il link e mantenere il testo.

### 5.4.2 Scheda di anteprima del link

> **Nota:** Richiede il modulo `link_preview`.

Quando incolli un solo indirizzo su una riga da solo (per esempio `https://example.com/articolo`), l'editor:

1. Mantiene l'indirizzo come link nel testo, che puoi modificare o eliminare.
2. Aggiunge una scheda di anteprima sotto il paragrafo. La scheda mostra il titolo, la descrizione e l'immagine della pagina,
   quando sono disponibili.
3. Aggiunge un paragrafo vuoto dopo la scheda, così puoi continuare a scrivere.

La scheda carica i suoi dati tramite la piattaforma, non dal tuo browser. Mentre i dati si caricano, la scheda mostra il testo
*Caricamento anteprima…*. Se la piattaforma non riesce a caricare la pagina, la scheda mostra l'indirizzo. Fai clic sul pulsante
con il suggerimento *Rimuovi anteprima* per rimuovere la scheda. La scheda è un blocco separato, quindi rimuoverla non rimuove il
link dal testo.

> **Nota:** La piattaforma mette in cache i dati di anteprima. Una modifica nella pagina esterna può impiegare fino a una
> settimana per comparire nella scheda.

## 5.5 Immagini

Fai clic su **Immagine** nella barra degli strumenti. Si apre la finestra **Inserisci immagine**. Ha tre schede:

| Scheda | Etichetta | Cosa fa |
| --- | --- | --- |
| Carica | **Carica** | Carica una nuova immagine oppure più immagini insieme. |
| Libreria dello spazio | **Libreria dello spazio** | Mostra le immagini dello spazio corrente nella libreria dei media. |
| Tutti i miei spazi | **Tutti i miei spazi** | Mostra le immagini di tutti i tuoi spazi. |

<!-- SCREENSHOT: Finestra Inserisci immagine sulla scheda Carica, con il pulsante Carica un'immagine, la casella Conserva originale e il testo Massimo 25 MiB per immagine -->
<!-- ![Finestra Inserisci immagine, scheda carica](../../images/it/05-writing-posts-3.png) -->

### 5.5.1 Carica immagine

Procedura:

1. Nella scheda **Carica**, fai clic su **Carica un'immagine** e scegli uno o più file. Puoi anche selezionare il file nel
   selettore dei file.
2. Lascia deselezionata la casella **Conserva originale**, a meno che non ti serva il file esattamente com'è.
3. Attendi il caricamento dell'immagine. Lo stato **Caricamento…** compare durante il caricamento.
4. Fai clic sull'immagine nell'elenco della scheda per inserirla nel punto del cursore.

Regole di caricamento:

| Regola | Valore |
| --- | --- |
| Formati accettati | PNG, JPEG, WebP e GIF. |
| Dimensione massima per file | 25 MiB (**Massimo 25 MiB per immagine.**). |
| Numero di file in una volta | Fino a 10 file. Selezionando da 2 a 10 file, vengono inseriti come galleria (vedi [5.6](#56-galleria-di-immagini)). Selezionando più di 10 file compare l'errore *Puoi aggiungere al massimo 10 immagini*. |
| Conserva originale | **Conserva originale** è disattivo per impostazione predefinita. Senza di esso, la piattaforma rimuove i metadati dell'immagine, compresa la posizione GPS, e ridimensiona un'immagine più grande di 2500 px sul lato lungo. Con esso, il file è salvato così com'è. |

> **Nota:** Un singolo file che carichi e inserisci è salvato nella libreria dei media dello spazio. Resta lì anche dopo
> l'eliminazione del post. La gestione dei media è nel [capitolo 6](06-media-and-references.md).

Se il caricamento non riesce, compare il messaggio *Caricamento dell'immagine non riuscito.* oppure il messaggio di errore del server.

### 5.5.2 Inserisci un'immagine da una libreria

1. Apri la scheda **Libreria dello spazio** o **Tutti i miei spazi**.
2. Fai clic sull'immagine che ti serve. L'immagine è inserita nel punto del cursore.

Le immagini della libreria con un avviso sul contenuto sono mostrate sfocate nell'elenco. Quando inserisci una di queste immagini,
mantiene l'avviso sensibile, ma non le singole categorie (vedi [5.7](#57-avvisi-sul-contenuto-per-immagini-e-copertine)).
La libreria mostra il messaggio *Nessuna immagine per ora.* quando lo spazio non ha immagini.

### 5.5.3 Testo alternativo nel testo

Ogni immagine nel testo ha un pulsante nell'angolo in alto a sinistra. Il pulsante mostra **+ ALT** quando l'immagine non ha
testo alternativo, e **ALT** quando ne ha uno. Il testo alternativo descrive l'immagine per i lettori che usano uno screen reader
o non possono vedere l'immagine.

Procedura:

1. Fai clic su **+ ALT** sull'immagine.
2. Scrivi il testo alternativo nel campo con l'etichetta **Testo alternativo**. Mantienilo breve e descrivi ciò che mostra l'immagine.
3. Fai clic su **Salva** per conservarlo, oppure su **Annulla** per chiudere il campo senza modifiche.

Il testo alternativo è salvato come testo alternativo dell'immagine Markdown.

### 5.5.4 Rimuovi un'immagine dal testo

Fai clic sul pulsante **×** nell'angolo in alto a destra dell'immagine. Il pulsante ha il suggerimento *Rimuovi immagine*. L'immagine
è rimossa solo dal corpo. Il file resta nella libreria dei media.

## 5.6 Galleria di immagini

Una galleria è un blocco di più immagini mostrate insieme. L'editor la salva come blocco di codice delimitato con la stringa
informativa `gallery`. Ogni riga del blocco è un'immagine.

Come creare una galleria:

1. Fai clic su **Immagine** e apri la scheda **Carica**.
2. Seleziona tra 2 e 10 file, oppure in una scheda della libreria seleziona tra 2 e 10 immagini. La finestra mostra **Seleziona fino a 10 immagini**.
3. Fai clic su **Inserisci galleria**. La galleria è inserita nel punto del cursore.

Regole della galleria:

| Regola | Valore |
| --- | --- |
| Immagini massime per galleria | 10 (**GALLERY_MAX**, mostrato come *Puoi aggiungere al massimo 10 immagini*). |
| Controllo al salvataggio | Il server rifiuta di salvare un post in cui un blocco `gallery` ha più di 10 righe immagine. L'errore è *Una galleria può contenere al massimo 10 immagini (trovate almeno N).* |
| Altri blocchi di codice | Sono controllati solo i blocchi con la stringa informativa `gallery`. Gli altri blocchi di codice non hanno limite di immagini. |

**Visualizzazione: griglia o carosello.** Una galleria di due o più immagini ha in cima al suo blocco nell'editor la
scelta **Visualizzazione: Griglia | Carosello**. **Griglia** è la disposizione descritta sopra (un'immagine grande e fino
a tre piccole, "+N" per le altre). **Carosello** mostra un'immagine alla volta, intera e non ritagliata, come i post con
più immagini di LinkedIn o Bluesky: il lettore scorre col dito, con la rotella o con i tasti freccia, e i pulsanti
freccia e il contatore (**2 / 5**) compaiono a pagina caricata. Il blocco Markdown è ```` ```gallery carousel ````, con lo
stesso limite di 10 immagini. In newsletter, feed ed esportazioni entrambe le visualizzazioni diventano l'elenco delle
immagini.

Controlli della galleria nell'editor:

- **Sposta immagine indietro** e **Sposta immagine avanti** cambiano l'ordine delle immagini.
- **Rimuovi immagine** rimuove un'immagine dalla galleria.
- Mentre un caricamento di più file è in corso, la galleria mostra **Caricamento x di y**. Un'immagine che non riesce mostra **Riprova** e il messaggio *nome: caricamento non riuscito*.
- L'etichetta del blocco è **Galleria di immagini**.

> **Nota:** Il blocco galleria è salvato come Markdown. L'editor lo mostra come galleria con i controlli sopra.

## 5.7 Avvisi sul contenuto per immagini e copertine

Un avviso sul contenuto nasconde un'immagine dietro una sovrapposizione sfocata. Il lettore fa clic sull'immagine per vederla. Gli avvisi
hanno quattro categorie:

| Categoria | Etichetta nell'interfaccia | Gruppo nella finestra |
| --- | --- | --- |
| `suggestive` | **Suggestivo** | **Contenuto per adulti** |
| `nudity` | **Nudità** | **Contenuto per adulti** |
| `explicit` | **Esplicito** | **Contenuto per adulti** |
| `other` | **Contenuto sensibile** | **Altro** |

Le etichette seguono la lingua dell'interfaccia. In inglese sono *Suggestive*, *Nudity*, *Explicit* e *Sensitive content*, nei gruppi *Adult content* e *Other*.

### 5.7.1 Imposta un avviso su immagine nel testo

1. Passa il mouse sull'immagine nel corpo. Fai clic sul pulsante al centro in basso dell'immagine. L'etichetta è **Aggiungi un avviso**
   quando l'immagine non ha avvisi, e **Avviso sul contenuto** quando ne ha uno.
2. Si apre la finestra **Aggiungi un avviso sul contenuto**. Seleziona una o più categorie.
3. Fai clic su **Fatto** per salvare. La finestra si chiude.

Gli avvisi sono salvati nel titolo dell'immagine Markdown come `sensitive` o `sensitive:nudity,explicit`.
Un'immagine con avviso è sfocata nell'editor. Fai clic sull'immagine per mostrarla. Un'immagine sfocata mostra il testo
*Contenuto sensibile — clicca per vedere*.

> **Nota:** L'avviso su un'immagine è un controllo visivo. Non impedisce al lettore di leggere l'immagine. Il lettore la vede
> solo dopo un clic. Imposta l'avviso su ogni immagine che lo richiede prima di pubblicare.

### 5.7.2 Rilevamento automatico

> **Nota:** Richiede il modulo `image_moderation`.

Quando carichi un'immagine, la piattaforma esegue un classificatore automatico. Il classificatore gira sul server, dentro la
piattaforma, e nessuna immagine esce dall'infrastruttura. Se lo classifica come sensibile, l'editor inserisce l'immagine con l'avviso
`sensitive` già impostato, quindi l'immagine è sfocata fin dall'inizio. Puoi comunque cambiare le categorie.

Se il classificatore non risponde in tempo, l'immagine è trattata come non sensibile e il caricamento non è bloccato. Controlla tu
stesso l'avviso su ogni immagine che lo richiede.

### 5.7.3 Avvisi su un'immagine di copertina

L'immagine di copertina ha un avviso proprio. Il pulsante **Aggiungi un avviso** (oppure **Avviso sul contenuto** quando la copertina
ha un avviso) si trova al centro in basso della copertina. La finestra e le categorie sono le stesse dell'immagine nel testo.
Mentre la copertina è sfocata, la sovrapposizione mostra *Contenuto sensibile — clicca per vedere*.

Il rilevamento automatico vale anche per le copertine. Una copertina che il classificatore segna come sensibile resta sfocata finché un lettore non fa clic.

## 5.8 Immagine di copertina

La copertina è un banner sopra il corpo del post.

Procedura per impostare una copertina:

1. Fai clic sul blocco della copertina, che mostra **Carica immagine di copertina (16:9, 800 × 450 px)**.
2. Scegli un'immagine. L'immagine si carica e compare nel blocco 16:9.

Controlli della copertina, visibili quando una copertina è impostata (compaiono quando passi il mouse sulla copertina da computer):

| Controllo | Etichetta | Effetto |
| --- | --- | --- |
| Libreria | **Scegli dalla libreria** | Apre il selettore di immagini sulla scheda della libreria. È offerto solo dove la libreria è disponibile. |
| Rimuovi | **Rimuovi** | Rimuove la copertina. Il post non ha più copertina dopo il salvataggio. |
| Avviso | **Aggiungi un avviso** oppure **Avviso sul contenuto** | Apre la finestra dell'avviso sul contenuto (vedi [5.7.3](#573-avvisi-su-unimmagine-di-copertina)). |
| Testo alternativo | **Testo alternativo** | Un campo di testo sotto la copertina. Segnaposto: *Descrivi l'immagine per chi non può vederla*. Massimo 300 caratteri. Il valore è salvato quando il campo perde il focus. |

La copertina è mostrata in un riquadro 16:9. L'immagine è ritagliata per adattarsi al riquadro. Il testo *Carica immagine di copertina
(16:9, 800 × 450 px)* è un consiglio. L'editor non rifiuta altre dimensioni.

Limiti della copertina:

| Regola | Valore |
| --- | --- |
| Testo alternativo | Massimo 300 caratteri. |
| Formati accettati | PNG, JPEG, WebP e GIF. |
| Dimensione massima per file | 25 MiB. |

> **Nota:** Un'immagine di copertina caricata nell'editor è salvata nella libreria dei media dello spazio. Cambiare o rimuovere la copertina
> non elimina il file.

## 5.9 Note a piè di pagina

> **Nota:** Richiede il modulo `notes`.

Le note a piè di pagina assegnano un numero a un punto del testo e mostrano il testo della nota alla fine del post. I lettori vedono un
riferimento numerato su cui possono fare clic.

Come aggiungere una nota:

1. Posiziona il cursore dove va il numero di riferimento.
2. Fai clic su **Nota a piè di pagina** nella seconda riga della barra degli strumenti. Si apre la finestra **Nota a piè di pagina**.
3. Scrivi la nota nel campo **Testo**. Il campo è obbligatorio.
4. Facoltativo: fai clic su **Aggiungi dettagli bibliografici** per mostrare i campi elencati sotto.
5. Fai clic su **Fatto** per inserire il riferimento nel punto del cursore. Fai clic su **Annulla** per chiudere la finestra senza modifiche.

Campi della finestra della nota:

| Campo | Etichetta | Nota |
| --- | --- | --- |
| Testo | **Testo** | Obbligatorio. Massimo 2000 caratteri. Il messaggio *La nota supera i 2000 caratteri.* compare se il testo è più lungo. |
| Dettagli | **Aggiungi dettagli bibliografici** | Apre i campi sotto. |
| Titolo | **Titolo** | Titolo della fonte. |
| Autore | **Autore** | Autore della fonte. |
| Tipo | **Tipo** | **Nota dell'autore** (predefinito), **Libro**, **Articolo** o **Web**. |
| Editore | **Editore / rivista / sito** | Editore, rivista o sito. |
| Anno | **Anno / data** | Anno o data della fonte. |
| URL | **URL** | Indirizzo della fonte. |
| ISBN | **ISBN** | ISBN di un libro. |
| DOI | **DOI** | DOI di un articolo. |
| Pagina | **Pagina** | Numero di pagina. |

L'elenco **Note a piè di pagina** sotto il corpo mostra ogni nota in ordine di numero. Per ogni nota:

- Cambia il testo nella casella. Il testo ha lo stesso limite di 2000 caratteri.
- Fai clic su **Modifica** per cambiare i dettagli bibliografici. Un punto (●) dopo **Modifica** indica che la nota ha dei dettagli.
- Fai clic su **Rimuovi** per eliminare la nota. Anche il segno di riferimento nel testo è rimosso.

Il suggerimento sotto l'elenco dice *Il riferimento nel testo è il numero cliccabile inserito con il pulsante "Nota"*.

<!-- SCREENSHOT: Finestra Nota a piè di pagina con il campo Testo, il pannello Aggiungi dettagli bibliografici aperto e il menu Tipo, e sotto il corpo l'elenco Note a piè di pagina con due note -->
<!-- ![Finestra della nota a piè di pagina e l'elenco delle note](../../images/it/05-writing-posts-4.png) -->

## 5.10 Menzioni

> **Nota:** Il completamento automatico richiede il modulo `discovery`.

Per menzionare un altro utente nel corpo:

1. Digita `@` e almeno una lettera dello username, per esempio `@ann`.
2. Compare un elenco di utenti dello spazio. Fai clic sull'utente, oppure usa i tasti freccia e **Invio**.
3. L'editor inserisce `@username` come testo semplice, seguito da uno spazio.

Il lettore vede la menzione come link al profilo dell'utente quando la pagina è renderizzata.

Regole:

- L'elenco compare solo quando lo spazio abilita **@menzioni** (vedi [4.12](04-blogs.md#412-funzionalità-e-politica-dei-commenti)).
  Se la funzione è disattiva, non compare alcun elenco e il testo resta semplice.
- I suggerimenti sono il proprietario, i collaboratori e i follower dello spazio il cui username inizia con il testo digitato,
  oppure il cui nome pubblico lo contiene. Il completamento parte dopo `@` e legge lettere minuscole, cifre, `_` e `-`.

## 5.11 Tag e hashtag

I tag raggruppano i post per argomento. Un post ha al massimo **5 tag** in totale. I tag provengono da due fonti:

- Il campo **Tag** nella colonna di destra. Digita una parola e premi **Invio** o il tasto virgola (`,`) per aggiungerla. Un tag diventa
  anche parte del post quando il campo perde il focus con del testo dentro.
- Hashtag nel corpo. Ogni `#parola` nel testo è un tag, a meno che la parola non sia un tag valido.

Come funziona il campo:

- Un `#` iniziale è rimosso quando aggiungi il tag. `#Viaggi` diventa `viaggi`.
- Le lettere maiuscole diventano minuscole. Spazi e trattini bassi diventano trattini.
- Premi **Backspace** in un campo vuoto per rimuovere l'ultimo tag.
- Fai clic sulla **×** di un tag per rimuoverlo. Il pulsante ha l'etichetta *Rimuovi tag \<nome\>*.
- Quando il post ha 5 tag, il campo è sostituito dal testo *massimo 5*. Rimuovi un tag per aggiungerne un altro.

Regole dei tag:

| Regola | Valore |
| --- | --- |
| Caratteri | Lettere minuscole, cifre e trattini singoli tra le parti, per esempio `note-di-viaggio`. |
| Lunghezza massima | 30 caratteri. |
| Massimo per post | 5, contando insieme i tag del campo e gli hashtag del corpo. |
| Duplicati | Un tag che compare due volte è conservato una sola volta. |

Regole degli hashtag:

- Un hashtag è `#` seguito da una lettera o una cifra, poi fino a altri 29 caratteri tra lettere, cifre, `_` o `-`.
- Un `#` subito dopo una lettera o una cifra non è un hashtag, per esempio il `#` in un indirizzo.
- Un `#` nel target di un link Markdown, come i marcatori delle note a piè di pagina, non è un hashtag.
- Un hashtag troppo lungo è ignorato. Non blocca il salvataggio.

Salvare con più di 5 tag fallisce con il messaggio *Massimo 5 tag per post (campo dedicato e hashtag nel testo insieme), trovati N: ...*.
Il messaggio elenca i tag trovati. Rimuovi un tag dal campo o dal corpo, poi salva di nuovo.

> **Nota:** La piattaforma non taglia mai i tag in silenzio al salvataggio. Mostra l'errore e mantiene il tuo testo.

## 5.12 Categoria

> **Nota:** Richiede il modulo `taxonomy`.

Una categoria è un argomento dello spazio. Ogni post ha al massimo una categoria. Il proprietario dello spazio crea le categorie nella
scheda **Impostazioni**, nella card **Categorie** (vedi [4.9](04-blogs.md#49-identità-dello-spazio-titolo-sottotitolo-descrizione-copertina-e-favicon)).

- Il selettore **Categoria** compare nella colonna di destra solo quando lo spazio ha almeno una categoria.
- La prima opzione è **Nessuna categoria**. Scegli una categoria dall'elenco per assegnarla.
- Eliminare una categoria non elimina i post. I post che la avevano non hanno più categoria.

## 5.13 Pubblicazione

> **Nota:** Richiede il modulo `publications`.

Una pubblicazione raggruppa post come capitoli, in ordine di lettura. Il selettore **Pubblicazione** nella colonna di destra assegna il post a una
pubblicazione. L'opzione **Nessuna pubblicazione** rimuove l'assegnazione. Le pubblicazioni sono descritte nel [capitolo 7](07-pages-publications-wiki.md).

## 5.14 Commenti, motori di ricerca e crawler IA per un post

> **Nota:** Il controllo **Commenti** richiede il modulo `comments`.

La colonna di destra ha tre impostazioni per il post corrente. Ogni impostazione ha un valore predefinito che segue lo spazio. Scegli un valore
per un solo post solo quando quel post deve essere diverso dallo spazio.

**Commenti**

| Opzione | Etichetta | Effetto |
| --- | --- | --- |
| Eredita | **Come lo spazio** | Il post usa la politica dei commenti dello spazio. È il valore predefinito. |
| Tutti | **Aperti** | I lettori iscritti e anonimi possono commentare. I commenti anonimi attendono nella coda di moderazione. |
| Iscritti | **Solo iscritti** | Solo i lettori iscritti possono commentare. |
| Chiusi | **Chiusi** | Nessun nuovo commento su questo post. |

Le etichette nella forma estesa sono *Aperti a tutti (richiede captcha)*, *Solo utenti iscritti* e *Chiusi*. Il captcha deve essere configurato sull'istanza.
La moderazione dei commenti è nel [capitolo 8](08-comments-and-moderation.md).

**Motori di ricerca**

| Opzione | Etichetta | Effetto |
| --- | --- | --- |
| Eredita | **Come lo spazio** | Il post segue l'impostazione dello spazio (vedi [4.6](04-blogs.md#46-visibilità-ricerca-e-crawler-ia)). |
| Consenti | **Consenti** | Il post può essere indicizzato. |
| Blocca | **Blocca** | Il post non è indicizzato. |

**Crawler IA/LLM**

| Opzione | Etichetta | Effetto |
| --- | --- | --- |
| Eredita | **Come lo spazio** | Il post segue l'impostazione dello spazio. |
| Consenti | **Consenti** | Il post è aperto ai crawler IA. |
| Blocca | **Blocca** | Il post chiede ai crawler IA di non usarlo. |

> **Nota:** Un post può solo limitare ciò che lo spazio consente. Se lo spazio blocca i motori di ricerca o i crawler IA, il post non
> può consentirli. Un post può bloccare un crawler che lo spazio consente.

> **Nota:** L'impostazione dei crawler IA chiede ai crawler di saltare il post con regole in stile `robots.txt`. Non è un blocco tecnico.

### 5.14.1 Password di lettura

Nella colonna laterale dell'editor, **Password di lettura** protegge un singolo post:

1. Scrivi una password (da 4 a 200 caratteri) e salva.
2. Per toglierla, seleziona **Rimuovi password** e salva.

Chi non è proprietario o membro dello spazio vede titolo, copertina, autore e data, poi un
modulo che chiede la password. Dopo lo sblocco il testo resta leggibile nella stessa scheda del
browser per 12 ore al massimo. Se cambi o togli la password, gli sblocchi già fatti non valgono più.

Un post protetto non mostra estratti negli elenchi e nei feed, la ricerca trova solo il suo
titolo, e le sue immagini e i suoi link non entrano nelle pagine Media e Link. La notifica della
newsletter non contiene estratti. Una traduzione creata da un post protetto ha la stessa password.

## 5.15 Stato: bozza, in revisione, pubblicato, pianificato

Ogni post ha uno di questi stati:

| Stato | Etichetta nell'interfaccia | Significato |
| --- | --- | --- |
| Bozza | **Bozza** | Il post è privato per chi scrive nello spazio. I lettori non lo vedono. |
| In revisione | **In revisione** | Il post attende un revisore o un proprietario. |
| Pubblicato | **Pubblicato** | Il post è pubblico, nei limiti della visibilità dello spazio. |
| Pianificato | **Pianificato** | Il post è pubblicato, ma la sua data di pubblicazione è nel futuro. I lettori lo vedono da quella data. |

Il controllo dello stato nella colonna di destra mostra tre scelte: **Bozza**, **In revisione** e **Pubblica ora**. Quando il post è pubblicato,
l'ultima scelta mostra **Pubblicato**. Quando il post è pianificato, mostra **Pianificato**.

### 5.15.1 Invia una bozza in revisione

1. Apri il post nell'editor.
2. Nella colonna di destra, fai clic su **In revisione** nel controllo **Stato**.

Solo una bozza può andare in revisione. Un post già in revisione o pubblicato non può andare in revisione.

### 5.15.2 Riporta un post in revisione a bozza

1. Fai clic su **Bozza** nel controllo **Stato** di un post in revisione.

Solo il proprietario dello spazio o un revisore può riportare un post a bozza. Gli altri autori ricevono il messaggio
*Serve essere proprietario del blog o revisore.*

> **Attenzione:** Fare clic su **Bozza** su un post pubblicato non lo rimuove dalla pubblicazione. La richiesta fallisce con il messaggio *Il post non è in revisione.*
> Per riportare un post pubblicato a bozza, usa **Rimuovi dalla pubblicazione** nell'elenco dei post (vedi [5.18](#518-elenco-dei-post)).

### 5.15.3 Pubblica un post

1. Fai clic su **Pubblica ora** nel controllo **Stato**.
2. Il post è pubblicato subito, con l'ora corrente come data di pubblicazione.

Il proprietario, un autore e un coautore possono pubblicare una bozza o un post in revisione. Un revisore può approvare un post in revisione.
Il messaggio per un utente che non può pubblicare è
*Serve essere proprietario/autore/co-autore, o revisore per approvare un post in revisione.*

Pubblicare un post già pubblicato non ha effetto. La richiesta riesce e il post resta com'è.

### 5.15.4 Pianifica un post

1. Fai clic su **Pianifica la pubblicazione…** sotto il controllo **Stato**. Il testo cambia in **Cambia data** quando il post è già pianificato.
2. Scegli data e ora nel campo. Il campo usa il fuso orario locale del browser.
3. Fai clic su **Pianifica** per confermare, oppure su **Annulla** per chiudere il campo.

Regole:

- L'orario più vicino che puoi scegliere è tra 5 minuti da ora.
- L'orario è salvato come istante UTC. L'etichetta **Pianificato per \<data\>** mostra la data nel tuo orario locale.
- Il post è pubblico da quel momento. Fino ad allora, i lettori non lo vedono.
- Fai clic su **Cambia data** per scegliere un altro orario. Fai clic su **Pubblica ora** per pubblicare subito.

> **Nota:** Un post pianificato ha lo stato pubblicato con una data futura. La colonna di destra lo mostra come **Pubblicato**, e l'elenco dei post
> lo mostra sotto **Pianificati**.

### 5.15.5 Rimuovi dalla pubblicazione

Usa **Rimuovi dalla pubblicazione** nelle azioni di riga dell'elenco dei post (vedi [5.18](#518-elenco-dei-post)). Il post torna a bozza.
La data di pubblicazione è rimossa. Il messaggio *Post riportato in bozza.* conferma la modifica. L'indirizzo pubblico del post smette di funzionare.

## 5.16 Salvataggio

Il salvataggio è manuale. L'editor non salva automaticamente.

- Su un post esistente, fai clic su **Salva** nell'intestazione o nella colonna di destra. Il pulsante mostra **Salvataggio…** mentre il salvataggio è in corso.
- Su un nuovo post, fai clic su **Salva**. Vedi [5.1](#51-crea-un-post).
- Il messaggio **Salvato.** compare sotto il corpo dopo un salvataggio riuscito. Le revisioni delle pagine wiki sono conservate nella scheda **Cronologia** (vedi il [capitolo 7](07-pages-publications-wiki.md)).

Il salvataggio invia tutto ciò che è nella pagina: titolo, corpo, copertina, tag, categoria, pubblicazione, note a piè di pagina e le tre impostazioni della
colonna di destra. Un campo che non hai modificato mantiene il suo valore.

> **Attenzione:** Le modifiche che non hai salvato non sono conservate. Salva prima di uscire dall'editor.

Le modifiche a un post pubblicato raggiungono i lettori dopo il salvataggio.

## 5.17 Traduzioni

Una traduzione è un post separato in un'altra lingua. Le traduzioni di un post formano un gruppo. I lettori vedono la versione nella loro lingua
quando esiste. Altrimenti vedono la lingua principale dello spazio (vedi [4.4](04-blogs.md#44-lingue)).

La scheda **Traduzioni** nella colonna di destra mostra:

- **Anche in**: le lingue in cui esiste il post. Ognuna è un link alla sua traduzione.
- Il badge con il numero di traduzioni.

Procedura per aggiungere una traduzione:

1. Apri il post nell'editor e seleziona la scheda **Traduzioni**.
2. Fai clic su **+ Aggiungi lingua**.
3. Scegli la lingua nell'elenco **Lingua…**. L'elenco mostra per primi le lingue del tuo profilo (vedi [3.6](03-profile.md#36-lingue)).
   Per usare un'altra lingua, scegli **Un'altra lingua…** e digita il suo codice di due lettere nel campo **Lingua (es. en)**.
   Sono offerte solo le lingue che il post non ha già.
4. Digita lo **Slug** e il **Titolo** della traduzione.
5. Scrivi il corpo della traduzione nell'editor.
6. Fai clic su **Crea traduzione**. La piattaforma apre il nuovo post.

Regole:

- Il codice lingua è formato da due lettere minuscole, per esempio `en` o `de`.
- Lo slug della traduzione segue le regole della [5.1.1](#511-slug-del-post). Deve essere unico nello spazio per quella lingua.
- La traduzione è creata come nuovo post. Imposta il suo stato separatamente.
- Fai clic su **Annulla** per chiudere il modulo senza creare la traduzione.

## 5.18 Elenco dei post

L'elenco dei post si trova nella scheda **Contenuti** → **Post** della dashboard dello spazio, su `/dashboard/blogs/<slug>`. Un elenco di tutti i post di tutti i tuoi spazi
si trova su `/dashboard/post`.

Filtri:

| Filtro | Etichetta | Mostra |
| --- | --- | --- |
| Tutti | **Tutti** | Ogni post. |
| Bozze | **Bozze** | I post in bozza. |
| In revisione | **In revisione** | I post in attesa di revisione. |
| Pianificati | **Pianificati** | I post pubblicati con una data futura. |
| Pubblicati | **Pubblicati** | I post pubblicati. |

Ogni riga mostra il titolo, la data, lo stato e le azioni di riga:

| Azione | Etichetta | Mostrata quando | Effetto |
| --- | --- | --- | --- |
| Visualizza | **Visualizza ↗** | Il post è pubblicato. | Apre la pagina pubblica del post. |
| Pubblica | **Pubblica** | Il post è una bozza e puoi scrivere nello spazio. | Pubblica subito il post. |
| Modifica | **Modifica** | Sempre. | Apre l'editor. |
| Rimuovi dalla pubblicazione | **Rimuovi dalla pubblicazione** | Il post è pubblicato. | Riporta il post a bozza. |
| Elimina | **Elimina** | Sempre. | Elimina il post (vedi [5.19](#519-elimina-un-post)). |

Il pulsante **Nuovo post** apre il modulo di [5.1](#51-crea-un-post). Quando lo spazio non ha post, l'elenco mostra il titolo **Ancora nessun post**
e il testo *Il primo post di questo spazio attende di essere scritto.*

> **Nota:** Le azioni di riga hanno l'etichetta **Azioni sul post** per gli screen reader. Il filtro senza risultati mostra *Nessun post in questa vista.*

## 5.19 Elimina un post

L'eliminazione di un post è definitiva. Il post, i suoi commenti, le sue note a piè di pagina e i suoi frammenti sono rimossi. Anche i tag e i
media e i link citati sono rimossi dal post. Le immagini nella libreria dei media non sono rimosse da questa azione.

Procedura:

1. Nell'elenco dei post, fai clic su **Elimina** nella riga del post. Si apre la finestra **Eliminare questo post?**.
2. Digita lo slug del post nel campo della finestra.
3. Fai clic su **Elimina definitivamente**.

> **Attenzione:** Non c'è un periodo di tolleranza né un ripristino per un post eliminato. Esporta lo spazio prima se ti serve una copia (vedi [4.11](04-blogs.md#411-zona-pericolosa)).

Solo il proprietario, un autore o un coautore può eliminare un post.

## 5.20 Problemi con la scrittura dei post

| Messaggio o sintomo | Causa e soluzione |
| --- | --- |
| *'\<slug\>' è riservato dal frontend (bibliografia/mappa/media/link/pagina) e non può essere usato come slug di un post.* | Lo slug è un percorso riservato. Scegline un altro. |
| *Lo slug del post può contenere solo lettere, cifre e i caratteri . _ ~ - (max 255).* | Lo slug contiene un carattere non ammesso, oppure è troppo lungo. |
| *Tag non valido: ...* | Un tag contiene un carattere non ammesso, oppure supera i 30 caratteri. Usa lettere minuscole, cifre e trattini singoli. |
| *Massimo 5 tag per post ...* | Il post ha più di 5 tag, contando gli hashtag. Rimuovi un tag o un hashtag. |
| *Una galleria può contenere al massimo 10 immagini ...* | Un blocco galleria ha più di 10 immagini. Dividilo in due gallerie. |
| *Categorie non valide: ...* | Una categoria di avviso sul contenuto non è uno dei quattro valori ammessi. |
| *Solo una bozza può essere mandata in revisione.* | Il post non è una bozza. Solo una bozza può andare in revisione. |
| *Il post non è in revisione.* | Hai provato a riportare un post a bozza, ma non è in revisione. Per un post pubblicato usa **Rimuovi dalla pubblicazione**. |
| *Il post non è pubblicato.* | Hai provato a rimuovere dalla pubblicazione un post che non è pubblicato. |
| *Serve essere proprietario del blog o revisore.* | Hai provato a riportare a bozza un post in revisione senza il ruolo di proprietario o revisore. |
| *Serve essere proprietario/autore/co-autore, o revisore per approvare un post in revisione.* | Non hai il ruolo per pubblicare. Chiedi a un proprietario, un autore o un coautore. |
| Il modulo resta aperto dopo **Salva** su un nuovo post, e compare un errore | Un passaggio dopo la creazione non è riuscito. La bozza esiste già. Apri l'elenco dei post, verifica che la bozza ci sia e modificala invece di creare di nuovo il post. |
| Le modifiche sono sparite dopo che ho lasciato la pagina | Il post non era stato salvato. Fai clic su **Salva** prima di uscire dall'editor. |
| L'immagine è sfocata e non la vedo | L'immagine ha un avviso sul contenuto. Fai clic sull'immagine per mostrarla, oppure rimuovi l'avviso nella finestra se è sbagliato. |
| L'anteprima non mostra le ultime modifiche | L'anteprima mostra l'ultima versione salvata. Fai clic su **Salva** e apri di nuovo **Anteprima ↗**. |
| Il link di anteprima dà "pagina non trovata" | Il link vale 2 ore. Apri di nuovo **Anteprima ↗** dall'editor per averne uno nuovo. |

---

[Precedente: 4. Blog](04-blogs.md) · [Indice](../README.md) · [Successivo: 6. Media e riferimenti](06-media-and-references.md)
