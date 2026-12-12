# 12. Sito personale solo

In modalità **solo** (`NOCT_DEPLOYMENT_MODE=solo`), una persona gestisce l'istanza come sito personale. Il proprietario è l'unico
Super Admin. Il sito ha uno **spazio principale**, che è la home page del sito a `/`. Gli altri spazi si raggiungono con il percorso.
I lettori possono avere un account quando l'amministratore lo attiva.

Questo capitolo descrive la modalità solo dal punto di vista del proprietario. Spiega come è organizzato il sito, come funzionano gli indirizzi,
quali funzioni sono diverse e cosa possono fare i lettori. La modalità piattaforma è descritta negli altri capitoli di questo manuale.
Le differenze sono elencate in [12.9](#129-differenze-tra-modalità-solo-e-piattaforma).

> **Solo in modalità solo.** Questo capitolo vale solo per un'istanza che gira in modalità solo. Se non sei sicuro della modalità,
> chiedi all'amministratore. Un'istanza in modalità piattaforma mostra la home della piattaforma, la scheda **Seguiti** e la directory
> degli spazi, come descritto nel [capitolo 10](10-reading-and-discovery.md).

## Indice

- [12.1 Il proprietario e il primo account](#121-il-proprietario-e-il-primo-account)
- [12.2 Lo spazio principale](#122-lo-spazio-principale)
- [12.3 Indirizzi del sito](#123-indirizzi-del-sito)
- [12.4 Altri spazi su un sito solo](#124-altri-spazi-su-un-sito-solo)
- [12.5 Slug e nomi riservati su un sito solo](#125-slug-e-nomi-riservati-su-un-sito-solo)
- [12.6 Account lettore](#126-account-lettore)
- [12.7 Funzioni della comunità sul sito](#127-funzioni-della-comunità-sul-sito)
- [12.8 Newsletter su un sito solo](#128-newsletter-su-un-sito-solo)
- [12.9 Differenze tra modalità solo e piattaforma](#129-differenze-tra-modalità-solo-e-piattaforma)
- [12.10 Lista di controllo del proprietario](#1210-lista-di-controllo-del-proprietario)
- [12.11 Limiti e regole](#1211-limiti-e-regole)
- [12.12 Problemi su un sito solo](#1212-problemi-su-un-sito-solo)

<!-- SCREENSHOT: Home pubblica di un sito solo che mostra lo spazio principale come home, con il titolo del sito, l'elenco dei post e la barra laterale con il riquadro di iscrizione alla newsletter -->
<!-- ![Home di un sito solo con lo spazio principale](../../images/it/12-solo-personal-site-1.png) -->

## 12.1 Il proprietario e il primo account

Il primo account registrato su un'istanza solo diventa il **Super Admin**. La piattaforma poi chiude la registrazione pubblica: ogni
tentativo successivo di creare un account restituisce il messaggio **Registrazione non disponibile: questa istanza è configurata per un singolo proprietario.**

Il proprietario è il Super Admin attivo più anziano dell'istanza. La piattaforma crea lo spazio principale per il proprietario alla prima
registrazione. Se l'amministratore crea il Super Admin dalla configurazione, la piattaforma crea lo spazio principale all'avvio.

L'account del proprietario è un account Super Admin. L'area di amministrazione è descritta nel Manuale amministratore.

> **Nota:** Il Super Admin non può eliminare l'account dalla pagina del profilo. La pagina restituisce il messaggio *Un Super Admin
> non può cancellare il proprio account da qui.* Vedi il [capitolo 11](11-privacy-and-data.md).

## 12.2 Lo spazio principale

Lo spazio principale è lo spazio centrale del sito. Ha queste proprietà:

- Il suo indirizzo è l'indirizzo del sito: `/`. Non ha uno slug nell'indirizzo.
- È creato per il proprietario. Quando l'istanza parte e lo spazio principale manca, la piattaforma lo crea per il Super Admin più anziano.
- Il suo nome deriva dal nome del sito che l'amministratore imposta (`NOCT_SITE_NAME`). Senza questa impostazione, il nome è lo username del proprietario.
- Non conta nel limite di spazi per account (5 per impostazione predefinita).
- Non può essere trasferito a un altro utente. Se provi, compare il messaggio *Il blog primario non può essere trasferito.*
- Puoi cambiarne le impostazioni, l'aspetto, i membri e i contenuti come per qualsiasi altro spazio. Vedi il [capitolo 4](04-blogs.md).

La home `/` del sito mostra lo spazio principale. Mostra i post dello spazio e il riquadro di iscrizione alla newsletter (vedi il
[capitolo 9](09-newsletter.md)).

## 12.3 Indirizzi del sito

Su un sito solo, gli indirizzi sono costruiti a partire dallo spazio principale e dagli altri spazi.

| Cosa | Indirizzo | Note |
| --- | --- | --- |
| Home del sito | `/` | Mostra lo spazio principale. |
| Un post dello spazio principale | `/post/<slug-del-post>` | Il segmento `post` è fisso. |
| Un post di un altro spazio | `/<slug-dello-spazio>/<slug-del-post>` | Lo slug dello spazio viene prima. |
| Home di un altro spazio | `/<slug-dello-spazio>` | Lo spazio si raggiunge con il percorso. |
| Profilo pubblico di un utente | `/u/<username>` | Uguale nelle due modalità. |
| Pagine del sito gestite dall'amministratore | `/p/<slug-della-pagina>` | Le pagine del sito includono le pagine legali. |
| Accesso e registrazione | `/login`, `/register` | La registrazione è chiusa per i nuovi account, tranne gli account lettore quando sono attivi. |

I sottodomini non sono usati su un sito solo. Gli altri spazi si raggiungono con il percorso, come nella tabella.

## 12.4 Altri spazi su un sito solo

Puoi creare altri spazi, oltre allo spazio principale.

1. Apri la dashboard e clicca **Nuovo spazio**, oppure apri `/dashboard`.
2. Inserisci lo **Slug**, il **Titolo** e, facoltativamente, il **Sottotitolo**.
3. Scegli la **Visibilità**.
4. Clicca **Crea**.

Il nuovo spazio si trova a `/<slug>`. Ha una propria home, propri post, proprie pagine e proprie impostazioni. Conta nel limite di spazi per account
(5 per impostazione predefinita). Lo spazio principale non conta.

Le regole per lo slug sono in [12.5](#125-slug-e-nomi-riservati-su-un-sito-solo). Il modulo di creazione e le impostazioni sono gli
stessi del [capitolo 4](04-blogs.md).

## 12.5 Slug e nomi riservati su un sito solo

Su un sito solo, le regole per lo slug sono più semplici che su una piattaforma:

- Uno slug può contenere lettere minuscole, cifre e trattini singoli. Non può iniziare o finire con un trattino.
- Uno slug può avere al massimo **63 caratteri**. Non c'è una lunghezza minima.
- Uno slug non può essere il nome di una pagina del sito, per esempio `dashboard`, `login`, `media` o `users`. Il messaggio è *'\<slug\>' è in conflitto con una pagina del sito.*

Scegli un nome che non sia il nome di una pagina del sito: un nome personale è una buona scelta.

> **Nota:** I nomi che la piattaforma riserva in un'istanza in modalità piattaforma (per esempio `blog`, `www` o `mail`) non sono riservati
> su un sito solo. Controlla la tabella delle regole per lo slug nel [capitolo 4](04-blogs.md#42-regole-per-nome-e-indirizzo).

## 12.6 Account lettore

Gli account lettore permettono ai visitatori di commentare il sito e di seguire il proprietario e gli spazi. Un lettore non scrive post
e non ha uno spazio. La descrizione completa dell'account lettore è nel [capitolo 2](02-account.md#29-account-lettore-solo-in-modalità-solo).

L'amministratore attiva gli account lettore nell'area di amministrazione. L'opzione è disponibile solo quando:

- l'istanza ha un server SMTP funzionante (i codici di conferma sono inviati via email), e
- l'istanza ha un segreto Turnstile per il captcha (il controllo anti-abuso del modulo di registrazione).

Se manca uno di questi requisiti, l'amministratore non può attivare l'opzione, e resta la pagina **Registrazione dei lettori non attiva su questo sito.**

Dopo che attivi gli account lettore:

1. I visitatori aprono `/register`. Vedono il modulo per i lettori.
2. Un lettore conferma l'indirizzo email con un codice di 6 cifre, e poi sceglie uno username e una password.
3. Un lettore può commentare, segnalare contenuti e seguire il proprietario e gli spazi.
4. Un lettore non può aprire la dashboard, tranne **Il mio profilo**.

I commenti di un lettore restano in attesa di moderazione finché tre di essi non sono approvati (vedi il
[capitolo 8](08-comments-and-moderation.md) e il [capitolo 2](02-account.md#29-account-lettore-solo-in-modalità-solo)).

## 12.7 Funzioni della comunità sul sito

Queste funzioni funzionano su un sito solo, con le stesse regole della piattaforma:

| Funzione | Dove in questo manuale | Note su un sito solo |
| --- | --- | --- |
| Commenti sui post | [Capitolo 8](08-comments-and-moderation.md) | I commenti anonimi e quelli dei lettori seguono la politica di commento del post. |
| Segnalazioni di contenuti | [Capitolo 8](08-comments-and-moderation.md) | Lettori e utenti possono segnalare contenuti. |
| Newsletter per i lettori | [Capitolo 9](09-newsletter.md) | Il proprietario invia campagne agli iscritti confermati dello spazio. |
| Seguire uno spazio o un utente | [Capitolo 10](10-reading-and-discovery.md) | I lettori possono seguire il proprietario e gli spazi. |
| Ricerca | [Capitolo 10](10-reading-and-discovery.md) | La casella di ricerca trova i post del sito. |
| Mappa delle connessioni | [Capitolo 10](10-reading-and-discovery.md) | Disponibile nella dashboard, con le stesse opzioni. |
| Esportazione dei dati ed eliminazione dell'account | [Capitolo 11](11-privacy-and-data.md) | I lettori possono esportare ed eliminare i propri account. |

## 12.8 Newsletter su un sito solo

La newsletter funziona sullo spazio principale e sugli altri spazi nello stesso modo che su una piattaforma (vedi il
[capitolo 9](09-newsletter.md)). Due regole sono diverse:

- Su un sito solo, uno spazio può sempre usare un proprio server SMTP per la newsletter. La piattaforma non deve consentirlo.
- La newsletter di uno spazio usa prima il server SMTP salvato per quello spazio. Il capitolo 9 descrive gli altri livelli.

L'email di conferma dell'iscrizione e le email dell'account usano sempre l'SMTP del sito.

## 12.9 Differenze tra modalità solo e piattaforma

| Argomento | Modalità piattaforma | Modalità solo |
| --- | --- | --- |
| Home `/` | Il feed dei post di tutti gli spazi pubblici, i tag di tendenza e la directory degli spazi | Lo spazio principale |
| Registrazione | Come impostata dall'amministratore | Chiusa dopo il primo account. Gli account lettore sono possibili quando attivi. |
| Spazi per account | 5 per impostazione predefinita. Conteggiati per ogni spazio. | 5 per impostazione predefinita. Lo spazio principale non conta. |
| Regole per lo slug | Da 4 a 63 caratteri, nomi riservati rifiutati | Fino a 63 caratteri, nomi delle pagine del sito rifiutati |
| Indirizzo di uno spazio | `<slug>.<host-del-sito>` con sottodomini, oppure percorso | Solo percorso |
| Interessi | Disponibili nel profilo e nella directory degli utenti | Non mostrati |
| Frammenti | Disponibili | Non disponibili. La dashboard non mostra la voce, e l'azione di salvataggio non è mostrata. |
| Scheda Seguiti | Disponibile nella home | Non applicabile: la home è lo spazio principale |
| Directory degli spazi nella home | Mostrata | Non mostrata nella home |
| Eliminazione dell'account del Super Admin | Non applicabile | Non consentita dalla pagina del profilo |
| Newsletter con SMTP per spazio | Solo se l'amministratore la consente | Sempre consentita |

## 12.10 Lista di controllo del proprietario

Usa questa lista dopo aver configurato il sito.

1. Accedi con l'account del proprietario e apri **Profilo** (`/dashboard/profile`). Imposta il nome visualizzato, la bio e l'avatar.
2. Apri lo spazio principale dalla dashboard. Imposta il titolo, il sottotitolo e la descrizione nella scheda **Impostazioni** (vedi il
   [capitolo 4](04-blogs.md)).
3. Scegli l'aspetto dello spazio nella scheda **Aspetto** → **Tema**.
4. Scrivi il tuo primo post nella scheda **Contenuti** → **Post** (vedi il [capitolo 5](05-writing-posts.md)).
5. Decidi se i lettori possono creare account. Chiedi all'amministratore di attivare gli account lettore, se li vuoi.
6. Decidi se vuoi una newsletter. Attiva **Avvisa gli iscritti a ogni nuovo post** nella scheda **Newsletter**, se la vuoi
   (vedi il [capitolo 9](09-newsletter.md)).
7. Scarica una copia dei tuoi dati da **Privacy e dati** nel profilo, e conservala in un luogo sicuro (vedi il
   [capitolo 11](11-privacy-and-data.md)).

## 12.11 Limiti e regole

| Voce | Regola |
| --- | --- |
| Account sull'istanza | Un proprietario (Super Admin). Account lettore quando attivi. |
| Spazi per account | 5 per impostazione predefinita, lo spazio principale non conta. |
| Slug | Lettere minuscole, cifre e trattini singoli. Fino a 63 caratteri. |
| Spazio principale | Creato con il proprietario. Non può essere trasferito. |
| Commenti dei lettori | Restano in attesa di moderazione finché tre non sono approvati. |
| Frequenza dei commenti dei lettori | Al massimo 5 commenti ogni 10 minuti. |
| Codice del lettore | Valido per 30 minuti. |
| Frammenti | Non disponibili. |
| Interessi | Non disponibili. |

## 12.12 Problemi su un sito solo

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| *Registrazione non disponibile: questa istanza è configurata per un singolo proprietario.* | Il sito ha già un proprietario, e la registrazione è chiusa | Accedi con l'account del proprietario. I lettori si registrano solo quando gli account lettore sono attivi. |
| Il messaggio **Registrazione dei lettori non attiva su questo sito.** | Gli account lettore sono disattivati, oppure manca l'SMTP o il captcha | Chiedi all'amministratore di attivare gli account lettore dopo aver configurato SMTP e captcha. |
| La home mostra lo spazio principale, non il feed | Modalità solo | Questo è il comportamento previsto. Il feed non fa parte della modalità solo. |
| *'\<slug\>' è in conflitto con una pagina del sito.* | Lo slug è il nome di una pagina del sito | Scegli un altro slug, per esempio un nome personale. |
| *Il blog primario non può essere trasferito.* | Hai provato a trasferire lo spazio principale | Lo spazio principale resta al proprietario. |
| *Un Super Admin non può cancellare il proprio account da qui.* | Il proprietario ha provato a eliminare l'account | L'account del proprietario non può essere eliminato dalla pagina del profilo. Chiedi all'amministratore il passo successivo. |
| La voce **Frammenti** manca nella dashboard | Modalità solo | I frammenti non sono disponibili in modalità solo. |
| I lettori non possono commentare | Gli account lettore sono disattivati, oppure la politica di commento è **Commenti disattivati** | Controlla l'impostazione degli account lettore e la politica del post. |

---

[Precedente: 11. Privacy e dati](11-privacy-and-data.md) · [Indice](../README.md) · [Successivo: 13. FAQ e risoluzione dei problemi](13-faq.md)
