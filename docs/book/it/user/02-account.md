# 2. Account

Il tuo account è la tua identità sull'istanza. Contiene il tuo indirizzo email, la tua password (o
il tuo collegamento di single sign-on), le impostazioni dell'autenticazione a due fattori e le tue
sessioni. Questo capitolo spiega come creare un account, accedere e uscire, recuperare una password
smarrita, proteggere l'account con un secondo fattore e creare token API.

Usa il tuo **indirizzo email** per accedere. Il nome utente non si usa mai per accedere.

<!-- SCREENSHOT: Pagina di accesso su /login, con i campi Email e Password, il link Password dimenticata?, il pulsante Continua e il link Crea un account -->
<!-- ![Pagina di accesso](../../images/it/02-account-1.png) -->

## Indice

- [2.1 Crea un account](#21-crea-un-account)
- [2.2 Accedi](#22-accedi)
- [2.3 Accesso con un provider (single sign-on)](#23-accesso-con-un-provider-single-sign-on)
- [2.4 Password dimenticata](#24-password-dimenticata)
- [2.5 Cambia la password](#25-cambia-la-password)
- [2.6 Autenticazione a due fattori](#26-autenticazione-a-due-fattori)
- [2.7 Sessioni e disconnessione](#27-sessioni-e-disconnessione)
- [2.8 Token API](#28-token-api)
- [2.9 Account lettore (solo in modalità solo)](#29-account-lettore-solo-in-modalità-solo)
- [2.10 Conferma di azioni sensibili (step-up)](#210-conferma-di-azioni-sensibili-step-up)
- [2.11 Problemi con il tuo account](#211-problemi-con-il-tuo-account)

## 2.1 Crea un account

Apri `/register` oppure fai clic su **Crea un account** nell'intestazione. L'amministratore può chiudere
le registrazioni. In tal caso la pagina mostra un avviso e nessun modulo. Vedi [2.1.3](#213-modalità-di-registrazione).

### 2.1.1 Campi

| Campo | Regola |
| --- | --- |
| **Username** | Da 3 a 32 caratteri. Lettere minuscole e cifre. Un singolo `-` o `_` può separare due parti. Non può iniziare né finire con un separatore, e due separatori non possono essere uno accanto all'altro. I nomi riservati sono rifiutati (vedi sotto). Il modulo verifica la disponibilità mentre scrivi. |
| **Email** | Un indirizzo email valido, al massimo 255 caratteri. L'indirizzo è salvato in minuscolo. Non deve appartenere a un altro account. |
| **Password** | Almeno 10 caratteri. Al massimo 1024 byte. Non ci sono altre regole di composizione. |
| **Ripeti password** | Deve coincidere con la password. Il modulo mostra **Le password non coincidono.** finché non coincidono. |

Non puoi usare i nomi utente riservati: `me`, `admin`, `api`, `www`, `root`, `system`, `notturni`,
`support`, `help`, `moderator`, `moderatore`, `null`, `undefined`, `search` e `users`. La lista è
fissa nel codice.

I messaggi di disponibilità sono **Username disponibile.** e **Username già in uso.** Il modulo mostra
anche **Username non valido.** quando il formato è errato.

Il modulo termina con un avviso che indica di aver letto l'informativa sulla privacy e la policy sui
cookie. I link portano a `/p/privacy` e `/p/cookie-policy`. Entrambe le pagine sono pagine statiche
dell'istanza.

### 2.1.2 Passaggi

1. Apri `/register`.
2. Inserisci un **Username** che rispetti le regole sopra. Attendi **Username disponibile.**
3. Inserisci la tua **Email**.
4. Inserisci una **Password** di almeno 10 caratteri.
5. Inserisci la stessa password in **Ripeti password**.
6. Fai clic su **Crea un account** (mostrato come **Creazione…** mentre la richiesta è in corso).
7. La piattaforma crea l'account, ti accede e apre `/dashboard`.

Dopo la registrazione non hai ancora uno spazio. Crealo da **I miei spazi** (vedi il
[capitolo 4](04-blogs.md)). Imposta i dati del tuo profilo nel [capitolo 3](03-profile.md).

> **Nota:** Il ruolo predefinito di un nuovo account sulla piattaforma è **Utente**. Gli account con un
> ruolo superiore sono creati da un amministratore.

### 2.1.3 Modalità di registrazione

L'amministratore imposta la modalità di registrazione nella configurazione della piattaforma. Ci sono
tre modalità.

| Modalità | Cosa vedi su `/register` |
| --- | --- |
| **Aperta** (predefinita) | Il modulo. |
| **Su invito** | L'avviso **Registrazione solo su invito: chiedi a chi gestisce la piattaforma.** e nessun modulo. |
| **Chiusa** | L'avviso **Le registrazioni sono chiuse su questa piattaforma.** e nessun modulo. |

Anche il backend rifiuta la richiesta in queste due modalità, quindi un modulo inviato in altro modo non
crea un account.

**Solo in modalità solo:** Il primo account che si registra diventa il **Super Admin** dell'istanza e
con esso viene creato il suo blog principale. Dopo, `/register` non crea account per altre persone. Il
backend risponde con il messaggio *Registration not available: this instance is configured for a single
owner.* Gli altri account in modalità solo sono creati da un amministratore, e gli account lettore sono
creati come descritto in [2.9](#29-account-lettore-solo-in-modalità-solo).

## 2.2 Accedi

1. Apri `/login` oppure fai clic su **Accedi**.
2. Inserisci la tua **Email** e la tua **Password**.
3. Fai clic su **Continua** (mostrato come **Accesso in corso…** mentre la richiesta è in corso).
4. Se nel tuo account è attiva l'autenticazione a due fattori, passa al secondo passaggio dell'accesso
   (vedi [2.2.1](#221-secondo-passaggio-due-fattori)).
5. Altrimenti la pagina apre `/dashboard`, oppure la pagina indicata nel parametro `next` dell'indirizzo,
   se la piattaforma lo riconosce come percorso interno sicuro.

### 2.2.1 Secondo passaggio (due fattori)

Dopo una password corretta, la pagina mostra **Passo 2 di 2** e il titolo **Conferma che sei tu**.

- Se il metodo è l'app di autenticazione, la pagina chiede il codice di sei cifre dell'app.
- Se il metodo è l'email, la pagina indica che un codice è stato inviato al tuo indirizzo email. Inserisci
  il codice di sei cifre contenuto in quel messaggio.

Il secondo passaggio ha un pulsante **Indietro** che torna al passaggio della password. Inserisci le sei
cifre e fai clic su **Verifica** (mostrato come **Verifica…** mentre la richiesta è in corso). L'accesso
è completato solo quando il codice è corretto.

> **Nota:** La sfida del secondo passaggio è valida per 5 minuti. Dopo, accedi di nuovo dal passaggio
> della password.

> **Nota:** Un codice dell'app funziona una sola volta. Se hai appena usato un codice, attendi il
> successivo.

### 2.2.2 Errori e limiti

| Situazione | Cosa succede |
| --- | --- |
| Email o password errate | Il messaggio è lo stesso per un'email sconosciuta e per una password errata. La piattaforma non mostra quale dei due dati è sbagliato. |
| Account disattivato | L'accesso è rifiutato. Un amministratore riattiva l'account. |
| Troppi tentativi | La piattaforma limita i tentativi per indirizzo IP (20 ogni 5 minuti) e per indirizzo email (5 ogni 5 minuti). Quando si raggiunge il limite, la richiesta restituisce HTTP `429` con un tempo di attesa. Attendi e riprova. |
| Codice del secondo passaggio errato o scaduto | La pagina mostra l'errore e mantiene il secondo passaggio. Il secondo passaggio accetta al massimo 8 tentativi per account in 5 minuti. |
| Account senza password | L'account accede solo tramite un provider. Usa [2.4](#24-password-dimenticata) per impostare una password. |

> **Nota:** L'accesso avviene solo con l'email. Il nome utente funziona solo nell'indirizzo del profilo e
> nelle menzioni.

## 2.3 Accesso con un provider (single sign-on)

> **Richiede il modulo `auth_sso`.** L'amministratore attiva il modulo e configura ogni provider. I
> pulsanti dei provider compaiono solo per i provider configurati dall'istanza.

Sotto il modulo della password, la pagina di accesso può mostrare **Continua con Google**, **Continua con
Microsoft**, **Continua con GitHub** o **Continua con LinkedIn**, dopo il separatore **oppure**. Gli stessi
pulsanti possono comparire nella pagina di registrazione.

Per accedere con un provider:

1. Fai clic sul pulsante del provider.
2. Accedi presso il provider e approva la richiesta.
3. La piattaforma ti riporta su Notturni e apre `/dashboard`.

Se l'accesso con il provider non riesce, la pagina mostra *Accesso con questo provider non riuscito. Riprova
o usa email e password.* Questo accade quando il provider non è configurato, quando neghi la richiesta o
quando il provider non fornisce un indirizzo email.

Regole che si applicano al single sign-on:

- **Un nuovo account** è creato dall'indirizzo email del provider. Il nome utente è generato a partire
  dall'email. Puoi cambiarlo in seguito, seguendo la regola in [3.2](03-profile.md#32-username).
- **Un account esistente** con la stessa email è collegato al provider solo dopo la conferma con il secondo
  fattore, se l'account ne ha uno. Se l'account non ha un secondo fattore, il collegamento è fatto
  direttamente.
- **Un account creato da un provider** non ha una password. Per impostarne una, usa
  [2.4](#24-password-dimenticata). Il modulo di cambio password descritto in [2.5](#25-cambia-la-password)
  rifiuta la richiesta per questo tipo di account.

## 2.4 Password dimenticata

1. Nella pagina di accesso, fai clic su **Password dimenticata?**.
2. Su `/forgot-password`, inserisci l'**Email** del tuo account e fai clic su **Invia il codice** (mostrato
   come **Invio…** mentre la richiesta è in corso).
3. La pagina mostra *Se quell'indirizzo corrisponde a un account, riceverai a breve un'email con un codice
   di 6 cifre.* Lo stesso messaggio compare sia che l'indirizzo appartenga a un account sia che non vi
   appartenga.
4. Apri l'email. Copia il **codice** di sei cifre.
5. Nella stessa pagina, inserisci il **codice**, una **Nuova password** di almeno 10 caratteri e fai clic su
   **Reimposta password** (mostrato come **Reimpostazione…** mentre la richiesta è in corso).
6. La pagina mostra *Password aggiornata. Ora puoi accedere con la nuova password.* Fai clic su **Torna al
   login**.

Regole:

- Il codice è valido per **10 minuti**.
- Una nuova richiesta invalida il codice precedente. Funziona solo il codice più recente.
- Un codice può essere usato una sola volta. Un codice scaduto, errato o già usato restituisce lo stesso
  errore.
- Il ripristino della password chiude tutte le sessioni aperte dell'account. Devi accedere di nuovo su ogni
  dispositivo.
- Le richieste sono limitate per indirizzo IP (20 ogni 5 minuti) e per indirizzo email (5 ogni 5 minuti).
- Un account disattivato non riceve alcuna email.

> **Nota:** Se non hai accesso all'indirizzo email dell'account, la password non può essere reimpostata
> dall'interfaccia. Contatta l'amministratore dell'istanza.

## 2.5 Cambia la password

Puoi cambiare la password dal tuo profilo. Apri `/dashboard/profile`, vai alla sezione **Sicurezza · MFA**
e trova la sottosezione **Cambia password**.

1. Inserisci la tua **Password attuale**.
2. Inserisci la **Nuova password** (almeno 10 caratteri).
3. Inserisci la stessa password in **Ripeti nuova password**. Il modulo mostra **Le password non coincidono.**
   finché non coincidono.
4. Fai clic su **Cambia password** (mostrato come **Cambio in corso…** mentre la richiesta è in corso).

> **Attenzione:** Il salvataggio chiude tutte le sessioni aperte dell'account, inclusa quella corrente.
> Devi accedere di nuovo. Salva prima il tuo lavoro.

Se la password attuale è errata, la pagina mostra *Password attuale non corretta.* Se l'account non ha una password,
mostra *Questo account non ha una password impostata (accesso solo tramite SSO).* In quel caso usa
[2.4](#24-password-dimenticata).

## 2.6 Autenticazione a due fattori

L'autenticazione a due fattori (2FA) aggiunge una seconda verifica alla password. La piattaforma supporta
due metodi. Il modulo che li fornisce è `auth_mfa`, attivo per impostazione predefinita.

| Metodo | Come arriva il codice | Codice | Validità |
| --- | --- | --- | --- |
| **App di autenticazione (TOTP)** | La tua app genera il codice. | Sei cifre, un nuovo codice ogni 30 secondi. HMAC-SHA1, come in RFC 6238. | Il server accetta il codice del passo di 30 secondi corrente, e quello del passo precedente e successivo. |
| **Codice via email** | La piattaforma invia un codice all'email del tuo account. | Sei cifre. | 10 minuti. |

Un solo metodo è attivo alla volta. Attivare un metodo sostituisce l'altro.

### 2.6.1 Attiva app di autenticazione

1. Apri `/dashboard/profile`, sezione **Sicurezza · MFA**.
2. Sotto **App di autenticazione (TOTP)**, fai clic su **Configura**.
3. Scansiona il codice QR (**QR code per configurare l'app di autenticazione**) con la tua app. Se non riesci
   a scansionarlo, apri **Non riesci a scansionare il QR? Inserisci il codice a mano** e digita il segreto nella
   tua app.
4. Inserisci il codice di sei cifre che mostra l'app, nel campo con il segnaposto `123456`.
5. Fai clic su **Conferma**. La pagina mostra **Autenticazione a due fattori (app) attivata.**

Il segreto è attivo solo dopo il passaggio 5. Se chiudi la pagina prima, resta l'impostazione precedente.

### 2.6.2 Attiva codice via email

1. Nella sezione **Sicurezza · MFA**, sotto **Codice via email**, fai clic su **Invia codice**.
2. Apri l'email e copia il codice di sei cifre.
3. Inserisci il codice nel campo e fai clic su **Conferma**. La pagina mostra **Autenticazione a due fattori
   (email) attivata.**

### 2.6.3 Disattiva autenticazione a due fattori

1. Nella sezione **Sicurezza · MFA**, fai clic su **Disattiva**.
2. La pagina chiede un **Codice di verifica**:
   - Con l'app, inserisci il codice corrente dell'app.
   - Con l'email, la pagina invia un codice al tuo indirizzo e lo richiede. Inseriscilo.
3. Fai clic su **Disattiva**. La pagina mostra **Autenticazione a due fattori disattivata.**

Per impostazione predefinita, la piattaforma chiede un codice prima di disattivare il 2FA. L'amministratore può
cambiare questa impostazione. Gli account Super Admin richiedono sempre un codice.

### 2.6.4 Cambio del metodo come Super Admin

Se l'autenticazione a due fattori è attiva e sei Super Admin, il cambio del metodo richiede una conferma
step-up (vedi [2.10](#210-conferma-di-azioni-sensibili-step-up)). Gli altri ruoli non la richiedono.

### 2.6.5 Amministratori e autenticazione a due fattori

L'amministratore può richiedere l'autenticazione a due fattori per gli account amministratore. Un
amministratore senza 2FA è poi bloccato fuori dall'area di amministrazione finché il 2FA non è attivo.
Configura il 2FA prima di avere bisogno dell'area di amministrazione.

> **Attenzione:** La piattaforma non fornisce codici di recupero. Se perdi il dispositivo con l'app e non
> puoi ricevere il codice via email, non puoi accedere. Contatta l'amministratore dell'istanza. Fai un backup
> dell'app, oppure tieni in considerazione un secondo metodo.

## 2.7 Sessioni e disconnessione

Quando accedi, la piattaforma crea una sessione:

- Un **token di accesso** è valido per 15 minuti per impostazione predefinita. Il browser lo rinnova in
  background.
- Un **token di aggiornamento** mantiene la sessione aperta per 30 giorni per impostazione predefinita. Il
  token è salvato in un cookie che gli script non possono leggere (`noct_refresh_token`).
- Ogni rinnovo emette un nuovo token di aggiornamento e chiude il precedente.

Per uscire, fai clic su **Esci** nell'intestazione della dashboard o nel menu. La sessione corrente si chiude.

Azioni che chiudono tutte le sessioni del tuo account:

- Un cambio della password nel tuo profilo ([2.5](#25-cambia-la-password)).
- Un ripristino della password ([2.4](#24-password-dimenticata)).
- Un'eliminazione dell'account ([capitolo 11](11-privacy-and-data.md)).

L'interfaccia non mostra un elenco delle sessioni aperte. Non puoi chiudere una sessione da un altro
dispositivo. Usa una delle azioni sopra per chiuderle tutte.

## 2.8 Token API

Un token API permette a uno script o a un'integrazione di chiamare l'API di Notturni senza l'editor. La
pagina è `/dashboard/token`, e la voce di menu è **Token API**.

La pagina ha tre parti:

- **Nuovo token**: un modulo con il campo **Nome** e il pulsante **Crea**.
- **Token attivi**: l'elenco dei token che non hai revocato. Le colonne sono **Nome**, **Prefisso**,
  **Creato il** e **Ultimo utilizzo**. Un token mai usato mostra **Mai**.
- **Revoca**: il pulsante su ogni riga. Prima di agire chiede **Revocare questo token? Chi lo usa perderà
  l'accesso all'API.**

Per creare un token:

1. Apri `/dashboard/token`.
2. Inserisci un **Nome** che ricordi l'uso, per esempio `newsletter-integration`. Il nome è solo
   un'etichetta.
3. Fai clic su **Crea**.
4. Copia subito il token completo. La pagina mostra **Questo è l'unico momento in cui il valore completo viene
   mostrato: copialo ora, non potrà essere recuperato in seguito.**
5. Conserva il token in un gestore di segreti o in un file di configurazione protetto.

Per usare un token, invialo nell'intestazione `Authorization`:

```http
Authorization: Bearer noct_<valore del token>
```

Dati sui token:

- Ogni token inizia con `noct_`. L'elenco mostra i primi 16 caratteri come **Prefisso**, così puoi
  riconoscere un token senza mostrarne il valore completo.
- La piattaforma salva solo un hash SHA-256 del token. Un token perso non può essere mostrato di nuovo. Crea
  un nuovo token e revoca quello vecchio.
- Un token ha i diritti dell'account che l'ha creato. La revoca di un token ha effetto dalla richiesta
  successiva.
- L'interfaccia non chiede una data di scadenza e non mostra gli scope.
- Un token revocato resta nel database per la traccia di audit. Non compare in **Token attivi**.

> **Attenzione:** Un token dà pieno accesso al tuo account tramite l'API. Trattalo come una password.
> Revocalo appena uno script o un'integrazione non ne ha più bisogno.

Gli endpoint che accettano un token sono descritti nel riferimento `docs/API.md`.

## 2.9 Account lettore (solo in modalità solo)

> **Solo in modalità solo.** Gli account lettore sono disattivati per impostazione predefinita. L'amministratore
> li attiva. Richiedono anche un servizio email funzionante e un captcha anti-abuso.

Un account lettore è per un visitatore che vuole commentare il sito o seguirlo. Un lettore non scrive post e
non ha uno spazio.

Quando la funzione è attiva, `/register` mostra un modulo per lettori al posto del modulo dell'account. Se la
funzione è disattiva, la pagina mostra **La registrazione dei lettori non è attiva su questo sito.**

### 2.9.1 Crea un account lettore

1. Apri `/register` e inserisci la tua **Email**.
2. Fai clic su **Invia il codice** (mostrato come **Invio…** mentre la richiesta è in corso).
3. La pagina mostra *Se l'indirizzo è valido, abbiamo inviato un codice di 6 cifre a ... È valido per 30
   minuti.* Apri l'email e copia il **codice di 6 cifre**.
4. Inserisci il **codice di 6 cifre**, un **Username**, una **Password** e **Ripeti password**.
5. Completa la verifica anti-abuso. Se la verifica manca, la pagina mostra **Completa la verifica
   anti-abuso.**
6. Fai clic su **Conferma e crea l'account** (mostrato come **Conferma…** mentre la richiesta è in corso).
7. La piattaforma ti accede e apre `/dashboard/profile`.

Per usare un altro indirizzo, fai clic su **Usa un'altra email**.

Il codice è valido per **30 minuti**. Le regole per nome utente e password sono le stesse descritte in
[2.1](#21-crea-un-account).

### 2.9.2 Cosa può fare un lettore

- Commentare il sito. I commenti dei lettori restano in attesa di moderazione finché tre di essi non sono
  approvati. Un lettore può pubblicare al massimo 5 commenti ogni 10 minuti.
- Segnalare contenuti. Vedi il [capitolo 8](08-comments-and-moderation.md).
- Seguire autori e spazi.
- Esportare i dati dell'account ed eliminarlo. Vedi il [capitolo 11](11-privacy-and-data.md).

### 2.9.3 Cosa non può fare un lettore

- Un lettore non può aprire alcuna parte della dashboard tranne **Il mio profilo**. Ogni altra rotta
  autenticata restituisce HTTP `403`.
- Un lettore non compare nella directory degli utenti.
- Un lettore non può scrivere su uno spazio.

## 2.10 Conferma di azioni sensibili (step-up)

Alcune azioni ti chiedono di confermare di nuovo la tua identità. La finestra si intitola **Conferma la tua
identità** e dice: *Questa azione è sensibile. Inserisci la tua password attuale per continuare.*

- Inserisci la tua **Password attuale**, oppure il codice dell'app o dell'email se l'account ha
  l'autenticazione a due fattori.
- Se l'account ha l'autenticazione a due fattori, il codice dell'app va inserito nel campo **Codice di
  verifica**. Per l'email, la pagina invia un codice al tuo indirizzo.
- La conferma è valida per **5 minuti**.
- Il numero di tentativi è limitato. Quando si raggiunge il limite, la pagina mostra *Troppi tentativi.
  Attendi qualche minuto e riprova.*

Le azioni che richiedono lo step-up sono le azioni di amministrazione (per esempio modificare le impostazioni
della piattaforma o i ruoli di altri account) e il cambio del secondo fattore da parte di un Super Admin.
[2.11](#211-problemi-con-il-tuo-account) elenca i messaggi che potresti vedere.

> **Nota:** Se il tuo account non ha una password (solo accesso tramite provider), la finestra dice *L'account
> non ha una password (accesso solo tramite SSO). Impostane una con la procedura «password dimenticata».*
> Imposta una password come descritto in [2.4](#24-password-dimenticata).

## 2.11 Problemi con il tuo account

| Messaggio o sintomo | Causa e soluzione |
| --- | --- |
| *Registration not available: this instance is configured for a single owner.* | Modalità solo. Il primo account esiste già. Chiedi al proprietario un account. |
| *Le registrazioni sono chiuse su questa piattaforma.* | Le registrazioni sono chiuse. Chiedi a un amministratore. |
| *Registrazione solo su invito.* | Modalità su invito. Chiedi a un amministratore. |
| *Username già in uso.* oppure *Username o email già in uso.* | Scegli un altro nome utente oppure usa un altro indirizzo email. |
| *Le password non coincidono.* | Inserisci la stessa password in entrambi i campi. |
| Il codice dell'app viene rifiutato | Controlla l'ora del tuo dispositivo. L'app e il server devono concordare sull'ora. Attendi il codice successivo. Un codice funziona una sola volta. |
| Il codice via email non arriva | Controlla la cartella dello spam. Attendi un minuto. Richiedi un nuovo codice. Il codice della richiesta precedente non funziona più. |
| *Troppi tentativi* oppure HTTP `429` | Attendi la fine della finestra (5 minuti per accesso e ripristino). |
| *Accesso con questo provider non riuscito.* | Riprova oppure usa email e password. Se continua a fallire, il provider non è configurato. Chiedi all'amministratore. |
| Disconnesso dopo il cambio della password | È un comportamento previsto. Tutte le sessioni sono chiuse. Accedi di nuovo. |
| Impossibile accedere dopo aver attivato il 2FA e perso il dispositivo | Contatta l'amministratore. La piattaforma non ha codici di recupero. |

---

[Precedente: 1. Introduzione](01-introduction.md) · [Indice](../README.md) · [Successivo: 3. Profilo](03-profile.md)
