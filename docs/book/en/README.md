# Notturni Book (English)

This is the English index of the Notturni book. It contains two manuals. Each chapter is a
separate Markdown file.

Other language: [Italiano](../it/README.md). Language home: [docs/book](../README.md).

## Manuals

| Manual | Audience | Start here |
| --- | --- | --- |
| **User Manual** | Readers, writers and blog owners who use a Notturni site from the browser. | [01. Introduction](user/01-introduction.md) |
| **Administrator Manual** | People who install, configure, moderate and operate a Notturni instance. | [01. Architecture](admin/01-architecture.md) |

The User Manual does not require any technical knowledge. The Administrator Manual assumes
that you can run commands in a terminal, that you know what PostgreSQL and S3 storage are, and
that you can read a YAML file.

## User Manual

| # | Chapter | What it covers |
| --- | --- | --- |
| 01 | [Introduction](user/01-introduction.md) | What Notturni is, platform and solo modes, roles, and a glossary of terms. |
| 02 | [Account](user/02-account.md) | Registering, signing in, password recovery, two-factor authentication, single sign-on, sessions, API tokens and reader accounts. |
| 03 | [Profile](user/03-profile.md) | Your profile page, username rules, public alias, languages, social links, the public profile and the user directory. |
| 04 | [Blogs](user/04-blogs.md) | Creating and configuring a space: name rules, limits, visibility, appearance, settings, collaborators and deletion. |
| 05 | [Writing posts](user/05-writing-posts.md) | The editor, formatting, images, mentions, notes, tags, categories, cover images, status and scheduling. |
| 06 | [Media and references](user/06-media-and-references.md) | The media library, bibliography, link collection and their public pages. |
| 07 | [Pages, publications and wiki](user/07-pages-publications-wiki.md) | Static pages, publications, wiki spaces, integrated wiki and Git export. |
| 08 | [Comments and moderation](user/08-comments-and-moderation.md) | Commenting, anonymous comments, moderation by owners, blocking and reports. |
| 09 | [Newsletter](user/09-newsletter.md) | Newsletters for blog owners and subscribers. |
| 10 | [Reading and discovery](user/10-reading-and-discovery.md) | The home feed, trends, tags, search, interests, fragments and the link map. |
| 11 | [Privacy and data](user/11-privacy-and-data.md) | Data export, account deletion, legal documents and what is public. |
| 12 | [Solo personal site](user/12-solo-personal-site.md) | The owner's view of a solo instance: root URLs, readers and community features. |
| 13 | [FAQ](user/13-faq.md) | Common questions and troubleshooting for users. |

## Administrator Manual

| # | Chapter | What it covers |
| --- | --- | --- |
| 01 | [Architecture](admin/01-architecture.md) | Components, data flow, the transactional outbox and the two deployment modes. |
| 02 | [Deployment modes](admin/02-deployment-modes.md) | Platform and solo modes, the lean profile, compose profiles and what changes per mode. |
| 03 | [Installation](admin/03-installation.md) | Podman Compose, K3s manifests and the Helm chart, with links to the install guides. |
| 04 | [Configuration](admin/04-configuration.md) | Environment variables by area, secrets and examples. |
| 05 | [First start](admin/05-first-start.md) | The first Super Admin, the setup wizard, base settings and first checks. |
| 06 | [Admin dashboard](admin/06-admin-dashboard.md) | Every `/admin/*` page, from users and blogs to settings, SEO, texts, legal pages and the audit log. |
| 07 | [Moderation](admin/07-moderation.md) | Content and comment queues, reports and the image moderation service. |
| 08 | [Modules](admin/08-modules.md) | Every module in `modules/`: purpose, enabling, settings, dependencies and effects when off. |
| 09 | [Storage and email](admin/09-storage-and-email.md) | S3, Garage, R2 and local storage, buckets, public URLs, SMTP and newsletter sending. |
| 10 | [Security](admin/10-security.md) | Authentication internals, MFA and SSO setup, step-up, API tokens, rate limits, CORS, headers, audit log and secret rotation. |
| 11 | [Backup and restore](admin/11-backup-and-restore.md) | The backup module, database dumps, bucket copies and a test restore. |
| 12 | [Monitoring](admin/12-monitoring.md) | Health endpoints, metrics, Zabbix, the observability profile, logs and the dead-letter queue. |
| 13 | [Maintenance and upgrades](admin/13-maintenance-and-upgrades.md) | `noct-ctl` commands, migrations, upgrades and the versioning policy. |
| 14 | [GDPR and compliance](admin/14-gdpr-and-compliance.md) | GDPR features, retention, export and erasure jobs, legal documents, NIS2 notes and the audit trail. |
| 15 | [Federation and directory](admin/15-federation-and-directory.md) | The federation and directory modules, linking instances and the rules for each mode. |
| 16 | [Troubleshooting](admin/16-troubleshooting.md) | Common problems and their fixes. |

## How to read this book

- Read the User Manual in order the first time. Later chapters use terms defined in
  chapter 01.
- Each chapter starts with a short introduction and, for long chapters, a local table of
  contents. Use the **Previous**, **Index** and **Next** links at the end of each chapter.
- Use the search function of your browser or your Git hosting to find a menu label, an
  environment variable or an endpoint.

## Conventions

- **UI labels** are quoted as the interface shows them, in **bold**. Labels come from the
  English interface catalog.
- **Routes** are written as the frontend defines them, for example `/dashboard/profile`.
  Route names are in Italian in both languages.
- **Mode markers.** A feature that works in one mode only is marked **Platform mode only** or
  **Solo mode only**. The mode is set by `NOCT_DEPLOYMENT_MODE`.
- **Module markers.** A feature that needs an optional module is marked **Requires the
  `<module>` module**. Administrators enable modules. See
  [Modules](admin/08-modules.md).
- **Callouts** use the following forms:

  > **Note:** additional information.

  > **Warning:** a risk of data loss, lockout or a security problem.

  > **Tip:** a shortcut or a good practice.

- **Procedures** are numbered lists. Each step names the control you use.
- **Screenshots** are marked with HTML comments, for example
  `<!-- SCREENSHOT: ... -->`. They are added later by the maintainers. In a rendered view,
  you do not see these markers.
- **Reference tables.** The Administrator Manual links to the complete reference files in
  `docs/` (for example `docs/CONFIGURATION.md`) instead of copying every value.
