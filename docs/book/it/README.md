# Libro di Notturni (italiano)

Questo è l'indice italiano del libro di Notturni. Contiene due manuali. Ogni capitolo è un
file Markdown separato.

Altra lingua: [English](../en/README.md). Pagina di partenza: [docs/book](../README.md).

## Manuali

| Manuale | Destinatari | Inizia da |
| --- | --- | --- |
| **Manuale utente** | Lettori, autori e proprietari di blog che usano un sito Notturni dal browser. | [01. Introduzione](user/01-introduction.md) |
| **Manuale amministratore** | Persone che installano, configurano, moderano e gestiscono un'istanza Notturni. | [01. Architettura](admin/01-architecture.md) |

Il Manuale utente non richiede alcuna conoscenza tecnica. Il Manuale amministratore presuppone
che tu sappia eseguire comandi in un terminale, che tu sappia cosa sono PostgreSQL e lo storage
S3 e che tu sappia leggere un file YAML.

## Manuale utente

| # | Capitolo | Contenuto |
| --- | --- | --- |
| 01 | [Introduzione](user/01-introduction.md) | Cos'è Notturni, modalità piattaforma e solo, ruoli e un glossario dei termini. |
| 02 | [Account](user/02-account.md) | Registrazione, accesso, recupero della password, autenticazione a due fattori, single sign-on, sessioni, token API e account lettore. |
| 03 | [Profilo](user/03-profile.md) | La pagina del tuo profilo, regole per il nome utente, alias pubblico, lingue, link social, profilo pubblico e directory degli utenti. |
| 04 | [Blog](user/04-blogs.md) | Creazione e configurazione di uno spazio: regole per il nome, limiti, visibilità, aspetto, impostazioni, collaboratori ed eliminazione. |
| 05 | [Scrivere post](user/05-writing-posts.md) | L'editor, la formattazione, le immagini, le menzioni, le note, i tag, le categorie, le immagini di copertina, lo stato e la pianificazione. |
| 06 | [Media e riferimenti](user/06-media-and-references.md) | La libreria dei media, la bibliografia, la raccolta di link e le relative pagine pubbliche. |
| 07 | [Pagine, pubblicazioni e wiki](user/07-pages-publications-wiki.md) | Pagine statiche, pubblicazioni, spazi wiki, wiki integrata ed esportazione Git. |
| 08 | [Commenti e moderazione](user/08-comments-and-moderation.md) | Commentare, commenti anonimi, moderazione da parte dei proprietari, blocchi e segnalazioni. |
| 09 | [Newsletter](user/09-newsletter.md) | Newsletter per i proprietari dei blog e per gli iscritti. |
| 10 | [Lettura e scoperta](user/10-reading-and-discovery.md) | Il feed della home, le tendenze, i tag, la ricerca, gli interessi, i frammenti e la mappa dei link. |
| 11 | [Privacy e dati](user/11-privacy-and-data.md) | Esportazione dei dati, eliminazione dell'account, documenti legali e cosa è pubblico. |
| 12 | [Sito personale solo](user/12-solo-personal-site.md) | La vista del proprietario di un'istanza solo: URL radice, lettori e funzioni di comunità. |
| 13 | [FAQ](user/13-faq.md) | Domande frequenti e risoluzione dei problemi per gli utenti. |

## Manuale amministratore

| # | Capitolo | Contenuto |
| --- | --- | --- |
| 01 | [Architettura](admin/01-architecture.md) | Componenti, flusso dei dati, outbox transazionale e le due modalità di distribuzione. |
| 02 | [Modalità di distribuzione](admin/02-deployment-modes.md) | Modalità piattaforma e solo, profilo lean, profili di compose e cosa cambia per modalità. |
| 03 | [Installazione](admin/03-installation.md) | Podman Compose, manifest K3s e il chart Helm, con link alle guide di installazione. |
| 04 | [Configurazione](admin/04-configuration.md) | Variabili d'ambiente per area, segreti ed esempi. |
| 05 | [Primo avvio](admin/05-first-start.md) | Il primo Super Admin, la procedura guidata di setup, le impostazioni di base e i primi controlli. |
| 06 | [Pannello di amministrazione](admin/06-admin-dashboard.md) | Ogni pagina `/admin/*`, dagli utenti e dai blog alle impostazioni, SEO, testi, pagine legali e log di audit. |
| 07 | [Moderazione](admin/07-moderation.md) | Code di contenuti e commenti, segnalazioni e servizio di moderazione delle immagini. |
| 08 | [Moduli](admin/08-modules.md) | Ogni modulo in `modules/`: scopo, attivazione, impostazioni, dipendenze ed effetti quando è disattivato. |
| 09 | [Storage ed email](admin/09-storage-and-email.md) | Storage S3, Garage, R2 e locale, bucket, URL pubblici, SMTP e invio delle newsletter. |
| 10 | [Sicurezza](admin/10-security.md) | Dettagli dell'autenticazione, configurazione di MFA e SSO, step-up, token API, rate limit, CORS, header, log di audit e rotazione dei segreti. |
| 11 | [Backup e ripristino](admin/11-backup-and-restore.md) | Il modulo di backup, i dump del database, le copie dei bucket e un ripristino di prova. |
| 12 | [Monitoraggio](admin/12-monitoring.md) | Endpoint di health, metriche, Zabbix, profilo di osservabilità, log e coda dead-letter. |
| 13 | [Manutenzione e aggiornamenti](admin/13-maintenance-and-upgrades.md) | Comandi `noct-ctl`, migrazioni, aggiornamenti e politica di versionamento. |
| 14 | [GDPR e conformità](admin/14-gdpr-and-compliance.md) | Funzioni GDPR, conservazione, job di esportazione ed eliminazione, documenti legali, note NIS2 e traccia di audit. |
| 15 | [Federazione e directory](admin/15-federation-and-directory.md) | I moduli di federazione e directory, il collegamento tra istanze e le regole per ogni modalità. |
| 16 | [Risoluzione dei problemi](admin/16-troubleshooting.md) | Problemi comuni e relative soluzioni. |

## Come leggere questo libro

- Leggi il Manuale utente in ordine la prima volta. I capitoli successivi usano termini
  definiti nel capitolo 01.
- Ogni capitolo inizia con una breve introduzione e, per i capitoli lunghi, con un indice
  locale. Usa i link **Precedente**, **Indice** e **Successivo** alla fine di ogni capitolo.
- Usa la funzione di ricerca del browser o del tuo host Git per trovare un'etichetta di menu,
  una variabile d'ambiente o un endpoint.

## Convenzioni

- Le **etichette dell'interfaccia** sono riportate come le mostra l'interfaccia, in **grassetto**.
  Le etichette provengono dal catalogo dell'interfaccia italiana.
- I **percorsi** sono scritti come li definisce il frontend, per esempio `/dashboard/profile`.
  I nomi dei percorsi sono in italiano in entrambe le lingue.
- **Marcatori di modalità.** Una funzione che funziona in una sola modalità è marcata
  **Solo in modalità piattaforma** o **Solo in modalità solo**. La modalità è impostata da
  `NOCT_DEPLOYMENT_MODE`.
- **Marcatori di modulo.** Una funzione che richiede un modulo opzionale è marcata
  **Richiede il modulo `<modulo>`**. Gli amministratori attivano i moduli. Vedi
  [Moduli](admin/08-modules.md).
- **Riquadri di avviso** usano le forme seguenti:

  > **Nota:** informazione aggiuntiva.

  > **Attenzione:** un rischio di perdita di dati, blocco dell'accesso o problema di sicurezza.

  > **Suggerimento:** una scorciatoia o una buona pratica.

- Le **procedure** sono elenchi numerati. Ogni passo indica il controllo da usare.
- Gli **screenshot** sono marcati con commenti HTML, per esempio
  `<!-- SCREENSHOT: ... -->`. Saranno aggiunti in seguito dai manutentori. In una vista
  renderizzata, questi marcatori non sono visibili.
- **Tabelle di riferimento.** Il Manuale amministratore rinvia ai file di riferimento completi
  in `docs/` (per esempio `docs/CONFIGURATION.md`) invece di copiare ogni valore.
