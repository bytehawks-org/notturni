# 6. Dashboard di amministrazione

Questo capitolo descrive ogni pagina sotto `/admin` per il personale della piattaforma. Copre chi può aprire ogni
pagina, che cosa fa ogni controllo, le regole e i limiti che si applicano e i passi per le attività comuni. Le code
di moderazione sono in [7. Moderazione](07-moderation.md). Le pagine dei moduli e le loro impostazioni sono in
[8. Moduli](08-modules.md), mentre le impostazioni di storage ed email sono in [9. Storage ed email](09-storage-and-email.md).

L'area di amministrazione è l'insieme delle pagine sotto `/admin`. Il layout è `frontend/src/app/admin/layout.tsx`.
Solo i ruoli elencati in [6.2](#62-chi-vede-cosa) possono aprirla. Gli altri utenti vengono inviati a `/dashboard`.

## Indice

- [6.1 Panoramica (`/admin`)](#61-panoramica-admin)
- [6.2 Chi vede cosa](#62-chi-vede-cosa)
- [6.3 Utenti (`/admin/utenti`)](#63-utenti-adminutenti)
- [6.4 Spazi (`/admin/blog`)](#64-spazi-adminblog)
- [6.5 Moderazione (`/admin/moderazione`, `/admin/moderazione-commenti`)](#65-moderazione-adminmoderazione-adminmoderazione-commenti)
- [6.6 Pagine statiche (`/admin/pagine`)](#66-pagine-statiche-adminpagine)
- [6.7 Testi del sito (`/admin/testi`)](#67-testi-del-sito-admintesti)
- [6.8 Impostazioni di piattaforma (`/admin/impostazioni`)](#68-impostazioni-di-piattaforma-adminimpostazioni)
- [6.9 Registro di audit (`/admin/registro`)](#69-registro-di-audit-adminregistro)
- [6.10 Identità e SEO (`/admin/seo`)](#610-identità-e-seo-adminseo)
- [6.11 Privacy e cookie (`/admin/legale`)](#611-privacy-e-cookie-adminlegale)
- [6.12 Newsletter (`/admin/newsletter`)](#612-newsletter-adminnewsletter)
- [6.13 Richieste GDPR (`/admin/gdpr`)](#613-richieste-gdpr-admingdpr)
- [6.14 Host Git noti (`/admin/git-sync`)](#614-host-git-noti-admingit-sync)
- [6.15 Federazione (`/admin/federazione`)](#615-federazione-adminfederazione)
- [6.16 Step-up: conferma delle azioni sensibili](#616-step-up-conferma-delle-azioni-sensibili)
- [6.17 Attività comuni](#617-attività-comuni)

## 6.1 Panoramica (`/admin`)

La panoramica è la prima pagina dell'area di amministrazione. Ha cinque parti.

<!-- SCREENSHOT: Panoramica di amministrazione con la riga dei KPI, la scheda delle code aperte, la scheda dei servizi e la scheda del monitoraggio -->
<!-- ![Panoramica di amministrazione](../../images/it/admin-dashboard-1.png) -->

### 6.1.1 Intestazione

- **Accesso come** `@<username> · <ruolo>`. Il ruolo è il ruolo di piattaforma salvato, per esempio `super_admin`.
- Un punto di stato con il testo **tutti i sistemi operativi** quando nessun servizio riporta `down`. Un servizio con
  stato `non configurato` non cambia il testo. Quando un servizio riporta `down`, il testo diventa
  **un servizio non risponde**.
- **Modalità \<modalità\>**, la modalità di deployment, per esempio `modalità platform`.

### 6.1.2 Dati principali

Quattro riquadri mostrano i totali da `GET /api/v1/admin/overview`:

| Riquadro | Valore | Riga secondaria |
| --- | --- | --- |
| **account** | Tutti gli account | `<n> nuovi negli ultimi 7 giorni` |
| **spazi** | Tutti gli spazi | `<n> sospesi` |
| **post pubblicati** | Post con stato pubblicato | Nessuna |
| **voci di audit oggi** | Eventi di audit registrati dall'inizio della giornata | Nessuna |

### 6.1.3 Code aperte

Cinque righe, ognuna con un conteggio e un link **Apri →**:

| Riga | Conteggio | Link |
| --- | --- | --- |
| Segnalazioni aperte | Segnalazioni aperte su spazi e post | `/admin/blog?state=reported` |
| Commenti in attesa | Commenti in attesa di approvazione | `/admin/moderazione-commenti` |
| Post in revisione | Post con stato di revisione | `/admin/moderazione` |
| Post nascosti | Post nascosti da un moderatore | `/admin/moderazione` |
| Spazi sospesi | Spazi con il flag di sospensione | `/admin/blog` |

Un conteggio pari a zero è mostrato in grigio. Le righe derivano dai campi `queue_*` e da `blogs_suspended`
della risposta della panoramica.

### 6.1.4 Servizi

La scheda **Servizi** elenca ogni servizio che l'API verifica, con una di tre etichette:

| Etichetta | Significato |
| --- | --- |
| **ok** | Il servizio ha risposto alla verifica |
| **giù** | Il servizio non ha risposto. Il punto nell'intestazione diventa **degradato**. |
| **non configurato** | Il servizio non è configurato in questa istanza |

L'elenco inizia sempre con `postgres`, che l'API riporta sempre come **ok**. Le voci successive derivano dai backend
che l'API verifica sull'istanza (per esempio Redis, NATS e lo storage a oggetti, a seconda del deployment). La voce
`moderation` è sempre l'ultima. Mostra **non configurato** quando non è impostato alcun URL del servizio di moderazione.

### 6.1.5 Monitoraggio

La scheda **Monitoraggio** mostra tre numeri:

- **Outbox in attesa**: eventi e job nella outbox transazionale che non sono ancora stati pubblicati.
- **Più vecchio in attesa (s)**: l'età, in secondi, della voce più vecchia della outbox in attesa. Un valore che continua
  a crescere significa che il worker non svuota la outbox.
- **Messaggi in dead-letter**: messaggi finiti nella dead letter del bus.

La scheda legge i tre numeri direttamente dal database e dal bus, anche quando gli endpoint di monitoraggio sono spenti.
Un valore che non può essere letto entro 2 secondi mostra `—`. Se `NOCT_MONITORING_TOKEN` non è impostato, la scheda
mostra anche il testo **Gli endpoint di monitoraggio sono spenti: imposta NOCT_MONITORING_TOKEN per attivarli.** Gli
endpoint di monitoraggio e il loro token sono descritti in [12. Monitoraggio](12-monitoring.md).

### 6.1.6 Scorciatoie alle sezioni

Sotto le schede, la panoramica mostra un riquadro per ogni sezione che il ruolo può usare. Ogni riquadro ha un
titolo e una breve descrizione. I riquadri sono **Utenti**, **Tutti gli spazi**, **Moderazione**, **Moderazione
commenti**, **Pagine statiche** e **Registro di audit**. Un moderatore vede solo **Moderazione commenti**.

In modalità `solo`, un Super Admin vede anche il banner di configurazione. Vedi [5.4](05-first-start.md#54-la-configurazione-guidata).

## 6.2 Chi vede cosa

La piattaforma ha quattro ruoli. I valori salvati sono mostrati in carattere di codice. Le etichette nell'interfaccia
sono in italiano, da `frontend/src/messages/it.json`, chiave `AdminUsers.role`.

| Valore salvato | Etichetta | Descrizione |
| --- | --- | --- |
| `super_admin` | Super admin | Controllo completo. Solo questo ruolo modifica le impostazioni, l'infrastruttura, i moduli, lo storage, l'email e le credenziali SSO. |
| `amministratore` | Amministratore | Gestisce utenti, spazi, post, il registro di audit, le pagine, i testi e la SEO. Non può assegnare o rimuovere il ruolo Amministratore o Super admin, disattivare un amministratore o reimpostare la password di un amministratore. |
| `moderatore` | Moderatore | Modera i commenti. |
| `utente` | Utente | Un account ordinario. |

> **Nota:** i valori salvati `amministratore` e `moderatore` sono in italiano. Usa questi valori quando scrivi una
> query sul database o sull'API. L'interfaccia mostra **Amministratore** e **Moderatore**.

### 6.2.1 Voci di menu per ruolo

Il menu è costruito in `frontend/src/app/admin/layout.tsx`. La tabella elenca ogni voce e i ruoli che la vedono.

| Voce di menu | Sezione | Percorso | Super Admin | Amministratore | Moderatore | Modalità |
| --- | --- | --- | --- | --- | --- | --- |
| Pagine statiche | Contenuti | `/admin/pagine` | Sì | Sì | No | Entrambe |
| Tutti gli spazi | Contenuti | `/admin/blog` | Sì | Sì | No | Entrambe |
| Moderazione | Moderazione | `/admin/moderazione` | Sì | Sì | No | Entrambe |
| Moderazione commenti | Moderazione | `/admin/moderazione-commenti` | Sì | Sì | Sì | Entrambe |
| Utenti | Utenti | `/admin/utenti` | Sì | Sì | No | Solo platform |
| Collaboratori | Utenti | `/admin/utenti/nuovo` | Sì | No | No | Solo solo |
| Identità e SEO | Sito | `/admin/seo` | Sì | Sì | No | Entrambe |
| Testi del sito | Sito | `/admin/testi` | Sì | Sì | No | Solo platform |
| Privacy e cookie | Sito | `/admin/legale` | Sì | Sì | No | Entrambe |
| Newsletter | Sito | `/admin/newsletter` | Sì | Sì | No | Entrambe |
| Impostazioni piattaforma | Sistema | `/admin/impostazioni` | Sì | No | No | Entrambe |
| Host Git noti | Sistema | `/admin/git-sync` | Sì | No | No | Entrambe |
| Federazione | Sistema | `/admin/federazione` | Sì | No | No | Entrambe, quando `federation` è attivo |
| Registro di audit | Sistema | `/admin/registro` | Sì | Sì | No | Entrambe |
| Richieste GDPR | Sistema | `/admin/gdpr` | Sì | Sì | No | Entrambe |
| Configurazione guidata | Sistema | `/admin/setup` | Sì | No | No | Solo solo |

Due regole valgono per il menu:

- Il layout reindirizza a `/dashboard` un utente che non ha né il ruolo di amministratore né quello di moderatore.
- La voce **Federazione** è mostrata solo a un Super Admin, e solo quando il modulo `federation` è attivo.
  Il layout legge l'elenco dei moduli attivi da `GET /api/v1/admin/config`.

Alcune voci chiamano le route API di un modulo opzionale: **Identità e SEO** (`branding`), **Privacy e
cookie** (`legal`), **Newsletter** (`newsletter`), **Host Git noti** (`git_sync`), **Richieste GDPR** (`gdpr`) e
**Federazione** (`federation`). L'API registra le route di un modulo solo mentre il modulo è attivo. Controlla
l'elenco dei moduli in [8. Moduli](08-modules.md) prima di mandare un utente a una di queste pagine.

### 6.2.2 Permessi per route API

L'API applica le stesse regole. La tabella elenca le route del modulo di amministrazione di base
(`crates/noct-admin/api.toml`). Il nome della route è il percorso dell'API.

| Route API | Super Admin | Amministratore | Moderatore |
| --- | --- | --- | --- |
| `GET /admin/overview` | Sì | Sì | Sì |
| `GET /admin/users`, `PATCH /admin/users/{user_id}`, `POST /admin/users/{user_id}/reset-password` | Sì | Sì | No |
| `POST /admin/users` (crea un account) | Sì | No | No |
| `GET /admin/blogs`, `PATCH /admin/blogs/{blog_id}`, `POST /admin/blogs` | Sì | Sì | No |
| `GET /admin/posts`, `PATCH /admin/posts/{post_id}` | Sì | Sì | No |
| `GET /admin/audit-log` | Sì | Sì | No |
| `PUT /admin/site-texts/{locale}` | Sì | Sì | No |
| `GET` e `PATCH /admin/config` | Sì | No | No |
| `GET /admin/modules`, `POST /admin/modules/{name}/enable`, `POST /admin/modules/{name}/disable` | Sì | No | No |
| `GET`, `PUT`, `DELETE` di `/admin/settings/smtp`, `/storage`, `/turnstile`, `/sso/{provider}`, `/backup-s3`, e le route `test` | Sì | No | No |
| `POST /admin/step-up` | Sì | No | No |

L'accesso del moderatore ai commenti usa le route dei commenti del modulo `comments`, descritte in
[7. Moderazione](07-moderation.md).

## 6.3 Utenti (`/admin/utenti`)

**Utenti** è l'elenco degli account. È disponibile a un Super Admin e a un Amministratore. Non è disponibile in
modalità `solo`, dove il menu la nasconde.

<!-- SCREENSHOT: Tabella utenti con il campo di ricerca, i menu a tendina dei ruoli, le pillole MFA e i pulsanti di stato -->
<!-- ![Tabella utenti](../../images/it/admin-dashboard-2.png) -->

### 6.3.1 La tabella

La tabella ha una riga per ogni account. Le righe sono ordinate per data di creazione, dalla più vecchia.

| Colonna | Contenuto |
| --- | --- |
| **Utente** | `@username` e l'indirizzo email |
| **Ruolo piattaforma** | Un menu a tendina con i quattro ruoli (vedi [6.3.3](#633-cambia-un-ruolo)) |
| **Spazi** | Numero di spazi di cui l'account è proprietario |
| **MFA** | **Attiva** o **Off** |
| **Iscritto dal** | Data di creazione |
| **Ultimo accesso** | Data dell'ultimo accesso, oppure **Mai** |
| **Stato** | **Attivo** o **Disattivato**, e il pulsante che lo cambia |
| **Azioni** | **Reset password** e i controlli di conferma |

### 6.3.2 Ricerca ed esportazione

- **Cerca** confronta il testo con lo username e l'indirizzo email. Il confronto è una sottostringa senza distinzione
  tra maiuscole e minuscole, quindi `%` e `_` sono caratteri normali. L'elenco si ricarica quando cambia il testo di ricerca.
- **Esporta CSV** scarica `notturni-utenti.csv` dall'elenco a schermo. Il file ha le colonne
  `username`, `email`, `platform_role`, `is_active`, `mfa_enabled`, `blogs_count`, `created_at`, `last_seen_at`.
  Il file contiene dati personali. Conservalo secondo la tua procedura GDPR.
- Il pulsante è disabilitato quando l'elenco è vuoto.

### 6.3.3 Cambia un ruolo

1. Trova l'account. Apri il menu a tendina del ruolo nella sua riga.
2. Seleziona il nuovo ruolo. Si apre una finestra di nota con il titolo **Modifica di @\<username\>**.
3. Scrivi il motivo nella nota. La nota è obbligatoria e deve avere almeno 3 caratteri. Viene scritta nel registro di audit.
4. Clicca **Conferma**. La riga si aggiorna. Se il server rifiuta la modifica, il testo dell'errore compare sotto il menu a tendina.

Regole per la modifica:

- **Solo un Super Admin** può assegnare o rimuovere il ruolo **Amministratore** o **Super admin**, e solo un Super Admin
  può modificare un account che ha già uno di questi ruoli. Un Amministratore vede queste opzioni disabilitate.
- Un Super Admin che assegna o rimuove **Super admin**, o promuove un utente ad **Amministratore**, deve confermare
  con lo step-up ([6.16](#616-step-up-conferma-delle-azioni-sensibili)).
- **L'ultimo Super Admin non può essere retrocesso.** L'API restituisce l'errore `Non si può retrocedere l'ultimo
  Super Admin.` Con l'interfaccia in inglese il messaggio è `The last Super Admin cannot be demoted.`
- Il menu a tendina del ruolo è disabilitato per un account che ha il ruolo Amministratore o Super admin, quando
  chi agisce è un Amministratore.

### 6.3.4 Disattiva e riattiva un account

1. Nella riga, clicca **Disattiva** (oppure **Riattiva** per un account inattivo).
2. Scrivi la nota nella finestra. La finestra è marcata come pericolosa quando disattivi. La nota è obbligatoria.
3. Clicca **Conferma**.

Regole ed effetti:

- Non puoi disattivare il tuo account. Il pulsante non compare nella tua riga, e l'API rifiuta la richiesta.
- Un Amministratore non può disattivare un Amministratore o un Super Admin. Solo un Super Admin può disattivare un Amministratore.
- Disattivare un Super Admin richiede lo step-up.
- Disattivare un account **revoca ogni sessione aperta** e invalida i token già emessi. L'account
  non può accedere finché non viene riattivato.
- Riattivare un account non ripristina le sue sessioni. L'utente accede di nuovo.
- Il registro di audit registra `user.activated` o `user.deactivated`, con la nota.

### 6.3.5 Reimposta una password

1. Clicca **Reset password** nella riga.
2. Clicca **Conferma** nella richiesta **Inviare il codice di reset?**, oppure **Annulla**.
3. Il server avvia lo stesso flusso email di **Password dimenticata**. L'utente riceve un'email con il codice di reset.
   La riga mostra poi **Email inviata**.

L'amministratore non vede mai la nuova password, e la piattaforma non la mostra. La richiesta è limitata a 20
richieste ogni 5 minuti per ogni utente. L'API rifiuta la richiesta in questi casi:

- L'account è disattivato (`400`, `L'utente non è attivo.`, "the user is not active"). Riattiva prima l'account.
- Il bersaglio è un Amministratore o un Super Admin, e chi agisce è un Amministratore che non è il bersaglio.
  Solo un Super Admin può reimpostare la password di un altro amministratore.

Ogni richiesta scrive l'evento di audit `user.password_reset_triggered`. Usa questa azione solo quando l'utente
ha accesso all'indirizzo email dell'account. Per un account senza accesso alla email, usa il comando di recupero
descritto in [13. Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md).

## 6.4 Spazi (`/admin/blog`)

**Tutti gli spazi** elenca ogni spazio dell'istanza, con il proprietario, la visibilità, il numero di post, le
segnalazioni aperte e lo stato. Gestisce anche le segnalazioni e le azioni di moderazione su uno spazio. È disponibile
a un Super Admin e a un Amministratore.

<!-- SCREENSHOT: Tabella di tutti gli spazi con uno spazio selezionato e il pannello laterale delle segnalazioni aperto, con i pulsanti di azione e il campo nota -->
<!-- ![Tutti gli spazi con il pannello delle segnalazioni](../../images/it/admin-dashboard-3.png) -->

### 6.4.1 L'elenco

- **Cerca** confronta lo slug, il titolo o lo username del proprietario.
- **I filtri di stato** sono chip: **Tutti**, **Segnalati**, **Attivi**, **Sospesi**, **In pausa**, **In cancellazione**.
  Il filtro **Segnalati** mostra gli spazi con segnalazioni aperte. La pagina legge il parametro di query `state`, quindi
  il link dalla panoramica apre l'elenco filtrato.
- La riga di riepilogo conta gli spazi e gli spazi con segnalazioni aperte.
- Le colonne della tabella sono **Spazio** (titolo e slug), **Proprietario**, **Visibilità**, **Post**, **Segnalazioni** e **Stato**.
  Clicca una riga per aprire il pannello laterale.

Lo stato di uno spazio è uno di questi: **Attivo**, **Sospeso**, **In pausa** (lo ha messo in pausa il proprietario),
**In cancellazione** (il proprietario lo ha eliminato e il periodo di tolleranza di 30 giorni è in corso). Uno spazio in
cancellazione può essere ripristinato dal proprietario durante il periodo di tolleranza.

### 6.4.2 Crea uno spazio per un utente

> **Solo modalità platform.** Il modulo non compare in modalità `solo`.

Il modulo **Crea uno spazio per un utente** si trova in cima alla pagina. Crea uno spazio e lo assegna a un
account attivo. Non invia alcuna email.

| Campo | Regola |
| --- | --- |
| **Indirizzo (slug)** | Lettere minuscole, cifre e trattini singoli. Al massimo 63 caratteri. Sono ammessi nomi brevi (3 caratteri o meno) e nomi riservati. Sono rifiutati i percorsi del sito e i nomi di infrastruttura. |
| **Titolo dello spazio** | Obbligatorio |
| **Proprietario (email o username)** | Un account attivo |
| **Visibilità** | **Pubblico**, **Iscritti**, **Privato** |
| **Tipo** | **Blog**. Il campo elenca anche **Wiki** e **Documentazione** quando l'istanza li abilita. Il campo è nascosto quando è disponibile solo **Blog**. |

Le regole sui nomi sono in [5.6.3](05-first-start.md#563-regole-per-uno-spazio-creato-da-un-amministratore). Clicca
**Crea spazio** per inviare. L'azione viene scritta nel registro di audit. Il messaggio di successo dice `Spazio “<slug>” assegnato a @<proprietario>.`

### 6.4.3 Modera uno spazio

Clicca una riga per aprire il pannello laterale. Il pannello mostra:

- Il titolo, il proprietario, la data di creazione, il numero di post, lo stato MFA del proprietario e il dominio email del proprietario.
- Le segnalazioni aperte, con il motivo (**Spam**, **Abuso**, **Illecito**, **Altro**), il segnalatore, la data, il post
  e la nota del segnalatore.
- Le azioni disponibili, come pulsanti di scelta.
- Una nota obbligatoria per il registro di audit, di almeno 3 caratteri.

Le azioni dipendono dallo stato attuale dello spazio:

| Azione | Mostrata quando | Effetto |
| --- | --- | --- |
| **Sospendi lo spazio** | Lo spazio non è sospeso | Lo spazio diventa irraggiungibile e in sola lettura, proprietario incluso. Le segnalazioni aperte vengono chiuse come gestite. |
| **Nascondi solo i post segnalati** | Lo spazio non è sospeso | Ogni post con una segnalazione aperta diventa nascosto. Lo spazio resta online. Le segnalazioni vengono chiuse come gestite. |
| **Disattiva l'account del proprietario** | Sempre | L'account del proprietario viene disattivato, le sue sessioni sono revocate e lo spazio viene sospeso. Le segnalazioni vengono chiuse come gestite. |
| **Archivia le segnalazioni** | Sempre | Nessuna modifica allo spazio. Le segnalazioni aperte vengono chiuse come archiviate. |
| **Ripristina lo spazio** | Lo spazio è sospeso | Revoca la sospensione. |

Regole:

- Il pulsante dell'azione è disabilitato finché la nota non ha almeno 3 caratteri.
- Un Amministratore non può disattivare il proprietario quando il proprietario è un Amministratore o un Super Admin.
- Nessuno può disattivare il proprio account con questa azione.
- Disattivare il proprietario quando il proprietario è un Super Admin richiede lo step-up.
- Ogni azione scrive un evento di audit: `blog.suspended`, `blog.unsuspended`, `blog.reported_posts_hidden`,
  `user.deactivated` oppure `blog.reports_dismissed`.

> **Richiede il modulo `reports`.** Il pannello chiama le route delle segnalazioni (`/admin/blogs/{blog_id}/reports` e
> `/admin/blogs/{blog_id}/action`). Ogni azione chiude le segnalazioni aperte dello spazio: **Archivia le segnalazioni**
> le chiude come archiviate, le altre azioni come gestite.

Il link **Apri lo spazio ↗** apre lo spazio pubblico.

## 6.5 Moderazione (`/admin/moderazione`, `/admin/moderazione-commenti`)

La moderazione dei post e la moderazione dei commenti sono descritte in [7. Moderazione](07-moderation.md). La panoramica
collega entrambe le pagine.

## 6.6 Pagine statiche (`/admin/pagine`)

**Pagine statiche** modifica le pagine del sito della piattaforma, come **Chi siamo** o **Contatti**. Queste pagine
sono servite sotto `/p/<slug>`. Solo un Amministratore o un Super Admin può aprire la pagina.

> **Richiede il modulo `pages`** (opzionale, attivo di default). Le pagine del sito sono gestite da questo modulo.

<!-- SCREENSHOT: Elenco delle pagine statiche filtrato per lingua, con il pulsante Nuova pagina e una pagina in bozza -->
<!-- ![Elenco delle pagine statiche](../../images/it/admin-dashboard-4.png) -->

### 6.6.1 Elenco e lingua

- **Cerca per titolo o slug** filtra l'elenco nella pagina.
- Il campo **Lingua** filtra l'elenco per codice lingua a due lettere. Una lingua senza pagine mostra il testo
  `Nessuna pagina trovata per la lingua "<locale>".`
- Ogni riga mostra il titolo, il percorso `/<slug>`, il codice lingua e lo stato, **pubblicata** o **bozza**.
- **Modifica** apre l'editor della pagina. **Chiudi** torna all'elenco.

### 6.6.2 Crea una pagina

1. Clicca **Nuova pagina**.
2. Inserisci lo **Slug** e la **Lingua** (un codice a due lettere, come `it` o `en`), poi il **Titolo**.
3. Seleziona **Pubblica subito** per pubblicare la pagina subito. Lascialo deselezionato per salvare una bozza.
4. Clicca **Crea**. L'elenco delle pagine mostra la nuova pagina. **Annulla** chiude il modulo senza salvare.

Lo slug è il segmento di percorso dopo `/p/`. Scegli uno slug che non entri in conflitto con una pagina esistente.

## 6.7 Testi del sito (`/admin/testi`)

**Testi del sito** riscrive i testi della home e del riquadro della newsletter, una lingua alla volta. Le letture pubbliche
arrivano da `GET /site-texts`. La pagina è disponibile solo in modalità `platform`. In modalità `solo` il menu non la mostra.

<!-- SCREENSHOT: Editor dei testi del sito con il gruppo Home selezionato, un campo personalizzato contrassegnato e il pulsante Salva che mostra il numero di modifiche -->
<!-- ![Editor dei testi del sito](../../images/it/admin-dashboard-5.png) -->

### 6.7.1 Come funziona

- La pagina ha due gruppi: **Home** e **Newsletter**.
- Il testo predefinito resta sotto ogni campo, così vedi che cosa vedono i visitatori quando il campo è vuoto.
- **Svuotare un campo ripristina il testo predefinito.**
- Un campo contrassegnato **non salvato** ha una modifica non ancora memorizzata. Un campo contrassegnato **personalizzato** ha un testo memorizzato.
- **Ripristina** rimette il testo predefinito nel campo.
- **Apri la home** apre la home pubblica in una nuova scheda.
- Il pulsante **Salva** mostra il numero di modifiche: **Nessuna modifica**, **Salva 1 modifica**, oppure **Salva \<n\> modifiche**.
  Il salvataggio è atomico: o vengono memorizzate tutte le modifiche, o nessuna.
- Le modifiche raggiungono i visitatori entro un minuto.

### 6.7.2 Regole

- Il testo è semplice, su una riga, senza caratteri di controllo.
- Il testo non può contenere i caratteri `{`, `}`, `<` o `>`, e nessun apostrofo può precedere direttamente `<` o `>`.
- Il testo non può superare 2000 caratteri.
- Una richiesta può modificare al massimo 200 campi. Un valore vuoto o `null` ripristina il testo predefinito.
- I testi con segnaposto, come un numero o un nome, non possono essere modificati in questa pagina.
- Nel testo di consenso alla newsletter, il tag `<privacy>…</privacy>` è il link all'informativa sulla privacy. Mantieni il tag così com'è.
  Il tag deve essere aperto e chiuso esattamente una volta, e non è ammesso nessun altro tag.
- Sono accettate solo le chiavi dei gruppi consentiti. L'API controlla ogni chiave.

La route API è `PUT /admin/site-texts/{locale}`. Scrive un solo evento di audit per l'intera modifica.

## 6.8 Impostazioni di piattaforma (`/admin/impostazioni`)

**Impostazioni di piattaforma** contiene le impostazioni dell'intera istanza. Solo un Super Admin può aprirla. Ogni modifica
salvata viene scritta nel registro di audit con il valore precedente e il nuovo. La pagina ha un pulsante **Salva**
nell'intestazione. È disabilitato finché il modulo non cambia.

> **Nota:** salvare le impostazioni richiede lo step-up. L'API lo chiede a ogni salvataggio. Vedi [6.16](#616-step-up-conferma-delle-azioni-sensibili).

<!-- SCREENSHOT: Metà superiore della pagina Impostazioni di piattaforma: scheda Accesso con il controllo segmentato della registrazione, e la scheda Spazi e moderazione -->
<!-- ![Impostazioni di piattaforma: accesso e spazi](../../images/it/admin-dashboard-6.png) -->

La pagina ha queste schede, dall'alto in basso:

1. **Accesso**
2. **Spazi e moderazione**
3. **Interessi utente** (solo modalità platform)
4. **Footer**
5. **Verifica** (solo modalità platform)
6. **Email in uscita (SMTP)**
7. **Archiviazione file (S3)**
8. **Turnstile**
9. **Provider SSO**
10. **Backup** (destinazione S3 dei backup)
11. **Infrastruttura** (sola lettura)

Le schede da 6 a 10 si salvano dai rispettivi moduli, con i propri pulsanti. Sono descritte in [9. Storage ed email](09-storage-and-email.md)
e in [8. Moduli](08-modules.md) per i moduli `backup` e `auth_sso`.

### 6.8.1 Accesso

| Controllo | Valori | Regola |
| --- | --- | --- |
| **Modalità di deployment** | Sola lettura | Impostata da `NOCT_DEPLOYMENT_MODE`. La nota dice che `solo` nasconde la gestione utenti. |
| **Lingua predefinita dell'interfaccia** | **Italiano** (`it`), **English** (`en`) | Usata per i visitatori e per i nuovi account. Ogni utente può cambiarla nel profilo. |
| **Registrazione** | **Aperta** (`open`), **Su invito** (`invite`), **Chiusa** (`closed`) | **Su invito** e **Chiusa** rifiutano nuove registrazioni, ciascuna con un proprio messaggio. La piattaforma non gestisce ancora gli inviti. |
| **Provider SSO** | Google, Microsoft, GitHub, LinkedIn | Si possono selezionare solo i provider che hanno credenziali (dall'ambiente o dalle impostazioni web). Senza selezione, sono attivi tutti i provider configurati. |
| **Richiedi MFA per gli admin** | Attivo o disattivo | Gli amministratori hanno bisogno di un secondo fattore per usare l'area di amministrazione. Vedi [5.7](05-first-start.md#57-autenticazione-a-più-fattori-per-gli-amministratori). |

I campi **Lingua predefinita dell'interfaccia** e **Registrazione** provengono dalla tabella `platform_config`. Le variabili
d'ambiente `NOCT_DEFAULT_LOCALE` e `NOCT_REGISTRATION_MODE` impostano solo il primo valore, alla prima installazione.

### 6.8.2 Spazi e moderazione

| Controllo | Intervallo o valori | Regola |
| --- | --- | --- |
| **Nomi di spazio riservati** | Elenco libero | Solo modalità platform. I nomi predefiniti sono chip grigi. I tuoi nomi si rimuovono con `×`. I nomi di 3 caratteri o meno sono sempre riservati. Vedi [5.6](05-first-start.md#56-nomi-riservati). |
| **Soglia di moderazione delle immagini** | Da `0.50` a `0.99`, passo `0.01`. Predefinito `0.80`. | Mostrata quando il modulo `image_moderation` è attivo. Sopra la soglia, l'immagine viene sfocata e messa in coda per la revisione. Se il servizio di moderazione è giù, il caricamento viene accettato. |
| **Spazi massimi per utente** | Da `1` a `100`. Predefinito `5`. | Il numero massimo di spazi che un account può possedere. In `solo`, il blog principale non conta. |
| **Storage massimo per spazio (MB)** | `0` o più, fino a `1048576`. Predefinito `0`. | `0` significa nessun limite. Il limite copre i file multimediali e i backup Markdown di uno spazio. |
| **Conservazione del registro di audit (giorni)** | Da `7` a `3650`. Predefinito `35`. | Gli eventi più vecchi vengono archiviati su storage quando l'archiviazione è attiva, poi rimossi dal database. Minimo 7 giorni. |
| **Conservazione archivi di audit (giorni)** | Da `30` a `3650`, mai meno della conservazione del registro. Predefinito `365`. | I file di archivio settimanali su storage vengono cancellati oltre questo limite. Un campo impostato da `NOCT_AUDIT_*_RETENTION_DAYS` è in sola lettura. |
| **Commenti anonimi (consenso a livello di piattaforma)** | Attivo o disattivo | Consente i commenti anonimi sull'istanza. Ogni spazio sceglie comunque la propria politica dei commenti. Se è disattivo, il server rifiuta i commenti anonimi su ogni spazio, anche su quelli con la politica **Iscritti + anonimi**. |
| **Registrazione dei lettori** | Attivo o disattivo | Solo modalità solo. L'interruttore resta disabilitato finché non sono configurati sia un server SMTP sia un captcha Turnstile. Un'opzione già attiva resta modificabile. I lettori registrati vedono i contenuti riservati agli iscritti e possono commentare. I loro commenti restano in moderazione finché tre di essi non vengono approvati. |

### 6.8.3 Interessi utente

> **Solo modalità platform.**

Gli interessi sono le scelte che gli utenti possono selezionare nel profilo, fino a 5 per utente. Filtrano anche la
directory degli utenti.

- Ogni interesse ha una **chiave** (per esempio `music`). La chiave non può essere cambiata dopo la creazione.
- Ogni interesse ha un'etichetta per ogni lingua. Aggiungi una lingua con il suo codice a due lettere e l'etichetta, poi clicca **Aggiungi**.
- Rimuovi un interesse con `×`. Rimuovi una traduzione con `×`, purché ne resti almeno una.
- Per aggiungere un interesse, inserisci la chiave, aggiungi almeno una traduzione e clicca **Aggiungi interesse**.
- Solo alla prima installazione, l'elenco viene popolato da `NOCT_DEFAULT_INTERESTS`. Un valore non valido fa usare
  all'istanza l'elenco predefinito, e viene scritto un avviso nel log.

### 6.8.4 Footer

Il footer ha quattro campi Markdown. Ogni campo contiene fino a 5000 caratteri. Immagini e link sono supportati.

| Campo | Chi lo può modificare | Note |
| --- | --- | --- |
| **Colonna 1** | Piattaforma e spazio | Uno spazio può sostituirlo |
| **Colonna 2** | Piattaforma e spazio | Uno spazio può sostituirlo |
| **Colonna 3** | Solo piattaforma | Nessuno spazio può sostituirlo |
| **Barra inferiore** | Solo piattaforma | Nessuno spazio può sostituirlo |

Il footer compare in fondo a ogni pagina pubblica, sulla piattaforma e su ogni spazio.

### 6.8.5 Verifica

> **Solo modalità platform.**

I badge di verifica sono assegnati a mano, oltre al badge bronzo automatico che ottiene un dominio personalizzato verificato.
Ogni elenco accetta voci che aggiungi con **Aggiungi** e rimuove con `×`.

| Badge | Elenco | Accetta |
| --- | --- | --- |
| Oro (verificato manualmente) | Email, username o domini | Testate giornalistiche, agenzie, organizzazioni, persone note |
| Argento (sponsor) | Email o username | Persone che hanno fatto una donazione a sostegno del progetto |
| Blu (domini fidati) | Domini | Domini di siti fidati. Il dominio della piattaforma è già incluso. |

I valori sono salvati in minuscolo.

### 6.8.6 Infrastruttura (sola lettura)

La scheda **Infrastruttura** mostra i valori in uso. Non puoi cambiarli qui. Ogni riga ha un'etichetta e un valore.

| Etichetta della riga | Chiave | Significato |
| --- | --- | --- |
| Modalità di deployment | `deployment_mode` | `solo` o `platform` |
| FQDN dell'istanza | `instance_fqdn` | L'host pubblico |
| Backend di storage | `storage_backend` | `localstorage` oppure `s3` |
| Endpoint S3 | `s3_endpoint_url` | L'endpoint S3, quando il backend è S3 |
| Servizio di moderazione | `moderation_service` | ✓ quando è impostato un URL del servizio di moderazione |
| SMTP | `smtp` | ✓ quando è in uso un server SMTP |
| Captcha | `captcha` | ✓ quando è impostata una chiave segreta Turnstile |
| NATS | `nats` | ✓ quando è impostato un URL NATS |
| Redis | `redis` | ✓ quando è impostato un URL Redis |
| Sottodomini | `subdomains_enabled` | Se i blog usano sottodomini |
| Worker interno | `worker_inline` | Se il worker gira dentro il processo dell'API |
| URL pubblico dello storage locale | `local_storage_public_url` | Solo con storage locale |
| Moduli attivi | `modules` | I nomi dei moduli, mostrati con il loro nome visualizzato |
| Bus di messaggi | `bus` | `memory` oppure `nats` |
| Cache | `cache` | `memory` oppure `redis` |

Un valore `—` significa che l'impostazione è vuota. Un valore ✗ significa che la funzione è spenta.

La scheda termina con il link **Apri la configurazione guidata**. Vedi [5.4](05-first-start.md#54-la-configurazione-guidata).

> **Nota:** l'elenco dei moduli in questa scheda è in sola lettura. La pagina non attiva né disattiva i moduli. Lo stato dei moduli
> si cambia tramite l'API (`POST /api/v1/admin/modules/{name}/enable` e `.../disable`) oppure con `NOCT_MODULES` alla prima
> installazione. Vedi [8. Moduli](08-modules.md).

## 6.9 Registro di audit (`/admin/registro`)

Il titolo della pagina è **Registro di audit**. La voce di menu è **Registro di audit**. Elenca le azioni sensibili dell'istanza.
È disponibile a un Super Admin e a un Amministratore. La pagina mostra gli eventi dal più recente al più vecchio, 50 alla volta.

<!-- SCREENSHOT: Tabella del registro di audit con i filtri per canale e azione aperti e una riga espansa per mostrarne i dettagli -->
<!-- ![Registro di audit](../../images/it/admin-dashboard-7.png) -->

### 6.9.1 Colonne

| Colonna | Contenuto |
| --- | --- |
| **Quando** | Data e ora dell'evento |
| **Azione** | Etichetta leggibile del tipo di evento |
| **Canale** | **Web** (sessione da dashboard o sito), **API** (token diretto) oppure **Sistema** (processo interno: bootstrap, job schedulati) |
| **Attore** | L'utente, il token core, il token utente, il sistema o anonimo |
| **Oggetto** | L'oggetto coinvolto |
| **Alias spazio** | Lo slug dello spazio, quando l'evento appartiene a uno spazio |
| **IP** | L'indirizzo del client registrato con l'evento |
| **Dettagli** | Il payload dell'evento, con la nota quando c'è |

### 6.9.2 Filtri

- **Filtra per canale**: **Tutti i canali**, **Web**, **API**, **Sistema**.
- **Filtra per azione**: **Tutte le azioni**, oppure un tipo di azione.
- **Carica altri** recupera i 50 eventi successivi.

L'API accetta questi filtri: `action`, `actor_id`, `target_id`, `blog_id`, `channel`, `since`, `until`, `limit` (al massimo
500) e `offset`. Vedi [docs/API.md](../../../API.md) per il formato della risposta.

### 6.9.3 Eventi che vedrai

Le etichette derivano da `AdminAuditLog.action` in `it.json`. Gli eventi più comuni sono:

| Gruppo | Eventi |
| --- | --- |
| Accesso | Accesso, Accesso fallito |
| Utenti | Cambio ruolo, Utente riattivato, Utente disattivato, Account eliminato (GDPR) |
| Spazi | Spazio sospeso, Spazio riattivato, eventi di invito, Ruolo collaboratore cambiato, Collaboratore rimosso |
| Post | Post nascosto, Post mostrato |
| Commenti | Commento approvato, Commento rifiutato |
| Token API | Token API creato, Token API revocato |
| Pagine | Pagina creata, Pagina aggiornata, Pagina eliminata |

Gli altri eventi, come `auth.super_admin_bootstrap`, `module.enabled`, `module.disabled` e le modifiche alle impostazioni,
compaiono con il loro nome tecnico quando il frontend non ha un'etichetta per essi.

### 6.9.4 Conservazione

Gli eventi più vecchi della finestra di conservazione escono dal database. Prima di uscire, vengono archiviati su storage
quando l'archiviazione è attiva. La finestra si imposta in **Impostazioni di piattaforma**, campo **Conservazione del registro di audit (giorni)**, con
un predefinito di 35 giorni e un minimo di 7. La pagina dice che gli eventi archiviati non compaiono qui. I comandi di manutenzione
del registro di audit sono in [13. Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md).

## 6.10 Identità e SEO (`/admin/seo`)

**Identità e SEO** stabilisce come il sito si presenta: il nome, l'icona, l'immagine di condivisione, il titolo e la
descrizione in ogni lingua, la verifica per i motori di ricerca e l'indicizzazione. La pagina richiede il modulo
`branding`. La descrizione della pagina dice che le sitemap sono generate automaticamente.

<!-- SCREENSHOT: Pagina Identità e SEO con l'anteprima dell'icona, l'anteprima dell'immagine di condivisione e i campi titolo e descrizione per la lingua italiana -->
<!-- ![Identità e SEO](../../images/it/admin-dashboard-8.png) -->

### 6.10.1 Identità

| Campo | Regola |
| --- | --- |
| **Nome del sito** | Al massimo 100 caratteri. Il predefinito è `Notturni`. |
| **Colore del tema** | Un colore esadecimale, per esempio `#3d6b5c`. Imposta il colore della barra del browser mobile. |

### 6.10.2 Icona e favicon

- Carica **una** immagine quadrata. Formati accettati: PNG, JPEG, WEBP.
- L'immagine deve misurare almeno 128 pixel per lato. La dimensione consigliata è 512 pixel.
- La piattaforma ricava sei dimensioni: 16, 32, 48, 180 (iOS), 192 e 512 pixel, per la scheda del browser, le scorciatoie e il manifest.
- **Carica** aggiunge l'icona. **Sostituisci** la cambia. **Rimuovi** la elimina e ripristina il predefinito.
- L'icona viene salvata subito. I messaggi di successo sono **Icona aggiornata** e **Icona rimossa**.

### 6.10.3 Immagine di condivisione

- Formati accettati: PNG, JPEG, WEBP. Larghezza di almeno 600 pixel. Consigliato 1200 × 630 pixel.
- L'immagine compare nelle anteprime dei social e dei sistemi di messaggistica.
- **Carica**, **Sostituisci** e **Rimuovi** funzionano come per l'icona. I messaggi di successo sono **Immagine aggiornata** e **Immagine rimossa**.

### 6.10.4 Titolo e descrizione per lingua

- Ogni lingua ha un **Titolo della home** (al massimo 120 caratteri), una **Descrizione** (al massimo 400 caratteri) e
  **Parole chiave** (al massimo 300 caratteri, separate da virgola, facoltative).
- Aggiungi una lingua con il suo codice a due lettere, poi clicca **Aggiungi**. Fino a 20 lingue. Vengono salvate solo le lingue compilate.
- Il titolo e la descrizione compaiono nei risultati di ricerca e nelle condivisioni, nella lingua del visitatore. Se una lingua
  del visitatore non ha una voce, si usa la lingua predefinita.
- Una descrizione vuota significa che i motori di ricerca ricavano la descrizione dal contenuto.
- L'**Anteprima del risultato di ricerca** mostra come appare la voce in un risultato.

### 6.10.5 Verifica e account social

- I campi **Google**, **Bing** e **Yandex** accettano solo il codice di verifica, non il meta tag completo. Il codice può contenere
  lettere, cifre, `-` e `_`.
- **Account X/Twitter** accetta l'account nella forma `@username`, fino a 15 caratteri. Viene usato per le schede di condivisione.

### 6.10.6 Altri meta tag

- Ogni meta tag extra ha un **Nome** e un **Contenuto**. Usali per i servizi che chiedono un tag di verifica.
- Il limite è di 10 tag.
- Il nome può contenere lettere, cifre, `:`, `.`, `_` e `-`. I nomi duplicati sono rifiutati.
- I nomi `robots`, `viewport`, `description` e gli altri nomi gestiti dalla piattaforma sono rifiutati.
- Il contenuto è testo semplice di al massimo 300 caratteri. Non può contenere `<`, `>` o virgolette doppie.

### 6.10.7 Indicizzazione

- **Blocca l'indicizzazione dell'intero sito** aggiunge `noindex` a ogni pagina, chiude `robots.txt` e svuota la sitemap.
  Il suggerimento dice che il blocco non rimuove ciò che i motori di ricerca hanno già indicizzato.
- Quando il blocco è attivo, la pagina mostra un avviso: "Il sito è chiuso all'indicizzazione: i motori di ricerca non lo indicizzeranno
  e la sitemap è vuota. Disattiva il blocco quando sei pronto a essere trovato."
- Il pulsante **Salva** memorizza il blocco insieme alle altre impostazioni della pagina.
- **Consenti i crawler AI/LLM** si imposta su ogni spazio, non qui.

### 6.10.8 Sitemap

Le sitemap sono generate automaticamente. Includono solo i contenuti pubblici e indicizzabili, con le traduzioni come lingue alternative.
Le bozze, i contenuti privati e gli spazi esclusi non compaiono mai.

| Sitemap | Indirizzo |
| --- | --- |
| Intero sito | `<sito>/sitemap.xml` |
| Singolo spazio | `<sito>/<slug>/sitemap.xml` |
| Singolo spazio su un sottodominio | `https://<slug>.<host>/sitemap.xml` |

La pagina mostra anche l'indirizzo di `robots.txt`. Invia le sitemap a Google Search Console e a Bing Webmaster.

### 6.10.9 Salvataggio

Il pulsante **Salva** memorizza i testi, i codici di verifica, l'account social, gli altri meta tag e il blocco dell'indicizzazione.
Le immagini vengono salvate subito, quando le carichi. Il messaggio di successo è **Impostazioni salvate**.

## 6.11 Privacy e cookie (`/admin/legale`)

**Privacy e cookie** contiene l'informativa sulla privacy e la policy sui cookie. I testi sono modelli scritti per
le funzioni della piattaforma. La pagina li adatta alle funzioni che l'istanza usa. La pagina richiede il modulo
`legal`. La pubblicazione crea le pagine `/p/privacy` e `/p/cookie-policy`.

> **Attenzione:** i testi sono un modello, non una consulenza legale. La pagina lo dice nel suo avviso. Fai revisionare
> i testi da un avvocato, in particolare i fornitori, i trasferimenti extra-UE e i periodi di conservazione.

<!-- SCREENSHOT: Pagina Privacy e cookie con il modulo dei dati del titolare e i badge di stato per i documenti privacy e cookie -->
<!-- ![Privacy e cookie](../../images/it/admin-dashboard-9.png) -->

### 6.11.1 Dati del titolare

Compila questi campi. Compaiono in ogni lingua. Il testo li usa nelle pagine pubblicate.

| Campo | Etichetta nel modulo | Esempio nel segnaposto | Aiuto |
| --- | --- | --- | --- |
| `controller_name` | Titolare: nome o organizzazione | Associazione Esempio | Chi è responsabile del trattamento |
| `controller_address` | Indirizzo (sede legale o residenza) | Via, città, paese | Obbligatorio nell'informativa (art. 13 GDPR) |
| `controller_email` | Email per la privacy | `privacy@example.com` | Dove gli utenti scrivono per esercitare i loro diritti |
| `controller_registry` | Dati di registrazione | Numero di impresa o di registro | Facoltativo: P.IVA, codice fiscale, numero di registrazione |
| `dpo_contact` | Responsabile della protezione dei dati (DPO) | Nome e contatto | Facoltativo. Se vuoto, il testo dice che non è stato nominato alcun DPO. |
| `hosting_description` | Hosting e fornitori principali | Per esempio il fornitore dei server | Testo che descrive dove sono ospitati i dati |
| `processors` | Altri fornitori | Fornitori di email e backup | Altri fornitori che trattano dati |
| `backup_retention` | Conservazione dei backup | Conservazione dei backup | Periodo di conservazione |
| `audit_archive_retention` | Conservazione dell'archivio di audit | Conservazione degli eventi archiviati | Necessario solo quando l'archivio di audit è attivo. La piattaforma non elimina da sola gli archivi: il periodo dichiarato deve essere rispettato. |
| `minimum_age` | Età minima | Età minima degli utenti | Facoltativo, da 10 a 18. Se vuoto, il testo usa 14 (Italia). |

Il modulo contrassegna alcuni campi come **obbligatori** e altri come **facoltativi**. Quando un dato che i testi richiedono
è vuoto, la pagina mostra **Alcuni dati del titolare mancano: la pubblicazione è bloccata finché non li inserisci**. Clicca **Salva** per
memorizzare i dati. Il messaggio **Dati salvati** conferma la modifica.

Se modifichi un dato dopo la pubblicazione, le pagine pubblicate vengono aggiornate.

### 6.11.2 Funzioni rilevate

La pagina elenca le funzioni attive sull'istanza. I testi descrivono solo queste funzioni:

| Chiave della funzione | Etichetta | Rilevata quando |
| --- | --- | --- |
| `newsletter` | Newsletter | Il modulo `newsletter` è attivo |
| `comments` | Commenti | Il modulo `comments` è attivo |
| `turnstile` | Commenti anonimi con Cloudflare Turnstile | I commenti o la registrazione dei lettori sono attivi, e le chiavi Turnstile sono impostate |
| `sso` | Accesso con account esterni | Almeno un provider SSO è configurato nel modulo `auth_sso` |
| `sso_google`, `sso_microsoft`, `sso_github`, `sso_linkedin` | Google, Microsoft, GitHub, LinkedIn | Quel provider ha un client ID e un client secret |
| `mfa` | Autenticazione a due fattori | Il modulo `auth_mfa` è attivo |
| `custom_domains` | Domini personali | Il modulo `custom_domains` è attivo |
| `git_sync` | Sincronizzazione Git | Il modulo `git_sync` è attivo |
| `link_preview` | Anteprime dei link | Il modulo `link_preview` è attivo |
| `image_moderation` | Analisi automatica delle immagini | Il modulo `image_moderation` è attivo e un URL del servizio di moderazione è impostato |
| `smtp` | Invio di email | È configurato un server SMTP |
| `backup` | Backup su storage esterno | Il modulo `backup` è attivo e il suo bucket S3 è impostato |
| `audit_archive` | Archivio del registro di audit | L'archivio di audit è attivo |
| `reports` | Segnalazioni | Il modulo `reports` è attivo |
| `gdpr_tools` | Esportazione ed eliminazione in autonomia | Il modulo `gdpr` è attivo |
| `discovery` | Feed, seguiti e statistiche di lettura | Il modulo `discovery` è attivo |
| `transfers` | Trasferimenti fuori dallo SEE | `sso` o `turnstile` è attivo |
| `tenant_smtp` | SMTP proprio di uno spazio o di un utente | Compare quando uno spazio o un utente usa il proprio SMTP per le newsletter |
| `federation_hub` | Ricerca federata, lato interrogante | L'istanza interroga altre istanze, come elencato nei collegamenti di federazione |
| `reader_accounts` | Account lettori | Solo modalità solo, con la registrazione dei lettori attiva |
| `solo` | Installazione monoutente | `deployment_mode` è `solo` |

La pagina mostra anche i valori **Dominio**, **Durata della sessione (giorni)** e **Conservazione del registro di audit (giorni)**.

Se attivi o disattivi una funzione, pubblica di nuovo i documenti. La pagina mostra **Da ripubblicare** quando una funzione cambia.

### 6.11.3 Modifica e pubblica un documento

1. Apri il documento: **Informativa privacy** (`/p/privacy`) oppure **Policy sui cookie** (`/p/cookie-policy`).
2. Seleziona una lingua. La pagina ha i modelli in italiano e in inglese. Aggiungi altre lingue con **Aggiungi lingua**,
   usando un codice a due lettere come `de`. Una nuova lingua parte con una copia del testo italiano o inglese.
3. Modifica il **Titolo** e il **Testo (Markdown)**. Il testo può usare segnaposto, scritti come `{tag}`, e blocchi condizionali
   che la pagina risolve alla pubblicazione.
4. Clicca **Salva testo**. L'**Anteprima** mostra il testo con i dati del titolare e le funzioni attive, e si aggiorna a ogni salvataggio.
5. Clicca **Pubblica**. Lo stato cambia in **Pubblicato**. La pubblicazione richiede un testo salvato: se il testo ha modifiche non salvate, la pagina chiede di salvare prima.

Stati:

| Stato | Significato |
| --- | --- |
| **Bozza** | Il testo è salvato ma non pubblicato |
| **Pubblicato** | La pagina è online |
| **Da ripubblicare** | La versione pubblicata è diversa dal testo, dai dati o dalle funzioni attuali |
| **Dati mancanti** | Un dato obbligatorio è vuoto. La pubblicazione è bloccata. |
| **Errori nel testo** | Il testo ha un errore nei segnaposto. La pubblicazione è bloccata. |

Altre azioni:

- **Ripubblica** compare quando il documento deve essere ripubblicato. Pubblica di nuovo il testo attuale.
- **Ripristina il modello** sostituisce il testo con il modello integrato. Le tue modifiche vengono perse.
- **Copia da…** copia il testo di un'altra lingua in quella attuale, dopo una conferma.
- **Ritira** rimuove la pagina pubblicata. La bozza resta.
- **Elimina** rimuove una lingua. Se quella lingua è pubblicata, la sua pagina scompare.

Ogni campo del titolare è una riga singola. La lunghezza massima dipende dal campo: 255 caratteri per il nome, l'email e i dati di registrazione, e 500 per l'indirizzo. I campi non possono contenere `{{` o `}}`.

## 6.12 Newsletter (`/admin/newsletter`)

La pagina newsletter della piattaforma contiene il riepilogo della piattaforma e le campagne. La pagina richiede il modulo
`newsletter`. La descrizione completa del flusso degli iscritti, del doppio opt-in, delle regole di invio e delle impostazioni SMTP è in
[9. Storage ed email](09-storage-and-email.md), e in [8. Moduli](08-modules.md) per il modulo.

<!-- SCREENSHOT: Pagina newsletter di piattaforma con i contatori degli iscritti e la tabella delle campagne -->
<!-- ![Newsletter di piattaforma](../../images/it/admin-dashboard-10.png) -->

- I contatori mostrano gli iscritti in tre stati: **In attesa di conferma**, **Confermati** e **Disiscritti**.
- **Campagne** elenca le campagne, dalla più recente. Ogni riga mostra i destinatari (`<count> destinatari`) e lo stato: **inviata il \<data\>**
  oppure **pianificata per il \<data\>**.
- **Nuova campagna** apre il modulo della campagna. Una campagna può essere inviata subito o pianificata.
- **Annulla** interrompe una campagna pianificata. La conferma dice **Annullare questa campagna pianificata? Non verrà inviata.**
  Si può annullare solo una campagna pianificata.
- Le impostazioni della newsletter sono nella stessa pagina, nella scheda **Newsletter**.

Ruoli: un Super Admin e un Amministratore possono aprire la pagina e modificare le impostazioni.

## 6.13 Richieste GDPR (`/admin/gdpr`)

**Richieste GDPR** elenca le richieste per i diritti degli interessati. La pagina richiede il modulo `gdpr`. La scadenza di legge è
30 giorni dalla richiesta. La pagina dice: le esportazioni partono subito, le eliminazioni richiedono un secondo amministratore.

<!-- SCREENSHOT: Tabella delle richieste GDPR con una richiesta di eliminazione aperta in attesa di approvazione e i pulsanti approva, rifiuta ed esegui -->
<!-- ![Richieste GDPR](../../images/it/admin-dashboard-11.png) -->

### 6.13.1 La tabella

| Colonna | Contenuto |
| --- | --- |
| **Richiesta** | L'utente, `@username` |
| **Tipo** | **Esportazione** o **Eliminazione** |
| **Ricevuta** | La data in cui la richiesta è stata registrata |
| **Scadenza** | La data entro cui la richiesta deve essere chiusa. L'etichetta **scaduta** compare quando la scadenza è passata. |
| **Stato** | **Aperta**, **Approvata**, **Completata** o **Rifiutata** |

I chip dei filtri sono **Tutte**, **Aperte**, **Approvate**, **Completate** e **Rifiutate**.

Gli utenti possono fare le proprie richieste di esportazione e di eliminazione dal profilo. Quelle richieste compaiono qui come completate.

### 6.13.2 Registra una richiesta ricevuta fuori dalla piattaforma

1. Clicca **Nuova richiesta (ricevuta fuori dal sistema)**.
2. Inserisci l'**Utente** e la **Nota**. La nota registra chi ha chiesto e come, per esempio la data dell'email.
3. Salva. La richiesta viene registrata con il nome dell'amministratore che l'ha creata.

### 6.13.3 Gestisci una richiesta

- **Esportazione.** Clicca **Esegui esportazione**. L'esportazione viene scaricata subito e la richiesta si chiude come completata. Compare il messaggio
  **Esportazione scaricata e richiesta chiusa**.
- **Eliminazione.** L'amministratore che ha registrato la richiesta non può approvarla. Un secondo amministratore clicca **Approva**.
  Il messaggio di approvazione è **Richiesta approvata**. Poi clicca **Esegui eliminazione**. L'account viene anonimizzato e compare
  il messaggio **Account anonimizzato**.
- **Rifiuta.** Clicca **Rifiuta**, inserisci il motivo e conferma. La richiesta si chiude come rifiutata.

L'eliminazione è irreversibile. L'API rifiuta l'approvazione quando la stessa persona ha registrato la richiesta.

Le regole complete per l'esportazione e la cancellazione sono in [14. GDPR e conformità](14-gdpr-and-compliance.md).

## 6.14 Host Git noti (`/admin/git-sync`)

**Host Git noti** memorizza le impronte attese delle chiavi SSH dei provider Git. La pagina richiede il modulo
`git_sync`. Solo un Super Admin può aprirla.

Quando un utente collega un repository su un host noto, la piattaforma accetta solo le chiavi che hanno una delle impronte
memorizzate. Un host con chiavi diverse viene rifiutato. Se non è configurato nessun host, ogni repository SSH si affida alla fiducia al primo uso,
o all'impronta che fornisce l'utente.

<!-- SCREENSHOT: Pagina Host Git noti con una voce host e le sue impronte -->
<!-- ![Host Git noti](../../images/it/admin-dashboard-12.png) -->

### 6.14.1 Aggiungi o aggiorna un host

1. Clicca **Aggiungi o aggiorna un host**, oppure **Modifica** su una riga.
2. Inserisci l'**Host** e la **Porta**.
3. Inserisci le **Impronte**, una per riga. Ogni riga ha la forma `SHA256:…`, come le pubblica il provider.
4. Inserisci una **Nota** che dice da dove hai preso l'impronta, per esempio la pagina della documentazione del provider.
5. Clicca **Salva**. Compare il messaggio **Host salvato**.

### 6.14.2 Rimuovi un host

1. Clicca il controllo di rimozione sulla riga.
2. Digita il nome dell'host per confermare.

Rimuovere un host ripristina la fiducia al primo uso per quell'host, e si applica di nuovo l'impronta facoltativa dell'utente.

### 6.14.3 Chiavi ruotate

Quando un provider ruota le sue chiavi, aggiorna le impronte dalla documentazione ufficiale del provider. Le sincronizzazioni esistenti
usano la chiave che hanno fissato. Falliscono finché il proprietario non salva di nuovo la configurazione. Il salvataggio verifica la chiave contro l'elenco aggiornato.

## 6.15 Federazione (`/admin/federazione`)

**Federazione** gestisce i collegamenti tra le installazioni Notturni, la chiave dell'istanza, la registrazione nella directory e le
impostazioni di federazione. Solo un Super Admin può aprirla, e il menu la mostra solo quando il modulo `federation` è attivo.
Se il modulo è spento, la pagina mostra il messaggio **Il modulo federazione non è attivo su questa installazione.**

La pagina ha queste aree:

- **Chiavi dell'istanza**: le chiavi che identificano questa installazione presso i suoi pari. Il record TXT di una chiave può essere copiato.
  **Avvia la rotazione** crea una chiave in attesa. **Verifica DNS e attiva** rende attiva la chiave in attesa quando il suo record TXT è visibile. **Compromissione** cancella subito la chiave privata e non può essere annullata. La pagina poi chiede di sostituire il
  record TXT della chiave compromessa e di avviare una rotazione.
- **Collegamenti**: le richieste in entrata e in uscita in attesa, i collegamenti attivi e quelli chiusi. Un collegamento può essere accettato
  (in modalità a senso unico o bidirezionale), rifiutato, revocato, annullato o eliminato.
- **Impostazioni**: se le installazioni solo possono aderire, e i limiti su collegamenti e adesioni.
- **Blocchi**: i pari bloccati, con **Sblocca**.
- **Avvisi**: proposte dei pari, con i pulsanti di decisione.
- **Directory**: la registrazione di questa istanza nella directory.

Il modulo, i suoi job e le sue impostazioni sono descritti in [8. Moduli](08-modules.md). Le procedure operative sono in
[15. Federazione e directory](15-federation-and-directory.md).

## 6.16 Step-up: conferma delle azioni sensibili

Alcune azioni richiedono una nuova conferma dell'account. L'interfaccia la chiede in una finestra (il componente **StepUp**). L'API
usa il token che la finestra restituisce.

### 6.16.1 Come funziona

1. L'API rifiuta l'azione sensibile con HTTP 403 e il codice `step_up_required`.
2. La finestra chiede la **password** dell'account. Se l'account ha MFA, chiede anche il **codice**, dall'app di autenticazione o dal codice via email.
3. L'API restituisce un token di step-up. Il token è valido per **300 secondi** (5 minuti).
4. Il browser ripete l'azione con il token nell'intestazione `X-Noct-Step-Up`.

Un token smette di funzionare quando cambia la password. Un token smette di funzionare anche quando la MFA viene attivata dopo che il token
è stato emesso senza un secondo fattore.

### 6.16.2 Azioni che richiedono lo step-up

| Azione | Route |
| --- | --- |
| Salvare le **Impostazioni di piattaforma** | `PATCH /admin/config` |
| Salvare, o eliminare, le impostazioni di SMTP, storage, SSO e destinazione backup | `PUT` e `DELETE` di `/admin/settings/smtp`, `/storage`, `/sso/{provider}`, `/backup-s3` |
| Testare SMTP, storage o la destinazione backup con impostazioni nel corpo | `POST .../test` |
| Assegnare o rimuovere **Super admin**, promuovere ad **Amministratore**, oppure attivare o disattivare un Super Admin | `PATCH /admin/users/{user_id}` |
| Disattivare il proprietario di uno spazio quando il proprietario è un Super Admin | `POST /admin/blogs/{blog_id}/action` con `deactivate_owner` |
| Spegnere il modulo `auth_mfa` | `POST /admin/modules/auth_mfa/disable` |
| Abilitare un nuovo secondo fattore per un Super Admin la cui MFA è già attiva | `POST /auth/mfa/totp/setup`, `/totp/confirm`, `/email/setup`, `/email/confirm` |

Le impostazioni Turnstile non richiedono lo step-up.

## 6.17 Attività comuni

### 6.17.1 Aggiungi un amministratore

1. Accedi come Super Admin.
2. Apri **Utenti**, trova l'account e apri il suo menu a tendina del ruolo.
3. Seleziona **Amministratore**. Scrivi la nota. Conferma e completa lo step-up.
4. Chiedi all'amministratore di accedere di nuovo e di attivare la MFA.

### 6.17.2 Crea un account per un collaboratore (solo)

> **Solo modalità solo.**

1. Apri **Collaboratori** (`/admin/utenti/nuovo`).
2. Inserisci il **Nome utente**, l'**Email** e, se vuoi, la **Password**. Lascia la password vuota per generarla.
3. Clicca **Crea account**. L'account è attivo, con il ruolo `utente`. Non viene inviata alcuna email.
4. Copia la password subito. La pagina la mostra una sola volta, e non può essere recuperata in seguito.
5. Consegna la password all'utente tramite un canale sicuro. Per dare all'account l'accesso a uno spazio, apri lo spazio, vai a
   **Collaboratori** e invita l'account per nome utente.

### 6.17.3 Crea un account (platform)

In modalità platform, la pagina **Utenti** ha il pulsante **Nuovo account** che apre lo stesso modulo in `/admin/utenti/nuovo`.
Solo un Super Admin può creare account. L'account viene creato allo stesso modo: è attivo, ha il ruolo `utente`
e non viene inviata alcuna email.

### 6.17.4 Gestisci una segnalazione aperta

1. Apri **Tutti gli spazi** dalla panoramica, con il filtro **Segnalati**.
2. Apri lo spazio, leggi le segnalazioni e i post.
3. Scegli un'azione e scrivi la nota.
4. Clicca il pulsante dell'azione.

Per una revisione a livello di post, usa **Moderazione** ([7. Moderazione](07-moderation.md)).

### 6.17.5 Cambia un'impostazione di piattaforma

1. Apri **Impostazioni di piattaforma**.
2. Cambia il controllo. Clicca **Salva** nell'intestazione.
3. Completa la finestra dello step-up.
4. Leggi il messaggio **Impostazioni salvate**.

### 6.17.6 Pubblica un'informativa sulla privacy

1. Apri **Privacy e cookie**.
2. Compila i dati del titolare e clicca **Salva**.
3. Apri il documento, controlla il testo nell'**Anteprima** e clicca **Pubblica**.
4. Apri `/p/privacy` in una finestra privata per controllare la pagina pubblica.

---

Precedente: [5. Primo avvio](05-first-start.md) · [Indice](../README.md) · [Successivo: 7. Moderazione](07-moderation.md)
