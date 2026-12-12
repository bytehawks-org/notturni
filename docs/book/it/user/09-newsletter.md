# 9. Newsletter

La newsletter invia email ai lettori di uno spazio. I lettori si iscrivono con il proprio indirizzo email e confermano
l'iscrizione con un link in un'email di conferma. I proprietari e gli autori di uno spazio inviano poi due tipi di email
agli iscritti confermati: una **notifica automatica** per ogni nuovo post pubblicato, e **campagne manuali** che scrivono e,
facoltativamente, pianificano.

Questo capitolo tratta il lato del lettore (iscriversi, confermare, disiscriversi, cancellare i miei dati), il lato del
proprietario e dell'autore dello spazio (la scheda **Newsletter**, i contatori degli iscritti, le notifiche, le campagne,
il nome del mittente e il banner, e le impostazioni SMTP personalizzate) e le regole e i limiti che si applicano.

> **Nota:** La newsletter è un modulo facoltativo (`newsletter`). È attiva per impostazione predefinita. Il modulo richiede
> i moduli `users`, `blogs`, `posts`, `events` e `audit`.

Gli spazi e le loro impostazioni sono nel [capitolo 4](04-blogs.md). La scrittura e la pubblicazione dei post, che attivano
le notifiche automatiche, sono nel [capitolo 5](05-writing-posts.md). Il tuo account e i tuoi dati personali sono nei
[capitolo 2](02-account.md) e [capitolo 11](11-privacy-and-data.md). La modalità solo, in cui il sito radice è il sito
personale di un solo proprietario, è nel [capitolo 12](12-solo-personal-site.md).

## Indice

- [9.1 Due tipi di newsletter](#91-due-tipi-di-newsletter)
- [9.2 Iscriviti alla newsletter di uno spazio](#92-iscriviti-alla-newsletter-di-uno-spazio)
- [9.3 Conferma la tua iscrizione](#93-conferma-la-tua-iscrizione)
- [9.4 Iscriviti alla newsletter della piattaforma](#94-iscriviti-alla-newsletter-della-piattaforma)
- [9.5 Ricevi e leggi le email](#95-ricevi-e-leggi-le-email)
- [9.6 Disiscriviti](#96-disiscriviti)
- [9.7 Disiscriviti ed elimina i miei dati](#97-disiscriviti-ed-elimina-i-miei-dati)
- [9.8 La scheda Newsletter di uno spazio](#98-la-scheda-newsletter-di-uno-spazio)
- [9.9 Contatori degli iscritti](#99-contatori-degli-iscritti)
- [9.10 Notifica automatica per i nuovi post](#910-notifica-automatica-per-i-nuovi-post)
- [9.11 Campagne manuali](#911-campagne-manuali)
- [9.12 Pianifica, modifica e annulla una campagna](#912-pianifica-modifica-e-annulla-una-campagna)
- [9.13 Stato delle campagne e conteggi di invio](#913-stato-delle-campagne-e-conteggi-di-invio)
- [9.14 Nome mittente, banner e testo del banner](#914-nome-mittente-banner-e-testo-del-banner)
- [9.15 SMTP personalizzato per uno spazio](#915-smtp-personalizzato-per-uno-spazio)
- [9.16 Cosa ricevono gli iscritti](#916-cosa-ricevono-gli-iscritti)
- [9.17 Limiti e regole](#917-limiti-e-regole)
- [9.18 Problemi con la newsletter](#918-problemi-con-la-newsletter)

<!-- SCREENSHOT: Home pubblica dello spazio /[blogSlug] con il riquadro di iscrizione nella colonna laterale, che mostra il campo email, la casella di consenso e il pulsante Iscrivimi -->
<!-- ![Riquadro di iscrizione nella home pubblica dello spazio](../../images/it/09-newsletter-1.png) -->

## 9.1 Due tipi di newsletter

La newsletter ha due tipi di campagna. La scheda **Newsletter** e l'elenco delle campagne mostrano il tipo nell'etichetta
**Notifica automatica** oppure **Campagna manuale**.

| Tipo | Creato da | Quando viene inviato | Modificabile |
| --- | --- | --- | --- |
| Notifica automatica (`post_notification`) | Il sistema, quando un post dello spazio viene pubblicato | Subito, oppure all'orario di pubblicazione del post se quell'orario è nel futuro | No. Puoi solo annullarla finché è pianificata |
| Campagna manuale (`manual`) | Un proprietario o un autore, con **Nuova campagna** | Subito, oppure all'orario pianificato | Sì, finché è pianificata |

Ogni spazio ha un proprio elenco di iscritti. Gli iscritti di uno spazio non ricevono i post o le campagne di un altro spazio.
La newsletter della piattaforma è un elenco separato (vedi [9.4](#94-iscriviti-alla-newsletter-della-piattaforma)).

## 9.2 Iscriviti alla newsletter di uno spazio

I lettori si iscrivono dalla pagina pubblica di uno spazio. Il riquadro di iscrizione si trova nella colonna laterale della
home dello spazio (`/[blogSlug]`).

1. Apri la home pubblica dello spazio, per esempio `/[blogSlug]`.
2. Nella colonna laterale, trova il riquadro con il titolo **Iscriviti alla newsletter**.
3. Scrivi il tuo indirizzo nel campo **La tua email**.
4. Seleziona la casella di consenso. Contiene il testo **Accetto l'informativa sulla privacy e acconsento a ricevere l'email di conferma**.
   Il link **informativa sulla privacy** apre la pagina della privacy.
5. Clicca **Iscrivimi**. Il pulsante è disabilitato finché la casella non è selezionata.
6. Il pulsante mostra **Invio…** mentre la richiesta è in corso.
7. Il riquadro mostra **Controlla la tua casella: ti abbiamo inviato un'email per confermare l'iscrizione.**

Il modulo di iscrizione non mostra se un indirizzo esiste già. Lo stesso messaggio compare per un indirizzo nuovo e per un
indirizzo già iscritto. Se la richiesta fallisce, il riquadro mostra **Non è stato possibile completare l'iscrizione. Riprova tra qualche minuto.**

La richiesta invia l'indirizzo email e la lingua della pagina (se la pagina ne ha una). Il sistema salva l'indirizzo IP della
richiesta e lo user agent (i primi 512 caratteri) come prova del consenso.

Se hai effettuato l'accesso, il sistema collega l'iscrizione al tuo account. Il collegamento all'account è facoltativo. Un lettore
con accesso riceve la stessa email di conferma di un lettore anonimo.

> **Nota:** Un'iscrizione non è attiva finché non la confermi. Fino ad allora l'indirizzo è nello stato **In attesa di conferma**
> e non riceve email della newsletter.

## 9.3 Conferma la tua iscrizione

Il sistema invia una sola email di conferma all'indirizzo. La lingua segue la lingua principale dello spazio: italiano se è `it`,
inglese per ogni altra lingua. L'oggetto italiano è *Conferma la tua iscrizione alla newsletter di `<nome dello spazio>`*. L'oggetto inglese è
*Confirm your subscription to the `<space name>` newsletter*. L'email contiene un link a `/newsletter/confirm?token=…`. Un'iscrizione
senza spazio (il digest della piattaforma) riceve l'email in inglese.

1. Apri l'email di conferma.
2. Clicca il link. Si apre la pagina **Conferma iscrizione**, che verifica il link.
3. Leggi il risultato:

| Titolo della pagina | Significato | Cosa fare |
| --- | --- | --- |
| **Iscrizione confermata**. Testo: *Da ora riceverai le email della newsletter. Grazie!* | L'iscrizione è attiva. | Nulla. |
| **Iscrizione già confermata**. Testo: *Questo link è già stato usato: la tua iscrizione risulta già attiva.* | Il link era già stato usato, oppure l'iscrizione era già attiva. | Nulla. |
| **Link scaduto o non valido**. Testo: *Questo link di conferma non è più valido. Se vuoi ancora iscriverti, richiedi una nuova email dal modulo di iscrizione.* | Il link è errato, l'iscrizione è stata rimossa o annullata, oppure il link ha più di 48 ore. | Iscriviti di nuovo dal modulo di iscrizione per ricevere una nuova email. |

Il link di conferma è valido per **48 ore**. Ogni nuova richiesta di iscrizione crea un nuovo link, e il nuovo link rende invalido
quello precedente. Un lettore disiscritto non può riattivare l'iscrizione con un vecchio link di conferma: deve iscriversi di nuovo.

La pagina di conferma ha un pulsante **Torna alla home** che apre `/`.

## 9.4 Iscriviti alla newsletter della piattaforma

In modalità piattaforma, la home `/` mostra un secondo riquadro di iscrizione sotto il contenuto della barra laterale. Iscrive il lettore
alla newsletter della piattaforma, che non è legata a uno spazio. I passaggi sono gli stessi di [9.2](#92-iscriviti-alla-newsletter-di-uno-spazio),
e la conferma è la stessa di [9.3](#93-conferma-la-tua-iscrizione).

La newsletter della piattaforma invia il riepilogo automatico e le campagne manuali che un amministratore crea nell'area di amministrazione.
Le campagne della lista della piattaforma usano l'etichetta **Notturni** come nome del mittente. I compiti dell'amministratore sono nel
Manuale amministratore.

## 9.5 Ricevi e leggi le email

Ogni email della newsletter (conferma, notifica automatica e campagna manuale) ha un link di disiscrizione alla fine.

- La versione testuale termina con la riga *Per non ricevere più queste email, disiscriviti qui:* seguita dal link.
- La versione HTML termina con un piè di pagina che mostra il nome dell'elenco, la data della tua conferma e il link di disiscrizione.

Le email vengono inviate all'indirizzo che hai indicato. Le email di campagna e di notifica contengono il banner dello spazio, se lo spazio
ne ha uno (vedi [9.14](#914-nome-mittente-banner-e-testo-del-banner)).

## 9.6 Disiscriviti

Per smettere di ricevere le email, usa il link di disiscrizione presente in una qualsiasi email della newsletter.

1. Clicca il link nell'email. Si apre `/newsletter/unsubscribe?token=…`.
2. Si apre la pagina **Disiscrizione dalla newsletter**. Se il link non ha un token, la pagina mostra
   **Link non valido: manca il codice di disiscrizione.**
3. Facoltativo: in **Motivo (facoltativo)**, scrivi perché te ne vai. Il segnaposto è *Raccontaci perché te ne vai, se vuoi…*.
4. Clicca **Disiscrivimi**. Il pulsante mostra **Disiscrizione in corso…** mentre la richiesta è in corso.
5. La pagina mostra **Fatto: sei stato disiscritto dalla newsletter.**

Lo stato dell'iscrizione diventa **Disiscritto**. Il sistema conserva il record, l'orario e il motivo. La richiesta di disiscrizione
è idempotente: un secondo clic sullo stesso link mostra lo stesso risultato, e un link per un'iscrizione già disiscritta ha comunque successo.

Un link con un token non valido restituisce l'errore **Link non valido.** Disiscriversi non rimuove l'indirizzo dal database. Per la rimozione
completa, vedi [9.7](#97-disiscriviti-ed-elimina-i-miei-dati).

## 9.7 Disiscriviti ed elimina i miei dati

La pagina di disiscrizione elimina anche il record della tua iscrizione, per il diritto alla cancellazione previsto dal GDPR.

1. Apri la pagina di disiscrizione dal link in un'email, come in [9.6](#96-disiscriviti).
2. Leggi il testo: *Invece di una semplice disiscrizione, puoi chiedere la cancellazione definitiva del tuo indirizzo email e di ogni dato
   legato a questa iscrizione (diritto alla cancellazione, GDPR). Questa azione non può essere annullata.*
3. Clicca **Cancella anche i miei dati**. Il pulsante mostra **Cancellazione in corso…** mentre la richiesta è in corso.
4. La pagina mostra **Fatto: i tuoi dati sono stati cancellati.**

La cancellazione rimuove la riga dell'iscritto. Questa cancellazione non può essere annullata. La pagina non chiede una conferma prima di cancellare.
Usa **Disiscrivimi** se vuoi solo smettere di ricevere le email e conservare il record dell'iscrizione.

I tuoi diritti generali e gli altri dati personali sono descritti nel [capitolo 11](11-privacy-and-data.md).

## 9.8 La scheda Newsletter di uno spazio

La scheda **Newsletter** si trova nella dashboard di uno spazio, a `/dashboard/blogs/[slug]`. Usa il nome della scheda **Newsletter** nella barra delle schede.

La scheda è visibile a:

- il **proprietario** dello spazio,
- l'**autore** e il **coautore** dello spazio.

La scheda ha queste parti, dall'alto in basso:

1. Tre contatori: **In attesa di conferma**, **Confermati** e **Disiscritti**.
2. Il pulsante **Avvisa gli iscritti a ogni nuovo post** con la spiegazione *Quando è attivo, un'email viene inviata automaticamente agli iscritti confermati di questo spazio ogni volta che pubblichi un post.*
3. La card **Configurazione email** (nome del mittente e banner), vedi [9.14](#914-nome-mittente-banner-e-testo-del-banner).
4. La card **SMTP del blog**, mostrata solo al proprietario, vedi [9.15](#915-smtp-personalizzato-per-uno-spazio).
5. L'elenco **Campagne** con il pulsante **Nuova campagna**, vedi [9.11](#911-campagne-manuali).

La scheda mostra un riquadro di errore se i dati non si caricano. I contatori e l'elenco mostrano un segnaposto durante il caricamento.

<!-- SCREENSHOT: Dashboard di uno spazio nella scheda Newsletter, con i tre contatori, l'interruttore Avvisa gli iscritti a ogni nuovo post, la card Configurazione email e l'elenco Campagne con il pulsante Nuova campagna -->
<!-- ![Scheda Newsletter della dashboard di uno spazio](../../images/it/09-newsletter-2.png) -->

## 9.9 Contatori degli iscritti

I tre contatori contano le iscrizioni dello spazio. Non sono filtrati per data.

| Contatore | Stato dell'iscrizione | Significato |
| --- | --- | --- |
| **In attesa di conferma** | `pending` | Il lettore ha chiesto l'iscrizione e non ha ancora cliccato il link di conferma, oppure il link è scaduto. |
| **Confermati** | `confirmed` | Il lettore riceve le notifiche e le campagne. |
| **Disiscritti** | `unsubscribed` | Il lettore ha usato il link di disiscrizione. Il record resta, con l'orario e il motivo. |

La scheda non mostra un elenco degli indirizzi degli iscritti, e non esporta l'elenco.

## 9.10 Notifica automatica per i nuovi post

Quando l'interruttore **Avvisa gli iscritti a ogni nuovo post** è attivo, il sistema crea una campagna per ogni post pubblicato nello spazio.

Il sistema crea la notifica quando sono vere tutte queste condizioni:

- Il post ha lo stato `published`.
- Il post non è nascosto.
- L'interruttore è attivo per lo spazio.

Regole per la notifica:

- Il sistema crea al massimo una notifica per ogni post. Un post pubblicato di nuovo non crea una seconda notifica.
- L'oggetto è **Nuovo post su** seguito dal nome dello spazio, due punti e il titolo del post. L'oggetto è troncato a 255 caratteri.
- Se il post ha un orario di pubblicazione nel futuro, la notifica è **pianificata** per quell'orario. Se l'orario è passato o vuoto, la notifica viene inviata subito.
- La notifica viene inviata agli iscritti dello spazio che hanno confermato prima della pubblicazione del post. Chi si iscrive dopo non riceve un post precedente come novità.
- Il corpo dell'email è costruito dal post. Contiene il titolo del post, un estratto, il link al post e il banner dello spazio, se impostato. Il post non ha un campo di riepilogo separato: l'estratto è il Markdown grezzo del post, troncato a 400 caratteri al confine di una parola, con `…` alla fine.

Per disattivare le notifiche automatiche, spegni l'interruttore. L'interruttore vale solo per i post pubblicati dopo la modifica. Una notifica già esistente non viene rimossa.
Per rimuovere una notifica pianificata, annullala (vedi [9.12](#912-pianifica-modifica-e-annulla-una-campagna)).

La notifica automatica è sempre una campagna di tipo **Notifica automatica**. Non puoi modificarne il contenuto o l'oggetto. Puoi solo annullarla finché è pianificata.

Un post nascosto (vedi il [capitolo 5](05-writing-posts.md)) non attiva una notifica.

## 9.11 Campagne manuali

Una campagna manuale è un'email che un proprietario o un autore scrive e invia agli iscritti confermati dello spazio.

1. Apri la scheda **Newsletter** dello spazio.
2. Nella card **Campagne**, clicca **Nuova campagna**. Si apre la finestra **Nuova campagna**.
3. In **Oggetto**, scrivi l'oggetto. Il campo è obbligatorio.
4. In **Contenuto**, scrivi il corpo dell'email. Il suggerimento dice **Markdown supportato**. Il segnaposto è *Scrivi il contenuto dell'email…*.
   Il contenuto è obbligatorio: un corpo con soli spazi mostra l'errore **Il contenuto dell'email non può essere vuoto.**
5. Facoltativo: in **Pianifica per (facoltativo)**, scegli una data e un orario nel tuo fuso orario locale. Il suggerimento dice **lasciando vuoto, l'invio parte subito**.
6. Clicca **Crea campagna**. Il pulsante mostra **Creazione…** mentre la richiesta è in corso.
7. La finestra si chiude e la campagna compare nell'elenco.

Se la data è vuota, o è nel passato, la campagna viene inviata subito. Lo stato diventa **In invio** e il worker invia le email in background.
Se la data è nel futuro, lo stato è **Pianificata** fino a quell'orario.

Il testo della campagna è Markdown. Il sistema converte il Markdown in HTML e rimuove l'HTML non sicuro prima dell'invio. Il corpo dell'email usa il nome
del mittente e il banner dello spazio (vedi [9.14](#914-nome-mittente-banner-e-testo-del-banner)).

## 9.12 Pianifica, modifica e annulla una campagna

Una campagna manuale può essere modificata o annullata solo finché il suo stato è **Pianificata**. Una campagna **In invio**, **Inviata**,
**Annullata** o **Non riuscita** non può essere modificata.

Per modificare una campagna pianificata:

1. Nell'elenco **Campagne**, clicca **Modifica** sulla riga della campagna.
2. Si apre la finestra **Modifica campagna** con l'oggetto, il contenuto e l'orario attuali.
3. Cambia l'oggetto, il contenuto o l'orario in **Pianifica per**.
4. Clicca **Salva**.

Regole per la modifica:

- Se l'orario viene cambiato in un orario passato, o se il campo dell'orario viene svuotato, la campagna viene inviata subito.
- Il backend blocca la campagna mentre la salva. Se il worker ha già avviato la campagna, la modifica fallisce con il messaggio
  *Solo una campagna pianificata (non ancora in invio) può essere modificata o annullata.*
- Una notifica automatica non può essere modificata. Il messaggio è *Una notifica automatica non è modificabile: si può solo annullare.*

Per annullare una campagna pianificata:

1. Nell'elenco **Campagne**, clicca **Annulla** sulla riga della campagna.
2. Conferma nella finestra del browser: *Annullare questa campagna pianificata? Non verrà inviata.*
3. Lo stato diventa **Annullata**. La campagna non viene inviata.

L'annullamento è disponibile per le campagne pianificate, comprese le notifiche automatiche. Una campagna annullata non può essere
pianificata di nuovo. Per inviare di nuovo il contenuto, crea una nuova campagna.

## 9.13 Stato delle campagne e conteggi di invio

Ogni campagna ha uno stato. Lo stato compare come etichetta nell'elenco.

| Stato | Significato |
| --- | --- |
| **Bozza** | La campagna è una bozza. L'interfaccia non crea bozze dalla finestra **Nuova campagna**. |
| **Pianificata** | La campagna attende il suo orario. Puoi modificarla o annullarla. |
| **In invio** | Il worker sta inviando la campagna, oppure la campagna è in coda per l'invio. |
| **Inviata** | Il worker ha inviato la campagna a tutti i destinatari raggiungibili. |
| **Annullata** | La campagna è stata annullata, oppure lo spazio è stato sospeso, messo in pausa o eliminato prima dell'invio. |
| **Non riuscita** | Il worker non è riuscito a inviare la campagna, per esempio perché le impostazioni email non sono valide. |

Ogni riga mostra anche:

- il tipo (**Notifica automatica** o **Campagna manuale**),
- la data: **inviata il** con la data quando lo stato è **Inviata**, **pianificata per** con la data quando lo stato è **Pianificata**,
  oppure la data di creazione per gli altri stati,
- il numero di destinatari, con il testo *N destinatari*,
- il numero di invii non riusciti, con il testo *N falliti*, quando il numero è maggiore di zero.

L'elenco mostra le campagne dello spazio, dalla più recente.

## 9.14 Nome mittente, banner e testo del banner

La card **Configurazione email** imposta l'aspetto delle email di campagna. Il testo dice: *Nome del mittente e banner mostrati nelle email di campagna.
Lascia vuoto per usare i valori predefiniti.*

| Campo | Etichetta nell'interfaccia | Regola |
| --- | --- | --- |
| Nome del mittente | **Nome mittente** (segnaposto *es. Redazione dello spazio*) | Testo libero. Un valore vuoto usa il nome dello spazio. |
| Banner | **Banner** (segnaposto `https://...`), con il pulsante **Carica** | Un URL `http://` o `https://`. Il pulsante carica un'immagine dal tuo computer nella libreria media dello spazio. |
| Testo alternativo del banner | **Testo alternativo del banner**, con il suggerimento *Per chi non vede l'immagine* | Il testo che descrive il banner. Segnaposto *Descrivi il banner*. |

Passaggi:

1. Apri la scheda **Newsletter** e trova la card **Configurazione email**.
2. In **Nome mittente**, scrivi il nome.
3. Per impostare un banner, scrivi il suo URL in **Banner**, oppure clicca **Carica** e seleziona un file immagine.
   L'anteprima **Anteprima banner** mostra l'immagine dopo il caricamento. Un errore di caricamento mostra **Caricamento non riuscito.**
4. In **Testo alternativo del banner**, descrivi l'immagine.
5. Salva la card. Il messaggio **Impostazioni salvate.** conferma il salvataggio.

Regole:

- Un URL del banner che non inizia con `http://` o `https://` viene rifiutato con l'errore *L'URL del banner deve iniziare con http:// o https://.*
  Il banner finisce in un tag immagine dell'email.
- Un campo lasciato vuoto viene svuotato, e torna in uso il valore predefinito.

Il nome del mittente è il nome mostrato nel campo **Da** delle email di campagna e di notifica dello spazio. Il banner e il suo testo alternativo sono mostrati in quelle email.

## 9.15 SMTP personalizzato per uno spazio

Le email della newsletter usano per impostazione predefinita il server SMTP della piattaforma. Due moduli permettono a uno spazio o a un utente
di usare un proprio server SMTP per la newsletter. L'amministratore della piattaforma può disattivarlo per tutti. Quando è disattivato, tutte
le newsletter usano l'SMTP del sito, e le impostazioni salvate vengono conservate e possono essere eliminate.

| Modulo | Dove | Chi | Usato per |
| --- | --- | --- | --- |
| **SMTP del blog** | Scheda **Newsletter** dello spazio, card **SMTP del blog** | Solo il proprietario | Email della newsletter di questo spazio |
| **SMTP personale per le newsletter** | `/dashboard/profile`, card **SMTP personale per le newsletter** | L'utente | Newsletter dei tuoi spazi che non hanno un SMTP del blog |

L'email di conferma dell'iscrizione usa sempre l'SMTP del sito. Anche le email dell'account usano l'SMTP del sito.

Il modulo ha questi campi:

| Campo | Regola |
| --- | --- |
| **Host** | Fino a 253 caratteri. |
| **Porta** | Una tra **25**, **465**, **587** o **2525**. Le altre porte sono rifiutate. |
| **Sicurezza** | **Nessuna**, **STARTTLS** o **TLS**. **Nessuna** invia la password e i messaggi in chiaro. |
| **Utente** | Facoltativo. Lascialo vuoto per nessuna autenticazione. Fino a 255 caratteri. |
| **Mittente (From)** | Un indirizzo, facoltativamente nella forma `Nome <indirizzo>`. Fino a 255 caratteri. |
| **Password** | Fino a 1024 caratteri. Una password richiede un **Utente**. |

Passaggi per salvare il modulo:

1. Apri la card e compila i campi.
2. Clicca **Salva impostazioni SMTP**. Il messaggio **Impostazioni SMTP salvate** conferma il salvataggio.
3. Facoltativo: clicca **Invia email di prova**. Il messaggio di prova va all'email del tuo account. La prova usa i valori del modulo e non salva nulla.
   Puoi inviare al massimo **3 prove all'ora**.
4. Per rimuovere le impostazioni, clicca **Elimina impostazioni SMTP**, poi digita il testo di conferma mostrato nella finestra. La password salvata viene eliminata con le impostazioni.

Regole:

- L'host deve risolversi in un indirizzo pubblico. Un host che si risolve in un indirizzo privato o riservato viene rifiutato. Un nome host che non si risolve entro 10 secondi viene rifiutato.
- Una password può essere salvata solo quando il server ha la chiave dei segreti (`NOCT_SECRETS_KEY`). Senza di essa, il salvataggio non è possibile.
- Una password salvata che non può essere letta (per esempio dopo un cambio di chiave) mostra il messaggio *La password salvata non può essere letta.*
  Inserisci di nuovo la password e salva, oppure elimina le impostazioni.
- Il testo in chiaro (**Sicurezza** impostata su **Nessuna**) è consentito solo quando l'amministratore lo permette. Un'impostazione salvata in chiaro che l'amministratore
  ha poi vietato fa fallire l'invio, finché non la salvi con STARTTLS o TLS, oppure non la elimini.
- Quando l'amministratore disattiva l'SMTP personalizzato, la card mostra che l'email usa l'SMTP del sito e che puoi solo eliminare le impostazioni salvate.
- Se le impostazioni salvate non possono essere usate, la card mostra **Invio non riuscito** con il modulo che ha fallito
  (**SMTP del blog**, **SMTP personale** oppure **SMTP del sito**), e non prova il modulo successivo.

> **Nota:** Gli indirizzi degli iscritti sono trattati dal provider SMTP che scegli. La card mostra questa avvertenza quando salvi un SMTP personalizzato.

## 9.16 Cosa ricevono gli iscritti

Un iscritto riceve queste email:

| Email | Quando | Contenuto |
| --- | --- | --- |
| Conferma | Dopo **Iscrivimi** | Un link per confermare l'iscrizione, valido per 48 ore. |
| Notifica automatica | Quando un post dello spazio viene pubblicato, se l'interruttore è attivo | Il titolo del post, un estratto, il link al post, il banner e il link di disiscrizione. |
| Campagna manuale | Quando la campagna viene inviata | Il contenuto scritto dal proprietario o dall'autore, il nome del mittente, il banner e il link di disiscrizione. |

Solo gli iscritti confermati ricevono le notifiche e le campagne. Un iscritto in attesa o disiscritto non riceve nulla.

## 9.17 Limiti e regole

| Voce | Regola |
| --- | --- |
| Link di conferma | Valido per 48 ore. Una nuova richiesta di iscrizione sostituisce il link. |
| Richieste di iscrizione per un indirizzo | Al massimo **3** richieste di iscrizione per indirizzo in **1 ora**. Le altre restituiscono un errore *troppe richieste*. |
| Modulo di iscrizione | L'indirizzo deve essere valido. La casella di consenso deve essere selezionata. |
| Lingua | Se impostata, la lingua deve essere un codice lingua valido. Il sistema la salva in minuscolo. |
| Nome del mittente | Testo libero, vuoto significa il valore predefinito. |
| URL del banner | Deve iniziare con `http://` o `https://`. |
| Testo alternativo del banner | Testo libero, vuoto significa nessun testo alternativo. |
| Estratto nelle notifiche | Fino a 400 caratteri. |
| Oggetto di una notifica automatica | Fino a 255 caratteri. |
| Prova delle impostazioni SMTP | Al massimo **3** prove all'ora. |
| Invio della campagna | Il worker ripete un invio non riuscito fino a **5** volte. |
| Campagne pianificate | Il worker cerca le campagne scadute ogni minuto. Una campagna parte entro circa un minuto dal suo orario. |
| Modifica e annullamento | Solo finché lo stato è **Pianificata**. |
| Notifica automatica | Una per post. Non modificabile. |
| Disiscrizione | Idempotente. La cancellazione è definitiva. |

Altri limiti che valgono per lo spazio stesso, come il numero di spazi che puoi avere, sono nel [capitolo 4](04-blogs.md).

## 9.18 Problemi con la newsletter

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| Compare *Controlla la tua casella*, ma non arriva nessuna email | L'email è nella cartella spam, oppure l'indirizzo è sbagliato | Controlla la cartella spam. Iscriviti di nuovo con l'indirizzo corretto. |
| Il link di conferma mostra **Link scaduto o non valido** | Il link ha più di 48 ore, oppure un link più recente lo ha sostituito | Iscriviti di nuovo per ricevere un nuovo link. |
| L'iscrizione mostra **Disiscritti** | Hai usato il link di disiscrizione | Iscriviti di nuovo dal modulo di iscrizione. |
| Manca la scheda **Newsletter** | Sei revisore o moderatore dello spazio, oppure il modulo è disattivato | La scheda è per proprietari, autori e coautori. |
| Nessuna notifica per un nuovo post | L'interruttore è disattivato, il post è nascosto, oppure il post non è pubblicato | Attiva l'interruttore e controlla lo stato del post. |
| Una campagna mostra **Non riuscita** | Le impostazioni email non sono valide, oppure il worker non è riuscito a inviare | Controlla le impostazioni SMTP personalizzate. Provale. Crea una nuova campagna. |
| Una campagna mostra **Annullata** senza una tua azione | Lo spazio è stato sospeso, messo in pausa o eliminato | Controlla lo stato dello spazio. Crea una nuova campagna quando lo spazio è attivo. |
| I pulsanti **Modifica** o **Annulla** danno un conflitto | La campagna è già in invio | Attendi che lo stato diventi **Inviata** o **Non riuscita**. |
| Il banner non compare | L'URL del banner non inizia con `https://` o `http://`, oppure l'immagine è stata rimossa | Carica di nuovo l'immagine in **Configurazione email**. |
| La card **SMTP del blog** manca | Non sei il proprietario dello spazio | Chiedi al proprietario. La tua card **SMTP personale per le newsletter** è nella pagina del tuo profilo. |
| *Non è stato possibile completare l'iscrizione* | Errore di rete oppure una richiesta ripetuta | Riprova tra qualche minuto. |

---

[Precedente: 8. Commenti e moderazione](08-comments-and-moderation.md) · [Indice](../README.md) · [Successivo: 10. Lettura e scoperta](10-reading-and-discovery.md)
