# 8. Commenti e moderazione

Questo capitolo spiega come i lettori commentano i post, come i commenti vengono approvati o nascosti, come i lettori segnalano
un post, uno spazio o un commento, come il proprietario di uno spazio o un mediatore lavora nella coda di moderazione e come
un autore viene bloccato. La scrittura dei post è nel [capitolo 5](05-writing-posts.md). Le impostazioni dello spazio sono nel
[capitolo 4](04-blogs.md).

I commenti sono un modulo (`comments`) e le segnalazioni sono un modulo (`reports`). Se il modulo `comments` è disattivato,
non compaiono la sezione dei commenti né la scheda **Commenti**. Se il modulo `reports` è disattivato, i pulsanti di segnalazione
di post e spazi non funzionano.

## Indice

- [8.1 Politiche dei commenti](#81-politiche-dei-commenti)
- [8.2 Scrivere un commento](#82-scrivere-un-commento)
- [8.3 Segnalazioni](#83-segnalazioni)
- [8.4 Coda di moderazione](#84-coda-di-moderazione)
- [8.5 Bloccare un autore](#85-bloccare-un-autore)
- [8.6 Moderazione della piattaforma](#86-moderazione-della-piattaforma)
- [8.7 Problemi](#87-problemi)

## 8.1 Politiche dei commenti

Ogni spazio ha una politica dei commenti. Un post può sostituirla. L'impostazione del post prevale su quella dello spazio.
Un post senza sostituzione usa la politica dello spazio.

La politica ha tre valori. Le etichette qui sotto sono quelle che mostra l'interfaccia.

| Valore della politica | Etichetta | Chi può commentare | Cosa succede a un nuovo commento |
| --- | --- | --- | --- |
| `members` | **Solo lettori iscritti** | Solo gli account registrati | Pubblicato subito, tranne che per gli account lettore (vedi [8.2.1](#821-lettori-registrati)). Predefinito. |
| `everyone` | **Iscritti + anonimi, pre-moderati** | Account registrati e visitatori anonimi | Account registrati: come `members`. I commenti anonimi restano sempre nella coda di moderazione. |
| `closed` | **Commenti disattivati** | Nessuno | Nessun nuovo commento. I commenti esistenti restano visibili. |

La politica dello spazio si imposta nella scheda **Commenti** della dashboard dello spazio, nella card **Regole dei commenti**. Le
opzioni sono le tre righe della tabella. Solo il proprietario dello spazio può salvare una modifica (vedi
[8.1.4](#814-chi-può-cambiare-la-politica)).

### 8.1.1 Politica del post

L'editor dei post ha un controllo **Commenti** nella colonna di destra (scheda **Post**). Mostra queste opzioni:

| Opzione | Significato |
| --- | --- |
| **Come lo spazio** | Il post usa la politica dello spazio. Questo è il predefinito. |
| **Aperti** | Come `everyone`, solo per questo post. |
| **Iscritti** | Come `members`, solo per questo post. |
| **Chiusi** | Come `closed`, solo per questo post. |

L'impostazione del post è salvata con il post.

### 8.1.2 Cosa mostra la sezione dei commenti

La sezione dei commenti in fondo a un post pubblicato mostra una riga di testo sulla politica accanto al titolo.
Il testo dipende dalla politica effettiva del post:

- *Solo lettori iscritti. I commenti dei nuovi account lettore restano in moderazione finché tre non sono approvati.*
- *Aperti a tutti. I commenti anonimi vengono moderati prima della pubblicazione.*
- *I commenti sono chiusi per questo post.*

### 8.1.3 Chiusura automatica dopo 90 giorni

La card **Regole dei commenti** della scheda **Commenti** ha l'opzione **Chiudi i commenti dopo 90 giorni**.
Quando è attiva, un post si chiude 90 giorni dopo la sua data di pubblicazione. Dopo quella data, la politica effettiva del post è
**Commenti disattivati**, anche se il post o lo spazio dicono altro. I nuovi commenti sono rifiutati con il messaggio
*"I commenti sono chiusi per questo post."* I commenti esistenti restano visibili.

La chiusura automatica non si applica a un post non pubblicato, e non si applica a una politica impostata su **Commenti disattivati**.

### 8.1.4 Chi può cambiare la politica

Solo il proprietario dello spazio salva la politica dello spazio e l'opzione di chiusura automatica. I mediatori vedono gli stessi
controlli **Regole dei commenti** nella scheda **Commenti**, ma salvare una modifica fallisce con il messaggio
*"Solo il proprietario può modificare il blog."*

> **Nota:** Impostare la politica dello spazio su **Iscritti + anonimi** richiede due condizioni sull'istanza. L'amministratore della piattaforma
> deve consentire i commenti anonimi, e l'istanza deve avere un captcha configurato. Senza di esse, il salvataggio fallisce. Impostare un post
> su **Aperti** richiede solo il captcha.

## 8.2 Scrivere un commento

<!-- SCREENSHOT: Sezione dei commenti di un post pubblicato, con accesso come lettore iscritto, che mostra la riga della politica, il modulo del commento e una risposta sotto un commento approvato -->
<!-- ![Sezione dei commenti di un post pubblicato](../../images/it/08-comments-and-moderation-1.png) -->

La sezione dei commenti mostra i commenti approvati del post, dal più vecchio. I commenti in attesa o nascosti non sono mostrati ai lettori.
Un lettore che non ha effettuato l'accesso vede il modulo di commento solo quando la politica è **Iscritti + anonimi**. Con
**Solo lettori iscritti**, il lettore vede un link per accedere al posto del modulo.

### 8.2.1 Lettori registrati

Per commentare con un account registrato:

1. Scrivi nel campo *Scrivi un commento…*.
2. Scegli **Invia**. Il pulsante mostra *"Invio…"* mentre il commento viene inviato.

Un account registrato che non è un account lettore pubblica il suo commento subito. Il commento compare subito nell'elenco.

Un **account lettore** (vedi [2.9](02-account.md#29-account-lettore-solo-in-modalità-solo)) è diverso:

- Un commento di un lettore resta in coda di moderazione finché tre suoi commenti non sono approvati.
  L'interfaccia mostra poi *"Commento inviato: sarà visibile dopo la moderazione."*
- Un lettore può pubblicare al massimo 5 commenti ogni 10 minuti. Il limite vale per l'account.
- Con la politica **Commenti disattivati**, nessun commento è accettato, neppure quelli degli account lettore.

### 8.2.2 Autori anonimi

I commenti anonimi sono consentiti solo con la politica **Iscritti + anonimi**. Per commentare senza account:

1. Inserisci un **Nome** e un'**Email (non pubblicata)**.
2. Completa il controllo Cloudflare Turnstile che compare sotto i campi. Il controllo compare solo quando l'istanza ha una chiave del sito Turnstile.
3. Scrivi il commento e scegli **Invia**.

I commenti anonimi restano sempre nella coda di moderazione. Dopo l'invio, l'interfaccia mostra *"Commento inviato: sarà visibile dopo la moderazione."*
Il commento non compare nell'elenco finché un moderatore non lo approva.

Se l'amministratore della piattaforma ha disattivato i commenti anonimi, il server rifiuta ogni commento anonimo,
anche sugli spazi con la politica **Iscritti + anonimi**. Il rifiuto dice *"I commenti anonimi sono disattivati su questa piattaforma."*

La piattaforma non salva in chiaro l'email di un commentatore anonimo. Conserva solo un hash con chiave, e l'API dei commenti
non la restituisce. L'email non è mostrata nel post. Un blocco (vedi [8.5](#85-bloccare-un-autore)) usa lo stesso tipo di
hash, non l'email stessa.

Il server controlla questi dati per un commento anonimo:

- L'email contiene una sola `@`, un dominio con un punto e nessuno spazio.
- Il token del captcha è valido. Se manca o non è valido, il commento è rifiutato con *"Verifica captcha non superata."*
- L'email non è nella lista dei bloccati dello spazio.

### 8.2.3 Risposte

Scegli **Rispondi** sotto un commento per scrivere una risposta. Il campo cambia in *"Scrivi una risposta…"*. La risposta segue le stesse
regole di un commento. Il pulsante di risposta è nascosto con la politica **Commenti disattivati**.

Un visitatore senza accesso vede il pulsante **Rispondi** solo con la politica **Iscritti + anonimi**, perché è l'unica politica in cui un visitatore può scrivere. Con **Solo lettori iscritti** non compare il pulsante **Rispondi**.

L'interfaccia mostra un solo livello di risposte. Una risposta compare sotto il commento padre. Una risposta non ha un proprio pulsante **Rispondi**.


### 8.2.4 Messaggi di errore quando un commento fallisce

Il modulo mostra il messaggio restituito dal server. I messaggi più comuni sono:

| Messaggio (come appare) | Significato | Causa |
| --- | --- | --- |
| *I commenti sono chiusi per questo post.* | I commenti sono chiusi per questo post. | Politica **Commenti disattivati**, oppure chiusura automatica. |
| *Questo blog accetta commenti solo da utenti registrati.* | Lo spazio accetta commenti solo da utenti registrati. | Commento anonimo con la politica **Solo lettori iscritti**. |
| *Nome e email sono richiesti per commentare senza account.* | Nome ed email sono obbligatori per commentare senza account. | Un commento anonimo senza nome o email. |
| *Email non valida.* | Email non valida. | Il controllo del formato dell'email non è superato. |
| *Verifica captcha non superata.* | Verifica captcha non superata. | Token Turnstile mancante o non valido. |
| *Non puoi commentare su questo blog.* | Non puoi commentare su questo spazio. | L'autore è nella lista dei bloccati. |
| *Commento a cui rispondere non valido.* | Il commento a cui rispondi non è valido. | Il commento padre appartiene a un altro post. |

## 8.3 Segnalazioni

I lettori possono segnalare un commento, un post o uno spazio. Una segnalazione va ai moderatori della piattaforma. Non rimuove
da sola il contenuto. Un moderatore della piattaforma decide cosa fare.

### 8.3.1 Segnala un commento

Un utente registrato può segnalare un commento approvato. Scegli **Segnala** sotto il commento. Il modulo chiede
*"Perché segnali questo commento?"*. Scrivi il motivo e scegli **Invia la segnalazione**. Il pulsante resta disabilitato finché il campo
non contiene testo. Il modulo mostra poi *"Segnalazione inviata. Grazie."*

Regole per le segnalazioni di commenti:

- Puoi segnalare un commento una sola volta. Una seconda segnalazione dello stesso commento non cambia nulla.
- Non puoi segnalare il tuo commento.
- Non puoi segnalare un commento in attesa o nascosto. Il server risponde *"Commento non trovato."*
- La nota è obbligatoria. Una nota vuota è rifiutata con *"La nota della segnalazione è obbligatoria."*
- La prima nota è quella che vedono i moderatori. Le segnalazioni successive dello stesso commento non la sostituiscono.
- Un utente può inviare al massimo 10 segnalazioni all'ora.

Gli utenti senza accesso non vedono il pulsante **Segnala**.

### 8.3.2 Segnala un post o uno spazio

Scegli **Segnala** nell'intestazione di un post per segnalare il post. Usa la stessa intestazione per segnalare lo spazio.
Il titolo della finestra è **Segnala questo post** o **Segnala questo spazio**.

| Campo | Opzioni |
| --- | --- |
| **Motivo** (obbligatorio) | **Spam o pubblicità**, **Abuso o molestie**, **Contenuto illecito**, **Altro** |
| **Dettagli (facoltativi)** | Testo libero. Il server conserva i primi 500 caratteri. |

La finestra dice *"La segnalazione arriva ai moderatori della piattaforma. Una sola per contenuto."* Dopo l'invio, l'interfaccia mostra
*"Segnalazione inviata ai moderatori"*. Se la richiesta fallisce, mostra *"Impossibile inviare la segnalazione"*.

Regole per le segnalazioni di post e spazi:

- Puoi segnalare un post una volta, e uno spazio una volta. Una seconda segnalazione dello stesso bersaglio restituisce la prima segnalazione.
- Non puoi segnalare il tuo post o il tuo spazio.
- Un post è segnalabile solo quando è pubblicato e visibile a te.
- Un visitatore senza accesso che sceglie **Segnala** va alla pagina di accesso.
- In modalità solo, gli utenti registrati non vedono il pulsante di segnalazione nell'intestazione del post.

Le segnalazioni di post e spazi sono lette dagli amministratori della piattaforma. Vedi [8.6](#86-moderazione-della-piattaforma).

## 8.4 Coda di moderazione

Il proprietario dello spazio e i mediatori usano la scheda **Commenti** della dashboard dello spazio. Gli altri ruoli non vedono la scheda.
Un mediatore è un membro dello spazio con il ruolo **mediatore**.

La scheda ha quattro code. Ogni coda ha un contatore e un filtro:

| Coda | Contenuto | Messaggio se vuota |
| --- | --- | --- |
| **In attesa** | Commenti in attesa di una decisione | *Nessun commento in attesa* |
| **Approvati** | Commenti visibili nel post | *Nessun commento approvato* |
| **Nascosti** | Commenti rifiutati o nascosti | *Nessun commento nascosto* |
| **Segnalati** | Commenti che qualcuno ha segnalato alla piattaforma, in qualsiasi stato | *Nessun commento segnalato* |

La coda **Segnalati** mantiene un commento finché la piattaforma non rimuove il segnale. Nessuna azione dell'interfaccia lo rimuove.
Ogni riga mostra l'autore, se l'autore è un account **iscritto** oppure un commentatore anonimo **non iscritto, pre-moderato**, il post
(*"su …"*) e la nota di segnalazione, se presente.

<!-- SCREENSHOT: Dashboard dello spazio, scheda Commenti, coda In attesa con due commenti selezionati e i pulsanti di gruppo Approva N e Nascondi N visibili, e la card Regole dei commenti a destra -->
<!-- ![Scheda Commenti con la coda di moderazione](../../images/it/08-comments-and-moderation-2.png) -->

### 8.4.1 Agisci su un commento

| Pulsante | Effetto |
| --- | --- |
| **Approva** | Imposta il commento come approvato. È visibile nel post. |
| **Nascondi** | Imposta il commento come nascosto. Esce dal post ma resta nella coda **Nascosti**. |
| **Rispondi** | Scrive una risposta firmata con il tuo account. La risposta è pubblicata subito. |
| **Segnala alla piattaforma** | Segnala il commento ai moderatori della piattaforma. La nota è obbligatoria. Il pulsante non compare se il commento è già segnalato. |
| **Blocca autore** | Blocca l'autore e nasconde questo commento. Vedi [8.5](#85-bloccare-un-autore). |

Il modulo **Segnala alla piattaforma** dice: *"La nota è obbligatoria e finisce nel registro di audit: spiega ai moderatori cosa non va."*
La nota di un moderatore sostituisce la nota precedente del commento.

### 8.4.2 Agisci su più commenti

Seleziona la casella di ogni commento, oppure scegli **Seleziona tutti**. I pulsanti di gruppo diventano **Approva N** e **Nascondi N**,
dove N è il numero di commenti selezionati.

### 8.4.3 Chi può moderare

| Ruolo | Vede la scheda | Può approvare, nascondere, rispondere e bloccare |
| --- | --- | --- |
| Proprietario dello spazio | Sì | Sì |
| Mediatore | Sì | Sì |
| Autore, coautore, revisore | No | No |
| Amministratore o moderatore della piattaforma | Solo se è anche mediatore dello spazio | Sì, sulla coda della piattaforma e tramite l'API |

Il server decide chi può moderare: il proprietario dello spazio, un mediatore dello spazio e i ruoli di piattaforma Super Admin,
Amministratore e Moderatore. L'interfaccia mostra la scheda solo a proprietari e mediatori.

La scheda contiene anche il testo *"Solo il proprietario e i mediatori dello spazio possono moderare i commenti."* Compare solo quando la scheda è aperta senza diritti
di moderazione.

### 8.4.4 Registro di audit

Ogni azione di moderazione scrive una voce nel registro di audit: approvazione, nascondimento, segnalazione e blocco. Le voci sono
destinate agli amministratori della piattaforma.

## 8.5 Bloccare un autore

Un blocco impedisce a un autore di commentare in uno spazio. Non influisce sugli altri spazi.

Per bloccare un autore, scegli **Blocca autore** sotto un commento nella scheda **Commenti**. L'effetto è:

1. L'autore è aggiunto alla lista dei bloccati dello spazio. L'etichetta è lo username preceduto da `@` per un autore registrato,
   oppure il nome scritto dal commentatore anonimo.
2. Il commento scelto è nascosto.
3. Gli altri commenti dello stesso autore restano come sono. Il blocco non li nasconde. Nascondili separatamente, se serve.
4. Da quel momento l'autore non può commentare né rispondere nello spazio. Il server rifiuta con *"Non puoi commentare su questo blog."*

Regole per i blocchi:

- Un autore registrato è bloccato per account. Un commentatore anonimo è bloccato per hash con chiave dell'indirizzo email. Un commentatore anonimo
  che usa un altro indirizzo email non è bloccato. I blocchi creati prima della versione 0.3.2 continuano a funzionare. Se
  l'amministratore cambia la chiave segreta del sito, i blocchi dei commentatori anonimi smettono di funzionare e i commentatori
  devono essere bloccati di nuovo.
- Non puoi bloccare il proprietario dello spazio. Il server risponde *"Non puoi bloccare il proprietario del blog."*
- La dashboard non chiede una nota.
- Bloccare due volte lo stesso autore non ha altri effetti.

La lista **Bloccati** si trova in fondo alla card **Regole dei commenti**. Ogni riga mostra l'etichetta, e per gli autori anonimi
*anonimo, email in hash*. Per rimuovere un blocco, scegli **Sblocca**. Sbloccare non approva i commenti nascosti dal blocco.
Se li vuoi di nuovo visibili, approvali di nuovo nella coda.

## 8.6 Moderazione della piattaforma

Gli amministratori e i moderatori della piattaforma hanno una coda per tutta la piattaforma: **Moderazione commenti**
(`/admin/moderazione-commenti`). I suoi filtri sono **Segnalati**, **In attesa**, **Approvati** e **Nascosti**. Ogni riga mostra lo spazio.
Un commento segnalato mostra anche la nota di segnalazione. Le azioni sono **Approva** e **Nascondi**.

Un commento segnalato ha anche il pulsante **Archivia segnalazione**. Rimuove la segnalazione alla piattaforma (il flag, la nota e la data)
e il commento esce dal filtro **Segnalati**. Lo stato del commento non cambia. L'azione è registrata nel registro di audit come `comment.report_dismissed`.

I lettori non vedono questa coda.

Le segnalazioni di post e spazi sono gestite nell'area di amministrazione della piattaforma, dai Super Admin e dagli Amministratori.
Per uno spazio, vedono le segnalazioni aperte con il motivo, la nota e lo username del segnalante. L'azione che chiude le segnalazioni
aperte di uno spazio richiede una nota di almeno 3 caratteri. Un'altra azione nasconde i post che hanno segnalazioni aperte.
Per gli spazi vedi il [capitolo 4](04-blogs.md).

## 8.7 Problemi

| Sintomo | Causa probabile | Cosa fare |
| --- | --- | --- |
| Nessuna sezione dei commenti in un post | Il modulo è disattivato, oppure la politica del post è **Commenti disattivati** | Chiedi al proprietario dello spazio di controllare la politica |
| Nessun modulo di commento, solo un link di accesso | La politica è **Solo lettori iscritti** e non hai effettuato l'accesso | Accedi |
| Il tuo commento non compare | Sei un account lettore, oppure sei anonimo, oppure il commento è in attesa | Attendi che un moderatore lo approvi |
| *Verifica captcha non superata.* | Il controllo captcha non è riuscito, oppure l'istanza non ha un captcha | Completa di nuovo il controllo. Se continua a fallire, contatta l'amministratore della piattaforma |
| *Impossibile inviare la segnalazione* | Errore di rete, oppure la segnalazione è stata rifiutata | Riprova più tardi |
| Nessuna scheda **Commenti** | Non sei il proprietario né un mediatore | Chiedi al proprietario di aggiungerti come mediatore |
| La politica non si salva per te | Solo il proprietario può cambiare la politica dello spazio | Chiedi al proprietario |

---

[Precedente: 7. Pagine, pubblicazioni e wiki](07-pages-publications-wiki.md) · [Indice](../README.md) · [Successivo: 9. Newsletter](09-newsletter.md)
