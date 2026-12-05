# 7. Moderazione

Questo capitolo spiega come vengono controllati i contenuti su un'istanza Notturni. Copre la pagina di moderazione dei post,
la pagina di moderazione dei commenti, le segnalazioni che i lettori inviano su uno spazio o su un post e il controllo
automatico delle immagini. Elenca anche i ruoli che possono agire su ciascuno di essi. Le altre pagine di amministrazione sono descritte in
[6. Dashboard di amministrazione](06-admin-dashboard.md). Gli interruttori dei moduli sono in [8. Moduli](08-modules.md).

Tre parti della moderazione dipendono da moduli opzionali:

- La coda dei commenti e le azioni sui commenti richiedono il modulo `comments`.
- Le segnalazioni richiedono il modulo `reports`. Senza di esso, le colonne delle segnalazioni mostrano 0 e non viene elencata alcuna segnalazione.
- Il controllo automatico delle immagini richiede il modulo `image_moderation`.

## Indice

- [7.1 Ruoli e chi può agire](#71-ruoli-e-chi-può-agire)
- [7.2 Moderazione dei post (`/admin/moderazione`)](#72-moderazione-dei-post-adminmoderazione)
- [7.3 Moderazione dei commenti (`/admin/moderazione-commenti`)](#73-moderazione-dei-commenti-adminmoderazione-commenti)
- [7.4 Segnalazioni su uno spazio o su un post](#74-segnalazioni-su-uno-spazio-o-su-un-post)
- [7.5 Moderazione automatica delle immagini](#75-moderazione-automatica-delle-immagini)
- [7.6 Attività comuni](#76-attività-comuni)
- [7.7 Casi limite e limiti](#77-casi-limite-e-limiti)

## 7.1 Ruoli e chi può agire

I ruoli di piattaforma sono salvati come `super_admin`, `amministratore`, `moderatore` e `utente`. L'interfaccia di amministrazione
li mostra come **Super admin**, **Amministratore**, **Moderatore** e **Utente**.

| Azione | Super admin | Amministratore | Moderatore | Utente |
| --- | --- | --- | --- | --- |
| Aprire `/admin/moderazione` (post) | sì | sì | no | no |
| Aprire `/admin/moderazione-commenti` (commenti) | sì | sì | sì | no |
| Agire sulle segnalazioni di uno spazio (pannello in `/admin/blog`) | sì | sì | no | no |
| Leggere il registro di audit (`/admin/registro`) | sì | sì | no | no |

Le regole di accesso derivano dalle dichiarazioni dell'API:

- `GET /admin/posts` e `PATCH /admin/posts/{post_id}` (`crates/noct-admin/api.toml`): `super_admin`, `amministratore`.
- `GET /admin/comments` (`modules/comments/api.toml`): `super_admin`, `amministratore`, `moderatore`.
- `GET /admin/blogs/{blog_id}/reports` e `POST /admin/blogs/{blog_id}/action` (`modules/reports/api.toml`):
  `super_admin`, `amministratore`.

Un utente con il ruolo `utente` non può aprire nessuna pagina di moderazione. Le route dei commenti e delle segnalazioni restituiscono 404
quando il loro modulo è spento (vedi [8. Moduli](08-modules.md)).

Ogni azione di moderazione scrive una voce nel registro di audit. La voce contiene l'attore, l'oggetto e, quando l'azione
richiede una nota, la nota. Leggi le voci in `/admin/registro` ([6.9](06-admin-dashboard.md#69-registro-di-audit-adminregistro)).

> **Nota:** il ruolo `amministratore` non può disattivare un altro amministratore o un Super Admin. Le regole per
> disattivare un proprietario sono in 7.4.

## 7.2 Moderazione dei post (`/admin/moderazione`)

La pagina elenca tutti i post di tutti gli spazi, dal più recente. Usala per nascondere un post che viola le regole
dell'istanza, e per mostrarlo di nuovo.

Colonne: **Post**, **Spazio**, **Stato**, **Segnalazioni** (il numero di segnalazioni aperte sul post) e **Moderazione**
(il pulsante). Il titolo della pagina è **Moderazione post**.

1. Apri `/admin/moderazione`.
2. Per filtrare l'elenco, scrivi nel campo di ricerca (segnaposto **Titolo, slug, spazio o autore…**). Il filtro confronta
   il titolo del post, lo slug del post, lo slug dello spazio e lo username dell'autore. La ricerca è una corrispondenza
   di testo senza distinzione tra maiuscole e minuscole.
3. Clicca **Nascondi** su un post visibile. Una finestra intitolata **Nascondere “{title}”?** chiede una nota. La nota è obbligatoria.
4. Per mostrare un post nascosto, clicca **Mostra**. La finestra è intitolata **Mostrare di nuovo “{title}”?** e chiede anch'essa una nota.

La pagina chiama `PATCH /api/v1/admin/posts/{post_id}` con `is_hidden` e `note`. Le regole dell'API:

- La nota è obbligatoria quando cambia la visibilità. Deve avere almeno 3 caratteri. L'API conserva fino a 1000
  caratteri. Una richiesta che non cambia la visibilità non richiede nota.
- La modifica scrive la voce di audit `post.hidden` o `post.unhidden`. La nota è salvata nella voce.
- Un post nascosto non è visibile ai lettori. Il post resta nel database, e il suo autore e il suo spazio non cambiano.

> **Nota:** la pagina non ha un filtro per stato. La colonna **Stato** mostra solo lo stato di ogni post.

## 7.3 Moderazione dei commenti (`/admin/moderazione-commenti`)

La pagina ha quattro filtri. Il predefinito è **Segnalati**.

| Filtro | Significato | Query API |
| --- | --- | --- |
| **Segnalati** | Commenti che un lettore ha inviato ai moderatori della piattaforma | `GET /admin/comments?reported=true` |
| **In attesa** | Commenti in attesa di una decisione | `GET /admin/comments?status=pending` |
| **Approvati** | Commenti visibili ai lettori | `GET /admin/comments?status=approved` |
| **Nascosti** | Commenti non visibili ai lettori | `GET /admin/comments?status=rejected` |

Ogni riga mostra il testo del commento, l'autore, il post e la data. Un commento mostra il suo stato (**in attesa**,
**approvato** o **nascosto**). Un commento segnalato mostra anche la pillola **segnalato**. Quando il segnalatore ha scritto una
nota, la riga la mostra sotto **Nota dello spazio**.

Azioni:

- **Approva** (mostrata quando il commento non è approvato): chiama `POST /api/v1/comments/{comment_id}/approve`. Il
  commento diventa visibile. Viene scritta la voce `comment.approved`.
- **Nascondi** (mostrata quando il commento non è nascosto): chiama `POST /api/v1/comments/{comment_id}/reject`. Il
  commento diventa nascosto. Viene scritta la voce `comment.rejected`.
- **Archivia segnalazione** (mostrata su un commento segnalato): chiama `POST /api/v1/admin/comments/{comment_id}/dismiss-report`.
  Azzera il flag di segnalazione, la nota e la data della segnalazione, e il commento esce dal filtro **Segnalati**. Lo stato
  del commento non cambia. Viene scritta la voce `comment.report_dismissed`. Una seconda chiamata su un commento non più
  segnalato non cambia nulla e non scrive voci. L'API risponde `404` per un commento sconosciuto.

La pagina non ha un campo per la nota. Un moderatore usa la stessa pagina e le stesse azioni di un amministratore.

**Come un commento ottiene il suo stato.** La regola è in `modules/comments/src/handlers_impl.rs`:

- Un account registrato che non è un account lettore pubblica subito il suo commento.
- Un account lettore (`is_reader`) resta `in attesa` finché non ha 3 commenti approvati. Un account lettore può pubblicare
  5 commenti nella finestra del rate limit, in aggiunta al limite per IP della route.
- Un commento di un visitatore anonimo va in moderazione. Richiede il captcha (`NOCT_TURNSTILE_SECRET_KEY`, vedi il
  modulo `comments` in [8. Moduli](08-modules.md)).

**Segnalazioni sui commenti.** Ogni utente autenticato può segnalare un commento approvato visibile a lui, una volta per
commento. Il proprietario e i mediatori di uno spazio possono segnalare qualsiasi commento di quello spazio. Una segnalazione imposta il flag
`reported_to_platform` e scrive `comment.reported`. La prima segnalazione imposta la nota che vedono i moderatori. Le segnalazioni
successive non cambiano la nota. Una seconda segnalazione dello stesso utente non cambia nulla e non scrive alcuna voce.

**Autori bloccati.** Il proprietario e i mediatori di uno spazio possono bloccare un autore in quello spazio. Il blocco rifiuta il
commento e scrive `comment.author_blocked`. Gli autori bloccati di uno spazio sono elencati in `GET /blogs/{slug}/blocked`.
Un blocco si rimuove con `DELETE /blogs/{slug}/blocked/{block_id}`. Il proprietario dello spazio gestisce i blocchi; la pagina
di amministrazione non li elenca.

La piattaforma non salva in chiaro l'email di un commentatore anonimo. Un blocco di un commentatore anonimo usa un hash con chiave
dell'email, derivato da `NOCT_SECRETS_KEY` (o da `NOCT_JWT_SECRET` se la chiave dedicata non è impostata). Cambiare quel segreto
fa smettere di funzionare questi blocchi. Vedi [10.11.2](10-security.md#10112-ruolo-critico-di-noct_secrets_key).

## 7.4 Segnalazioni su uno spazio o su un post

Un lettore registrato può segnalare uno spazio (`POST /blogs/{slug}/report`) o un post pubblicato (`POST /posts/{post_id}/report`).

Regole per una segnalazione:

- Il motivo è uno tra **Spam o pubblicità** (`spam`), **Abuso o molestie** (`abuse`), **Contenuto illecito**
  (`illegal`) e **Altro** (`other`).
- La nota è facoltativa. Viene salvata con un massimo di 500 caratteri.
- Un utente può segnalare lo stesso bersaglio una sola volta. Un utente non può segnalare uno spazio di cui è proprietario, né un post
  che ha scritto o che si trova nel proprio spazio. La segnalazione di un post richiede che il post sia visibile all'utente.
- Una nuova segnalazione ha lo stato `open`. Lo staff la chiude con un'azione: lo stato diventa `actioned`, oppure `dismissed`
  per l'azione **Archivia le segnalazioni**.
- La segnalazione non invia alcuna email al proprietario.

### Dove lo staff agisce sulle segnalazioni

Il pannello delle segnalazioni si trova nella pagina `/admin/blog`, accanto all'elenco degli spazi (vedi [6.4.3](06-admin-dashboard.md#643-modera-uno-spazio)).
Il pannello mostra le segnalazioni aperte dello spazio selezionato. La risposta dell'API di `GET /admin/blogs/{blog_id}/reports`
contiene, per ogni segnalazione aperta, il tipo di bersaglio, lo slug e il titolo del post (per una segnalazione su un post), il motivo, la nota, lo
username del segnalatore e la data. Contiene anche lo stato MFA del proprietario e il dominio dell'indirizzo email del proprietario. La
risposta non include l'indirizzo completo.

L'elenco **Azione** offre queste scelte. L'elenco dipende dallo stato dello spazio:

| Azione (valore) | Etichetta del pulsante | Effetto |
| --- | --- | --- |
| `suspend` | **Sospendi lo spazio** | Sospende lo spazio. È irraggiungibile e in sola lettura per tutti, proprietario incluso. |
| `restore` | **Ripristina lo spazio** | Revoca la sospensione. Mostrata solo per uno spazio sospeso. |
| `hide_reported_posts` | **Nascondi solo i post segnalati** | Nasconde ogni post dello spazio che ha una segnalazione aperta. |
| `deactivate_owner` | **Disattiva l'account del proprietario** | Disattiva l'account del proprietario, termina le sue sessioni e sospende lo spazio. |
| `dismiss` | **Archivia le segnalazioni** | Non interviene sullo spazio e chiude le segnalazioni aperte come archiviate. |

Regole per le azioni:

- **Nota.** Ogni azione richiede una nota di almeno 3 caratteri. L'API conserva fino a 1000 caratteri. La nota è salvata
  nella voce di audit.
- **Chiusura.** Ogni azione tranne `dismiss` chiude le segnalazioni aperte dello spazio con stato `actioned`. L'azione
  `dismiss` le chiude con stato `dismissed`. La chiusura registra l'ora e il membro dello staff.
- **Voci di audit.** `suspend` scrive `blog.suspended`. `restore` scrive `blog.unsuspended`. `hide_reported_posts`
  scrive `blog.reported_posts_hidden` ed elenca i post nascosti. `deactivate_owner` scrive `user.deactivated`.
  `dismiss` scrive `blog.reports_dismissed`.
- **Account dei proprietari.** `deactivate_owner` rifiuta di disattivare il tuo account. Rifiuta di disattivare un
  amministratore o un Super Admin, a meno che chi chiama non sia un Super Admin. Disattivare un Super Admin richiede anche uno
  step-up (vedi [6.16](06-admin-dashboard.md#616-step-up-conferma-delle-azioni-sensibili)).
- **Valori sconosciuti.** Un valore diverso dai cinque sopra restituisce un errore che elenca i valori ammessi.

> **Attenzione:** `suspend`, `deactivate_owner` e `hide_reported_posts` restano in vigore dopo che le segnalazioni sono chiuse.
> Controlla lo spazio, i suoi post e il suo proprietario prima di usarli. Annulla ciascuna con il suo passo: **Ripristina lo spazio** per
> uno spazio sospeso, **Mostra** nella pagina dei post (7.2) per un post nascosto, e la riattivazione dell'account in
> [6.3.4](06-admin-dashboard.md#634-disattiva-e-riattiva-un-account) per il proprietario.

## 7.5 Moderazione automatica delle immagini

Il modulo opzionale `image_moderation` controlla ogni immagine che un utente carica. Il controllo viene eseguito una volta, al caricamento.

Come viene controllato un caricamento:

1. Il modulo media riceve il caricamento. Se `image_moderation` è spento, non viene eseguito alcun controllo e l'immagine viene salvata come non sensibile.
2. Se il modulo è attivo, il backend legge la soglia dalle impostazioni di piattaforma (`moderation_threshold`). Il
   predefinito è `0.8`. La pagina di amministrazione **Soglia di moderazione delle immagini** offre valori da `0.50` a `0.99` (vedi
   [6.8.2](06-admin-dashboard.md#682-spazi-e-moderazione)). L'API accetta qualsiasi valore maggiore di 0 e fino a 1.
3. Un'immagine più grande di 4 MiB non viene inviata così come caricata quando il backend ha creato una sua variante WebP. Il backend
   invia la variante più grande.
4. Il backend invia l'immagine al servizio di moderazione all'indirizzo `NOCT_MODERATION_SERVICE_URL`, con la soglia. Il
   servizio gira nel proprio container (`moderation/README.md`). L'immagine non lascia l'infrastruttura.
5. Il servizio classifica l'immagine come `normal` o `nsfw` e restituisce l'etichetta con il punteggio più alto, e il suo
   punteggio. L'immagine è sensibile solo quando quell'etichetta è `nsfw` **e** il suo punteggio è uguale o superiore alla soglia. Un'immagine
   che ottiene 0,75 come `nsfw` con soglia 0,8 non è sensibile.
6. Il record del media salva il risultato in `is_sensitive`. L'API restituisce lo stesso valore nella risposta del caricamento.

Comportamento in caso di guasto:

- **Fail open.** Se il servizio non è raggiungibile, restituisce un errore o restituisce una risposta che non può essere letta, il caricamento
  viene accettato e salvato come non sensibile. Il backend scrive un avviso nel log e non blocca nulla. La panoramica di amministrazione
  non mostra ancora lo stato del servizio di moderazione, quindi controllalo tu: `GET /health` sul servizio, dalla rete dello stack.
- **Soglia predefinita del servizio.** Il servizio usa la sua soglia di 0,7 solo quando il backend non invia una soglia valida. Il
  backend ne invia sempre una.

Altre regole che incidono sul flag:

- **Immagini modificate.** Una copia modificata di un'immagine mantiene il flag di sensibilità della sua origine. La copia modificata è sensibile se
  l'origine è sensibile.
- **Avvisi di contenuto impostati dagli autori.** Un autore può contrassegnare come sensibile l'immagine di copertina di un post (il campo
  `cover_image_is_sensitive`). Un'immagine del post o una copertina può anche avere una o più categorie di avviso di contenuto:
  `suggestive`, `nudity`, `explicit` o `other`. Qualsiasi altro valore viene rifiutato. Quando una copertina viene impostata dalla libreria multimediale
  e l'immagine ha almeno una categoria, la copertina viene contrassegnata come sensibile.
- **Visualizzazione.** Un'immagine sensibile viene sfocata per i lettori. Il lettore seleziona **Mostra immagine sensibile** per rivelarla. Nessuna
  impostazione mostra un'immagine sensibile senza questo controllo.

Il modello è `Falconsai/nsfw_image_detection` (Apache-2.0). La sua soglia è un valore di partenza. Non è stata tarata su un campione dei tuoi contenuti, quindi verifica i risultati prima di fare affidamento sul controllo. Il servizio non ha route pubbliche.

## 7.6 Attività comuni

**Nascondi un post che viola le regole**

1. Apri `/admin/moderazione` come Super admin o Amministratore.
2. Trova il post con il campo di ricerca e clicca **Nascondi**.
3. Scrivi il motivo nella nota (almeno 3 caratteri) e conferma.
4. Controlla il registro di audit per `post.hidden`.

**Approva un commento in attesa**

1. Apri `/admin/moderazione-commenti` e seleziona il filtro **In attesa**.
2. Leggi il commento, poi clicca **Approva** o **Nascondi**.

**Gestisci le segnalazioni di uno spazio**

1. Apri `/admin/blog` e seleziona lo spazio. Il pannello delle segnalazioni mostra le sue segnalazioni aperte.
2. Scegli l'azione adatta. Usa **Nascondi solo i post segnalati** per un post non valido. Usa **Sospendi lo spazio** per uno spazio che
   deve smettere di pubblicare. Usa **Archivia le segnalazioni** quando le segnalazioni non sono valide.
3. Scrivi la nota (almeno 3 caratteri) e conferma. Controlla il registro di audit.

**Esamina le segnalazioni sui commenti**

1. Apri `/admin/moderazione-commenti`. Il filtro predefinito è **Segnalati**.
2. Leggi la **Nota dello spazio** di ogni commento. Poi approva il commento, nascondilo, oppure clicca **Archivia segnalazione**
   se la segnalazione non è valida. **Archivia segnalazione** lascia il commento nel suo stato attuale.

## 7.7 Casi limite e limiti

- Un Moderatore non può aprire la pagina dei post né agire sulle segnalazioni. Affida le azioni sui post a un Amministratore.
- Disattivare `comments` rimuove le route dei commenti, quindi la coda dei commenti smette di funzionare. I commenti salvati restano nel database.
- Disattivare `reports` rimuove le route delle segnalazioni. La colonna **Segnalazioni** della pagina dei post mostra 0, e nessuna segnalazione compare nel
  pannello. Le segnalazioni salvate restano nel database. Vedi 8.5.
- Disattivare `image_moderation` interrompe i nuovi controlli. Le immagini già contrassegnate restano contrassegnate.
- Una segnalazione non arriva mai al proprietario per email.
- La pagina dei post non elenca i post per stato, e la pagina dei commenti non elenca i post per spazio. Usa il campo di ricerca di
  ogni pagina, oppure le pagine degli spazi in `/admin/blog`, per restringere i risultati.

---

Precedente: [6. Dashboard di amministrazione](06-admin-dashboard.md) · [Indice](../README.md) · [Successivo: 8. Moduli](08-modules.md)
