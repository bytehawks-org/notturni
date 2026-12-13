# 4. Blog

Uno **spazio** è una raccolta di post con un proprio indirizzo, nome, aspetto e membri. L'interfaccia lo
chiama **spazio** nella maggior parte dei punti (**I miei spazi**, **Nuovo spazio**). Alcune etichette e il
codice lo chiamano *blog*. Questo capitolo usa **spazio** per l'oggetto del prodotto e mantiene le etichette
come le mostra l'interfaccia.

Questo capitolo spiega come creare uno spazio, quali nomi e limiti si applicano e come configurarlo: identità,
lingue, visibilità, aspetto, funzionalità, collaboratori ed eliminazione. La scrittura dei post è nel
[capitolo 5](05-writing-posts.md). I commenti e la moderazione sono nel [capitolo 8](08-comments-and-moderation.md).
La newsletter è nel [capitolo 9](09-newsletter.md).

<!-- SCREENSHOT: Pagina I miei spazi su /dashboard con il modulo Nuovo spazio aperto, con i campi Slug, Titolo, Sottotitolo, Nome predefinito dell'autore, Tipo di spazio e Visibilità, e il contatore "N su 5 disponibili" -->
<!-- ![Pagina I miei spazi con il modulo del nuovo spazio](../../images/it/04-blogs-1.png) -->

## Indice

- [4.1 Crea uno spazio](#41-crea-uno-spazio)
- [4.2 Regole per nome e indirizzo](#42-regole-per-nome-e-indirizzo)
- [4.3 Tipo di spazio](#43-tipo-di-spazio)
- [4.4 Lingue](#44-lingue)
- [4.5 Nome predefinito dell'autore e tuo alias nello spazio](#45-nome-predefinito-dellautore-e-tuo-alias-nello-spazio)
- [4.6 Visibilità, ricerca e crawler IA](#46-visibilità-ricerca-e-crawler-ia)
- [4.7 Collaboratori e inviti](#47-collaboratori-e-inviti)
- [4.8 Ruoli e cosa possono fare](#48-ruoli-e-cosa-possono-fare)
- [4.9 Identità dello spazio: titolo, sottotitolo, descrizione, copertina e favicon](#49-identità-dello-spazio-titolo-sottotitolo-descrizione-copertina-e-favicon)
- [4.10 Aspetto](#410-aspetto)
- [4.11 Zona pericolosa](#411-zona-pericolosa)
- [4.12 Funzionalità e politica dei commenti](#412-funzionalità-e-politica-dei-commenti)
- [4.13 Lo spazio principale (solo in modalità solo)](#413-lo-spazio-principale-solo-in-modalità-solo)
- [4.14 Problemi con gli spazi](#414-problemi-con-gli-spazi)
- [4.15 Importa contenuti da un altro sito](#415-importa-contenuti-da-un-altro-sito)
- [4.16 Esporta contenuti verso un altro sito](#416-esporta-contenuti-verso-un-altro-sito)
- [4.17 Campi personalizzati](#417-campi-personalizzati)
- [4.18 Impaginazione delle pagine](#418-impaginazione-delle-pagine)
- [4.19 Dominio personale dello spazio](#419-dominio-personale-dello-spazio)

## 4.1 Crea uno spazio

> **Nota:** Solo gli utenti con accesso effettuato possono creare uno spazio.

Il contatore nella sezione **I miei spazi** mostra quanti spazi puoi ancora creare. In modalità piattaforma il
limite predefinito è di **5 spazi per ogni account**. L'amministratore può cambiarlo nelle impostazioni della
piattaforma. Conta ogni spazio di cui sei proprietario, compresi gli spazi in pausa o in attesa di eliminazione.
In modalità solo lo spazio principale non conta (vedi [4.13](#413-lo-spazio-principale-solo-in-modalità-solo)).

> **Nota:** Il contatore **N su 5 disponibili** usa il numero 5 fisso nel codice della dashboard. Non legge il
> limite della piattaforma. Se l'amministratore imposta un limite diverso, il server applica il nuovo limite, ma
> il contatore continua a mostrare 5.

Procedura:

1. Accedi.
2. Apri `/dashboard`. La sezione **I miei spazi** elenca i tuoi spazi. Se non ne hai, mostra **Ancora nessun spazio**.
3. Nel modulo **Nuovo spazio**, compila i campi (vedi la tabella sotto).
4. Fai clic su **Crea**. Il nuovo spazio compare subito in **I miei spazi**. La sua dashboard è
   `/dashboard/blogs/<slug>`.

| Campo | Etichetta | Obbligatorio | Regola |
| --- | --- | --- | --- |
| Slug | **Slug (sottodominio)** | Sì | La parte dell'indirizzo dello spazio. Vedi [4.2](#42-regole-per-nome-e-indirizzo). |
| Titolo | **Titolo** | Sì | Mostrato nello spazio. Non può essere vuoto. Massimo 255 caratteri. |
| Sottotitolo | **Sottotitolo** | No | Massimo 64 caratteri. Mostrato sotto il titolo. |
| Nome predefinito dell'autore | **Nome predefinito dell'autore su questo spazio** | No | Massimo 255 caratteri. Vedi [4.5](#45-nome-predefinito-dellautore-e-tuo-alias-nello-spazio). |
| Tipo di spazio | **Tipo di spazio** | Sì | **Blog**, **Wiki** o **Documentazione**. Non si può cambiare dopo la creazione. Vedi [4.3](#43-tipo-di-spazio). |
| Visibilità | **Visibilità** | Sì | **Pubblico** (predefinito), **Solo iscritti** o **Diario privato**. Vedi [4.6](#46-visibilità-ricerca-e-crawler-ia). |

> **Nota:** Il modulo di creazione non chiede la lingua principale. Un nuovo spazio usa come lingua principale la lingua
> dell'interfaccia che stai usando (**Italiano** o **English**). Puoi cambiarla in seguito e aggiungere altre lingue (vedi [4.4](#44-lingue)).

> **Suggerimento:** Lo slug non si può cambiare dopo la creazione. Scegline uno con attenzione.

## 4.2 Regole per nome e indirizzo

Lo slug è il nome dello spazio nel suo indirizzo. Le regole dipendono dalla modalità dell'istanza.

| Regola | Modalità piattaforma | Modalità solo |
| --- | --- | --- |
| Lunghezza | Da 4 a 63 caratteri | Fino a 63 caratteri. Nessun minimo. |
| Caratteri | Lettere minuscole da `a` a `z`, cifre da `0` a `9`, trattini singoli tra le parti (per esempio `il-mio-diario`). | Gli stessi. |
| Nomi riservati | Rifiutati. La lista include `blog`, `www`, `mail`, `journal`, `api`, `admin`, `monitor`, `stats`, `status`, `search`, `users` e `s3`. Il Super Admin può aggiungerne altri. | Rifiutati quando il nome è una pagina del sito, per esempio `dashboard`, `login`, `media`, `tag` o `users`. |
| Unicità | Lo slug deve essere unico nell'istanza. | Lo stesso. |

> **Nota:** In modalità piattaforma il modulo mostra il suggerimento *min 4 caratteri · nomi riservati bloccati*.

L'indirizzo di uno spazio dipende da come è configurata l'istanza:

- Con i sottodomini attivi, l'indirizzo è `<slug>.<host del sito>`, per esempio `il-mio-diario.example.com`.
- Altrimenti l'indirizzo è `<indirizzo del sito>/<slug>`.

La scheda **Dominio personalizzato** nella scheda **Impostazioni** ha un campo disabilitato e la nota *Disabilitato
finché non arriva il routing dei sottodomini.* Non puoi ancora collegare un dominio tuo a uno spazio dalla dashboard. Su un'istanza solo la card è nascosta.

## 4.3 Tipo di spazio

Il tipo di spazio decide la struttura dello spazio pubblico. Lo scegli una sola volta, quando crei lo spazio.

| Tipo | Etichetta nel modulo | Struttura pubblica |
| --- | --- | --- |
| Blog | **Blog — articoli in ordine cronologico** | Post in ordine di data. La modalità di visualizzazione è **feed**. |
| Wiki | **Wiki — pagine collegate e modificabili (sperimentale)** | Un albero di pagine con breadcrumb. Le pagine possono collegarsi tra loro. |
| Documentazione | **Documentazione — una guida strutturata in capitoli (sperimentale)** | Un indice laterale, il sommario della pagina a destra e i link alla pagina precedente e successiva. |

> **Nota:** I tipi wiki e documentazione sono sperimentali. L'istanza li deve abilitare con l'impostazione
> `NOCT_EXPERIMENTAL_FEATURES`. Se l'istanza non li abilita, la piattaforma rifiuta la creazione con il messaggio
> *La funzione sperimentale «wiki» non è attiva su questa istanza (NOCT_EXPERIMENTAL_FEATURES).* Il messaggio indica
> la funzione disattiva.

Il tipo di spazio non si può cambiare dopo la creazione. Un blog usa solo la modalità di visualizzazione feed.

Uno spazio wiki o documentazione ha una sezione **Visualizzazione** nella scheda **Impostazioni**. Offre i due layout
**Wiki** (albero delle pagine, breadcrumb e pagine che collegano a quella corrente) e **Documentazione** (indice laterale,
sommario nella pagina a destra e pagina precedente/successiva). Il proprietario può passare dall'uno all'altro. La sezione
è in sola lettura per gli altri ruoli.

## 4.4 Lingue

Ogni spazio ha una **lingua principale** e può avere altre lingue.

- La card **Lingue** nella scheda **Impostazioni** mostra la lingua principale come etichetta, per esempio
  *it · principale*.
- Per cambiare la lingua principale, apri la sezione **Lingue** della scheda **Impostazioni** e scegli la lingua nel menu
  a tendina **Lingua principale**. Salva. Una lingua che diventa principale viene rimossa dalle lingue aggiuntive.
  L'etichetta della lingua principale si aggiorna al termine del salvataggio.
- **Aggiungi dalle lingue del tuo profilo** aggiunge una lingua già presente nel tuo profilo (vedi
  [3.6](03-profile.md#36-lingue)). Fai clic sul chip della lingua per rimuoverla.
- La lingua principale non è elencata di nuovo tra le lingue aggiuntive. La piattaforma rifiuta ogni codice lingua che
  non sia formato da due lettere minuscole, per esempio `it`, `en` o `de`.

La card mostra questa nota: *I lettori vedono prima i post nella loro lingua; quelli non tradotti ricadono sulla
principale.* Un lettore vede un post nella lingua che preferisce quando esiste una traduzione. Altrimenti vede la
lingua principale.

## 4.5 Nome predefinito dell'autore e tuo alias nello spazio

I post mostrano il nome dell'autore. Il nome è preso dalla prima scelta che ha un valore:

1. L'alias che lo spazio imposta per i suoi autori, nel campo **Nome predefinito dell'autore su questo spazio**
   (segnaposto: *vuoto = username dello scrittore*). Un collaboratore può anche impostare un alias sullo spazio per i
   post che firma lì.
2. La scelta fatta nel tuo profilo in **Firma i miei post come** (vedi [3.5](03-profile.md#35-firma-i-tuoi-post-come)).
3. Il tuo username.

> **Nota:** L'alias dello spazio prevale sempre sulla tua scelta personale. Svuota il campo nello spazio per usare di
> nuovo la tua scelta personale.

Il proprietario dello spazio imposta **Nome predefinito dell'autore su questo spazio** nella card **Identità** della
scheda **Impostazioni**. Un coautore imposta un alias per lo stesso spazio in **Collaboratori** (vedi
[4.7](#47-collaboratori-e-inviti)).

## 4.6 Visibilità, ricerca e crawler IA

La card **Visibilità** nella scheda **Impostazioni** controlla chi può leggere lo spazio.

| Opzione | Etichetta | Effetto |
| --- | --- | --- |
| Pubblico | **Pubblico** | Chiunque può leggere. Lo spazio è elencato nella directory quando l'indicizzazione è attiva. |
| Solo iscritti | **Solo iscritti** | Solo gli utenti di Notturni con accesso effettuato possono leggere. I visitatori senza accesso vedono la pagina *"Contenuto riservato agli iscritti"*, con **Accedi** e, se l'istanza accetta nuovi account, **Registrati**. |
| Diario privato | **Diario privato** | Solo tu. Non ci sono follower, commenti né newsletter. |

Dopo la card visibilità ci sono due interruttori:

| Interruttore | Etichetta | Effetto |
| --- | --- | --- |
| Indicizzazione nella ricerca | **Consenti ai motori di ricerca di indicizzare questo spazio** | Controlla anche l'elenco nella directory pubblica. Disattivalo per nascondere lo spazio ai motori di ricerca e alla directory. |
| Crawler IA | **Consenti i crawler IA/LLM** | Applicato tramite `robots.txt`. Chiede ai crawler di non usare i contenuti. Non li blocca con un controllo tecnico. |

## 4.7 Collaboratori e inviti

Puoi aggiungere altri utenti a uno spazio come collaboratori. Solo il proprietario può invitare, cambiare i ruoli e
rimuovere i collaboratori. La scheda **Collaboratori** è visibile solo al proprietario.

### 4.7.1 Invita un collaboratore

1. Apri lo spazio in **I miei spazi** e fai clic sulla scheda **Collaboratori**.
2. Nella card **Invita un collaboratore**, digita lo **Username** dell'account.
3. Scegli il **Ruolo**: **coautore** o **mediatore**.
4. Fai clic su **Invia invito**.

L'invito resta in sospeso finché l'altro utente non lo accetta. L'elenco **Inviti** nella stessa scheda mostra gli inviti
in sospeso come `@username`, e puoi fare clic su **Revoca** per annullarne uno.

> **Nota:** La dashboard offre solo i ruoli **coautore** e **mediatore**. I ruoli **autore** e **revisore** esistono nel
> backend, ma non si possono assegnare dalla dashboard.

### 4.7.2 Accetta o rifiuta un invito

1. Accedi come utente invitato.
2. Su `/dashboard`, la sezione **Invito** elenca gli inviti che ti attendono. Ognuno indica che il proprietario ti invita
   nello spazio con un ruolo e che puoi firmarvi i post con un alias.
3. Fai clic su **Accetta** per diventare membro, oppure su **Rifiuta** per non accettare.

L'intestazione della dashboard mostra il numero di inviti in sospeso, per esempio *1 invito a collaborare*.

### 4.7.3 Rimuovi un collaboratore e cambia un ruolo

1. Apri la scheda **Collaboratori**.
2. Nell'elenco dei membri, cambia il ruolo con il selettore, oppure fai clic su **Rimuovi** nella riga.

## 4.8 Ruoli e cosa possono fare

| Ruolo | Chi | Schede della dashboard visibili |
| --- | --- | --- |
| **proprietario** | Il creatore dello spazio, o l'account che ha ricevuto la proprietà. | Tutte le schede, compresi **Aspetto**, **Importa**, **Esporta**, **Git**, **Collaboratori** e **Impostazioni**. |
| **coautore** | Un collaboratore che il proprietario ha invitato. | **Panoramica**, **Post**, **Indice**, **Pagine**, **Pubblicazioni**, **Note**, **Media** e **Newsletter**. |
| **mediatore** | Un collaboratore che modera i commenti. | **Panoramica** e **Commenti**. |
| **autore** e **revisore** | Ruoli che il backend supporta. | **Panoramica**, **Post** e **Indice** per un revisore. Non sono offerti nella dashboard. |

- La scheda **Panoramica** è sempre visibile a ogni membro.
- Le schede **Aspetto**, **Importa**, **Esporta**, **Git**, **Collaboratori** e **Impostazioni** sono riservate al proprietario.
- Un collaboratore può firmare i post con un alias che lo spazio consente (vedi [4.5](#45-nome-predefinito-dellautore-e-tuo-alias-nello-spazio)).
- L'intestazione della dashboard mostra il tuo ruolo nello spazio, per esempio *sei coautore*.

## 4.9 Identità dello spazio: titolo, sottotitolo, descrizione, copertina e favicon

La card **Identità** nella scheda **Impostazioni** (solo proprietario) contiene questi campi.

| Campo | Etichetta | Regola |
| --- | --- | --- |
| Titolo | **Titolo** | Non può essere vuoto. Massimo 255 caratteri. |
| Slug | **Slug** | In sola lettura nelle impostazioni. Non si può cambiare dopo la creazione. |
| Sottotitolo | **Sottotitolo** | Massimo 64 caratteri. Se è vuoto, viene rimosso. |
| Descrizione | **Descrizione breve** | Massimo 256 caratteri. Se è vuota, viene rimossa. |
| Nome predefinito dell'autore | **Nome predefinito dell'autore su questo spazio** | Vedi [4.5](#45-nome-predefinito-dellautore-e-tuo-alias-nello-spazio). |
| Immagine di copertina | **Immagine di copertina** | Banner facoltativo nella home page pubblica dello spazio. Pulsante **Modifica copertina**. |
| Formato della copertina | **Formato della copertina** | **Panoramico** (predefinito), **Standard** o **Alto**. |
| Punto focale verticale | **Punto focale verticale** | La parte dell'immagine che resta visibile quando l'immagine viene ritagliata. |
| Favicon | **Favicon** | Icona facoltativa mostrata nella scheda del browser sulle pagine pubbliche dello spazio. |

Il caricamento della copertina e della favicon segue queste regole:

- Un'immagine può arrivare fino a **25 MiB**.
- Senza l'opzione **Conserva originale**, la piattaforma rimuove i metadati dell'immagine, compresa la posizione GPS.
  Ridimensiona anche un'immagine più grande di **2500 px** sul lato lungo.
- Attiva **Conserva originale** solo se ti serve il file così com'è. In quel caso la piattaforma salva il file senza modifiche.
- L'anteprima **Anteprima copertina** mostra la copertina. Mostra *Carica una copertina per vedere l'anteprima.* quando
  non c'è una copertina.

Procedura per salvare i campi dell'identità:

1. Apri la scheda **Impostazioni** (`/dashboard/blogs/<slug>?tab=settings`).
2. Cambia i campi nella card **Identità**.
3. Fai clic su **Salva modifiche**. Il messaggio *Impostazioni salvate* conferma il salvataggio.

## 4.10 Aspetto

La scheda **Aspetto** → **Tema** (solo proprietario) controlla i colori, i font e il layout delle pagine pubbliche dello spazio. Ha
un'anteprima dal vivo, *Anteprima live · vista lettore*, che si aggiorna quando cambi le impostazioni.

| Impostazione | Opzioni e regole |
| --- | --- |
| **Preset** | **Notturni**, **Carta**, **Ardesia** e **Lavanda**. Un preset sostituisce la palette. |
| **Palette** | Fino a **5 colori**: **Sfondo**, **Testo**, **Primario**, **Attenuato** e **Bordo**. La saturazione di ogni colore deve restare sotto il 90%. |
| **Contrasto** | Mostra il rapporto di contrasto del testo, del colore primario e del colore attenuato rispetto allo sfondo, con un controllo AA. |
| **Tipografia** | **Font dei titoli**, **Font del corpo** e **Font a spaziatura fissa (codice)**. Lo spazio può usare al massimo **3 font diversi**. |
| **Corpo del testo** | **17**, **18** o **19** pixel. |
| **Misura** | **Stretta** o **Normale**. La misura è la lunghezza della riga. |
| **Home dello spazio** | La vista della home pubblica: **Elenco** (predefinita), **Masonry**, **Flusso**, **In evidenza** o **Indice cronologico**. Ogni opzione ha un'anteprima. **Elenco** ha lo stile delle schede **Standard** o **Minimale**. **Flusso** mostra gli ultimi **5** o **10** articoli per intero. |
| **Footer dello spazio** | Markdown facoltativo che sostituisce le colonne 1 e 2 del footer della piattaforma solo per questo spazio. La colonna 3 e la barra inferiore restano quelle della piattaforma. |
| **Variante scura** | **Genera variante scura** crea una palette scura dalla palette chiara. **Rigenera variante scura** la ricostruisce e **Rimuovi variante scura** la elimina. La variante scura è usata quando un lettore sceglie il tema scuro. |

La home dello spazio ha anche un box **Archivio** nella colonna laterale, in ogni vista. Elenca gli anni con il numero di post e i mesi dell'anno più recente. Ogni voce apre la pagina di archivio dello spazio (`/<spazio>/archivio`, o `/archivio` per lo spazio principale). Quella pagina cerca i post per testo e li filtra per anno e mese. Uno spazio salvato con il vecchio layout **Magazine** ora mostra la vista **Masonry**. Gli altri spazi salvati mantengono la vista **Elenco** e lo stile delle schede.

Il font dei titoli deve essere un font serif. Il font del corpo deve essere un font sans-serif. Il font a spaziatura fissa
deve essere un font monospazio. Gli elenchi dei font sono fissi:

- Serif: **Lora**, **Merriweather**, **Playfair Display**, **Source Serif 4** e **Crimson Pro**.
- Sans-serif: **Inter**, **Nunito Sans**, **Work Sans**, **Source Sans 3** e **Karla**.
- Monospazio: **JetBrains Mono**, **Fira Code**, **IBM Plex Mono**, **Source Code Pro** e **Space Mono**.

Procedura:

1. Apri la scheda **Aspetto** → **Tema**.
2. Scegli un preset oppure cambia la palette, i font e il layout.
3. Controlla l'anteprima e il controllo del contrasto.
4. Fai clic su **Salva aspetto**. La pagina mostra *Salvato.*

> **Attenzione:** La piattaforma rifiuta una palette o un'impostazione dei font che non rispetta le regole sopra. Il
> messaggio di errore indica la regola violata.

## 4.11 Zona pericolosa

La card **Zona pericolosa** (solo proprietario) contiene le azioni che cambiano lo stato dello spazio. Si trova in fondo
alla scheda **Impostazioni**.

### 4.11.1 Trasferisci la proprietà

1. Fai clic su **Trasferisci…**.
2. Scegli un coautore attuale nell'elenco. Nell'elenco compaiono solo i coautori.
3. Fai clic su **Conferma**.

Dopo il trasferimento resti coautore, a meno che tu non lasci lo spazio.

> **Nota:** Su un'istanza solo, lo spazio principale non si può trasferire (vedi [4.13](#413-lo-spazio-principale-solo-in-modalità-solo)).

### 4.11.2 Pausa e riapertura

- **Pausa** mostra ai lettori una pagina *in pausa*. Non viene cancellato nulla. La newsletter si ferma.
- Mentre lo spazio è in pausa, continui a lavorarci dalla dashboard. Nella scheda **Impostazioni** compare l'avviso *Lo spazio
  è in pausa: i lettori vedono una pagina di attesa, tu continui a lavorarci da qui.*
- **Riapri** rende di nuovo pubblico lo spazio.

### 4.11.3 Esporta tutto

Solo il proprietario può esportare uno spazio.

1. Fai clic su **Richiedi export**. Il pulsante mostra **Caricamento…** mentre il file viene preparato.
2. Il browser scarica subito il file `notturni-<slug-spazio>.zip`. La piattaforma non conserva un link di download.
3. Apri il file ZIP. Contiene:
   - un file Markdown per ogni post, con i metadati nel front matter;
   - `blog.json` con le impostazioni dello spazio;
   - `media.json` con l'URL di ogni immagine. I file delle immagini non sono nello ZIP;
   - `links.json`;
   - le pagine, i commenti, le categorie e le note, quando i moduli che li contengono sono attivi.

> **Nota:** Lo ZIP non contiene i file delle immagini. Se ti servono, scaricali dalla libreria dei media prima di eliminare lo spazio.

### 4.11.4 Elimina uno spazio

L'eliminazione di uno spazio è una cancellazione logica con un periodo di tolleranza.

1. Fai clic su **Elimina…**.
2. Nella finestra di conferma, digita lo **slug** dello spazio.
3. Fai clic su **Elimina tra 30 giorni**.

Cosa succede dopo l'eliminazione:

- Nella scheda **Impostazioni** compare l'avviso *Spazio in cancellazione dal `<data>`: verrà eliminato definitivamente dopo 30 giorni.*
- Hai **30 giorni** per ripristinarlo. Fai clic su **Ripristina** nell'avviso o nella zona pericolosa.
- Dopo 30 giorni, la piattaforma elimina tutti i post, le pagine e le immagini dello spazio. L'eliminazione non si può annullare.
- I follower non ricevono notifiche.

> **Attenzione:** Eliminare uno spazio rimuove tutti i suoi contenuti dopo il periodo di tolleranza. Esporta lo spazio prima
> se ti serve una copia.

Su un'istanza in modalità solo, lo spazio principale non può essere eliminato. La zona pericolosa mostra la nota *Lo spazio
principale del sito non può essere eliminato.* al posto dell'azione di eliminazione. L'API risponde `409` (vedi
[4.13](#413-lo-spazio-principale-solo-in-modalità-solo)).

## 4.12 Funzionalità e politica dei commenti

La card **Funzionalità** nella scheda **Impostazioni** attiva o disattiva queste funzioni per lo spazio:

| Funzione | Etichetta | Effetto |
| --- | --- | --- |
| Menzioni | **@menzioni** | Completamento automatico e link ai profili nei post. |
| Pagine statiche | **Pagine statiche** | Pagine sotto `/pagina/<slug>`, per esempio una pagina *Chi siamo*. Vedi il [capitolo 7](07-pages-publications-wiki.md). |
| Mappa pubblica | **Mappa pubblica** | I lettori vedono la mappa dei collegamenti su `/mappa`. |
| Bibliografia | **Bibliografia** | I lettori vedono l'elenco delle note su `/bibliografia`. |
| Media | **Media** | I lettori vedono le immagini dei post pubblicati su `/media`. |
| Link | **Link** | I lettori vedono i link dei post pubblicati su `/link`. |

Quando disattivi **Bibliografia**, **Media** o **Link**, la voce di menu scompare e la pagina risponde *non trovata* ai lettori. Anche gli endpoint pubblici rispondono `404`.

La **politica dei commenti** nella stessa scheda ha tre opzioni:

| Opzione | Etichetta | Effetto |
| --- | --- | --- |
| Iscritti | **Solo lettori iscritti** | Il valore predefinito. I commenti sono pubblicati subito. Puoi nasconderli in seguito. |
| Tutti | **Iscritti + anonimi** | I commenti anonimi attendono nella coda di moderazione. L'istanza deve avere il captcha configurato. |
| Chiusi | **Commenti disattivati** | Non si accettano nuovi commenti. I commenti esistenti restano visibili. |

La moderazione dei commenti è nel [capitolo 8](08-comments-and-moderation.md).

## 4.13 Lo spazio principale (solo in modalità solo)

> **Solo in modalità solo.** In modalità solo, l'istanza ha un solo spazio principale. La piattaforma lo crea alla prima
> registrazione e all'avvio, e lo marca come spazio principale dell'istanza.

- Il suo indirizzo è l'indirizzo del sito, non un indirizzo di spazio.
- Non conta nel limite di spazi per account.
- Non può essere trasferito a un altro utente.
- Non può essere eliminato. L'API risponde `409` e non scrive nulla.
- Il suo nome deriva dal nome del sito (`NOCT_SITE_NAME`). Senza di esso, il nome è lo username del proprietario.

## 4.14 Problemi con gli spazi

| Messaggio o sintomo | Causa e soluzione |
| --- | --- |
| *Limite massimo di 5 spazi per utente raggiunto.* | Sei proprietario del numero massimo di spazi. Elimina uno spazio che non usi più, oppure chiedi all'amministratore di aumentare il limite. |
| *'`<slug>`' è un nome riservato alla piattaforma.* | Lo slug è un nome riservato. Scegline un altro. |
| *Lo slug può contenere solo lettere minuscole, numeri e trattini.* | Usa lettere minuscole, cifre e trattini singoli. |
| *La modalità di visualizzazione `<mode>` non è disponibile per questo tipo di spazio.* | La modalità di visualizzazione non corrisponde al tipo di spazio. Un blog usa solo la modalità di visualizzazione feed. |
| *Lo slug digitato non corrisponde.* | Lo slug digitato nella finestra di eliminazione non è lo slug dello spazio. |
| *Solo il proprietario può modificare il blog.* | Sei un collaboratore. Solo il proprietario cambia le impostazioni, l'aspetto e i membri. |
| *Il blog primario non può essere trasferito.* | Modalità solo: lo spazio principale non può cambiare proprietario. |
| Lo spazio mostra *in cancellazione* | Lo spazio è nel periodo di tolleranza. Fai clic su **Ripristina** per conservarlo. |
| Un collaboratore non vede lo spazio | Controlla che l'invito sia stato accettato (**Accetta** su `/dashboard`). Un invito rifiutato o revocato non dà accesso. |

## 4.15 Importa contenuti da un altro sito

> **Solo il proprietario.** La scheda c'è quando l'amministratore tiene attivo il modulo `import`.

Puoi portare in uno spazio di cui sei proprietario i post di un altro sito. Esporta i contenuti dal vecchio sito, poi
apri la scheda **Backup** → **Importa** dello spazio.

| Origine | Cosa esportare |
| --- | --- |
| WordPress | **Strumenti → Esporta → Tutti i contenuti** (un file WXR `.xml`). |
| Ghost | **Impostazioni → Labs → Esporta i contenuti** (un file `.json`). |
| Drupal, Joomla | Un export CSV, JSON o XML della tabella dei contenuti (per esempio con phpMyAdmin o Views Data Export). I campi sono già associati. |
| Altri siti | Un file CSV, JSON o XML. Associ i suoi campi ai campi del post. |

1. Scegli il **Formato** e il **File di esportazione** (al massimo 50 MiB e 10.000 elementi).
2. Scegli le opzioni:
   - **Stato**: mantieni lo stato dell'origine, o importa tutto in bozza.
   - **Indirizzo già usato**: salta l'elemento, o importalo con un nuovo indirizzo (`-2`, `-3`...).
   - **Copia le immagini**: le immagini del testo e la copertina vanno nella libreria media dello spazio.
   - **Indirizzo del sito di origine**: serve per le immagini con percorso relativo, e per Ghost.
3. Seleziona **Anteprima**. Non viene salvato nulla. Vedi quanti elementi ha il file e i primi elementi convertiti.
4. Per un file CSV, JSON o XML, associa i campi del file ai campi del post. **Titolo** e **Testo** sono obbligatori.
   Poi seleziona **Aggiorna l'anteprima**.
5. Seleziona **Avvia l'importazione**. L'importazione continua in background: puoi chiudere la pagina. L'elenco sotto
   mostra l'avanzamento, i contatori e gli elementi non importati, con il motivo.

In uno spazio gira una sola importazione alla volta. I testi diventano Markdown. Le categorie vengono create quando lo
spazio ha le categorie attive. I post importati non inviano la newsletter agli iscritti. Un'immagine che non si può
scaricare mantiene l'indirizzo originale.

## 4.16 Esporta contenuti verso un altro sito

> **Solo il proprietario.** La scheda c'è quando l'amministratore tiene attivo il modulo `export`.

La scheda **Backup** → **Esporta** di uno spazio prepara un archivio ZIP con i suoi post, pronto per un'altra piattaforma o per una
tua copia. È diversa da **Esporta tutto** nella zona pericolosa (vedi [4.11.3](#4113-esporta-tutto)), che dà subito
l'intero spazio in formati aperti.

1. Scegli il **Formato**: WordPress, Ghost, Drupal, Joomla, oppure un file CSV, JSON o XML.
2. Per CSV, JSON e XML scegli il **Formato del testo**: Markdown o HTML. Gli altri formati usano sempre HTML.
3. Scegli se includere bozze e testi in revisione, e i file delle immagini della libreria media.
4. Seleziona **Prepara l'archivio**. L'archivio si prepara in background. Quando è pronto, seleziona **Scarica**.

L'archivio resta scaricabile per alcuni giorni (7 di default), poi viene cancellato. Contiene il file del formato e,
nella cartella `media/`, le immagini con un file `index.csv` che collega ogni indirizzo al suo file. In WordPress usa
**Strumenti → Importa → WordPress**; in Ghost, **Impostazioni → Labs → Importa**. Puoi anche importare il file
dell'archivio in un altro spazio di Notturni (vedi [4.15](#415-importa-contenuti-da-un-altro-sito)).

## 4.17 Campi personalizzati

> **Solo proprietario.** La scheda esiste se l'amministratore tiene attivo il modulo `custom_fields`.

La scheda **Campi** di uno spazio aggiunge ai suoi post campi tuoi, per esempio un luogo, un voto o la data di un evento.
Uno spazio ha al massimo 30 campi.

1. Scrivi l'**Etichetta**. La **Chiave** viene suggerita da questa: è il nome stabile usato dall'API e negli export, e
   non si può cambiare dopo.
2. Scegli il **Tipo**: testo breve, testo lungo, numero, data, link, sì/no o scelta. Per una scelta, scrivi una scelta
   per riga.
3. Se vuoi, aggiungi un **Testo di aiuto**, mostrato sotto il campo nell'editor.
4. Tieni attivo **Mostra ai lettori** per un campo pubblico. Un campo privato è visibile solo a te e ai membri dello
   spazio.

Usa le frecce per cambiare l'ordine, **Modifica** per cambiare etichetta, scelte, aiuto o visibilità, ed **Elimina** per
togliere un campo con i suoi valori in tutti i post. Chi scrive compila i campi nella scheda **Post** dell'editor; i
campi pubblici con un valore compaiono sotto il post. Una traduzione parte con i valori del post originale.

## 4.18 Impaginazione delle pagine

> **Solo proprietario.** La scheda esiste se l'amministratore tiene attivo il modulo `layouts`.

La scheda **Aspetto** → **Layout** di uno spazio costruisce a blocchi tre pagine, una per linguetta:

- **Home**: la pagina iniziale dello spazio. In uno spazio wiki o documentazione sostituisce l'indice delle pagine: usa il
  blocco **Indice** per mostrarlo.
- **Categoria**: la home filtrata per categoria (`?category=`). Il blocco **Contenuto della pagina** mostra i post della
  categoria. Senza questa impaginazione si usa quella della home.
- **Newsletter**: la cornice di ogni email della newsletter dello spazio. Accetta solo testo, post, immagine, pulsante e
  separatore, in una colonna; il blocco **Contenuto della pagina** colloca la campagna o l'avviso del nuovo articolo. Il link
  di disiscrizione è sempre aggiunto in fondo.

Senza impaginazione salvata ogni pagina resta quella predefinita.

1. Scegli **Parti dall'impaginazione predefinita** (la home attuale, già divisa in blocchi) o **Parti da una pagina vuota**.
2. In fondo a ogni colonna scegli un tipo di blocco e premi **Aggiungi**. La colonna principale accoglie tutti i blocchi;
   la colonna laterale non accoglie **Colonne**. Se la colonna laterale è vuota, la pagina è a colonna unica.
3. Clicca un blocco per le sue opzioni: per esempio il testo Markdown (con gli snippet `[[noct:...]]`), la vista e il numero
   dei **Post**, il tag o la categoria da mostrare, l'indirizzo e il testo alternativo di un'**Immagine**.
4. Trascina i blocchi o usa le frecce per cambiare l'ordine; usa ⧉ per duplicare e ✕ per rimuovere.
5. Premi **Salva**. **Vedi la pagina** apre la home in una nuova scheda.

Lo **Schema della pagina** a destra mostra la posizione dei blocchi; cliccane uno per aprirlo. **Ripristina predefinita**
elimina l'impaginazione e torna alla home predefinita. Un blocco **Post** con **Segue i filtri della pagina** mostra i post
della categoria scelta con il blocco **Categorie**.

**Anteprima live** mostra sotto il builder la pagina con le modifiche non ancora salvate e la aggiorna dopo ogni modifica.
Per la newsletter mostra l'email con un testo di esempio, anche nella versione testuale. Per la pagina **Categoria** scegli
la categoria di esempio. Il link dell'anteprima vale 10 minuti.

## 4.19 Dominio personale dello spazio

Puoi servire uno spazio pubblico su un tuo dominio, per esempio `diario.example.com`. Solo il proprietario lo
imposta, e solo in modalità piattaforma.

1. Apri lo spazio nella dashboard, scheda **Impostazioni**, sezione **Dominio**.
2. Scrivi il dominio e premi **Imposta dominio**.
3. Pubblica nel DNS del dominio il record TXT mostrato (`_notturni-challenge.<dominio>`).
4. Punta il dominio alla piattaforma con il CNAME mostrato. Per un dominio di secondo livello (senza `www.` o altro
   prefisso, dove il DNS non ammette un CNAME) la scheda mostra invece i record A/AAAA da creare; se non ne mostra,
   chiedili all'amministratore.
5. Premi **Verifica DNS**. Il certificato TLS può richiedere qualche minuto.

Con il dominio attivo:

- il dominio diventa l'indirizzo principale dello spazio: `<slug>.<piattaforma>` e `<piattaforma>/<slug>` rimandano
  al dominio;
- link canonici, feed, sitemap e link delle newsletter usano il dominio;
- la dashboard resta sulla piattaforma. **Accedi** sul tuo dominio passa dall'accesso della piattaforma e torna sul
  dominio già autenticato (un codice monouso, valido un minuto);
- se lo spazio non è pubblico il dominio resta verificato ma non lo serve.

Per tornare agli indirizzi della piattaforma premi **Rimuovi dominio**.

---

[Precedente: 3. Profilo](03-profile.md) · [Indice](../README.md) · [Successivo: 5. Scrivere post](05-writing-posts.md)
