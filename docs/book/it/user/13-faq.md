# 13. FAQ e risoluzione dei problemi

Questo capitolo risponde alle domande che gli utenti fanno più spesso. Ogni risposta è breve e rimanda al capitolo che descrive
la funzione per intero. L'ultima parte elenca i messaggi e i sintomi segnalati dagli utenti, con la causa e l'azione da compiere.

Usa l'indice per trovare il tuo argomento. I capitoli di questo manuale sono:
[1](01-introduction.md) introduzione, [2](02-account.md) account, [3](03-profile.md) profilo,
[4](04-blogs.md) spazi, [5](05-writing-posts.md) scrivere post, [6](06-media-and-references.md) media e riferimenti,
[7](07-pages-publications-wiki.md) pagine, pubblicazioni e wiki, [8](08-comments-and-moderation.md) commenti e moderazione,
[9](09-newsletter.md) newsletter, [10](10-reading-and-discovery.md) lettura e scoperta,
[11](11-privacy-and-data.md) privacy e dati, e [12](12-solo-personal-site.md) sito personale solo.

> **Suggerimento:** L'accesso usa il tuo indirizzo email, non lo username. Usa l'indirizzo email del tuo account nel campo **Email** della
> pagina di accesso.

## Indice

- [13.1 Account e accesso](#131-account-e-accesso)
- [13.2 Autenticazione a due fattori](#132-autenticazione-a-due-fattori)
- [13.3 Profilo](#133-profilo)
- [13.4 Spazi](#134-spazi)
- [13.5 Scrivere e pubblicare post](#135-scrivere-e-pubblicare-post)
- [13.6 Immagini, media e riferimenti](#136-immagini-media-e-riferimenti)
- [13.7 Pagine, pubblicazioni e wiki](#137-pagine-pubblicazioni-e-wiki)
- [13.8 Commenti e segnalazioni](#138-commenti-e-segnalazioni)
- [13.9 Newsletter](#139-newsletter)
- [13.10 Lettura, ricerca e scoperta](#1310-lettura-ricerca-e-scoperta)
- [13.11 Frammenti e mappa delle connessioni](#1311-frammenti-e-mappa-delle-connessioni)
- [13.12 Privacy e i tuoi dati](#1312-privacy-e-i-tuoi-dati)
- [13.13 Modalità solo](#1313-modalità-solo)
- [13.14 Limiti in sintesi](#1314-limiti-in-sintesi)
- [13.15 Risoluzione dei problemi per messaggio](#1315-risoluzione-dei-problemi-per-messaggio)
- [13.16 Risoluzione dei problemi per sintomo](#1316-risoluzione-dei-problemi-per-sintomo)
- [13.17 Cosa inviare all'amministratore](#1317-cosa-inviare-allamministratore)

<!-- SCREENSHOT: Pagina di accesso a /login con i campi Email e Password e il pulsante Continua -->
<!-- ![Pagina di accesso](../../images/it/13-faq-1.png) -->

## 13.1 Account e accesso

**Come creo un account?**
Apri `/register` e segui i passaggi del [capitolo 2](02-account.md#21-crea-un-account). In modalità solo, il primo account è il proprietario
e la registrazione pubblica si chiude subito dopo (vedi [12.1](12-solo-personal-site.md#121-il-proprietario-e-il-primo-account)).

**Posso accedere con il mio username?**
No. L'accesso usa il tuo indirizzo email e la tua password. Lo username funziona nell'indirizzo del tuo profilo e nelle menzioni (vedi
[2.2](02-account.md#22-accedi)).

**Ho dimenticato la password. Cosa faccio?**
Apri `/forgot-password`, inserisci il tuo indirizzo email e segui i passaggi del [capitolo 2](02-account.md#24-password-dimenticata).

**Ho sbagliato la password troppe volte. Posso ancora accedere?**
Attendi che il limite si azzeri. La piattaforma limita i tentativi per indirizzo IP e per indirizzo email. La risposta indica il tempo di attesa.
Vedi [2.2.2](02-account.md#222-errori-e-limiti).

**Posso cambiare la password?**
Sì. Apri le impostazioni di sicurezza e segui [2.5](02-account.md#25-cambia-la-password).

**Ho acceduto con un provider e non ho una password. Come ne ottengo una?**
Usa la pagina di recupero password per impostare una password per il tuo account. Vedi [2.4](02-account.md#24-password-dimenticata).

**Come esco da tutti i miei dispositivi?**
Apri l'elenco delle sessioni e revoca quelle che non usi. Vedi [2.7](02-account.md#27-sessioni-e-disconnessione).

**Come creo un token API?**
Apri `/dashboard/token`. I passaggi e le regole sono in [2.8](02-account.md#28-token-api).

## 13.2 Autenticazione a due fattori

**Posso usare un codice via email invece di un'app di autenticazione?**
Sì. Entrambi i metodi sono descritti in [2.6](02-account.md#26-autenticazione-a-due-fattori). Il codice via email è il secondo metodo.

**Ho perso l'app di autenticazione. Cosa faccio?**
Accedi con il metodo che funziona ancora, oppure chiedi all'amministratore di reimpostare il secondo passaggio. I compiti dell'amministratore
sono nel Manuale amministratore.

**Posso disattivare l'autenticazione a due fattori?**
Sì, dalle impostazioni di sicurezza. La piattaforma chiede prima un codice. Vedi [2.6.3](02-account.md#263-disattiva-autenticazione-a-due-fattori).

## 13.3 Profilo

**Ogni quanto posso cambiare lo username?**
Una volta ogni **5 giorni**. Il profilo mostra la data del prossimo cambio. Vedi [3.2](03-profile.md#32-username).

**Qual è la differenza tra lo username e l'alias pubblico?**
Lo username è il tuo indirizzo unico (`/u/<username>`, `@username`), e il tuo accesso non lo usa. L'alias pubblico è il nome che i lettori
vedono sui tuoi post e sul profilo. Vedi [3.5](03-profile.md#35-firma-i-tuoi-post-come).

**Come cambio l'indirizzo email del mio account?**
Usa la sezione **Email** del profilo. Ogni cambio di indirizzo richiede un codice inviato al vecchio indirizzo e poi al nuovo.
Vedi [3.10](03-profile.md#310-indirizzo-email).

**Chi può vedere il mio profilo?**
Chiunque può aprire il tuo profilo pubblico a `/u/<username>`. Il tuo profilo compare nella directory degli utenti quando **Elencato nella
directory utenti** è attivo. Vedi [3.14](03-profile.md#314-il-tuo-profilo-pubblico) e [3.15](03-profile.md#315-la-directory-degli-utenti).

**Quanti interessi posso scegliere?**
Fino a **5**, in modalità piattaforma. Gli interessi non sono mostrati in modalità solo. Vedi [10.11](10-reading-and-discovery.md#1011-interessi).

**Che cos'è il sigillo di verifica?**
Un segno che mostra un livello di verifica sul tuo profilo. Le regole e i passaggi sono in [3.11](03-profile.md#311-verifica-sigillo-e-dominio-personalizzato).

**Posso usare un mio dominio come nome utente?**
Sì, quando il dominio è verificato con un record DNS. I passaggi sono in [3.11](03-profile.md#311-verifica-sigillo-e-dominio-personalizzato).

## 13.4 Spazi

**Quanti spazi posso avere?**
Fino a **5** per impostazione predefinita. L'amministratore può cambiare il limite. In modalità solo, lo spazio principale non conta. Vedi
[4.1](04-blogs.md#41-crea-uno-spazio) e [4.13](04-blogs.md#413-lo-spazio-principale-solo-in-modalità-solo).

**Quali sono le regole per il nome di uno spazio?**
Lo slug ha da 4 a 63 caratteri in modalità piattaforma, con lettere minuscole, cifre e trattini singoli. I nomi riservati sono rifiutati.
Vedi [4.2](04-blogs.md#42-regole-per-nome-e-indirizzo).

**Posso cambiare l'indirizzo (slug) del mio spazio?**
L'indirizzo di uno spazio è impostato quando lo crei. Per le regole vedi [4.2](04-blogs.md#42-regole-per-nome-e-indirizzo).

**Chi può scrivere post nel mio spazio?**
Il proprietario, i coautori e gli autori. Un revisore approva i post, e un mediatore modera i commenti. Vedi
[4.8](04-blogs.md#48-ruoli-e-cosa-possono-fare).

**Come invito un collaboratore?**
Apri la scheda **Collaboratori**, inserisci lo username o l'indirizzo email, e scegli il ruolo. Vedi
[4.7](04-blogs.md#47-collaboratori-e-inviti).

**Come elimino uno spazio?**
Apri la zona pericolosa nelle impostazioni dello spazio. Vedi [4.11](04-blogs.md#411-zona-pericolosa). Lo spazio principale di un sito in modalità solo non può essere eliminato. Vedi [4.13](04-blogs.md#413-lo-spazio-principale-solo-in-modalità-solo).

**Perché non vedo la scheda **Impostazioni**?**
Solo il proprietario cambia le impostazioni, l'aspetto e i membri. Vedi [4.8](04-blogs.md#48-ruoli-e-cosa-possono-fare).

## 13.5 Scrivere e pubblicare post

**Quali sono gli stati di un post?**
Bozza, in revisione, pubblicato e pianificato. Vedi [5.15](05-writing-posts.md#515-stato-bozza-in-revisione-pubblicato-pianificato).

**Quanti tag può avere un post?**
Fino a **5** tag. Un tag ha al massimo 30 caratteri, con lettere minuscole, cifre e trattini singoli. Un post con più tag è rifiutato con un errore,
e i tag non vengono tagliati in silenzio. Vedi [5.11](05-writing-posts.md#511-tag-e-hashtag).

**Come pianifico un post?**
Imposta una data e un orario di pubblicazione nella sezione pubblicazione dell'editor. Il post va online a quell'orario. Vedi
[5.13](05-writing-posts.md#513-pubblicazione) e [5.15](05-writing-posts.md#515-stato-bozza-in-revisione-pubblicato-pianificato).

**Posso scrivere lo stesso post in due lingue?**
Sì. Aggiungi una traduzione al post. Vedi [5.17](05-writing-posts.md#517-traduzioni).

**Posso ripristinare una versione precedente di un post?**
L'editor conserva le revisioni del post. Apri il pannello delle revisioni per vederle. Vedi [5.16](05-writing-posts.md#516-salvataggio).

**Come elimino un post?**
Apri il post nell'elenco dei post, e usa l'azione di eliminazione. Vedi [5.19](05-writing-posts.md#519-elimina-un-post).

**Il mio post non è visibile ai lettori. Perché?**
Controlla lo stato. Una bozza, un post in revisione o un post pianificato non sono visibili. Un post nascosto non è visibile nel feed né nella
ricerca. Vedi [5.15](05-writing-posts.md#515-stato-bozza-in-revisione-pubblicato-pianificato).

## 13.6 Immagini, media e riferimenti

**Come aggiungo un'immagine a un post?**
Usa il pulsante immagine nell'editor, oppure trascina il file nell'editor. Vedi [5.5](05-writing-posts.md#55-immagini).

**Posso ritagliare o ruotare un'immagine dopo il caricamento?**
Sì. Apri l'immagine nella libreria dei media e usa l'editor delle immagini. Vedi [6.7](06-media-and-references.md#67-modifica-immagine-ruota-rifletti-e-ritaglia).

**Che cos'è il testo alternativo e perché è obbligatorio?**
Il testo alternativo descrive l'immagine per chi non può vederla. Scrivilo per ogni immagine. Vedi
[6.4](06-media-and-references.md#64-dettagli-immagine-titolo-testo-alternativo-didascalia-e-avviso).

**Come segno un'immagine sensibile?**
Usa l'opzione di avviso sul contenuto sull'immagine. I lettori vedono l'immagine sfocata finché non la rivelano. Vedi
[5.7](05-writing-posts.md#57-avvisi-sul-contenuto-per-immagini-e-copertine).

**Posso eliminare un'immagine che un post usa?**
Controlla prima l'uso. La libreria dei media mostra dove un'immagine è usata. Vedi [6.9](06-media-and-references.md#69-elimina-immagini).

**Quali sono i limiti di archiviazione?**
Lo spazio ha un limite di archiviazione impostato dall'amministratore. Vedi
[6.10](06-media-and-references.md#610-limiti-di-archiviazione-ed-elaborazione-delle-immagini).

**Dove sono le mie note a piè di pagina e i miei riferimenti?**
La bibliografia raccoglie le note a piè di pagina dei tuoi post. Vedi
[6.11](06-media-and-references.md#611-bibliografia-note-a-piè-di-pagina-in-tutti-i-post).

## 13.7 Pagine, pubblicazioni e wiki

**Qual è la differenza tra una pagina e un post?**
Una pagina è una pagina statica dello spazio, per esempio una pagina *Chi siamo*. Un post è uno scritto datato. Vedi
[7.1](07-pages-publications-wiki.md#pagine-statiche).

**Che cos'è una pubblicazione?**
Una pubblicazione raggruppa post o pagine come un unico documento, per esempio un libro o un rapporto. Vedi
[7.2](07-pages-publications-wiki.md#pubblicazioni).

**Posso modificare una pagina wiki?**
Se sei autore o coautore di uno spazio wiki o documentazione, sì. Vedi [7.3](07-pages-publications-wiki.md#spazi-wiki-e-documentazione).

**Posso collegare il mio repository Git a uno spazio?**
Sì, per il proprietario dello spazio. Vedi [7.4](07-pages-publications-wiki.md#sincronizzazione-git-solo-proprietario).

## 13.8 Commenti e segnalazioni

**I lettori possono commentare senza un account?**
Sì, quando la politica del post consente i commenti anonimi. Vedi [8.1](08-comments-and-moderation.md#81-politiche-dei-commenti).

**Perché il mio commento non compare?**
Il commento attende nella coda di moderazione. I commenti anonimi e i commenti con una politica che richiede approvazione attendono il proprietario. Vedi
[8.4](08-comments-and-moderation.md#84-coda-di-moderazione).

**Come segnalo un commento o un post?**
Usa l'azione di segnalazione. Puoi segnalare una volta lo stesso contenuto. Vedi [8.3](08-comments-and-moderation.md#83-segnalazioni).

**Come blocco un autore?**
Usa l'azione di blocco sull'autore nell'area di moderazione del tuo spazio. Vedi [8.5](08-comments-and-moderation.md#85-bloccare-un-autore).

## 13.9 Newsletter

**Perché non ho ricevuto l'email di conferma?**
Controlla la cartella spam. Iscriviti di nuovo se l'email non c'è. Il modulo di iscrizione accetta al massimo tre richieste per lo stesso indirizzo in un'ora.
Vedi [9.2](09-newsletter.md#92-iscriviti-alla-newsletter-di-uno-spazio).

**Il link di conferma dice che è scaduto. Cosa faccio?**
Un link di conferma è valido per 48 ore. Iscriviti di nuovo per ricevere un nuovo link. Vedi [9.3](09-newsletter.md#93-conferma-la-tua-iscrizione).

**Come interrompo la newsletter?**
Usa il link di disiscrizione in fondo a una qualsiasi email della newsletter. Vedi [9.6](09-newsletter.md#96-disiscriviti).

**Posso eliminare i miei dati dall'elenco della newsletter?**
Sì. Usa **Cancella anche i miei dati** nella pagina di disiscrizione. L'azione è definitiva. Vedi [9.7](09-newsletter.md#97-disiscriviti-ed-elimina-i-miei-dati).

**Posso inviare una newsletter ai miei lettori?**
Sì, quando sei proprietario o autore dello spazio. Scrivi una campagna manuale nella scheda **Newsletter**. Vedi
[9.11](09-newsletter.md#911-campagne-manuali).

**Posso modificare una campagna dopo averla creata?**
Solo finché è pianificata e non ancora in invio. Vedi [9.12](09-newsletter.md#912-pianifica-modifica-e-annulla-una-campagna).

## 13.10 Lettura, ricerca e scoperta

**Perché non vedo un post nel feed?**
Il feed mostra solo post pubblicati e visibili di spazi pubblici di tipo blog. Vedi [10.1](10-reading-and-discovery.md#101-la-home).

**Quanti post mostra il feed della home?**
Il feed mostra i 20 post più recenti che corrispondono ai filtri. Non ha paginazione. Vedi [10.1](10-reading-and-discovery.md#101-la-home).

**Come cerco una parola?**
Scrivi almeno 2 caratteri nella casella di ricerca. La ricerca confronta il titolo e il corpo dei post pubblicati. Vedi
[10.5](10-reading-and-discovery.md#105-cerca-con-la-casella-di-ricerca).

**Perché l'ordine dei risultati non è per pertinenza?**
La ricerca elenca prima i post più recenti. Non ordina i risultati per pertinenza. Vedi [10.5](10-reading-and-discovery.md#105-cerca-con-la-casella-di-ricerca).

**Come seguo uno spazio o un utente?**
Usa il pulsante **Segui** sulla scheda dello spazio, sulla pagina dello spazio, oppure sul profilo dell'utente. Vedi
[10.12](10-reading-and-discovery.md#1012-segui-spazi-e-utenti).

**Perché il mio spazio non è nella directory degli spazi?**
Compaiono solo gli spazi pubblici che permettono ai motori di ricerca di indicizzarli. Gli spazi privati, sospesi o in pausa non compaiono. Vedi
[10.9](10-reading-and-discovery.md#109-sfoglia-la-directory-degli-spazi) e [4.6](04-blogs.md#46-visibilità-ricerca-e-crawler-ia).

## 13.11 Frammenti e mappa delle connessioni

**Quanto può essere lungo un frammento?**
Fino al **15%** del testo del post. Un passaggio più lungo è rifiutato. Vedi [10.15](10-reading-and-discovery.md#1015-frammenti-salva-un-passaggio-di-un-post).

**Altri lettori possono vedere i miei frammenti?**
Nessuna pagina dell'applicazione attuale mostra i frammenti di altri lettori. I frammenti sono privati per te. Vedi
[10.15](10-reading-and-discovery.md#1015-frammenti-salva-un-passaggio-di-un-post).

**Perché la mappa delle connessioni è vuota?**
La mappa mostra i tag, le categorie e i link tra post. Un post senza nessuno di questi non è mostrato quando **Solo post collegati a
qualcosa** è attivo. Vedi [10.17](10-reading-and-discovery.md#1017-la-mappa-delle-connessioni).

## 13.12 Privacy e i tuoi dati

**Come ottengo una copia dei miei dati?**
Apri **Profilo**, vai a **Privacy e dati** e clicca **Scarica i miei dati**. Il file è JSON e si scarica subito. Vedi
[11.4](11-privacy-and-data.md#114-scarica-una-copia-dei-tuoi-dati).

**Come elimino il mio account?**
Apri **Profilo**, vai a **Privacy e dati**, clicca **Elimina il mio account** e scrivi il tuo username. L'azione è definitiva. Vedi
[11.6](11-privacy-and-data.md#116-elimina-il-tuo-account).

**I miei post saranno eliminati con il mio account?**
No. I tuoi post e i tuoi commenti restano sulla piattaforma. L'account viene reso anonimo. Vedi
[11.7](11-privacy-and-data.md#117-cosa-rimuove-la-cancellazione-e-cosa-conserva).

**Quanto in fretta la piattaforma risponde a una richiesta GDPR via email?**
Il termine di legge è di 30 giorni dalla ricezione. Vedi [11.9](11-privacy-and-data.md#119-richieste-fatte-al-di-fuori-della-app).

**Dove sono l'informativa privacy e la cookie policy?**
A `/p/privacy` e `/p/cookie-policy`. Vedi [11.12](11-privacy-and-data.md#1112-pagine-legali-informativa-privacy-e-cookie-policy).

## 13.13 Modalità solo

**Che cos'è la modalità solo?**
Una modalità per un solo proprietario che gestisce un sito personale. Il sito ha uno spazio principale a `/`. Vedi il [capitolo 12](12-solo-personal-site.md).

**Perché nella home non c'è il feed?**
In modalità solo la home è lo spazio principale. Vedi [12.2](12-solo-personal-site.md#122-lo-spazio-principale).

**Perché non c'è la voce Frammenti?**
I frammenti non sono disponibili in modalità solo. Vedi [12.9](12-solo-personal-site.md#129-differenze-tra-modalità-solo-e-piattaforma).

**Perché gli interessi non sono mostrati?**
Gli interessi non sono disponibili in modalità solo. Vedi [12.9](12-solo-personal-site.md#129-differenze-tra-modalità-solo-e-piattaforma).

**I lettori possono avere un account?**
Sì, quando l'amministratore attiva gli account lettore. Vedi [12.6](12-solo-personal-site.md#126-account-lettore).

## 13.14 Limiti in sintesi

| Voce | Limite | Dove |
| --- | --- | --- |
| Cambio dello username | Una volta ogni 5 giorni | [3.2](03-profile.md#32-username) |
| Interessi per utente | 5 | [10.11](10-reading-and-discovery.md#1011-interessi) |
| Spazi per account | 5 per impostazione predefinita, lo spazio principale non conta in modalità solo | [4.1](04-blogs.md#41-crea-uno-spazio) |
| Lunghezza dello slug | Da 4 a 63 caratteri (modalità piattaforma); fino a 63 (solo) | [4.2](04-blogs.md#42-regole-per-nome-e-indirizzo) |
| Tag per post | 5 | [5.11](05-writing-posts.md#511-tag-e-hashtag) |
| Lunghezza di un tag | 30 caratteri | [5.11](05-writing-posts.md#511-tag-e-hashtag) |
| Lunghezza di un frammento | 15% del testo del post | [10.15](10-reading-and-discovery.md#1015-frammenti-salva-un-passaggio-di-un-post) |
| Testo di ricerca | 2 caratteri almeno; 100 nella casella di ricerca | [10.5](10-reading-and-discovery.md#105-cerca-con-la-casella-di-ricerca) |
| Feed | 20 post, nessuna pagina | [10.1](10-reading-and-discovery.md#101-la-home) |
| Tag di tendenza | 8 tag, ultimi 7 giorni | [10.3](10-reading-and-discovery.md#103-di-tendenza-questa-settimana) |
| Link di conferma della newsletter | 48 ore | [9.3](09-newsletter.md#93-conferma-la-tua-iscrizione) |
| Richieste di iscrizione alla newsletter | 3 per indirizzo all'ora | [9.17](09-newsletter.md#917-limiti-e-regole) |
| Commenti dei lettori | 5 ogni 10 minuti | [2.9.2](02-account.md#292-cosa-può-fare-un-lettore) |
| Termine di risposta GDPR | 30 giorni | [11.9](11-privacy-and-data.md#119-richieste-fatte-al-di-fuori-della-app) |

## 13.15 Risoluzione dei problemi per messaggio

La tabella elenca i messaggi che l'applicazione mostra, il loro significato e cosa fare. I messaggi del server seguono la lingua dell'interfaccia: con l'interfaccia in inglese compaiono in inglese. Ogni capitolo ha la propria tabella dei problemi, con più dettagli.

| Messaggio | Significato | Cosa fare |
| --- | --- | --- |
| *Username di conferma non corretto.* | Lo username digitato per eliminare l'account non corrisponde | Scrivi il tuo username esattamente. |
| *Un Super Admin non può cancellare il proprio account da qui.* | L'account Super Admin non può essere eliminato dal profilo | Chiedi a un altro amministratore il passo successivo. |
| *Il blog primario non può essere trasferito.* | Lo spazio principale di un sito solo non può cambiare proprietario | Lo spazio principale resta al proprietario. |
| *Limite massimo di N spazi per utente raggiunto.* | Possiedi il numero massimo di spazi (N è il limite della piattaforma) | Elimina uno spazio che non usi, oppure chiedi all'amministratore di alzare il limite. |
| *'\<slug\>' è un nome riservato alla piattaforma.* | Lo slug è riservato | Scegli un altro slug. |
| *Lo slug può contenere solo lettere minuscole, numeri e trattini.* | Lo slug contiene un carattere non valido | Usa lettere minuscole, cifre e trattini singoli. |
| *Il frammento selezionato supera il 15% del testo del post.* | Il frammento è troppo lungo | Seleziona un passaggio più corto. |
| *Accedi per salvare i frammenti* | Non hai effettuato l'accesso | Accedi. |
| *Scrivi almeno 2 caratteri.* | Il testo di ricerca è troppo corto | Scrivi almeno 2 caratteri. |
| *Troppe richieste. Attendi un momento e riprova.* | Troppe richieste in poco tempo | Attendi e riprova. |
| *Registrazione non disponibile: questa istanza è configurata per un singolo proprietario.* | La modalità solo ha un proprietario, e la registrazione è chiusa | Accedi con l'account del proprietario, oppure chiedi un account lettore quando sono attivi. |
| *Ricerca non disponibile. Riprova.* | Il servizio di ricerca non ha risposto | Riprova più tardi. |
| **Registrazione dei lettori non attiva su questo sito.** | Gli account lettore sono disattivati | Chiedi all'amministratore. |
| **Link non valido: manca il codice di disiscrizione.** | Il link di disiscrizione non ha il codice | Usa il link completo dell'email. |
| **Link scaduto o non valido** (conferma) | Il link è errato, scaduto o sostituito da uno più recente | Iscriviti di nuovo. |
| **Impossibile inviare la segnalazione** | Errore di rete, oppure il server ha rifiutato la segnalazione, per esempio perché il contenuto è tuo | Riprova più tardi. Se il contenuto è tuo, non c'è nulla da segnalare. |
| **Impossibile salvare il frammento.** | La selezione è troppo lunga, oppure la rete ha fallito | Seleziona un passaggio più corto e riprova. |
| **Nulla da mappare** | Nessun contenuto da mostrare sulla mappa, oppure i filtri lo nascondono | Rimuovi i filtri. |

## 13.16 Risoluzione dei problemi per sintomo

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| Non riesco ad accedere, e l'email è corretta | La password è errata, l'account è disattivato, oppure è raggiunto il limite di tentativi | Reimposta la password. Attendi che il limite si azzeri. Chiedi all'amministratore se l'account è disattivato. |
| Il secondo passaggio dell'accesso non accetta il mio codice | Il codice è errato o scaduto, oppure ci sono stati troppi tentativi | Inserisci l'ultimo codice. Attendi se è raggiunto il limite. |
| Le mie modifiche non compaiono nel sito pubblico | Il post è una bozza, pianificato, in revisione o nascosto, oppure la pagina è in cache | Controlla lo stato del post. Ricarica la pagina. |
| L'immagine non si vede | Il file è ancora in elaborazione, oppure l'immagine è stata rimossa | Carica di nuovo l'immagine. Controlla la libreria dei media. |
| L'immagine è sfocata | L'immagine ha un avviso sul contenuto | Clicca il controllo per rivelarla sull'immagine. |
| L'email della newsletter non arriva | L'email è nella cartella spam, oppure l'indirizzo è sbagliato | Controlla la cartella spam. Iscriviti di nuovo con l'indirizzo corretto. |
| Manca la scheda **Newsletter** | Non sei proprietario, autore o coautore dello spazio | Chiedi al proprietario. |
| Il feed non mostra il mio post | Il post non è pubblicato, è nascosto, oppure lo spazio è privato | Controlla lo stato del post e la visibilità dello spazio. |
| La ricerca non trova una parola del mio post | La parola non è nel titolo o nel corpo | Cerca una parola del titolo o del testo. |
| La mappa non mostra una bozza | **Includi bozze e pagine non pubblicate** è disattivato | Attiva l'opzione. |
| Il download dei miei dati non parte | Errore di rete, oppure la sessione è scaduta | Accedi di nuovo e riprova. |
| Non riesco a eliminare il mio account | Lo username digitato non corrisponde, oppure l'account è il Super Admin | Scrivi lo username esattamente. Per l'account Super Admin, chiedi all'amministratore. |
| Una pagina mostra la lingua sbagliata | Il cookie della lingua dell'interfaccia o la lingua del browser sono diversi | Scegli la lingua dal selettore delle lingue. |

## 13.17 Cosa inviare all'amministratore

Quando chiedi aiuto all'amministratore, invia le informazioni elencate qui sotto. Aiutano l'amministratore a trovare rapidamente la causa.

1. Il tuo username e l'indirizzo email del tuo account. Non inviare la password.
2. L'indirizzo della pagina (URL) dove si verifica il problema.
3. Il messaggio esatto sullo schermo, se presente.
4. L'orario del problema, con il fuso orario.
5. I passaggi che hai compiuto prima del problema.
6. Per una richiesta GDPR: il tipo di richiesta (esportazione o cancellazione) e la data in cui l'hai inviata.

> **Attenzione:** Non inviare mai la password, un codice di autenticazione a due fattori o un token API via email o in una richiesta di supporto.
> L'amministratore non ne ha mai bisogno.

---

[Precedente: 12. Sito personale solo](12-solo-personal-site.md) · [Indice](../README.md)
