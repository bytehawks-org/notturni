# 7. Pagine, pubblicazioni e wiki

Questo capitolo tratta le parti di uno spazio organizzate attorno ai post e non attorno a un singolo post: le pagine statiche,
le pubblicazioni (serie ordinate di post), gli spazi wiki e documentazione, la libreria delle note e il backup Git.
La scrittura di un post è nel [capitolo 5](05-writing-posts.md). Immagini e riferimenti sono nel
[capitolo 6](06-media-and-references.md). I commenti sono nel [capitolo 8](08-comments-and-moderation.md).

Ogni parte è un modulo o una funzione opzionale. Se una scheda o una funzione ti manca, chiedi al proprietario dello spazio:
l'interfaccia non la mostra, e la disponibilità dipende dalla piattaforma e dallo spazio.

## Chi può usare cosa

La dashboard dello spazio mostra un insieme di schede diverso per ogni ruolo. Le regole vengono dal codice della dashboard
(`frontend/src/app/dashboard/blogs/[slug]/page.tsx`):

| Ruolo | Schede nella dashboard dello spazio |
| --- | --- |
| Proprietario | Tutte le schede, compresa **Git** e **Impostazioni** |
| Autore e coautore | Panoramica, Post, Indice, Pagine, Pubblicazioni, Note, Media, Newsletter |
| Revisore | Panoramica, Post, Indice |
| Moderatore | Panoramica, Commenti |

La scheda **Contenuti** → **Indice** compare negli spazi wiki e documentazione, e negli spazi blog con la **Wiki integrata** attiva. La sincronizzazione Git è riservata al proprietario: la dashboard
non la mostra agli altri ruoli, e l'API rifiuta le richieste degli altri ruoli.

## Pagine statiche

Una pagina statica è una pagina autonoma di uno spazio, per esempio *Chi siamo* o *Contatti*. Ha un proprio indirizzo e non fa parte
dell'elenco dei post. Le pagine si scrivono con lo stesso editor dei post.

### Attiva le pagine

Le pagine sono un modulo (`pages`). La scheda Pagine mostra il messaggio *"Le pagine statiche non sono attive per questo spazio:
puoi attivarle dalla scheda Impostazioni."* Per attivarle, il proprietario apre **Impostazioni** e attiva la funzione lì.
Quando le pagine sono disattivate, la scheda Pagine mostra quel messaggio e nessun elenco.

### Gestisci le pagine

Apri la scheda **Contenuti** → **Pagine** della dashboard dello spazio. La scheda compare dopo che il proprietario ha attivato le pagine statiche nelle **Impostazioni**. L'elenco mostra ogni pagina con il suo stato (**Pubblicata** o **Bozza**),
un'azione **Vedi** per le pagine pubblicate e un'azione **Pubblica** per le bozze. Usa **Nuova pagina** per crearne una.

Quando l'elenco è vuoto, la scheda mostra *"Nessuna pagina."*

### Indirizzo di una pagina

Una pagina pubblicata è servita a questo indirizzo:

```text
https://<host>/<slug-dello-spazio>/pagina/<slug-della-pagina>
```

In modalità solo, le pagine dello spazio principale sono servite alla radice del dominio, senza lo slug dello spazio:

```text
https://<host>/pagina/<slug-della-pagina>
```

Se in modalità solo apri la vecchia forma `https://<host>/<slug-dello-spazio-principale>/pagina/<slug-della-pagina>`, la
piattaforma la reindirizza alla forma con la radice (HTTP 308).

Lo slug della pagina deriva dal titolo quando crei la pagina. Puoi cambiarlo prima di pubblicarla.
I link al vecchio indirizzo smettono di funzionare dopo che cambi lo slug: la piattaforma non li reindirizza.

### Pagine figlie e campo padre

In uno spazio wiki o documentazione, una pagina può avere una **Pagina padre** (il campo *Pagina padre*, con il valore
*Nessuna (livello principale)* quando la pagina non ha un padre). I padri costruiscono l'albero delle pagine e l'indice.
In uno spazio blog il campo padre non compare, e le pagine sono un elenco piatto.

## Pubblicazioni

Una pubblicazione raccoglie post come **capitoli** sotto un unico indirizzo, in ordine di lettura. Usala per una serie, un corso
o un libro scritto a parti.

### Crea una pubblicazione

Apri la scheda **Pubblicazioni** della dashboard dello spazio e scegli **Nuova pubblicazione**. Compila:

- **Titolo**
- **Nome nell'URL**: solo minuscole, numeri e trattini. L'indirizzo è `/<slug-dello-spazio>/pub/<nome>`.
- **Descrizione** (facoltativa)

L'elenco delle pubblicazioni mostra, per ognuna, il numero di capitoli pubblicati (*"X di Y capitoli pubblicati"*).
Quando non ci sono pubblicazioni, la scheda mostra *"Nessuna pubblicazione"*.

L'elenco pubblico di tutte le pubblicazioni di uno spazio è a `/<slug-dello-spazio>/pub`. Mostra solo le pubblicazioni
che hanno capitoli pubblicati.

### Assegna i post come capitoli

La scheda Pubblicazioni non aggiunge capitoli a una pubblicazione. Per aggiungere un post, apri il post nell'editor e scegli
la pubblicazione nella colonna di destra (campo **Pubblicazione**). Un post appartiene al massimo a una pubblicazione.
I post senza pubblicazione non compaiono in nessuna serie.

La scheda mostra *"Nessun capitolo: assegna un post a questa pubblicazione dall'editor."* quando una pubblicazione non ha post.

### Ordine dei capitoli

L'ordine dei capitoli funziona in due modi:

- **Senza un ordine salvato**, i capitoli seguono la data di pubblicazione, dal più vecchio.
- **Con un ordine salvato**, i capitoli seguono l'ordine che salvi. Trascina un capitolo, oppure usa **Sposta su** e **Sposta giù**
  (le frecce), poi scegli **Salva ordine**. La scheda conferma con *"Ordine salvato"*.

Il suggerimento dell'interfaccia dice: *"Senza un ordine esplicito, i capitoli seguono la data di pubblicazione, dal più vecchio."*

Ogni capitolo mostra il suo tempo di lettura (*"X min"*). Le bozze non sono pubblicate, quindi non compaiono nell'elenco pubblico
dei capitoli. La pagina pubblica mostra l'indice della pubblicazione e i capitoli in ordine, con i link **Precedente** e **Successivo** tra di essi.

### Modifica ed elimina una pubblicazione

Usa **Modifica pubblicazione** per cambiare titolo, nome nell'URL o descrizione. Per eliminare una pubblicazione, digita il suo nome
nell'URL nella finestra di conferma. I post restano nello spazio: perdono solo la loro pubblicazione.

## Spazi wiki e documentazione

Uno spazio può essere un **wiki** o uno spazio **documentazione**, invece di un blog. In questi spazi i contenuti sono organizzati
come un albero di pagine, con un indice, una cronologia delle revisioni e link tra le pagine.

Gli spazi wiki e documentazione sono **sperimentali**. La piattaforma li offre solo quando l'installazione li abilita con
`NOCT_EXPERIMENTAL_FEATURES` (valori `wiki` e/o `docs`, vedi [configurazione](../../../CONFIGURATION.md)). Quando il flag è disattivato,
non puoi creare questi spazi, e l'interfaccia non li offre. Il resto di questa sezione presume che il flag sia attivo.

### Indice

La scheda **Contenuti** → **Indice** mostra l'albero delle pagine. Usala per organizzare le pagine:

- **Sposta su** e **Sposta giù** cambiano l'ordine tra le pagine dello stesso livello.
- **Rendi sottopagina della precedente** annida una pagina sotto la pagina che la precede.
- **Porta al livello superiore** sposta una pagina di un livello più in alto nell'albero.

Le modifiche non si applicano subito. Scegli **Salva indice** per applicarle; **Annulla modifiche** ripristina l'albero salvato.
La scheda conferma con *"Indice salvato"*. Quando non ci sono pagine, mostra *"Nessuna pagina"* e ti invita a creare la prima.

Una pagina e le sue traduzioni sono **una sola voce** dell'indice. I codici di lingua accanto al titolo (per esempio `IT` `EN`)
aprono ciascuna traduzione. Quando sposti una pagina, le sue traduzioni si spostano con lei: ogni traduzione va sotto la
traduzione del nuovo padre nella stessa lingua. Una nuova traduzione prende il posto della sua pagina. Sul sito pubblico l'indice
mostra ogni pagina nella lingua della pagina che stai leggendo; una pagina senza quella traduzione compare nella lingua principale
dello spazio.

### Revisioni e cronologia

Ogni salvataggio di una pagina crea una revisione. Il pannello **Cronologia** di una pagina elenca le revisioni, con quella attuale
segnata come *corrente*. Per tornare a un testo precedente, scegli **Ripristina questa versione**. Un ripristino crea una nuova revisione:
le revisioni precedenti restano nella cronologia.

Se la cronologia non si carica, il pannello mostra *"Impossibile caricare la cronologia."*. Se non ci sono revisioni, mostra *"Nessuna revisione."*.

La cronologia mostra la nota sulla modifica di ogni revisione. La nota è facoltativa: se la lasci vuota, la revisione non ha nota.
Seleziona una revisione per vedere le differenze rispetto alla precedente.

### Link tra le pagine

Le pagine di un wiki possono collegarsi tra loro. Una pagina wiki pubblicata mostra l'elenco **Pagine che rimandano qui**
quando almeno un'altra pagina la collega, così vedi dove un argomento è usato. L'elenco fa parte della pagina pubblica:
anche i lettori lo vedono.

### Chi vede la cronologia

La cronologia è visibile al proprietario, agli autori, ai coautori e ai revisori. Il revisore può leggere e
confrontare le revisioni, ma non vede **Ripristina questa versione**: ripristinare è una modifica.
In un diario privato la vede solo il proprietario.

I lettori vedono la cronologia solo se il proprietario attiva **Impostazioni → Funzioni → Cronologia pubblica delle pagine wiki**
(spenta per impostazione predefinita). Allora una pagina pubblicata mostra il link **Cronologia**, che apre
`/{spazio}/cronologia/{pagina}`: l'elenco delle revisioni, con chi ha salvato ciascuna e le differenze. I lettori non possono
ripristinare nulla. Le bozze e le pagine programmate tengono la cronologia per chi scrive. Attivala solo se i testi precedenti
possono essere pubblici: una revisione conserva anche quello che hai tolto dopo dalla pagina.

### Versioni della documentazione

In uno spazio wiki o documentazione la scheda **Contenuti** → **Indice** ha la sezione **Versioni della documentazione**. Una versione (per
esempio `v1`, *Versione 1*) è una copia in sola lettura delle pagine pubblicate in quel momento, con le traduzioni e il loro posto
nell'albero. Le pagine correnti continuano a cambiare; la versione no.

- **Crea versione**: scegli uno slug (da 1 a 40 caratteri tra `a-z`, `0-9`, punto, trattino e trattino basso) e un'etichetta.
  Entrano nella versione solo le pagine pubblicate. Uno spazio può avere fino a 20 versioni.
- **Rinomina** cambia l'etichetta. **Elimina** ti chiede di scrivere lo slug, poi cancella la versione e le sue pagine.

I lettori aprono le versioni a `/{spazio}/versioni`, oppure con il selettore **Versione** sopra l'indice di ogni pagina. Una
pagina di una versione mostra un avviso con il link alla versione corrente. I link `[[pagina]]` restano dentro la versione. Le
pagine delle versioni non sono indicizzate dai motori di ricerca. Le immagini non sono copiate: se cancelli un file dai media, lo
perdono anche le versioni precedenti.


### Pubblicazione

In uno spazio wiki o documentazione, pubblicare una pagina la rende visibile sul sito pubblico, come per un post.
Valgono ancora le regole di visibilità dello spazio (vedi [capitolo 4](04-blogs.md)).

## Wiki integrata in uno spazio blog

Uno spazio blog può avere una wiki accanto agli articoli e alle pubblicazioni. Le pagine wiki hanno l'indice ad albero,
la cronologia delle revisioni e i link `[[pagina]]`, come in uno spazio wiki.

Anche la wiki integrata è **sperimentale**: richiede il valore `wiki` in `NOCT_EXPERIMENTAL_FEATURES`.

### Attiva la wiki

Il proprietario apre **Impostazioni** → funzioni e attiva **Wiki integrata**. Compaiono la scheda **Contenuti** → **Indice** nella dashboard
e la voce **Wiki** nel menu pubblico dello spazio.

Per disattivarla, converti in articoli o elimina prima le pagine wiki: se esistono pagine, la piattaforma rifiuta la disattivazione.

### Articolo o pagina wiki

Nell'editor, il campo **Tipo di contenuto** offre due valori:

| Tipo | Dove compare |
| --- | --- |
| **Articolo** | Home, feed, archivio e RSS. Può essere un capitolo di una pubblicazione. |
| **Pagina wiki** | Indice della wiki, con cronologia delle revisioni. Non compare nella home, nel feed e nell'RSS, e non può essere un capitolo. |

Puoi cambiare il tipo di un contenuto già salvato: la conversione vale per il contenuto e per tutte le sue traduzioni.
Dalla scheda **Contenuti** → **Indice**, **+ Nuova pagina wiki** apre l'editor con il tipo già impostato.

Gli articoli possono usare i link `[[pagina]]` verso le pagine wiki. La pagina collegata mostra l'articolo in **Pagine che rimandano qui**.

### Indirizzo della wiki

L'indice pubblico è a `https://<host>/<slug-dello-spazio>/wiki` (in modalità solo, `https://<host>/wiki`). Una pagina wiki ha lo
stesso indirizzo di un post e usa l'impaginazione della wiki (albero e percorso). Lo slug `wiki` è riservato e non puoi usarlo per un post.

### Spazi solo iscritti

In uno spazio **Solo iscritti**, chi non ha effettuato l'accesso vede la pagina *"Contenuto riservato agli iscritti"* al posto
dell'indice, della home e dei post. La pagina mostra **Accedi** e, se l'istanza accetta nuovi account, **Registrati**.

## Libreria delle note

Le note sono la libreria delle note a piè di pagina di uno spazio. Ogni nota a piè di pagina che aggiungi in un post è una nota.
La libreria ti permette di riusarle e di ripulire i duplicati. Le note a piè di pagina stesse sono descritte nel
[capitolo 5](05-writing-posts.md).

Apri la scheda **Note** della dashboard dello spazio. Modulo: `notes`.

- **Nuova nota**: aggiungi una nota a mano. Compila **Testo**, **Tipo** e, facoltativamente, **URL / DOI**.
- **Ricerca**: il campo *Cerca nelle note…* filtra l'elenco.
- **Filtro**: **Tutte**, **Non usate** (non citate in nessun post, mostrate come *"Non citata in nessun post"*) e **Duplicati?**
  (note segnate come *possibile duplicato*).
- La tabella mostra le colonne **Nota**, **Tipo**, **Usata** e **Aggiornata**.

### Unisci i duplicati

Una nota segnata come possibile duplicato offre **Unisci in …**, con le scelte **questa** e **l'altra**. L'unione mantiene la nota
di destinazione ed elimina l'altra. Ogni nota a piè di pagina che citava la nota eliminata ora cita la nota mantenuta, e mostra il testo
della nota mantenuta. Quando l'unione è completata, l'interfaccia mostra *"Note unite"*.

### Importa ed esporta BibTeX

- **Esporta BibTeX** scarica le note dello spazio come voci BibTeX.
- **Importa BibTeX** apre un riquadro in cui incolli le voci (`@book`, `@article`, `@misc` e altre). Si leggono i campi titolo,
  autore, anno e URL o DOI. Le voci già esistenti sono saltate. Il risultato indica quante note sono state importate, oppure *"Nessuna nuova nota"*.

La bibliografia pubblica di uno spazio è descritta nel [capitolo 6](06-media-and-references.md).

## Sincronizzazione Git (solo proprietario)

La sincronizzazione Git esporta i testi pubblicati di uno spazio come file Markdown su un branch di un repository Git.
Conserva una copia dei tuoi testi fuori dalla piattaforma. Il modulo è `git_sync`.

L'interfaccia dichiara che la sincronizzazione è **solo esportazione**: le modifiche fatte a mano nel repository non tornano
sulla piattaforma, e l'esportazione successiva le sovrascrive.

### Collega un repository

Apri la scheda **Backup** → **Git** (solo proprietario) e compila **Impostazioni**:

- **Indirizzo del repository**. Usa `https://` senza credenziali, oppure un indirizzo SSH
  (`git@host:utente/repo.git` oppure `ssh://git@host/utente/repo.git`).
- **Branch**: il predefinito è `notturni-backup`. Non può essere il branch predefinito del repository.
- **Accesso**: scegli un metodo.
  - **Token personale (HTTPS)**: un token con permesso di scrittura sul solo questo repository. Aggiungi un **Nome utente** se il
    provider lo richiede (predefinito `git`). Il token è salvato; se è già impostato, lascia il campo vuoto per mantenerlo.
  - **Chiave di deploy SSH**: la piattaforma genera una chiave al salvataggio e mostra la parte pubblica in **Chiave di deploy pubblica**.
    Aggiungila al repository come chiave di deploy con permesso di scrittura, poi copiala con **Copia**. **Genera una nuova chiave**
    sostituisce quella attuale. La piattaforma registra anche la chiave host del provider. Puoi inserire una **Impronta host attesa**
    (`SHA256:…`): la sincronizzazione è rifiutata se l'impronta non corrisponde.
- **Includi anche le bozze**: disattivato per impostazione predefinita. Quando è attivo, anche le bozze e i post in revisione vengono esportati.
- **Sincronizzazione attiva**.

Scegli **Salva**. La scheda conferma con *"Impostazioni salvate"*.

### Esegui e leggi lo stato

**Sincronizza ora** avvia un'esportazione e mostra *"Sincronizzazione avviata"*. Il riquadro **Stato** mostra l'ultimo esito:

| Stato | Significato |
| --- | --- |
| In corso… | Un'esportazione è in corso |
| Inviata | I file sono stati inviati al repository |
| Nessuna novità | Nessun testo è cambiato dall'ultima esportazione |
| Errore | L'esportazione non è riuscita; il riquadro mostra l'errore |

Il riquadro mostra anche l'ultima esecuzione, il numero di pagine esportate e l'ultimo commit. *Mai eseguita* significa che
nessuna esportazione è ancora partita.

### Rimuovi la sincronizzazione

**Rimuovi sincronizzazione** elimina il token salvato e la configurazione nella piattaforma. Non tocca il repository: i file già
inviati restano lì. Digita lo slug dello spazio per confermare.

### Privacy

Il repository di destinazione è un servizio che scegli tu. I testi inviati lasciano la piattaforma, e ciò che accade loro lì
è di tua responsabilità. Eliminare contenuti o il tuo account sulla piattaforma non li elimina dal repository remoto.
Se servono eliminati, rimuovi tu i file dal repository.

## Problemi

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| La scheda Pagine dice che le pagine non sono attive | La funzione **pagine** è disattivata per lo spazio | Proprietario: attivala in **Impostazioni** |
| La pagina della pubblicazione è vuota | Nessun capitolo è pubblicato, oppure i capitoli sono bozze | Pubblica almeno un capitolo |
| Le modifiche all'indice si perdono | **Salva indice** non è stato scelto | Scegli **Salva indice** prima di lasciare la scheda |
| Manca la scheda **Contenuti** → **Indice** | Lo spazio è un blog senza la **Wiki integrata** | Proprietario: attiva **Wiki integrata** in **Impostazioni** (funzione sperimentale) |
| La wiki integrata non si disattiva | Lo spazio ha ancora pagine wiki | Converti le pagine in articoli o eliminale, poi riprova |
| Una pagina wiki non compare nel feed | Le pagine wiki non sono articoli | Cambia il **Tipo di contenuto** in **Articolo** |
| La sincronizzazione Git mostra *Errore* | Indirizzo errato, token senza permesso di scrittura, oppure impronta host diversa | Controlla l'indirizzo, i permessi del token o l'impronta attesa, poi scegli **Sincronizza ora** |
| Una nota a piè di pagina mostra un altro testo dopo un'unione | La nota a piè di pagina ora cita la nota mantenuta | Controlla quale nota hai mantenuto nell'unione |

---

[Precedente: 6. Media e riferimenti](06-media-and-references.md) · [Indice](../README.md) · [Successivo: 8. Commenti e moderazione](08-comments-and-moderation.md)
