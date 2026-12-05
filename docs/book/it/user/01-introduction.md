# 1. Introduzione

Notturni è una piattaforma open source per scrivere. Pubblichi post nel tuo spazio, invii
newsletter ai tuoi lettori e leggi il lavoro di altri autori. La piattaforma è multiutente,
multilingue e progettata per la conformità al GDPR. Non usa l'intelligenza artificiale: l'editor,
il feed e la ricerca lavorano sul testo che scrivi.

Questo capitolo spiega i concetti di base della piattaforma. Gli altri capitoli usano questi
termini, quindi leggilo per primo.

<!-- SCREENSHOT: Home page pubblica di un'istanza Notturni, utente non autenticato, con l'intestazione e i link Ultimi, Blog, Pubblicazioni, Chi siamo, Accedi e Crea un account -->
<!-- ![Home page pubblica di un'istanza Notturni](../../images/it/01-introduction-1.png) -->

## Indice

- [1.1 Cosa puoi fare con Notturni](#11-cosa-puoi-fare-con-notturni)
- [1.2 Modalità di distribuzione: piattaforma e solo](#12-modalità-di-distribuzione-piattaforma-e-solo)
- [1.3 Account e ruoli della piattaforma](#13-account-e-ruoli-della-piattaforma)
- [1.4 Ruoli su uno spazio](#14-ruoli-su-uno-spazio)
- [1.5 Il sito pubblico e la dashboard](#15-il-sito-pubblico-e-la-dashboard)
- [1.6 Lingue](#16-lingue)
- [1.7 Glossario](#17-glossario)
- [1.8 Limiti in sintesi](#18-limiti-in-sintesi)
- [1.9 Dove andare dopo](#19-dove-andare-dopo)

## 1.1 Cosa puoi fare con Notturni

Con un account Notturni puoi:

- Creare uno o più **spazi** (chiamati *blog* in alcune etichette e negli indirizzi del prodotto).
  Uno spazio è una raccolta pubblica o privata di post. Il limite per account è impostato dalla
  piattaforma: vedi il [capitolo 4](04-blogs.md).
- Scrivere **post** in un editor di testo formattato. L'editor salva il testo in Markdown. Vedi il
  [capitolo 5](05-writing-posts.md).
- Caricare e gestire immagini, riferimenti bibliografici e link. Vedi il
  [capitolo 6](06-media-and-references.md).
- Raggruppare i post in **pubblicazioni**, scrivere **pagine statiche** e gestire una **wiki** o uno
  spazio di documentazione, quando queste funzioni sono abilitate. Vedi il
  [capitolo 7](07-pages-publications-wiki.md).
- Accettare o moderare i **commenti** e segnalare contenuti ai moderatori. Vedi il
  [capitolo 8](08-comments-and-moderation.md).
- Gestire una **newsletter** per i tuoi iscritti. Vedi il [capitolo 9](09-newsletter.md).
- Leggere il feed, cercare, seguire persone e spazi e salvare brani dei post come
  **frammenti**. Vedi il [capitolo 10](10-reading-and-discovery.md).
- Esportare i tuoi dati ed eliminare il tuo account. Vedi il
  [capitolo 11](11-privacy-and-data.md).

Un lettore non ha bisogno di uno spazio. Un lettore può leggere i contenuti pubblici, seguire
gli autori e commentare, quando lo spazio lo consente. Alcune azioni richiedono un account con
accesso effettuato.

## 1.2 Modalità di distribuzione: piattaforma e solo

Un'istanza Notturni funziona in una di due modalità. L'amministratore sceglie la modalità con la
variabile d'ambiente `NOCT_DEPLOYMENT_MODE`. Non puoi cambiarla dall'interfaccia. Leggi il
Manuale amministratore per i dettagli.

| Modalità | Chi la usa | Cosa cambia per te |
| --- | --- | --- |
| **Piattaforma** (predefinita, `platform`) | Molti utenti su una stessa istanza. Ogni utente ha un account e può possedere fino al limite della piattaforma di spazi. | Sono disponibili la directory delle persone (`/users`) e le funzioni di scoperta. Ogni spazio ha un proprio indirizzo. Sono mostrati interessi, sigillo di verifica ed etichette dei ruoli. |
| **Solo** (`solo`) | Un solo proprietario che gestisce un sito personale. | Il primo account registrato diventa Super Admin. La registrazione pubblica si chiude. Il sito ha un **blog principale** che è la home page `/`. Interessi, frammenti e sigillo di verifica non sono disponibili. Gli altri spazi si raggiungono tramite percorso, non tramite sottodominio. |

> **Nota:** In modalità solo, la dashboard dell'utente nasconde alcune voci. La voce Frammenti e il
> selettore degli interessi non sono mostrati. Una pagina non disponibile nella modalità corrente
> restituisce `404`.

La modalità solo può anche consentire gli **account lettore**: visitatori che confermano un indirizzo
email per commentare o seguire il sito. L'amministratore li abilita. Vedi il
[capitolo 2](02-account.md#29-account-lettore-solo-in-modalità-solo).

Il sito solo è descritto nel [capitolo 12](12-solo-personal-site.md).

**Solo in modalità piattaforma** e **Solo in modalità solo** indicano le funzioni che funzionano in una
sola modalità.

## 1.3 Account e ruoli della piattaforma

Ogni persona che accede ha un **ruolo sulla piattaforma**. Il ruolo dà accesso a parti dell'istanza.
È separato dai ruoli su uno spazio (vedi [1.4](#14-ruoli-su-uno-spazio)).

| Ruolo sulla piattaforma | Etichetta nell'interfaccia | Cosa può fare il ruolo |
| --- | --- | --- |
| `super_admin` | Super admin | Tutto ciò che può fare un amministratore. L'account Super Admin è sempre escluso dalla directory degli utenti, e questo non si può cambiare dall'interfaccia. Quando l'autenticazione a due fattori è attiva, la modifica richiede una conferma step-up. Il primo Super Admin è creato al momento della distribuzione. |
| `amministratore` | Amministratore | Apre l'area di amministrazione (`/admin`) e gestisce utenti, spazi, impostazioni e moderazione. |
| `moderatore` | Moderatore | Apre le pagine di moderazione dell'area di amministrazione (per esempio segnalazioni e commenti). Non gestisce utenti né impostazioni. |
| `utente` | Utente | Il ruolo predefinito per un nuovo account. Può creare spazi e scrivere, entro i limiti della piattaforma. |

Gli account lettore (modalità solo, facoltativi) hanno uno stato proprio. Un lettore può usare solo un
piccolo insieme di pagine: il profilo, i commenti, le segnalazioni, i follow, l'esportazione dei dati e
l'eliminazione dell'account. Ogni altra rotta autenticata restituisce `403`.

> **Attenzione:** I ruoli sulla piattaforma e i ruoli su uno spazio sono indipendenti. Un
> amministratore non scrive su uno spazio di un'altra persona, a meno che il proprietario dello spazio
> non lo inviti. Essere amministratore non ti dà un ruolo su uno spazio.

## 1.4 Ruoli su uno spazio

Uno spazio ha un **proprietario**. Il proprietario può aggiungere **collaboratori**. Ogni collaboratore
ha uno dei ruoli seguenti. Nell'interfaccia il proprietario è mostrato come **proprietario**.

| Ruolo | Etichetta | Può fare |
| --- | --- | --- |
| Proprietario (`owner`) | Proprietario | Tutto sullo spazio: impostazioni, aspetto, esportazione Git, collaboratori, inviti, trasferimento, sospensione ed eliminazione. |
| Autore (`autore`) | Autore | Scrive post e pagine, usa pubblicazioni, note, media e strumenti della newsletter. Pubblica i propri post. |
| Coautore (`co_autore`) | Coautore | Le stesse capacità di un autore. Il proprietario invita i coautori. |
| Revisore (`revisore`) | Revisore | Legge i post e lo schema, riporta una bozza allo stato di bozza e approva i post in revisione. Un revisore non può scrivere nuovi post. |
| Mediatore (`mediatore`) | Mediatore | Modera i commenti dello spazio. |

Dalla dashboard il proprietario può invitare solo coautori e mediatori. I ruoli **autore** e
**revisore** non sono offerti nella dashboard, quindi questo libro non descrive come assegnarli.
Vedi il [capitolo 4](04-blogs.md#47-collaboratori-e-inviti).

> **Nota:** Uno spazio privato è un diario personale. Solo il proprietario può scrivere, anche se un
> collaboratore ha un ruolo.
>
> **Nota:** In modalità solo le etichette dei ruoli sono nascoste. I permessi restano attivi.

## 1.5 Il sito pubblico e la dashboard

Notturni ha due parti che usi dallo stesso browser.

- **Il sito pubblico** è ciò che vedono i lettori. Ha un'intestazione con i link **Ultimi**, **Blog**,
  **Pubblicazioni**, **Chi siamo** e **Persone** (la directory delle persone, modalità piattaforma).
  Quando non hai effettuato l'accesso, l'intestazione mostra **Accedi** e **Crea un account**. Quando
  hai effettuato l'accesso, mostra **Dashboard**.
- **La dashboard** è la tua area privata, in `/dashboard`. Il menu a sinistra raggruppa le voci in
  sezioni. Le voci dipendono dal tuo ruolo.

Il menu della dashboard per un utente standard ha queste voci, in quest'ordine:

| Sezione | Voce | Percorso |
| --- | --- | --- |
| Contenuti | **I miei spazi** | `/dashboard` |
| Contenuti | **Post** | `/dashboard/post` |
| Contenuti | **Pubblicazioni** | `/dashboard/pubblicazioni` |
| Contenuti | **Media** | `/dashboard/media` |
| Archivio | **Bibliografia** | `/dashboard/bibliografia` |
| Archivio | **Link** | `/dashboard/link` |
| Archivio | **Mappa** | `/dashboard/mappa` (non mostrata sugli schermi piccoli) |
| Archivio | **Frammenti** | `/dashboard/frammenti` (solo in modalità piattaforma) |
| Account | **Profilo** | `/dashboard/profile` |
| Account | **Token API** | `/dashboard/token` |

Se sei amministratore o moderatore, il menu aggiunge la voce **AMMINISTRAZIONE**, che apre `/admin`,
dopo le voci dell'account.

Un lettore vede una sola voce, **Il mio profilo**, che apre `/dashboard/profile`.

<!-- SCREENSHOT: Barra laterale della dashboard con le sezioni Contenuti, Archivio e Account, per un utente standard in modalità piattaforma -->
<!-- ![Barra laterale della dashboard per un utente standard](../../images/it/01-introduction-2.png) -->

Su uno schermo piccolo il menu è una barra in basso. Le voci che non sono mostrate lì restano
disponibili dal pulsante **Altro**.

Alcune pagine della dashboard richiedono uno spazio. Se non hai ancora uno spazio, la pagina **I miei
spazi** mostra **Ancora nessun spazio** e un modulo per crearlo. Vedi il [capitolo 4](04-blogs.md).

## 1.6 Lingue

Notturni separa tre tipi di lingua. Tienili distinti quando configuri il tuo account.

| Impostazione | Dove | Cosa cambia |
| --- | --- | --- |
| **Lingua dell'interfaccia** | Profilo, sezione **Lingue** | Le etichette, i menu e i messaggi dell'interfaccia. Non cambia mai i tuoi post. È salvata nel tuo account, quindi si applica su ogni dispositivo. |
| **Lingua madre** | Profilo, sezione **Lingue** | La lingua in cui scrivi. Usata dal filtro della directory e come predefinita per i tuoi contenuti. |
| **Lingue di fallback** | Profilo, sezione **Lingue** | Fino a 5 lingue. Usate per tradurre i tuoi contenuti e come lingue alternative per i lettori. |

La lingua dell'interfaccia può essere **Italiano** o **English**. La lingua dei contenuti è libera:
puoi scrivere in uno qualsiasi dei codici ISO 639-1 accettati dalla piattaforma (per esempio `it`,
`en`, `de`). Ogni spazio ha una lingua predefinita e può aggiungerne altre (vedi il
[capitolo 4](04-blogs.md#44-lingue)). Ogni post può avere delle traduzioni (vedi il
[capitolo 5](05-writing-posts.md)).

## 1.7 Glossario

I termini seguenti sono usati nell'interfaccia e in questo libro. La prima colonna mostra il termine
che vedi nel prodotto. Dove il codice usa un altro nome, il nome del codice è mostrato tra parentesi.

| Termine | Significato |
| --- | --- |
| **Spazio** (`blog`) | Una raccolta di post con un proprio indirizzo, impostazioni, aspetto e membri. Nel prodotto, ogni raccolta è uno spazio. Il suo tipo è **Blog**, **Wiki** o **Documentazione**. La maggior parte delle etichette dice *spazio*. Alcuni percorsi e alcune etichette dicono ancora *blog*. |
| **Blog** | Uno spazio di tipo Blog: articoli in ordine cronologico. È il tipo predefinito. |
| **Wiki** e **Documentazione** | Tipi di spazio con un albero di pagine e link interni. Sono **sperimentali**: sono disponibili solo quando l'amministratore abilita le funzioni sperimentali. |
| **Proprietario** | L'account che ha creato uno spazio. Solo il proprietario può eliminare, trasferire, sospendere o esportare lo spazio. |
| **Slug** | Il nome breve di uno spazio, usato nel suo indirizzo. Per esempio, `mio-diario`. Una volta creato lo spazio, lo slug non si può cambiare. |
| **Blog principale** | Solo in modalità solo. Lo spazio che è la home page `/` del sito. |
| **Post** | Un testo scritto in uno spazio. Ha un titolo, un corpo, uno stato e, facoltativamente, un'immagine di copertina, tag, una categoria e traduzioni. |
| **Bozza** | Un post non ancora pubblicato. |
| **In revisione** | Un post che un autore ha inviato alla revisione. Un revisore o il proprietario lo pubblica. |
| **Pianificato** | Un post con una data di pubblicazione futura. Diventa visibile in quella data. |
| **Pubblicato** | Un post che i lettori possono vedere. |
| **Nascosto** | Un post pubblicato ma nascosto dalle pagine pubbliche. |
| **Pubblicazione** | Un insieme di post raggruppati come capitoli, con un indice. Vedi il [capitolo 7](07-pages-publications-wiki.md). |
| **Pagina statica** | Una pagina di uno spazio, come *Chi siamo* o *Contatti*. Le pagine statiche devono essere abilitate per lo spazio. |
| **Frammento** | Un brano di un post che un lettore seleziona e salva. Solo in modalità piattaforma. Un frammento può essere al massimo il 15% del post. |
| **Nota** | Una nota a piè di pagina di un post, oppure una voce della libreria delle note dello spazio. |
| **Bibliografia** | Un elenco di riferimenti di uno spazio o di un post. |
| **Newsletter** | Un'email che il proprietario invia agli iscritti di uno spazio. |
| **Username** | Il tuo identificativo unico in Notturni. Nelle menzioni e nei link si scrive con `@`, per esempio `@mario`. Compare nell'indirizzo del tuo profilo. |
| **Alias** (pseudonimo) | Un nome pubblico che sostituisce il tuo username in un post o in uno spazio. L'alias può essere diverso dal tuo nome reale. |
| **Nome visualizzato** | Un alias pubblico facoltativo sul tuo profilo. |
| **Segui** | Un abbonamento a una persona o a uno spazio. I follower vedono i nuovi contenuti dell'account seguito nel feed. |
| **Interesse** | Un tag della lista della piattaforma che scegli nel tuo profilo per trovare persone con gli stessi interessi. Solo in modalità piattaforma. |
| **Sigillo di verifica** | Un livello mostrato accanto a un profilo: *bronzo* (dominio personalizzato verificato), *argento*, *oro* o *blu*. Solo in modalità piattaforma. |
| **Account lettore** | Solo in modalità solo. Un account per un visitatore che conferma un indirizzo email per commentare e seguire. |
| **Super Admin** | Il ruolo sulla piattaforma che ha tutti i diritti di un amministratore. |
| **Step-up** | Una seconda conferma che alcune azioni sensibili richiedono, con la password attuale o con un codice. Vedi il [capitolo 2](02-account.md#210-conferma-di-azioni-sensibili-step-up). |

## 1.8 Limiti in sintesi

La piattaforma applica i limiti seguenti. L'amministratore può modificare il limite di spazi per
account (`max_blogs_per_user`, predefinito `5`). Gli altri valori sono fissi nel codice. Il capitolo
che descrive ogni funzione riporta le regole complete.

| Elemento | Limite | Note |
| --- | --- | --- |
| Spazi per account | 5 per impostazione predefinita | Impostazione della piattaforma. Conta ogni spazio di cui sei proprietario. In modalità solo il blog principale non conta. |
| Slug dello spazio | Da 4 a 63 caratteri | Lettere minuscole, cifre e trattini singoli. I nomi riservati sono rifiutati. Vedi il [capitolo 4](04-blogs.md#42-regole-per-nome-e-indirizzo). |
| Titolo dello spazio | 255 caratteri | Non può essere vuoto. |
| Sottotitolo dello spazio | 64 caratteri | Facoltativo. |
| Descrizione dello spazio | 256 caratteri | Facoltativa. |
| Username | Da 3 a 32 caratteri | Lettere minuscole e cifre, con un singolo `-` o `_` tra le parti. Una modifica ogni 5 giorni. Vedi il [capitolo 3](03-profile.md#32-username). |
| Password | Almeno 10 caratteri, al massimo 1024 byte | Si applica alla registrazione, alla modifica e al ripristino della password. |
| Link social su un profilo | 5 | Solo URL HTTP o HTTPS. |
| Lingue di fallback su un profilo | 5 | I duplicati sono rimossi. |
| Interessi su un profilo | 5 | Solo in modalità piattaforma. |
| Immagine del profilo (avatar) | 2 MiB | PNG, JPEG o WebP. |
| Caricamento di immagini | 25 MiB per immagine | Mostrato nel modulo dell'immagine di copertina dello spazio. |
| Palette di uno spazio | 5 colori | Saturazione inferiore al 90%. |
| Font di uno spazio | 3 font diversi | Un font serif, un font sans-serif e un font monospazio sono scelti dalla lista della piattaforma. |
| Piè di pagina dello spazio | 5000 caratteri per colonna | Markdown. Sostituzione facoltativa delle colonne 1 e 2. |
| Frammento di un post | 15% del post | Solo in modalità piattaforma. |
| Link di esportazione | Valido 7 giorni | Esportazione dello spazio. Vedi il [capitolo 4](04-blogs.md#411-zona-pericolosa). |
| Periodo di tolleranza per l'eliminazione dello spazio | 30 giorni | Dopo il periodo di tolleranza lo spazio viene cancellato. |

## 1.9 Dove andare dopo

- Per creare un account e accedere, leggi il [capitolo 2, Account](02-account.md).
- Per impostare la tua identità pubblica, leggi il [capitolo 3, Profilo](03-profile.md).
- Per creare il tuo primo spazio, leggi il [capitolo 4, Blog](04-blogs.md).
- Per scrivere il tuo primo post, leggi il [capitolo 5, Scrivere post](05-writing-posts.md).

Se qualcosa non funziona, leggi il [capitolo 13, FAQ](13-faq.md).

---

Precedente: nessuno · [Indice](../README.md) · [Successivo: 2. Account](02-account.md)
