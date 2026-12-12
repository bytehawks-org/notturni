# 6. Media e riferimenti

Questo capitolo riguarda i file che usi nei post e gli elenchi che la piattaforma costruisce dai tuoi testi:
la **libreria dei media** (immagini), la **bibliografia** (note a piè di pagina) e l'indice dei **link** (URL citati nei
tuoi post). Tratta anche le pagine pubbliche che i lettori usano per sfogliare questi elenchi.

La scrittura dei post che usano questi file è nel [capitolo 5](05-writing-posts.md). Le pagine statiche, le
pubblicazioni e le pagine wiki sono nel [capitolo 7](07-pages-publications-wiki.md). I commenti sono nel
[capitolo 8](08-comments-and-moderation.md).

> **Nota:** Gli elenchi sono costruiti a partire dal testo dei tuoi post. Non li gestisci a mano. Una voce della libreria,
> una nota o un link compaiono quando un post li cita, e scompaiono quando nessun post li cita più.

<!-- SCREENSHOT: Libreria dei media /dashboard/media con il sottotitolo che mostra il numero di file, i filtri Tutti, Non usate, Senza alt e Con avviso, e la griglia delle schede immagine con i relativi badge -->
<!-- ![Libreria dei media con filtri e badge](../../images/it/06-media-and-references-1.png) -->

## Indice

- [6.1 Dove si trovano i tuoi media](#61-dove-si-trovano-i-tuoi-media)
- [6.2 Carica immagine](#62-carica-immagine)
- [6.3 Trova immagini](#63-trova-immagini)
- [6.4 Dettagli immagine: titolo, testo alternativo, didascalia e avviso](#64-dettagli-immagine-titolo-testo-alternativo-didascalia-e-avviso)
- [6.5 Tag immagine](#65-tag-immagine)
- [6.6 Copia URL o Markdown](#66-copia-url-o-markdown)
- [6.7 Modifica immagine: ruota, rifletti e ritaglia](#67-modifica-immagine-ruota-rifletti-e-ritaglia)
- [6.8 Importa le immagini già citate nei post](#68-importa-le-immagini-già-citate-nei-post)
- [6.9 Elimina immagini](#69-elimina-immagini)
- [6.10 Limiti di archiviazione ed elaborazione delle immagini](#610-limiti-di-archiviazione-ed-elaborazione-delle-immagini)
- [6.11 Bibliografia: note a piè di pagina in tutti i post](#611-bibliografia-note-a-piè-di-pagina-in-tutti-i-post)
- [6.12 Link: URL citati nei post](#612-link-url-citati-nei-post)
- [6.13 Anteprime dei link](#613-anteprime-dei-link)
- [6.14 Pagine pubbliche di media, bibliografia e link](#614-pagine-pubbliche-di-media-bibliografia-e-link)
- [6.15 Problemi con media e riferimenti](#615-problemi-con-media-e-riferimenti)

## 6.1 Dove si trovano i tuoi media

Ogni spazio ha una propria libreria dei media. I file di uno spazio non sono condivisi con altri spazi. Puoi vedere la libreria in due punti:

| Punto | Indirizzo | Cosa mostra |
| --- | --- | --- |
| Scheda Media di uno spazio | `/dashboard/blogs/<slug>` con la scheda **Media** | La libreria di quello spazio. La scheda è visibile agli autori. Non è visibile ai lettori e ai revisori. |
| Tutti i miei media | `/dashboard/media` | Le immagini di tutti i tuoi spazi in un unico elenco. Ogni file mostra lo spazio a cui appartiene. |

Il sottotitolo della pagina dice *N file da tutti i tuoi spazi.* Una libreria vuota mostra il titolo **Nessuna immagine** e il testo
*Le immagini caricate nei tuoi spazi compariranno qui.* In uno spazio, lo stato vuoto dice *Carica un'immagine o importa quelle già citate nei post.*

La libreria salva i file nello storage dell'istanza. Il testo della libreria dice *Immagini caricate dall'editor o qui, salvate nello storage
dell'istanza (compatibile S3 o locale).*

> **Nota:** Puoi caricare in uno spazio quando ne sei autore. In `/dashboard/media`, il selettore **Carica in** sceglie lo spazio
> quando scrivi in più di uno. Gli spazi in sola lettura compaiono nell'elenco, ma non puoi cambiarne i file.

## 6.2 Carica immagine

Puoi caricare un'immagine dalla libreria, oppure dalla finestra immagine dell'editor dei post (vedi [5.5](05-writing-posts.md#55-immagini)).
Entrambi i modi salvano il file nella libreria dello spazio.

Procedura dalla libreria:

1. Apri la scheda **Media** dello spazio, oppure `/dashboard/media`.
2. Fai clic su **Carica**. In `/dashboard/media`, scegli prima lo spazio in **Carica in** se ne hai più di uno.
3. Scegli il file nel selettore dei file. Il selettore accetta file PNG, JPEG, WebP e GIF.
4. Lascia deselezionata la casella **Conserva originale**, a meno che non ti serva il file esattamente com'è (vedi la tabella sotto).
5. Il messaggio *Immagine caricata* conferma il caricamento. Il nuovo file compare nell'elenco.

Regole di caricamento:

| Regola | Valore |
| --- | --- |
| Formati accettati | PNG (`image/png`), JPEG (`image/jpeg`), WebP (`image/webp`) e GIF (`image/gif`). La piattaforma controlla il contenuto del file, non solo il nome. |
| Dimensione massima per file | 25 MiB (**Massimo 25 MiB per immagine.**). |
| Pixel massimi | 60 megapixel. Un'immagine più grande è rifiutata con un errore 400. |
| Conserva originale | Disattivo per impostazione predefinita. Vedi sotto. |
| Quota dello spazio | Impostata dall'amministratore della piattaforma. Un file che la supera è rifiutato. Vedi [6.10](#610-limiti-di-archiviazione-ed-elaborazione-delle-immagini). |

**Conserva originale** controlla cosa fa la piattaforma con il file:

- **Disattivo** (predefinito): la piattaforma rimuove i metadati dell'immagine, compresa la posizione GPS. Ridimensiona anche un'immagine
  il cui lato più lungo supera i 2500 px, portandola a 2500 px.
- **Attivo**: la piattaforma salva il file così com'è, con i suoi metadati e la sua dimensione.

> **Suggerimento:** Mantieni l'impostazione predefinita per le foto scattate con il telefono. La posizione GPS di una foto è un dato personale,
> e l'impostazione predefinita la rimuove.

Il testo nella finestra dice *Senza questa opzione, i metadati (compresa la posizione GPS) vengono rimossi e le immagini più grandi di 2500 px sul lato lungo vengono ridimensionate.*

### 6.2.1 Controllo automatico del contenuto

> **Nota:** Richiede il modulo `image_moderation`.

Ogni caricamento esegue sul server un classificatore automatico. Il classificatore segna un'immagine come sensibile quando trova nudità o contenuti
sensibili. Il risultato compare nei dettagli dell'immagine, nel campo **Moderazione automatica** (**segnalata** oppure **ok**). Il testo sotto dice
*l'immagine non lascia mai il server*: il classificatore gira dentro la piattaforma.

> **Attenzione:** Il controllo automatico è un aiuto per l'autore. Non è una barriera di sicurezza legale. Leggi ogni immagine prima di pubblicarla e
> imposta tu l'avviso sul contenuto quando il classificatore non lo rileva (vedi [6.4](#64-dettagli-immagine-titolo-testo-alternativo-didascalia-e-avviso)).

Se il classificatore non risponde in tempo, il caricamento riesce comunque e l'immagine è segnata come **ok**. Il segno **ok** non prova che l'immagine sia sicura.

## 6.3 Trova immagini

La libreria ha tre modi per restringere l'elenco. Funzionano insieme.

**Ricerca e ordinamento**

| Controllo | Etichetta | Effetto |
| --- | --- | --- |
| Ricerca | **Cerca** (segnaposto *Titolo, testo alternativo o nome file*) | Cerca nel titolo, nel testo alternativo e nel nome del file. |
| Ordinamento | **Ordina** | **Più recenti** (predefinito), **Più vecchie**, **Più grandi** o **Più piccole**. |
| Spazio | **Blog** (solo in `/dashboard/media`) | **Tutti i blog** oppure uno dei tuoi spazi. |
| Periodo | **Anno** e **Mese** | Filtra per data del primo utilizzo: la data del primo post pubblicato che usa l'immagine. Un'immagine che nessun post pubblicato usa viene filtrata con la data di caricamento. |

La card mostra la data come *Usata `<data>`* quando l'immagine è in uso, e come *Caricata `<data>`* negli altri casi.

**Filtri** (chip sopra la griglia, etichetta **Filtra i media**):

| Filtro | Etichetta | Mostra |
| --- | --- | --- |
| Tutti | **Tutte** | Ogni immagine. |
| Non usate | **Non usate** | Immagini che nessun post, pagina, commento o altro elemento usa. Ogni scheda mostra la nota **Non usata in nessun post** nei dettagli. |
| Senza alt | **Senza alt** | Immagini senza testo alternativo. |
| Con avviso | **Con avviso** | Immagini con un avviso sul contenuto, impostato da te o dal classificatore. |

Il conteggio del sottotitolo non cambia quando filtri. I filtri cambiano solo le schede che vedi.

Ogni scheda mostra dei badge:

| Badge | Etichetta | Significato |
| --- | --- | --- |
| Senza alt | **Senza alt** | L'immagine non ha testo alternativo. |
| Non usata | **Non usata** | Nessun elemento usa l'immagine. |
| In uso | **In uso** | Almeno un elemento usa l'immagine. L'immagine non può essere eliminata. |
| Sensibile | **Sensibile** | L'immagine ha un avviso sul contenuto. |

Selezione di più immagini: ogni scheda ha una casella con l'etichetta *Seleziona \<nome\>*. Quando selezioni dei file, la barra mostra **N selezionate**, con
i pulsanti **Seleziona non usate**, **Deseleziona tutto** ed **Elimina selezionate (N)**. Ogni cambio di ricerca, filtro, spazio, ordinamento o pagina
cancella la selezione.

## 6.4 Dettagli immagine: titolo, testo alternativo, didascalia e avviso

Fai clic su una scheda per aprire il pannello dei dettagli. Gli autori possono cambiare questi campi. I lettori vedono solo i campi che mostrano le pagine pubbliche.

| Campo | Etichetta | Regola | Dove è usato |
| --- | --- | --- | --- |
| Titolo | **Titolo** (segnaposto *Facoltativo, mostrato nella libreria*) | Facoltativo. Massimo 200 caratteri. | Mostrato nella libreria. La libreria mostra il testo alternativo quando il titolo è vuoto. |
| Testo alternativo | **Testo alternativo** (obbligatorio) | Mostrato con l'indicazione **obbligatorio**. | Descrive l'immagine per i lettori che non la possono vedere. I post mantengono il testo alternativo scritto nel loro Markdown. |
| Didascalia | **Didascalia** (segnaposto *Facoltativa, mostrata sotto l'immagine*) | Facoltativa. | Mostrata sotto l'immagine nelle pagine pubbliche dove compare. |
| Avviso sul contenuto | **Avviso sul contenuto** | **Nessuno**, oppure uno o più tra **Suggestivo**, **Nudità**, **Esplicito** e **Contenuto sensibile**. | Sfoca l'immagine nelle pagine pubbliche. |
| Tag | **Tag** | Vedi [6.5](#65-tag-immagine). | Usati nella libreria e nell'indice dei link. |

Procedura:

1. Fai clic sulla scheda dell'immagine.
2. Cambia i campi nel pannello dei dettagli.
3. Fai clic su **Salva**. Il messaggio *Dettagli salvati* conferma il salvataggio.

> **Nota:** Il valore della libreria è il predefinito per gli usi futuri dell'immagine. Un post che usa già l'immagine mantiene il testo alternativo e
> l'avviso scritti nel proprio Markdown. Per cambiarli in quel post, modifica il post (vedi [5.5](05-writing-posts.md#55-immagini)).

> **Nota:** Il campo del testo alternativo è indicato come obbligatorio nell'interfaccia. Compilalo per ogni immagine che i lettori devono capire.

Il pannello dei dettagli mostra anche questi dati:

| Voce | Etichetta | Contenuto |
| --- | --- | --- |
| Uso | **Usata in** | Gli elementi che usano l'immagine, con il loro tipo e il link. I tipi includono **Post**, **Copertina del post**, **Revisione**, **Copertina del blog**, **Pagina**, **Pubblicazione**, **Nota**, **Commento**, **Newsletter**, **Documento legale**, **Testo del sito**, **Avatar** e **Profilo**. |
| Blog | **Blog** | Lo spazio che possiede il file. |
| Primo utilizzo | **Primo utilizzo** | La data del primo post pubblicato che usa l'immagine. Compare solo se l'immagine è in uso. |
| Caricata | **Caricata** | La data del caricamento. |
| Dimensione | **Dimensione** | La dimensione del file salvato. |
| Moderazione automatica | **Moderazione automatica** | **segnalata** oppure **ok**. |
| Segnalazione manuale | **Le immagini sono segnate come sensibili manualmente dall'autore.** | Spiega che l'avviso è impostato da te. |

## 6.5 Tag immagine

I tag delle immagini raggruppano le immagini per argomento. Sono separati dai tag dei post.

Regole:

- Un'immagine ha fino a **5 tag** propri.
- Un tag usa lettere senza accenti, cifre e trattini, con un massimo di **30 caratteri**. Il suggerimento del campo dice *Facoltativi, fino a 5: lettere senza accenti, cifre e trattini, massimo 30 caratteri. Premi Invio o virgola per aggiungere.*
- Premi **Invio** o il tasto virgola per aggiungere un tag. Fai clic sulla **×** di un tag, con etichetta *Rimuovi il tag \<nome\>*, per rimuoverlo.
- Il campo mostra *Raggiunto il limite di 5 tag* quando l'immagine ha 5 tag. Rimuovine uno per aggiungerne un altro.
- La sezione **Tag dei post che la usano (sola lettura)** elenca i tag che hanno i post che usano l'immagine. Non puoi cambiarli qui. Cambiano quando cambi i post.

## 6.6 Copia URL o Markdown

Il pannello dei dettagli ha due pulsanti:

| Pulsante | Etichetta | Risultato |
| --- | --- | --- |
| **Copia URL** | **Copia URL** | Copia l'indirizzo pubblico del file. Una conferma dice *URL copiato*. |
| **Copia Markdown** | **Copia Markdown** | Copia la riga Markdown dell'immagine, per esempio `![Testo alternativo](<indirizzo>)`. Una conferma dice *Markdown copiato*. |

> **Attenzione:** **Copia Markdown** non aggiunge l'avviso sul contenuto. Se l'immagine è sensibile, aggiungi tu l'avviso nell'editor
> (vedi [5.7](05-writing-posts.md#57-avvisi-sul-contenuto-per-immagini-e-copertine)), oppure inserisci l'immagine dalla libreria con **Immagine** nell'editor.
> Se la copia non riesce, compare il messaggio *Copia non riuscita*.

## 6.7 Modifica immagine: ruota, rifletti e ritaglia

L'editor delle immagini crea una **nuova copia** di un'immagine. Il file originale non cambia. Aprilo con il pulsante **Modifica immagine** nel pannello dei dettagli.

> **Nota:** Si possono modificare solo immagini PNG, JPEG e WebP. Le immagini GIF e le immagini importate senza un file salvato non si possono modificare.

L'editor ha questi controlli:

| Controllo | Etichetta | Effetto |
| --- | --- | --- |
| Ruota | **Ruota a sinistra**, **Ruota a destra** | Ruota l'immagine di 90 gradi. |
| Rifletti | **Rifletti in orizzontale**, **Rifletti in verticale** | Specchia l'immagine. Il pulsante resta premuto mentre la riflessione è attiva. |
| Ritaglia | **Ritaglio** con i chip **Nessun ritaglio**, **Libero**, **1:1**, **4:3**, **16:9** e **21:9** | Imposta la forma dell'area di ritaglio. **Nessun ritaglio** mantiene l'immagine intera. Scegliere una forma diversa da **Nessun ritaglio** mostra l'area di ritaglio. |
| Salva | **Salva copia** | Salva la nuova copia. Il testo **Salvataggio…** compare durante il salvataggio. |
| Annulla | **Annulla** | Chiude l'editor senza salvare. |

Uso da tastiera per il ritaglio: porta il focus sull'area di ritaglio o su una delle sue maniglie, poi usa i tasti freccia.

Cosa fa la piattaforma con una copia modificata:

- L'ordine è: orientamento EXIF, rotazione, riflessioni, poi ritaglio.
- La copia mantiene il formato del file di origine.
- La copia non ha metadati EXIF o GPS.
- Il lato più lungo della copia è al massimo 2500 px.
- La copia ottiene una voce propria nella libreria. Testo alternativo, titolo, didascalia e avviso sul contenuto sono copiati dall'origine.
- La copia è un'immagine sensibile quando lo è l'origine, oppure quando il classificatore segnala la copia.
- I file JPEG modificati sono salvati con qualità 88, i WebP con qualità 90, e i PNG senza perdita. Un WebP senza perdita diventa con perdita. Il profilo colore di un file WebP va perso.
- Per salvare serve almeno una modifica. Un salvataggio senza modifiche è rifiutato.
- Il ritaglio deve restare dentro l'immagine.

Errori nella modifica:

| Messaggio o stato | Causa |
| --- | --- |
| L'immagine non può essere caricata. | Il file manca o non può essere letto. |
| 400 per una GIF, un WebP animato o un APNG | Questi formati non si possono modificare. |
| 400 per un'immagine oltre 60 megapixel | L'immagine è troppo grande per essere modificata. |
| 400 per una copia oltre 25 MiB | Il file modificato sarebbe troppo grande. |
| 413 | È raggiunta la quota dello spazio (vedi [6.10](#610-limiti-di-archiviazione-ed-elaborazione-delle-immagini)). |

**Usa come copertina**: anche la copia di un'immagine può diventare la copertina dello spazio. Si fa dalla card **Immagine di copertina** nella scheda **Impostazioni**
dello spazio. L'editor della copertina dice *Il salvataggio crea una nuova copia e la imposta come copertina. L'originale non cambia.* Solo il proprietario può impostare la copertina
(vedi [4.9](04-blogs.md#49-identità-dello-spazio-titolo-sottotitolo-descrizione-copertina-e-favicon)).

## 6.8 Importa le immagini già citate nei post

Alcune immagini sono citate nei post ma non sono nella libreria. Succede per gli spazi creati prima che esistesse la libreria.

1. Apri la scheda **Media** dello spazio.
2. Fai clic su **Importa dai post**. Il messaggio *Immagini dei post importate* conferma l'importazione.

L'importazione aggiunge queste immagini alla libreria. La loro dimensione risulta zero e non hanno un caricatore. Eseguire di nuovo l'importazione non aggiunge nulla di nuovo.

> **Nota:** Un'immagine importata non ha un file salvato nella libreria. Non puoi modificarla. Puoi comunque cambiare titolo, testo alternativo, didascalia, avviso e tag.

## 6.9 Elimina immagini

Puoi eliminare un'immagine solo quando nessun elemento la usa. La piattaforma controlla questi elementi:

- Un post, una copertina di post, una pagina o una revisione.
- Un commento.
- Una campagna di newsletter.
- Un documento legale, un testo di branding o un testo del sito.
- Un profilo o un avatar.
- La copertina dello spazio.
- Qualsiasi riferimento in uno spazio che non possiedi. Un riferimento in qualsiasi spazio blocca l'eliminazione.

Un'immagine usata mostra il badge **In uso**. La sua azione **Elimina** è disabilitata, con il testo *In uso: rimuovi prima i riferimenti*.

### 6.9.1 Elimina una immagine

1. Apri il pannello dei dettagli dell'immagine.
2. Fai clic su **Elimina**.
3. Conferma nella finestra. Il testo dice *Eliminare questa immagine? Non è reversibile.*

Se l'immagine è in uso, compare il messaggio *In uso: rimuovila prima dal contenuto*. Rimuovi l'immagine dai post, dalle pagine o dagli altri elementi, poi eliminala.
Il messaggio *Immagine eliminata* conferma l'eliminazione.

### 6.9.2 Elimina più immagini non usate

1. Seleziona le immagini. Usa **Seleziona non usate** per selezionare tutte le immagini non usate della pagina, oppure selezionale una per una.
2. Fai clic su **Elimina selezionate (N)**.
3. Conferma. Il testo dice *Eliminare N file non usati? Non è reversibile.*

La piattaforma elimina al massimo **100 immagini** in una richiesta. Le immagini in uso non vengono eliminate. La riga del risultato dice *N eliminate, M non eliminate.* I file bloccati
sono elencati con il motivo, **in uso** oppure **non trovato**.

> **Attenzione:** Un'eliminazione rimuove il file dallo storage. Non si può annullare.

> **Nota:** Il controllo dei riferimenti cerca l'indirizzo dell'immagine come testo dentro i post. Un indirizzo esterno che contiene l'indirizzo
> della tua immagine blocca l'eliminazione. Un indirizzo in forma con codifica percentuale non è trovato dal controllo.

## 6.10 Limiti di archiviazione ed elaborazione delle immagini

**Quota dello spazio.** L'amministratore della piattaforma può impostare uno spazio massimo di archiviazione per ogni spazio. Il totale dei file dello spazio, comprese
le copie ridimensionate, deve restare sotto questo limite. Quando un caricamento lo supererebbe, la piattaforma rifiuta il caricamento con il messaggio
*Spazio massimo per questo blog superato (N MB).* Se l'amministratore non ha impostato un limite, non c'è alcun controllo di quota.

**Copie responsive.** Per i file PNG, JPEG e WebP, la piattaforma crea per i lettori copie WebP più piccole, al 100 %, 75 %, 50 % e 25 % della
dimensione salvata. Una copia più stretta di 320 px non viene creata. Le copie contano nella quota dello spazio. Eliminare un'immagine elimina anche le sue copie.
I file GIF e le immagini animate non hanno copie.

**Metadati.** I caricamenti senza **Conserva originale** perdono i metadati. L'orientamento dell'immagine è applicato ai pixel prima che i metadati siano rimossi.

## 6.11 Bibliografia: note a piè di pagina in tutti i post

> **Nota:** Richiede il modulo `notes`.

La bibliografia raccoglie le note a piè di pagina dei tuoi post. Una nota è scritta una volta in un post (vedi [5.9](05-writing-posts.md#59-note-a-piè-di-pagina)).
La bibliografia mostra ogni nota distinta una sola volta, con i post che la citano.

Regole del raggruppamento:

- Le note con lo stesso testo sono una sola voce. Il confronto ignora maiuscole e minuscole e spazi in più.
- Ogni voce elenca le **citazioni**: i post che usano la nota. L'etichetta **Citata in** introduce l'elenco.
- Le voci sono ordinate per data del primo post che le cita, dal più recente.
- I campi bibliografici della nota sono mostrati nella voce: autore, titolo, editore, anno, pagina, ISBN, DOI (come link) e tipo.

Le etichette dei tipi sono **Libro**, **Articolo**, **Web** e **Nota dell'autore**.

### 6.11.1 La bibliografia di uno spazio

Apri `/<slug dello spazio>/bibliografia` (la voce **Bibliografia** del menu pubblico dello spazio). I lettori vedono la bibliografia dei post pubblicati dello spazio.

In questa pagina:

- **Filtra per tipo** elenca **Tutte · N** e un filtro per ogni tipo usato dallo spazio. Ogni filtro mostra il numero di note di quel tipo.
- **Ordinamento** ha **Ordine di citazione** (predefinito) e **Più citate**.
- **Ricerca e filtri** permette ai lettori di cercare per testo, anno e mese.
- La pagina mostra 20 voci alla volta, con paginazione.

Il titolo e la descrizione della pagina dicono *N note in N post, senza duplicati.*

### 6.11.2 La tua bibliografia in tutti gli spazi

Apri `/dashboard/bibliografia`. Elenca le note di tutti i tuoi spazi, con i filtri di ricerca, anno e mese e la paginazione delle altre pagine d'archivio.
Questo elenco comprende anche le note delle tue bozze. Una citazione da una bozza non ha una data di pubblicazione finché il post non è pubblicato.

Il titolo della pagina è **Bibliografia**. Il sottotitolo dice *Ogni nota di tutti i post dei tuoi spazi, senza duplicati.* Un elenco vuoto dice *Nessuna nota*.

## 6.12 Link: URL citati nei post

L'indice dei link raccoglie gli indirizzi web che compaiono nei tuoi post, come link nel testo. Ogni indirizzo è elencato una sola volta, con i post che lo citano.

Regole del raggruppamento:

- I link sono raggruppati per **sito**: il nome dell'host dell'indirizzo. Per esempio, tutti i link a `example.com` formano un solo gruppo.
- Nella pagina, i gruppi con più link compaiono per primi.
- Ogni link mostra il suo testo e i post che lo citano.
- Le immagini e i segni delle note a piè di pagina non sono link in questo indice.

### 6.12.1 I link di uno spazio

Apri `/<slug dello spazio>/link` (la voce **Link** del menu pubblico dello spazio). I lettori vedono i link dei post pubblicati.

In questa pagina:

- **Indice dei siti** elenca i siti dello spazio.
- Ogni gruppo di sito elenca i suoi link. Ogni link mostra le sue citazioni.
- **Ricerca e filtri** permette ai lettori di cercare per indirizzo, testo del link e titolo del post, e di filtrare per anno e mese.
- La pagina mostra 20 link alla volta, raggruppati per sito, con paginazione.

Il sottotitolo dice *Ogni URL condiviso nei post, raggruppato per sito. Le anteprime sono recuperate una sola volta dal server; il tuo browser non contatta mai il terzo.*

### 6.12.2 I tuoi link in tutti gli spazi

Apri `/dashboard/link`. Elenca i link di tutti i tuoi spazi, raggruppati per sito. L'elenco comprende anche i link delle tue bozze.
Il sottotitolo dice *Ogni URL citato nei post di tutti i tuoi spazi, raggruppato per sito.* Un elenco vuoto dice *Nessun link*.

## 6.13 Anteprime dei link

> **Nota:** Richiede il modulo `link_preview`.

Un'anteprima del link è la scheda che mostra il titolo e l'immagine di una pagina web. L'editor aggiunge una scheda quando incolli un solo indirizzo su una riga da solo
(vedi [5.4.2](05-writing-posts.md#542-scheda-di-anteprima-del-link)). Gli stessi dati compaiono anche nella pagina pubblica del post.

Come la piattaforma carica un'anteprima:

- La piattaforma recupera la pagina una sola volta per ogni indirizzo, sul server. Il tuo browser e quelli dei lettori non contattano il terzo.
- I dati provengono dai tag Open Graph della pagina. Per YouTube, la piattaforma usa i dati oEmbed.
- La piattaforma conserva un'anteprima per una settimana. Poi controlla di nuovo la pagina.
- Un controllo fallito (host non raggiungibile, pagina non HTML, nessun tag) è conservato per 6 ore. Così si evitano tentativi ripetuti verso un host che non risponde.
- Un recupero in tempo reale scade dopo 8 secondi. Legge al massimo 3 MiB di HTML e non segue i reindirizzamenti.
- La piattaforma conserva l'anteprima di un indirizzo per tutti i post che lo citano. Due post con lo stesso indirizzo generano una sola richiesta.

> **Nota:** Un'anteprima mostra i dati della pagina esterna al momento dell'ultimo controllo. Una modifica nella pagina esterna compare alla scadenza della cache.

## 6.14 Pagine pubbliche di media, bibliografia e link

I lettori sfogliano gli elenchi pubblici di uno spazio a questi indirizzi:

| Pagina | Indirizzo | Contenuto |
| --- | --- | --- |
| Media | `/<slug dello spazio>/media` | Immagini dei post pubblicati. |
| Bibliografia | `/<slug dello spazio>/bibliografia` | Note a piè di pagina dei post pubblicati (vedi [6.11.1](#6111-la-bibliografia-di-uno-spazio)). |
| Link | `/<slug dello spazio>/link` | Link dei post pubblicati (vedi [6.12.1](#6121-i-link-di-uno-spazio)). |

Solo i post pubblicati alimentano queste pagine. Un post in bozza o in revisione non aggiunge nulla.

Il proprietario può disattivare ogni pagina nella card **Funzionalità** dello spazio (vedi [4.12](04-blogs.md#412-funzionalità-e-politica-dei-commenti)). Una pagina disattivata risponde *non trovata*.

Nelle pagine di bibliografia, link e media, la ricerca e i filtri sono nella sezione **Ricerca e filtri**. La sezione si apre da sola quando un filtro è attivo. Il selettore **Vista** della pagina media resta fuori dalla sezione.

### 6.14.1 Pagina pubblica dei media

Il titolo della pagina è **Media**. Il sottotitolo dice *N immagini citate nei post pubblicati. Ogni immagine ha il suo testo alternativo; le immagini segnalate restano sfocate finché non scegli di mostrarle.*

- **Vista** sceglie **Griglia** (predefinito) oppure **Per post**. **Per post** raggruppa le immagini sotto il post che le cita.
- Un'immagine sensibile è sfocata. Il lettore seleziona **Mostra immagine sensibile** per vederla. La sovrapposizione mostra la categoria dell'avviso.
- **Ingrandisci** apre un'immagine a grandezza piena.
- La pagina mostra *Nessuna immagine per ora.* quando nessun post pubblicato ha un'immagine.

> **Nota:** La pagina dei media si basa sullo stesso avviso del post. Un'immagine che segni come sensibile nella libreria è sfocata anche qui.

### 6.14.2 Pagine pubbliche di bibliografia e link

I filtri e la ricerca funzionano come descritto in [6.11.1](#6111-la-bibliografia-di-uno-spazio) e [6.12.1](#6121-i-link-di-uno-spazio).
La pagina mostra *Nessun risultato per i filtri attivi.* quando un filtro non restituisce risultati.

## 6.15 Problemi con media e riferimenti

| Messaggio o sintomo | Causa e soluzione |
| --- | --- |
| *Spazio massimo per questo blog superato (N MB).* | È raggiunta la quota dello spazio. Elimina le immagini non usate, oppure chiedi all'amministratore della piattaforma di aumentare il limite. |
| 413 durante il caricamento | Stessa causa di sopra. |
| *Caricamento dell'immagine non riuscito.* | Il caricamento è fallito. Controlla il formato (PNG, JPEG, WebP o GIF), la dimensione (al massimo 25 MiB) e il numero di pixel (al massimo 60 megapixel). Riprova. |
| *In uso: rimuovi prima i riferimenti* | Un elemento usa l'immagine. Trova l'elemento in **Usata in** e rimuovi l'immagine da lì. Poi elimina l'immagine. |
| L'eliminazione multipla riporta *N non eliminate* | Le immagini selezionate sono in uso oppure non trovate. Il risultato indica il motivo per ogni file bloccato. |
| *L'immagine non può essere caricata.* nell'editor | L'editor non riesce a leggere il file dell'immagine. Inserisci di nuovo l'immagine dalla libreria dei media. |
| L'immagine non è sfocata in un post | Imposta l'avviso sul contenuto dell'immagine nel post (vedi [5.7](05-writing-posts.md#57-avvisi-sul-contenuto-per-immagini-e-copertine)). |
| Una nuova nota o un nuovo link non compare nella pagina della bibliografia o dei link | Il post non è pubblicato. I lettori vedono solo i post pubblicati. |
| Un'anteprima del link manca oppure mostra solo l'indirizzo | La pagina non si è potuta leggere, oppure l'ultimo controllo è fallito. La piattaforma riprova dopo 6 ore. |

---

[Precedente: 5. Scrivere post](05-writing-posts.md) · [Indice](../README.md) · [Successivo: 7. Pagine, pubblicazioni e wiki](07-pages-publications-wiki.md)
