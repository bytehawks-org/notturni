# 11. Privacy e dati

Questo capitolo spiega quali dati personali Notturni conserva su di te, cosa possono vedere gli altri, come scarichi una copia
dei tuoi dati, come elimini il tuo account e come la piattaforma gestisce una richiesta che fai fuori dall'applicazione.
Descrive anche le pagine legali dell'installazione.

Il capitolo descrive il lato dell'utente. Il lato amministrativo della coda GDPR, le impostazioni di conservazione e i documenti
legali sono nel Manuale amministratore. Il tuo accesso, le tue sessioni e i tuoi token API sono nel [capitolo 2](02-account.md).
I campi del tuo profilo sono nel [capitolo 3](03-profile.md). I commenti e le segnalazioni sono nel
[capitolo 8](08-comments-and-moderation.md). Le iscrizioni alla newsletter sono nel [capitolo 9](09-newsletter.md).

> **Nota:** Le funzioni GDPR sono un modulo facoltativo (`gdpr`), attivo per impostazione predefinita. Il modulo richiede
> i moduli `users` e `audit`. L'esportazione e l'eliminazione dell'account descritte qui sono le funzioni self-service di questo modulo.

## Indice

- [11.1 Quali dati Notturni conserva su di te](#111-quali-dati-notturni-conserva-su-di-te)
- [11.2 Cosa possono vedere gli altri](#112-cosa-possono-vedere-gli-altri)
- [11.3 Impostazioni della privacy nel profilo](#113-impostazioni-della-privacy-nel-profilo)
- [11.4 Scarica una copia dei tuoi dati](#114-scarica-una-copia-dei-tuoi-dati)
- [11.5 Cosa contiene il file esportato](#115-cosa-contiene-il-file-esportato)
- [11.6 Elimina il tuo account](#116-elimina-il-tuo-account)
- [11.7 Cosa rimuove la cancellazione e cosa conserva](#117-cosa-rimuove-la-cancellazione-e-cosa-conserva)
- [11.8 Spazi di tua proprietà prima di eliminare il tuo account](#118-spazi-di-tua-proprietà-prima-di-eliminare-il-tuo-account)
- [11.9 Richieste fatte al di fuori della app](#119-richieste-fatte-al-di-fuori-della-app)
- [11.10 Dati sulla tua attività: letture e registro di audit](#1110-dati-sulla-tua-attività-letture-e-registro-di-audit)
- [11.11 Frammenti e dati della newsletter](#1111-frammenti-e-dati-della-newsletter)
- [11.12 Pagine legali: informativa privacy e cookie policy](#1112-pagine-legali-informativa-privacy-e-cookie-policy)
- [11.13 Cookie e dati locali](#1113-cookie-e-dati-locali)
- [11.14 Limiti e scadenze](#1114-limiti-e-scadenze)
- [11.15 Problemi con privacy e dati](#1115-problemi-con-privacy-e-dati)

<!-- SCREENSHOT: Pagina del profilo a /dashboard/profile, sezione Privacy e dati, con il pulsante Scarica i miei dati e il pulsante Elimina il mio account -->
<!-- ![Sezione Privacy e dati del profilo](../../images/it/11-privacy-and-data-1.png) -->

## 11.1 Quali dati Notturni conserva su di te

Notturni conserva i dati di cui le funzioni hanno bisogno. La tabella elenca i tipi di dati per area.

| Area | Dati conservati | Dove li vedi |
| --- | --- | --- |
| Account | Username, indirizzo email, nome visualizzato, nome e cognome, ruolo sulla piattaforma, se l'autenticazione a due fattori è attiva, data di registrazione | Pagine del profilo e dell'account |
| Profilo | Bio, avatar, link social, lingua madre, altre lingue, paese, interessi, dominio verificato, impostazione di elenco nella directory | Profilo (`/dashboard/profile`) |
| Sicurezza | Sessioni, metadati dei token API, impostazioni di autenticazione a due fattori (MFA), collegamenti di single sign-on (SSO), codici di reimpostazione della password | Pagine dell'account e della sicurezza (vedi il [capitolo 2](02-account.md)) |
| Spazi | Spazi di cui sei proprietario, appartenenze, inviti | Dashboard (vedi il [capitolo 4](04-blogs.md)) |
| Post | Post e revisioni che hai scritto, con il nome dell'autore che hai scelto | Post e dashboard (vedi il [capitolo 5](05-writing-posts.md)) |
| Commenti | Commenti che hai scritto, e la lista dei bloccati degli spazi in cui sei bloccato. Per un commentatore anonimo resta solo un hash con chiave dell'email (per i blocchi), non l'email | Commenti (vedi il [capitolo 8](08-comments-and-moderation.md)) |
| Social | Seguiti di spazi e utenti | Scheda Seguiti (vedi il [capitolo 10](10-reading-and-discovery.md)) |
| Frammenti | Passaggi salvati dai post | I miei frammenti (vedi il [capitolo 10](10-reading-and-discovery.md)) |
| Newsletter | Le tue iscrizioni a una newsletter di spazio o a quella della piattaforma, e le tue impostazioni SMTP se le hai impostate | Newsletter (vedi il [capitolo 9](09-newsletter.md)) |
| Audit | Un registro delle azioni che compi, con l'indirizzo IP e lo user agent della richiesta | Scaricabile nel tuo export |

La piattaforma conserva solo i dati delle funzioni attive. Un modulo disattivato non raccoglie i suoi dati.

## 11.2 Cosa possono vedere gli altri

Alcuni dati sono pubblici per progetto. Altri sono visibili solo a te o alle persone che gestiscono uno spazio.

| Dato | Visibile a | Note |
| --- | --- | --- |
| Username, nome visualizzato, bio, avatar, livello di verifica, dominio verificato, interessi, numero di follower | Tutti, sul tuo profilo pubblico `/u/[username]` | Il profilo pubblico mostra solo questi campi. |
| Il tuo profilo nella directory degli utenti | Tutti, quando **Elencato nella directory utenti** è attivo | Vedi [11.3](#113-impostazioni-della-privacy-nel-profilo). |
| Il tuo indirizzo email | Solo a te e agli amministratori | L'indirizzo email non fa parte del profilo pubblico. |
| I tuoi post pubblicati e i tuoi spazi pubblici | Tutti | Un post firmato con un alias mostra l'alias, non lo username. |
| Commenti che hai scritto | Tutti, sul post | I commenti seguono la politica del post. |
| Username di chi segue uno spazio o un utente, e degli utenti che un utente segue | Tutti, tramite l'API pubblica | L'API pubblica restituisce queste liste per username, senza lettori, account fuori dalla directory e account con elenchi privati. Chi ha attivo **Mantieni privati i miei elenchi di follower e seguiti** non ha un elenco pubblico. I contatori dei follower compaiono su schede e profili. |
| Il totale dei tuoi follower su tutti i tuoi spazi e sul tuo profilo | Solo a te | Il conteggio complessivo è mostrato solo nel tuo profilo. Ogni spazio e il tuo profilo pubblico mostrano solo il proprio conteggio. |
| Frammenti che hai salvato | Solo a te | I frammenti sono sempre privati. Nessuna pagina li mostra ad altre persone (vedi [10.15](10-reading-and-discovery.md#1015-frammenti-salva-un-passaggio-di-un-post)). |
| Sessioni, token API, impostazioni MFA, collegamenti SSO | Solo a te | L'export dei dati include i metadati dei tuoi token API, non il loro valore. |
| Le voci del tuo registro di audit | Solo a te e agli amministratori | Le ricevi nell'export dei dati. |

> **Attenzione:** Le liste di follower e di seguiti sono pubbliche tramite l'API, a meno che tu non le imposti come private (vedi [11.3](#113-impostazioni-della-privacy-nel-profilo)).
> Se non vuoi che altri vedano chi segui, imposta le liste come private, oppure smetti di seguire lo spazio o l'utente.

## 11.3 Impostazioni della privacy nel profilo

Apri **Profilo** (`/dashboard/profile`). La sezione **Privacy e dati** contiene i controlli per i tuoi dati.

| Impostazione | Cosa fa |
| --- | --- |
| **Elencato nella directory utenti** | Quando è attivo, il tuo profilo compare in `/users`. Quando è disattivato, il tuo profilo è raggiungibile solo con il suo link diretto `/u/[username]`, e non è nell'elenco pubblico. |
| **Mantieni privati i miei elenchi di follower e seguiti** | Quando è attivo, gli altri non possono vedere chi ti segue né chi segui. Gli altri visitatori vedono *Questo utente mantiene privati questi elenchi.* Il conteggio dei follower resta visibile, e sei nascosto dagli elenchi dei follower dei tuoi spazi. Disattivo per impostazione predefinita. |
| **Alias pubblico** (nome visualizzato) | Il nome che compare sui tuoi post e sul profilo. Usa un alias per tenere privato il tuo nome legale. |
| Interessi | Visibili sul tuo profilo pubblico. Scegli solo gli interessi che vuoi mostrare. Vedi il [capitolo 10](10-reading-and-discovery.md). |
| Link social | Visibili sul tuo profilo pubblico. Rimuovi i link che non vuoi pubblicare. |
| Avatar | Visibile sul tuo profilo pubblico. Rimuovilo con i controlli dell'avatar. |

L'account Super Admin non viene mai mostrato nella directory pubblica. Questa impostazione non può essere cambiata.

## 11.4 Scarica una copia dei tuoi dati

Notturni ti dà una copia dei tuoi dati personali in formato JSON. È il diritto di accesso e alla portabilità
(GDPR art. 15 e art. 20).

1. Accedi e apri **Profilo** (`/dashboard/profile`).
2. Vai alla sezione **Privacy e dati**.
3. Clicca **Scarica i miei dati**. La descrizione dice: *Profilo, blog di tua proprietà, post e commenti scritti, frammenti salvati, seguiti e token API.*
4. Il browser scarica un file chiamato `notturni-dati-<username>.json`.
5. Se la richiesta fallisce, la pagina mostra l'errore sotto il pulsante.

L'esportazione è immediata. Non attende un amministratore. La piattaforma registra l'esportazione nel registro di audit con l'evento
`user.data_exported`, e registra nella coda degli amministratori una richiesta di esportazione GDPR completata.

Il file è un unico documento JSON. I campi sono descritti in [11.5](#115-cosa-contiene-il-file-esportato).

## 11.5 Cosa contiene il file esportato

L'esportazione è un unico oggetto JSON con una sezione per ogni area. Le sezioni includono:

| Sezione | Contenuto |
| --- | --- |
| `account` | Il tuo ID, username, indirizzo email, nome visualizzato, nome e cognome, ruolo sulla piattaforma, se l'autenticazione a due fattori è attiva, e la data di registrazione. I campi del profilo del modulo profilo sono aggiunti a questa sezione. |
| `api_tokens` | Il nome, il prefisso del token, la data di creazione, l'ultimo utilizzo e la data di revoca di ogni token API. Il valore del token e il suo hash non sono inclusi. |
| `audit_log` | Fino a **1000** voci di audit più recenti in cui sei l'autore dell'azione: la data, l'azione, l'indirizzo IP e lo user agent. |
| `blogs_owned` | Gli spazi di cui sei proprietario: slug, titolo, sottotitolo, descrizione, visibilità e data di creazione. |
| `memberships` | Gli spazi in cui sei membro, con il tuo ruolo. |
| `posts_authored` | I post che hai scritto, con la lingua, il contenuto e la data di creazione. |

Gli altri moduli aggiungono le proprie sezioni. Esempi sono i frammenti salvati, i seguiti, le iscrizioni alla newsletter, i collegamenti
di login social, i domini personalizzati e le impostazioni di sincronizzazione Git. Ogni sezione è inclusa solo quando il suo modulo è attivo.

> **Nota:** L'export non include la password né il valore di un token API.

## 11.6 Elimina il tuo account

Eliminare l'account rimuove il tuo accesso e rende anonimi i dati del tuo account. L'azione è definitiva e non può essere annullata
(GDPR art. 17).

Prima di iniziare, leggi [11.7](#117-cosa-rimuove-la-cancellazione-e-cosa-conserva) e
[11.8](#118-spazi-di-tua-proprietà-prima-di-eliminare-il-tuo-account).

1. Scarica prima una copia dei tuoi dati (vedi [11.4](#114-scarica-una-copia-dei-tuoi-dati)).
2. Accedi e apri **Profilo** (`/dashboard/profile`).
3. Vai alla sezione **Privacy e dati**.
4. Clicca **Elimina il mio account**. La descrizione dice: *Sessioni, token API, link social, frammenti e SSO rimossi per sempre. Blog, post e commenti già scritti restano, con autore "Utente eliminato". Non reversibile.*
5. Il modulo chiede di digitare il tuo username per confermare. L'etichetta dice: *Per confermare, scrivi il tuo username* seguito dal tuo username in grassetto.
6. Scrivi il tuo username esattamente. Lo username distingue maiuscole e minuscole.
7. Clicca **Conferma eliminazione**. Il pulsante mostra **Eliminazione in corso…** mentre la richiesta è in corso.
8. La piattaforma ti disconnette e apre la pagina di accesso.

> **Nota:** Dopo l'eliminazione, il nome che la piattaforma mostra per l'account è **Utente eliminato**. La piattaforma usa
> questo nome in entrambe le lingue dell'interfaccia. I post e i commenti dell'account eliminato mostrano questo nome, a meno
> che lo spazio non imposti un nome autore predefinito, che la piattaforma mantiene.

Se lo username digitato non corrisponde, la richiesta fallisce con il messaggio *Username di conferma non corretto.* L'account non viene eliminato.

L'account **Super Admin** non può eliminare sé stesso da questa pagina. La richiesta fallisce con il messaggio *Un Super Admin
non può cancellare il proprio account da qui.* La piattaforma ha bisogno di almeno un Super Admin.

> **Attenzione:** L'eliminazione dell'account non può essere annullata. La piattaforma non ripristina un account eliminato, le sue sessioni,
> i suoi token API o i suoi link social.

## 11.7 Cosa rimuove la cancellazione e cosa conserva

La cancellazione avviene in un'unica transazione. Registra la voce di audit e la richiesta di cancellazione, poi rende anonimo l'account.
Ogni modulo rimuove i propri dati.

**Rimossi:**

| Dato | Rimosso da |
| --- | --- |
| Sessioni, token API e codici di reimpostazione della password | Modulo di autenticazione (`auth`) |
| Impostazioni di autenticazione a due fattori (MFA) e codici via email | Modulo di autenticazione a due fattori (`auth_mfa`) |
| Collegamenti di single sign-on | Modulo SSO (`auth_sso`) |
| Link social e cambi di email in sospeso | Modulo profilo |
| Registrazioni di lettori in sospeso con il tuo indirizzo email | Modulo di autenticazione |
| Le tue appartenenze e i tuoi inviti negli spazi | Modulo spazi (`noct-blogs`) |
| I tuoi frammenti salvati | Modulo frammenti (`fragments`) |
| I tuoi seguiti di spazi e utenti | Modulo discovery (`discovery`) |
| Le tue iscrizioni alla newsletter e le tue impostazioni SMTP della newsletter | Modulo newsletter (`newsletter`) |
| Le tue impostazioni di sincronizzazione Git | Modulo di sincronizzazione Git (`git_sync`) |
| I tuoi domini personalizzati | Modulo dei domini personalizzati (`custom_domains`) |
| Il tuo avatar e i file salvati del tuo profilo | Modulo profilo, dopo il commit |
| La tua bio, nome e cognome, paese, lingua madre, altre lingue, interessi, dominio verificato, data del cambio di username, lingua dell'interfaccia ed elenco nella directory | Modulo profilo |

**Conservati:**

| Dato | Perché resta | Cosa vedi |
| --- | --- | --- |
| Spazi di tua proprietà | Gli spazi appartengono alla piattaforma e ai loro lettori (vedi [11.8](#118-spazi-di-tua-proprietà-prima-di-eliminare-il-tuo-account)) | Lo spazio resta online |
| Post che hai scritto | I post restano sui loro spazi | Il contenuto resta. Il nome dell'autore mostra **Utente eliminato**, a meno che lo spazio non imposti un nome autore predefinito |
| Commenti che hai scritto | I commenti restano sui loro post | I commenti restano. Il nome dell'autore mostra **Utente eliminato** |
| Voci di blocco che hai creato negli spazi | Il blocco protegge lo spazio | L'etichetta dell'autore bloccato è sostituita con il nome anonimo, e la nota è rimossa |
| Voci del registro di audit | Il registro di audit conserva la traccia delle azioni. La conservazione è impostata dall'amministratore | Non ti sono mostrate. Gli amministratori possono vederle. |

Dopo l'eliminazione, la riga dell'account resta con uno username anonimo e un indirizzo email anonimo nel dominio `.invalid`.
Il nome visualizzato diventa il nome anonimo, e la password viene rimossa. L'account viene impostato come non attivo, quindi non puoi
accedervi di nuovo.

I file salvati, come il tuo avatar, vengono rimossi dopo il commit. Se un file non può essere rimosso subito, la piattaforma
riprova la rimozione più tardi.

> **Nota:** Il nome dell'autore salvato su ogni post (il nome che hai scelto quando lo hai pubblicato) non cambia quando l'account viene eliminato.
> La cancellazione rimuove il collegamento tra il tuo account e i tuoi post, e la riga dell'account non mostra più i tuoi dati.

## 11.8 Spazi di tua proprietà prima di eliminare il tuo account

Eliminare il tuo account non trasferisce la proprietà dei tuoi spazi. Gli spazi mantengono l'ID del proprietario dell'account reso anonimo.
Dopo l'eliminazione, il tuo account non è attivo, quindi non puoi gestire uno spazio che possiede.

Prima di eliminare l'account:

1. Apri ogni spazio di cui sei proprietario e decidi cosa farne.
2. Chiedi all'amministratore della piattaforma cosa fare dello spazio, prima di eliminare l'account.
3. Quando lo spazio non serve più, eliminalo dalle sue impostazioni (vedi il [capitolo 4](04-blogs.md)).
4. Poi elimina l'account.

> **Attenzione:** Non eliminare il tuo account finché sei proprietario di uno spazio che altre persone usano. La piattaforma non
> trasferisce lo spazio a un altro proprietario durante la cancellazione.

## 11.9 Richieste fatte al di fuori della app

Alcune richieste non si possono fare nell'applicazione. Per esempio, una persona che non riesce ad accedere chiede i propri dati, o la cancellazione dei propri dati.

1. Usa il canale di contatto che l'amministratore dell'installazione indica. Indica l'indirizzo email del tuo account, così
   l'amministratore può collegare la richiesta al tuo account.
2. L'amministratore registra la richiesta nella pagina **Richieste GDPR** dell'area di amministrazione, con la data di ricezione.
3. Il termine di legge per rispondere a una richiesta è di **30 giorni** dalla data di ricezione (GDPR art. 12).
4. Una richiesta di esportazione viene eseguita subito, quando l'amministratore la esegue. Una richiesta di cancellazione richiede
   l'approvazione di un secondo amministratore prima di essere eseguita.
5. L'amministratore chiude la richiesta con lo stato **completata** o **rifiutata**.

Le richieste che fai nell'applicazione sono completate subito. Compaiono come completate nella coda degli amministratori.

## 11.10 Dati sulla tua attività: letture e registro di audit

**Letture.** Quando un lettore apre un post, la pagina del post invia al server una registrazione di lettura. La registrazione usa il meccanismo
beacon del browser. Non imposta un cookie e non conserva un identificativo del lettore. La piattaforma conta al massimo una lettura per lo stesso
indirizzo IP e lo stesso post in una finestra di 6 ore. Il proprietario e gli autori di uno spazio vedono i totali giornalieri nella scheda **Panoramica**
(vedi il [capitolo 4](04-blogs.md)).

**Registro di audit.** La piattaforma registra le azioni degli account nel registro di audit. Ogni voce contiene l'azione, la data e, per le richieste,
l'indirizzo IP e lo user agent. L'amministratore imposta per quanti giorni il registro di audit viene conservato. L'intervallo consentito è da
**7 a 3650 giorni**. L'export dei tuoi dati include le tue voci di audit più recenti (fino a 1000).

## 11.11 Frammenti e dati della newsletter

**Frammenti.** I frammenti sono sempre privati. Puoi rimuovere un frammento in qualsiasi momento dal post o da
**I miei frammenti** (vedi [10.16](10-reading-and-discovery.md#1016-i-miei-frammenti)). L'export li include, e l'eliminazione dell'account li rimuove.

**Newsletter.** Ogni email della newsletter ha un link di disiscrizione alla fine. La pagina di disiscrizione ha due azioni:

- **Disiscrivimi** interrompe le email e conserva il record dell'iscrizione.
- **Cancella anche i miei dati** rimuove la riga dell'iscritto. Questa azione è definitiva.

I passaggi completi sono nel [capitolo 9](09-newsletter.md#96-disiscriviti).

## 11.12 Pagine legali: informativa privacy e cookie policy

L'installazione pubblica due pagine legali come pagine normali del sito:

| Pagina | Indirizzo | Contenuto |
| --- | --- | --- |
| Informativa privacy | `/p/privacy` | L'informativa privacy dell'installazione. |
| Cookie policy | `/p/cookie-policy` | La cookie policy dell'installazione. |

L'amministratore scrive questi documenti nell'area di amministrazione, sotto **Documenti legali**. Il testo è generato per le funzioni
che l'installazione usa, quindi una funzione disattivata non compare nel testo. L'amministratore compila i dati del titolare del trattamento
e pubblica le pagine in ogni lingua.

L'iscrizione alla newsletter porta all'informativa privacy. Il modulo di registrazione del lettore porta alla cookie policy.

## 11.13 Cookie e dati locali

L'applicazione salva un cookie per la lingua dell'interfaccia. Quando il cookie non c'è, l'interfaccia usa la lingua del browser.
Le letture dei post non usano cookie (vedi [11.10](#1110-dati-sulla-tua-attività-letture-e-registro-di-audit)).

L'accesso crea una sessione. Puoi controllare e revocare le tue sessioni nelle pagine dell'account (vedi il [capitolo 2](02-account.md)).

Per l'elenco completo dei cookie, della loro finalità e della loro durata, leggi la cookie policy dell'installazione a `/p/cookie-policy`.

## 11.14 Limiti e scadenze

| Voce | Regola |
| --- | --- |
| Termine di risposta legale per una richiesta | 30 giorni dalla ricezione (GDPR art. 12) |
| Dimensione dell'export | La sezione `audit_log` ha fino a 1000 voci |
| Consegna dell'export | Immediata, come file JSON |
| Conferma dell'eliminazione | Scrivi il tuo username esattamente |
| Eliminazione del Super Admin | Non consentita dalla pagina del profilo |
| Conservazione del registro di audit | Da 7 a 3650 giorni, impostati dall'amministratore |
| Conteggio delle letture | Una lettura per indirizzo IP e post ogni 6 ore |
| Visibilità dei frammenti | Sempre privati (nessuna impostazione) |
| Cancellazione dalla newsletter | Definitiva, dalla pagina di disiscrizione |

## 11.15 Problemi con privacy e dati

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| *Username di conferma non corretto.* | Lo username digitato non corrisponde | Scrivi lo username esattamente, con le stesse maiuscole. |
| *Un Super Admin non può cancellare il proprio account da qui.* | Sei il Super Admin | Chiedi a un altro amministratore di cambiare il tuo ruolo, oppure mantieni l'account. |
| Il download non parte | Errore di rete, oppure la sessione è scaduta | Accedi di nuovo e riprova. |
| Il mio nome compare ancora su un post dopo l'eliminazione dell'account | Il nome dell'autore salvato sul post non cambia alla cancellazione | Chiedi all'amministratore della piattaforma se il post deve essere rimosso o modificato. |
| Il mio profilo pubblico manca nella directory degli utenti | **Elencato nella directory utenti** è disattivato | Attiva l'opzione in **Privacy e dati**. |
| Non riesco ad accedere dopo la cancellazione | L'account è reso anonimo e non è attivo | Questo è il risultato previsto. Non puoi recuperare l'account. |
| Uno spazio di cui sono proprietario è ancora online dopo l'eliminazione del mio account | La cancellazione non trasferisce la proprietà degli spazi | Chiedi all'amministratore di trasferire o eliminare lo spazio. |
| Voglio che i miei dati siano rimossi, ma non riesco ad accedere | Usa il canale di richiesta dell'installazione | Vedi [11.9](#119-richieste-fatte-al-di-fuori-della-app). |

---

[Precedente: 10. Lettura e scoperta](10-reading-and-discovery.md) · [Indice](../README.md) · [Successivo: 12. Sito personale solo](12-solo-personal-site.md)
