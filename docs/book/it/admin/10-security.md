# 10. Sicurezza

Questo capitolo spiega come Notturni protegge gli account, le sessioni, le azioni di amministrazione e i segreti, e
quali impostazioni si controllano. Tratta le regole per password e sessioni, i limiti di frequenza su accesso e
recupero, l'autenticazione a più fattori (MFA), l'accesso tramite provider esterni (SSO), la conferma step-up per le
azioni sensibili, i token API, gli header di sicurezza del browser, la gestione dei segreti e il registro di audit.

La maggior parte dei limiti di questo capitolo è fissata nel codice. Si modificano solo cambiando il codice. Le
impostazioni controllabili sono variabili d'ambiente, elencate in [Configurazione](04-configuration.md) e in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md). Il contratto HTTP di ogni endpoint di sicurezza è in
[docs/API.md](../../../API.md).

## Indice

- [10.1 Ruoli e cosa possono fare](#101-ruoli-e-cosa-possono-fare)
- [10.2 Password, username e indirizzi email](#102-password-username-e-indirizzi-email)
- [10.3 Sessioni, token e cookie](#103-sessioni-token-e-cookie)
- [10.4 Limiti di frequenza](#104-limiti-di-frequenza)
- [10.5 Autenticazione a più fattori](#105-autenticazione-a-più-fattori)
- [10.6 Accesso esterno (SSO)](#106-accesso-esterno-sso)
- [10.7 Conferma step-up](#107-conferma-step-up)
- [10.8 Protezioni dell'account Super Admin](#108-protezioni-dellaccount-super-admin)
- [10.9 Token API](#109-token-api)
- [10.10 Sicurezza del browser: CORS, CSP e header](#1010-sicurezza-del-browser-cors-csp-e-header)
- [10.11 Segreti: cosa sono e come proteggerli](#1011-segreti-cosa-sono-e-come-proteggerli)
- [10.12 Accesso al monitoraggio](#1012-accesso-al-monitoraggio)
- [10.13 Registro di audit](#1013-registro-di-audit)
- [10.14 Checklist di sicurezza](#1014-checklist-di-sicurezza)

## 10.1 Ruoli e cosa possono fare

Notturni ha ruoli di piattaforma e ruoli per blog. I ruoli di piattaforma stabiliscono chi può aprire `/admin` e le
rotte API di amministrazione. I ruoli per blog stabiliscono cosa una persona può fare dentro uno spazio.

| Ruolo di piattaforma | Accesso |
| --- | --- |
| **Super Admin** (`super_admin`) | Tutto. Solo un Super Admin può attivare o disattivare i moduli, assegnare o rimuovere il ruolo Super Admin e modificare le impostazioni che richiedono step-up. |
| **Amministratore** (`amministratore`) | Gran parte di `/admin`. Le operazioni che l'API riserva al Super Admin o protegge con step-up vengono rifiutate. |
| **Moderatore** (`moderatore`) | Le pagine di moderazione. |
| **Utente** (`utente`) | Il proprio account e i propri spazi. |

Le voci di menu esatte e il permesso di ogni rotta API sono in [6.2](06-admin-dashboard.md#62-chi-vede-cosa).
Le rotte che richiedono step-up sono elencate in [10.7](#107-conferma-step-up).

Il comando `noct-ctl` crea solo account con ruolo `utente`. I ruoli superiori a `utente` si assegnano dalle pagine di
amministrazione o dall'API.

## 10.2 Password, username e indirizzi email

### 10.2.1 Regole per la password

- Almeno **10 caratteri**. Il limite conta i caratteri Unicode, non i byte.
- Al massimo **1024 byte**. Un valore più lungo viene rifiutato.
- Il valore segnaposto di `.env.example` viene rifiutato per il bootstrap del Super Admin (vedi [5.2](05-first-start.md#52-creare-il-primo-super-admin)).

La password viene salvata come hash. Notturni non salva mai la password in chiaro e non la scrive in un log o in una
voce di audit.

### 10.2.2 Cambio e reimpostazione della password

- **Cambio da utente connesso** (`POST /api/v1/users/me/password`): l'utente inserisce la password attuale e la nuova.
  Il cambio cancella tutte le sessioni dell'account.
- **Password dimenticata**: l'utente richiede la reimpostazione via email. Anche la reimpostazione cancella tutte le
  sessioni.
- **Recupero senza email** (per esempio in `solo` senza SMTP): un operatore del server esegue
  `noct-ctl user reset-password --email <indirizzo>`. Il comando legge la nuova password dallo standard input, revoca
  le sessioni e scrive una voce di audit. La password non è mai un argomento del comando, quindi non finisce nella
  cronologia della shell.

  ```bash
  podman compose exec backend noct-ctl user reset-password --email admin@example.com
  ```

  In un terminale il comando mostra `Password:` e non visualizza ciò che digiti. Senza terminale, legge una riga dallo
  standard input. Usa `podman compose exec -i` per passare una riga al comando tramite pipe.

### 10.2.3 Username e indirizzi email

- **Username**: da 3 a 32 caratteri. Solo lettere minuscole, cifre, `-` e `_`. Un trattino o un underscore non può
  iniziare o terminare il nome, e due di questi caratteri non possono essere consecutivi. I nomi riservati (per esempio
  `admin`, `api`, `root`, `support`) vengono rifiutati. L'elenco completo è in [5.2.1](05-first-start.md#521-regole).
- **Email**: massimo 255 caratteri, nessuno spazio né carattere di controllo, e un dominio con almeno due etichette. Il
  backend salva l'indirizzo in minuscolo.
- **L'accesso usa l'indirizzo email, non lo username.** `POST /api/v1/auth/login` accetta `email` e `password`. Lo
  username è solo un identificativo pubblico.

## 10.3 Sessioni, token e cookie

Notturni usa due token per un utente connesso.

| Token | Durata | Dove si trova |
| --- | --- | --- |
| **Token di accesso** (JWT) | 15 minuti (`NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES`) | Nella memoria della scheda del browser. Il frontend non lo salva in `localStorage`. Il client lo invia come `Authorization: Bearer`. |
| **Token di refresh** | 30 giorni (`NOCT_JWT_REFRESH_TOKEN_TTL_DAYS`) | Un cookie `httpOnly` chiamato `noct_refresh_token`, limitato al percorso `/api/v1/auth`. |

Regole che derivano da questo modello:

- Il token di refresh non compare nel corpo JSON. JavaScript non può leggerlo.
- `/api/v1/auth/refresh` e `/api/v1/auth/logout` richiedono anche l'header `X-CSRF-Token`. Il suo valore coincide con
  il cookie `noct_csrf_token`, che JavaScript può leggere. Un sito esterno non può leggerlo, quindi non può inviare
  l'header.
- Ogni altra richiesta che modifica dati richiede l'header `Authorization`. Un sito esterno non può impostare questo
  header in una richiesta cross-site, quindi questa regola è già una protezione CSRF.
- Il cambio di password cancella le sessioni. I token di accesso emessi prima del cambio smettono di funzionare subito,
  perché il backend confronta l'ora di emissione del token con l'ora dell'ultimo cambio delle credenziali.

### 10.3.1 Impostazioni dei cookie

| Variabile | Default | Effetto |
| --- | --- | --- |
| `NOCT_SESSION_COOKIE_SECURE` | `true` | Flag `Secure` sul cookie di refresh. Mantieni `true` su ogni deployment HTTPS. Usa `false` solo per `http` in locale. |
| `NOCT_SESSION_COOKIE_SAMESITE` | `lax` | Attributo `SameSite`. |
| `NOCT_SESSION_COOKIE_DOMAIN` | non impostato | Impostalo solo quando frontend e API condividono un dominio padre, per esempio `.notturni.example.com`. |

Con `NOCT_SESSION_COOKIE_SECURE=true`, il browser non invia il cookie di refresh su `http` semplice. Uno stack locale su
`http://localhost` funziona solo con `NOCT_SESSION_COOKIE_SECURE=false`. Gli esempi di sviluppo in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md#minimal-examples) impostano `false`.

> **Attenzione:** Un deployment senza TLS con `NOCT_SESSION_COOKIE_SECURE=false` invia il cookie di refresh in chiaro.
> Attiva TLS prima di aprire il sito agli utenti.

## 10.4 Limiti di frequenza

I limiti di frequenza sono contatori a finestra fissa. Un contatore parte dalla prima richiesta e si azzera alla fine
della finestra. Con Redis i contatori sono condivisi da tutte le repliche. Senza Redis (modalità `solo`, cache in
memoria) ogni processo conta per conto proprio.

### 10.4.1 Limiti per rotta

I valori seguenti vengono dal codice. Non sono variabili d'ambiente.

| Azione | Limite | Finestra | Chiave |
| --- | --- | --- | --- |
| Accesso (`POST /api/v1/auth/login`) | 20 tentativi | 5 minuti | per IP del client |
| Accesso | 5 tentativi | 5 minuti | per indirizzo email |
| Richiesta di reimpostazione password | 20 | 5 minuti | per IP del client |
| Richiesta di reimpostazione password | 5 | 5 minuti | per indirizzo email |
| Registrazione | 10 | 10 minuti | per IP del client |
| Registrazione | 3 | 10 minuti | per indirizzo email |
| Verifica della registrazione | 20 | 10 minuti | per IP del client |
| Verifica della registrazione | 5 | 10 minuti | per indirizzo email e IP del client |
| Controllo del codice MFA | 8 | 5 minuti | per account |
| Step-up (`POST /api/v1/admin/step-up`) | 10 | 5 minuti | per utente |
| Step-up | 20 | 5 minuti | per IP del client |
| Prova SMTP (`POST .../smtp/test`) | 5 | 1 ora | per utente |

Quando un limite viene superato, l'API risponde `429 Too Many Requests` con l'header `Retry-After` in secondi.

### 10.4.2 Cosa succede quando la cache non risponde

Il limitatore ha due modalità, scelte dal chiamante:

- **Fail open.** La richiesta passa quando la cache non risponde. Accesso, registrazione e reimpostazione usano questa
  modalità, quindi un guasto di Redis non impedisce agli utenti di accedere. Il limite di frequenza non si applica
  durante il guasto.
- **Fail closed.** La richiesta viene rifiutata quando la cache non risponde. Step-up e gli endpoint di federazione
  usano questa modalità, perché proteggono operazioni sensibili.

Il backend scrive un avviso nel log in entrambi i casi.

### 10.4.3 Endpoint di monitoraggio

Gli endpoint di monitoraggio hanno un proprio limite (10 errori per client in 60 secondi, 300 errori globali in 60
secondi). Vedi [10.12](#1012-accesso-al-monitoraggio) e [12. Monitoraggio](12-monitoring.md).

## 10.5 Autenticazione a più fattori

L'MFA è il modulo `auth_mfa`. È un modulo opzionale che si abilita nell'elenco dei moduli (vedi [8. Moduli](08-modules.md)).
Gli utenti lo attivano nel proprio profilo.

### 10.5.1 Metodi

| Metodo | Come funziona | Note |
| --- | --- | --- |
| **TOTP** (app di autenticazione) | Un codice di 6 cifre, con passi di 30 secondi. Il segreto è generato dal backend e restituito come URI `otpauth://` e come codice QR in SVG. | Il codice QR è generato sul backend. Il segreto non viene mai inviato a un servizio di terze parti. |
| **Codice via email** | Un codice di 6 cifre, valido per **10 minuti**, inviato tramite il worker e SMTP. | Richiede un SMTP globale funzionante (vedi [9. Storage ed email](09-storage-and-email.md)). |

La sfida di accesso dura **5 minuti**. Dopo una password corretta, l'accesso risponde con una sfida MFA. L'utente inserisce
poi il codice nello stesso modulo.

### 10.5.2 Attivazione

1. L'utente accede e avvia la configurazione MFA dalla dashboard.
2. Per il TOTP, il backend restituisce il segreto e il codice QR. L'utente lo aggiunge a un'app di autenticazione e
   inserisce il primo codice. La conferma (`POST /api/v1/auth/mfa/totp/confirm`) attiva l'MFA.
3. Per l'email, il backend invia un codice all'indirizzo dell'account. La conferma (`POST /api/v1/auth/mfa/email/confirm`)
   attiva l'MFA con il metodo email.

Un codice TOTP già usato non può essere riutilizzato. È una protezione contro il replay.

### 10.5.3 Disattivazione di MFA

- `NOCT_MFA_DISABLE_REQUIRES_CODE=true` (default): l'utente deve inserire un codice valido per disattivare l'MFA. Un
  token di accesso rubato non basta per rimuovere il secondo fattore.
- `NOCT_MFA_DISABLE_REQUIRES_CODE=false`: il comportamento precedente. La disattivazione non richiede codici. Un
  `super_admin` deve comunque inserire il codice.
- Un account con metodo email che chiama la rotta di disattivazione senza codice riceve un nuovo codice via email. La
  rotta risponde `202` e attende il codice.

### 10.5.4 MFA per gli account Super Admin

- La prima configurazione di un Super Admin richiede solo la sessione.
- Quando l'MFA è già attiva, le rotte di configurazione e conferma richiedono un token step-up ([10.7](#107-conferma-step-up)).
- Il Super Admin deve sempre inserire il codice per disattivare l'MFA. Se l'account ha il flag del metodo ma non ha un
  fattore salvato, l'API risponde `403` con `step_up_factor_unavailable`.
- Un Super Admin senza MFA può comunque registrare un fattore usando solo la sessione. Vedi i limiti in
  [10.7.3](#1073-limiti-noti).

### 10.5.5 Fattore perso

Notturni non emette codici di recupero. Un utente che perde il secondo fattore non può accedere con quel fattore. Prima
di richiedere l'MFA per gli amministratori, conserva un secondo account Super Admin con un fattore funzionante (vedi
[10.8](#108-protezioni-dellaccount-super-admin)).

## 10.6 Accesso esterno (SSO)

L'accesso tramite un provider esterno è il modulo `auth_sso`. I provider sono Google, Microsoft, GitHub e LinkedIn.
Un provider funziona solo quando sono impostati il suo client ID e il suo client secret.

### 10.6.1 Configurare un provider

Per ogni provider, imposta le variabili indicate in [docs/CONFIGURATION.md](../../../CONFIGURATION.md#external-identity-providers-auth_sso):

| Provider | Client ID | Client secret |
| --- | --- | --- |
| Google | `NOCT_OAUTH_GOOGLE_CLIENT_ID` | `NOCT_OAUTH_GOOGLE_CLIENT_SECRET` |
| Microsoft | `NOCT_OAUTH_MICROSOFT_CLIENT_ID` | `NOCT_OAUTH_MICROSOFT_CLIENT_SECRET` |
| GitHub | `NOCT_OAUTH_GITHUB_CLIENT_ID` | `NOCT_OAUTH_GITHUB_CLIENT_SECRET` |
| LinkedIn | `NOCT_OAUTH_LINKEDIN_CLIENT_ID` | `NOCT_OAUTH_LINKEDIN_CLIENT_SECRET` |

Altre due variabili sono comuni a tutti i provider e restano nell'ambiente:

- `NOCT_OAUTH_REDIRECT_BASE_URL`: l'origine pubblica dell'API. Da essa si costruisce l'URI di redirect registrato presso
  ogni provider, per esempio `https://api.example.com/api/v1/auth/sso/github/callback`. Registra esattamente questo URI
  nella console di ogni provider.
- `NOCT_FRONTEND_URL`: l'origine del frontend. Dopo l'accesso l'utente torna qui.

Il client ID e il client secret si possono anche salvare dalla pagina delle impostazioni di amministrazione (sezioni
`sso_google`, `sso_microsoft`, `sso_github`, `sso_linkedin`). In questo caso il secret viene cifrato con
`NOCT_SECRETS_KEY`. L'URL base del redirect e l'URL del frontend restano solo nell'ambiente.

Un provider senza credenziali risponde `503` sulla sua rotta di accesso.

### 10.6.2 Flusso di accesso e collegamento dell'account

1. Il browser apre `GET /api/v1/auth/sso/{provider}/login`. Il backend salva un valore di state nel cookie
   `noct_sso_state` per **10 minuti**, limitato al percorso `/api/v1/auth/sso`.
2. Il provider riporta l'utente a `GET /api/v1/auth/sso/{provider}/callback`. Il backend verifica lo state, scambia il
   codice e legge le informazioni dell'utente. Ogni richiesta al provider ha un timeout di 10 secondi.
3. Il backend applica queste regole:
   - Nessun utente ha questa identità collegata e nessun utente ha questa email: viene creato un nuovo account. Lo
     username deriva dalla parte dell'email prima di `@`.
   - L'identità collegata esiste già: l'utente accede.
   - Un utente ha la stessa email e **non** ha l'MFA: l'identità viene collegata e l'utente accede.
   - Un utente ha la stessa email e l'**MFA** attiva: l'identità non viene ancora collegata. L'utente deve prima inserire
     il codice MFA. Solo dopo viene creato il collegamento.
4. Il callback risponde sempre con un redirect, mai con JSON:
   - Successo: `{frontend}/dashboard`.
   - MFA richiesta: `{frontend}/login?mfa_challenge=...&mfa_method=...`.
   - Errore: `{frontend}/login?sso_error=1`.

> **Nota:** La documentazione API indica che gli endpoint di accesso e di callback SSO non sono stati testati end to end
> con credenziali reali dei provider. Prova ogni provider con le sue credenziali reali prima di usarlo in produzione.
> LinkedIn può richiedere modifiche alla richiesta delle informazioni utente.

## 10.7 Conferma step-up

<!-- SCREENSHOT: Finestra di conferma step-up che chiede la password e il secondo fattore -->
<!-- ![Finestra di conferma step-up che chiede la password e il secondo fattore](../../images/it/10-security-1.png) -->

Lo step-up è una prova breve che il Super Admin è la persona connessa in questo momento. È richiesto per le operazioni più
sensibili, anche quando la sessione è valida.

### 10.7.1 Come funziona

1. Chiama `POST /api/v1/admin/step-up` con un corpo JSON:
   - `password`: sempre richiesta.
   - `code`: richiesto solo quando l'account ha l'MFA. Codice TOTP o codice via email.
2. Le risposte sono:
   - `200` con `step_up_token` e `expires_in: 300`.
   - `202` con `code_required: true` e il `method`, quando l'MFA è attiva e il codice manca. Con il metodo email viene
     inviato anche il codice. Ripeti la chiamata con il codice.
   - `400` con `step_up_failed`: password o codice errati. I due casi ricevono la stessa risposta.
   - `403` con `step_up_no_password`: l'account ha solo l'accesso SSO e nessuna password. Imposta una password con il
     flusso di password dimenticata.
   - `403` con `step_up_factor_unavailable`: l'account ha l'MFA ma il modulo `auth_mfa` è disattivato. Riattiva il
     modulo. Il fattore non viene mai saltato.
   - `429`: troppi tentativi (limiti in [10.4](#104-limiti-di-frequenza)).
3. Invia il token nell'header `X-Noct-Step-Up` nella richiesta protetta.

Il token è valido per **5 minuti**. Può essere usato più di una volta in quei 5 minuti. Appartiene all'utente che lo ha
richiesto. Smette di funzionare dopo un cambio di password e quando l'MFA viene attivata dopo la sua emissione.

Senza un token valido, una rotta protetta risponde `403` con `code: step_up_required`.

### 10.7.2 Operazioni protette

- Salvare o cancellare le impostazioni globali di SMTP, storage, backup e SSO (`PUT` e `DELETE` di `/admin/settings/smtp`,
  `/storage`, `/backup-s3` e `/sso/{provider}`).
- Eseguire la prova di queste impostazioni quando il corpo della richiesta contiene valori. Una prova con corpo vuoto non
  richiede token.
- Assegnare o rimuovere il ruolo Super Admin, promuovere un utente ad Amministratore, o attivare o disattivare un Super Admin.
- Disattivare il proprietario di uno spazio quando il proprietario è un Super Admin.
- Modificare la configurazione di piattaforma (`PATCH /admin/config`).
- Configurare o confermare l'MFA per un Super Admin con MFA già attiva.
- Disattivare il modulo `auth_mfa`.

L'attivazione e la disattivazione dei moduli, eccetto `auth_mfa`, **non** sono protette da step-up. Anche le impostazioni
di Turnstile non sono protette. La documentazione API indica entrambi i casi come decisioni deliberate.

### 10.7.3 Limiti noti

Questi limiti derivano dall'implementazione e dalla documentazione API. Non sono errori corretti in questa release.

- Il token di step-up è un bearer token. Chiunque lo possieda può usarlo per 5 minuti. Il logout non lo revoca.
- Un Super Admin senza MFA può registrare un fattore usando solo la sessione. Un attaccante con una sessione rubata può
  quindi escludere il proprietario. Attiva l'MFA su ogni account Super Admin per chiudere questa lacuna.
- Una conferma MFA rifiutata conta comunque nel limite MFA per account. Una sessione rubata può esaurire questo limite per
  5 minuti.
- Per il metodo email, un nuovo step-up invia un nuovo codice e invalida il codice di configurazione. Se il token di
  step-up scade tra `email/setup` e `email/confirm`, esegui di nuovo la configurazione.
- I codici via email usano l'SMTP globale. Se le impostazioni SMTP salvate non si possono leggere, lo step-up risponde
  `202`, ma nessuna email lascia il server. Ripristina con `noct-ctl settings reset smtp` (vedi [10.11](#1011-segreti-cosa-sono-e-come-proteggerli)).

## 10.8 Protezioni dell'account Super Admin

- Il bootstrap crea il primo Super Admin a partire da tre variabili. Non aggiorna mai un account esistente. Vedi
  [5.2](05-first-start.md#52-creare-il-primo-super-admin).
- Un `super_admin` con MFA attiva richiede lo step-up per ogni modifica del proprio fattore MFA.
- Un `super_admin` deve sempre inserire il codice per disattivare l'MFA.
- Un Super Admin non può essere disattivato senza step-up. Vale anche quando lo fa un altro Super Admin.
- Mantieni almeno due account Super Admin, ciascuno con MFA, così che la perdita di un fattore non blocchi la piattaforma.
  Verifica questa procedura su un'istanza di prova prima di averne bisogno.

## 10.9 Token API

I token API permettono a un programma di chiamare l'API senza una sessione del browser. Notturni ha due tipi di token.

| Tipo | Titolare | Creato da | Uso tipico |
| --- | --- | --- | --- |
| **core** | Il motore o un servizio, non una persona | `noct-ctl token create --name <nome>` sul server | Script di manutenzione, attività pianificate, servizi interni |
| **utente** | Un utente | L'utente, nella dashboard, in `/dashboard/token` | Script che lavorano sugli spazi dell'utente |

### 10.9.1 Formato e conservazione

- Un token è una stringa opaca che inizia con `noct_`. Non è un JWT.
- Il database salva solo l'hash SHA-256 del token.
- Il valore completo viene mostrato **una sola volta**, alla creazione. Conservalo in un gestore di password o in un
  secret store. Notturni non può mostrarlo di nuovo.

### 10.9.2 Creare un token core

```bash
podman compose exec -T backend noct-ctl token create --name "maintenance-script"
```

Il comando stampa il token una sola volta. Copialo subito. Il nome può avere fino a 255 caratteri e non può essere vuoto.

### 10.9.3 Creare e revocare un token utente

1. Accedi, poi apri `/dashboard/token`.
2. Crea un token. Copia il valore quando la pagina lo mostra.
3. Per revocare un token, chiama `DELETE /api/v1/tokens/{token_id}` con una credenziale valida. L'endpoint è descritto in
   [docs/API.md](../../../API.md#api-tokens-core-engine--direct-user-access).

L'API elenca anche i token in `GET /api/v1/tokens`. La creazione e la revoca dei token vengono scritte nel registro di
audit (vedi [10.13](#1013-registro-di-audit)).

### 10.9.4 Politica dei token

- Per default i token non hanno una data di scadenza. Revoca i token che non usi più.
- Tratta un token come una password. Non inserirlo in un repository, in un log o in una chat.
- Ruota un token core: crea un nuovo token, aggiorna il consumatore, poi revoca il vecchio.

## 10.10 Sicurezza del browser: CORS, CSP e header

### 10.10.1 CORS

L'API accetta chiamate dal browser tra origini diverse solo dalle origini in `NOCT_CORS_ORIGINS` (elenco separato da
virgole, default `http://localhost:3000`). L'API invia credenziali, quindi il browser invia il cookie di refresh solo a
un'origine presente in questo elenco. Includi ogni origine da cui è servito il frontend.

Per i sottodomini di ogni blog, usa `NOCT_CORS_ORIGIN_REGEX`. L'espressione regolare deve corrispondere all'origine
completa, per esempio:

```text
https://([a-z0-9-]+\.)?notturni\.example\.com
```

### 10.10.2 Content Security Policy

Il frontend imposta la Content Security Policy (CSP) per ogni richiesta. Il codice si trova in `frontend/src/proxy.ts`.
Crea un nuovo nonce casuale per ogni richiesta. La policy consente script solo con quel nonce, più gli script caricati da
uno script fidato (`strict-dynamic`), e l'origine di Cloudflare Turnstile. La policy contiene anche:

- `frame-ancestors 'none'`: il sito non può essere incorporato in un frame.
- `form-action 'self'`, `base-uri 'self'`.
- `img-src` che include `data:`, `https:` e l'origine dello storage.

La CSP non si configura con una variabile. La modifica di uno script di terze parti o di una nuova origine di immagini
richiede una modifica del codice.

### 10.10.3 Altri header

Il deployment Kubernetes imposta questi header in un `Middleware` di Traefik (`k8s/middleware-security-headers.yaml`):

| Header | Valore |
| --- | --- |
| `Strict-Transport-Security` | `max-age=31536000; includeSubDomains; preload`. Inviato solo nelle risposte TLS. |
| `X-Content-Type-Options` | `nosniff` |
| `X-Frame-Options` | `DENY` |
| `Referrer-Policy` | `strict-origin-when-cross-origin` |

Il chart Helm applica lo stesso middleware (vedi [docs/HELM.md](../../../HELM.md)).

L'API stessa aggiunge header ad alcune risposte:

- Ogni risposta sotto `/api/v1/admin/` e `/api/v1/auth/` contiene `Cache-Control: no-store`, perché può contenere segreti
  come password generate e token.
- I file serviti da `/storage/` dal backend di storage locale contengono `X-Content-Type-Options: nosniff`.

> **Attenzione:** HSTS con `includeSubDomains` e `preload` si applica a ogni sottodominio dell'host. Controlla i record DNS
> e i sottodomini prima di attivarlo su un dominio che usi per altri servizi.

## 10.11 Segreti: cosa sono e come proteggerli

### 10.11.1 Variabili dei segreti

| Variabile | Scopo | Minimo | Generata con |
| --- | --- | --- | --- |
| `NOCT_JWT_SECRET` | Firma i JWT, i codici OTP e i link firmati | 32 byte, non il segnaposto | `openssl rand -base64 48` |
| `NOCT_SECRETS_KEY` | Cifra i segreti TOTP, le credenziali di sync Git e i segreti salvati dal web | 32 caratteri | `openssl rand -base64 32` |
| `NOCT_SECRETS_SALT` | Salt facoltativo per la chiave sopra. Funziona solo insieme a `NOCT_SECRETS_KEY` | 16 caratteri | `openssl rand -base64 24` |
| `NOCT_MONITORING_TOKEN` | Bearer token per gli endpoint di monitoraggio | 32 caratteri | `openssl rand -hex 32` |
| `NOCT_REVALIDATE_SECRET` | Segreto condiviso tra l'API e l'invalidazione della cache del frontend. Deve essere identico su entrambi i lati | — | `openssl rand -base64 32` |
| `NOCT_S3_SECRET_ACCESS_KEY`, `NOCT_BACKUP_S3_SECRET_ACCESS_KEY`, password SMTP, client secret OAuth | Accesso a servizi esterni | — | Emessi dal provider |

Il backend rifiuta i valori segnaposto di `.env.example`. Un `NOCT_JWT_SECRET` o un `NOCT_MONITORING_TOKEN` troppo corti
interrompono l'avvio.

### 10.11.2 Ruolo critico di NOCT_SECRETS_KEY

- Cifra i valori salvati. Un dump del database senza la chiave non rivela i segreti TOTP, le credenziali Git né le
  password salvate dal web.
- **Perdere o cambiare la chiave rende illeggibili i segreti salvati.** Non esiste un comando di rotazione. Le sezioni
  coinvolte segnalano `secrets_unreadable`. Ripristina la chiave originale, oppure cancella la sezione e inserisci di
  nuovo il segreto.
- Conserva una copia della chiave **fuori** dal database e dal cluster. Un dump conservato accanto alla chiave non è
  protetto.
- Senza `NOCT_SECRETS_KEY`, i valori TOTP e Git usano una chiave derivata da `NOCT_JWT_SECRET`. Cambiare il segreto JWT
  rompe quindi questi valori. Imposta `NOCT_SECRETS_KEY` su ogni istanza di produzione.
- La chiave deriva anche l'hash dell'email di ogni commentatore anonimo, usato per i blocchi. La piattaforma non conserva
  l'email in chiaro dei commentatori anonimi. Cambiare la chiave fa smettere di funzionare i blocchi dei commentatori anonimi;
  i blocchi degli account registrati non sono interessati.

### 10.11.3 Segreti salvati dal web

La pagina delle impostazioni di amministrazione salva queste sezioni: SMTP, storage (S3), Turnstile, i quattro provider SSO
e la destinazione dei backup. Il salvataggio richiede `NOCT_SECRETS_KEY`. Senza di essa l'API risponde `409`.

L'API restituisce solo `password_set` o `secret_set`. Non restituisce mai il valore. Le voci di audit contengono i nomi dei
campi, non i valori. I dettagli su precedenza, step-up e controllo di cambio dello storage sono in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md#web-settings-precedence-secrets-and-operations).

Reimposta una sezione dalla riga di comando. Questo comando non richiede la chiave:

```bash
podman compose exec -T backend noct-ctl settings show
podman compose exec -T backend noct-ctl settings reset smtp
```

`settings show` elenca ogni sezione con la data di modifica e indica se contiene un segreto. Non stampa mai i valori.
`reset` riporta la sezione ai valori di ambiente e scrive l'azione di audit `platform.settings_reset`.

### 10.11.4 Rotazione di un segreto

| Segreto | Procedura |
| --- | --- |
| `NOCT_JWT_SECRET` | Cambia il valore, poi riavvia l'API e il worker. I token di accesso firmati con il valore vecchio smettono di funzionare, e il frontend ne ottiene di nuovi con il cookie di refresh. I link firmati e i codici derivati in corso smettono di funzionare. I valori TOTP e Git cifrati con la chiave derivata si rompono, a meno che non sia impostato `NOCT_SECRETS_KEY`. |
| `NOCT_SECRETS_KEY` | Non esiste un comando di rotazione. Non cambiarla su un'istanza che contiene segreti salvati dal web. Cambiarla fa smettere di funzionare anche i blocchi dei commentatori anonimi. |
| `NOCT_MONITORING_TOKEN` | Cambia il valore nell'ambiente o nel Secret Kubernetes, poi riavvia l'API, il worker e ogni scraper o Collector che lo usa. |
| `NOCT_REVALIDATE_SECRET` | Cambialo contemporaneamente su API e frontend, poi riavvia entrambi. |
| Chiavi dei provider (S3, SMTP, OAuth) | Crea la nuova chiave presso il provider, aggiorna la variabile o l'impostazione dal web, e verifica la connessione con la funzione di prova. Poi revoca la vecchia chiave presso il provider. |

Registra ogni rotazione nel registro delle modifiche. Notturni non registra le modifiche alle variabili d'ambiente.

## 10.12 Accesso al monitoraggio

Gli endpoint di monitoraggio (`/api/v1/monitor/status`, `/api/v1/monitor/metrics`) e l'endpoint `/metrics` del worker
richiedono `NOCT_MONITORING_TOKEN`. Senza il token rispondono `404`. Puoi limitare i client per indirizzo con
`NOCT_MONITORING_ALLOWED_CIDRS`. Un client che non è nell'elenco riceve `403`, anche con il token corretto.

Il limite sulle richieste fallite è di 10 errori per client in 60 secondi, e di 300 errori globali in 60 secondi.
Quando si raggiunge il limite globale, ogni client riceve `429`, compresi gli scraper legittimi. Configura un avviso su
`noct_monitor_auth_failures_total`. I dettagli sono in [12. Monitoraggio](12-monitoring.md).

`NOCT_TRUSTED_PROXIES` cambia il modo in cui viene letto l'indirizzo del client. Impostalo solo quando un reverse proxy
si trova davvero davanti all'API. Il codice considera attendibile l'header `X-Forwarded-For` non appena questa variabile
è impostata, quindi una porta dell'API raggiungibile direttamente permette a un client di inviare un indirizzo falso.

## 10.13 Registro di audit

Notturni scrive un evento di audit per ogni azione sensibile. Gli eventi includono accessi, accessi falliti, esiti dello
step-up, cambi di ruolo, modifiche ai moduli, creazione e revoca di token, modifiche alle impostazioni e richieste GDPR.

- Ogni evento salva l'ora, l'azione, il canale (Web, API o Sistema), l'attore, il bersaglio, l'alias dello spazio, l'IP del
  client e i dettagli. Gli eventi di step-up non registrano password, codici o token. Gli eventi di impostazioni registrano
  i nomi dei campi, mai i valori.
- Il Super Admin e l'Amministratore leggono gli eventi in **Registro** (`/admin/registro`). Vedi
  [6.9](06-admin-dashboard.md#69-registro-di-audit-adminregistro).
- Gli eventi più vecchi della finestra di conservazione lasciano il database. La conservazione predefinita è di **35 giorni**,
  il minimo è di **7 giorni**. La imposti in **Impostazioni piattaforma** (`/admin/impostazioni`), alla voce
  **Conservazione registro di audit (giorni)**, oppure con `NOCT_AUDIT_RETENTION_DAYS` (il pannello la mostra allora in
  sola lettura).
- Anche gli archivi contengono indirizzi IP, quindi scadono: per default **365 giorni** dopo la fine della loro settimana
  (**Conservazione archivi di audit (giorni)**, oppure `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS`; da 30 a 3650 giorni, mai meno
  del database). Il job giornaliero cancella i file scaduti; una settimana cancellata non si ripristina.
- L'archiviazione è attiva per default (`NOCT_AUDIT_ARCHIVE_ENABLED=true`). Il worker archivia in storage ogni settimana ISO
  completata prima di cancellarne gli eventi. Una settimana archiviata si ripristina con `noct-ctl audit restore <settimana>`,
  per esempio `2026w36`. I comandi di manutenzione sono in [13. Manutenzione e aggiornamenti](13-maintenance-and-upgrades.md).

Conserva l'archivio. Un registro di audit cancellato insieme al database non offre prove dopo un incidente. Per gli aspetti
GDPR e NIS2, vedi [14. GDPR e conformità](14-gdpr-and-compliance.md).

## 10.14 Checklist di sicurezza

Usa questo elenco prima di aprire l'istanza agli utenti. Ogni voce ha un link alla sezione che la spiega.

1. [ ] `NOCT_SESSION_COOKIE_SECURE=true` e TLS su ogni host pubblico ([10.3.1](#1031-impostazioni-dei-cookie)).
2. [ ] `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY`, `NOCT_MONITORING_TOKEN` e `NOCT_REVALIDATE_SECRET` sono valori casuali,
   non i segnaposto ([10.11.1](#10111-variabili-dei-segreti)).
3. [ ] Una copia di `NOCT_SECRETS_KEY` è conservata fuori dal database e dal cluster ([10.11.2](#10112-ruolo-critico-di-noct_secrets_key)).
4. [ ] `NOCT_CORS_ORIGINS` elenca esattamente le origini del frontend ([10.10.1](#10101-cors)).
5. [ ] HSTS e gli altri header sono applicati all'ingress o al reverse proxy ([10.10.3](#10103-altri-header)).
6. [ ] `NOCT_MFA_DISABLE_REQUIRES_CODE` è `true` (il default) ([10.5.3](#1053-disattivazione-di-mfa)).
7. [ ] Ogni Super Admin ha l'MFA, e presso l'istanza esistono due account Super Admin ([10.8](#108-protezioni-dellaccount-super-admin)).
8. [ ] I provider SSO sono stati provati con credenziali reali, e i loro URI di redirect corrispondono ([10.6](#106-accesso-esterno-sso)).
9. [ ] Ogni token API in uso ha un titolare e un piano di revoca ([10.9](#109-token-api)).
10. [ ] `NOCT_TRUSTED_PROXIES` è impostato solo dietro un reverse proxy reale ([10.12](#1012-accesso-al-monitoraggio)).
11. [ ] La conservazione dell'audit è impostata e l'archivio è attivo ([10.13](#1013-registro-di-audit)).
12. [ ] Gli interruttori di sviluppo `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` e `NOCT_GIT_SYNC_ALLOW_PRIVATE` sono `false`
    ([docs/CONFIGURATION.md](../../../CONFIGURATION.md#security-and-gdprnis2)).

---

Precedente: [9. Storage ed email](09-storage-and-email.md) · [Indice](../README.md) · [Successivo: 11. Backup e ripristino](11-backup-and-restore.md)
