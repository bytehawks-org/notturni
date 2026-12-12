# Module matrix

This page lists all the modules of Notturni: the core modules and the optional modules, what each one does, and how they
depend on each other. It also lists what each module adds: routes, tables, jobs, variables and screens. It is the
reference to use when you switch a module on or off, plan a release, or add a new module.

- How to switch modules on and off (environment, Helm, web UI, precedence):
  [CONFIGURATION.md](CONFIGURATION.md#modules-fixed-by-the-operator) and the admin book, chapter
  [Modules](book/en/admin/08-modules.md).
- Variables per module: [PARAMETERS.md](PARAMETERS.md).
- Release priority of each module: [RELEASE_PLAN.md](RELEASE_PLAN.md).

Data as of version **0.3.28**: 39 modules (10 core, 29 optional), 359 routes, 95 tables. The `sandbox` module is a
test bench: it is compiled only in the tests and is not part of these counts.

## Contents

1. [Concepts](#1-concepts)
2. [Core modules](#2-core-modules)
3. [Optional modules](#3-optional-modules)
4. [Dependencies](#4-dependencies)
5. [Soft integrations between modules](#5-soft-integrations-between-modules)
6. [Infrastructure needed by the modules](#6-infrastructure-needed-by-the-modules)
7. [Screens hidden when a module is off](#7-screens-hidden-when-a-module-is-off)
8. [Behavior in solo mode](#8-behavior-in-solo-mode)
9. [How to update this page](#9-how-to-update-this-page)

## 1. Concepts

| Term | Meaning |
| --- | --- |
| Core module | `kind = "core"` in `module.toml`. Always on. It cannot be switched off and it cannot be put in `NOCT_MODULES_DISABLED` (the start-up fails). |
| Optional module | `kind = "optional"`. It can be switched on and off at runtime, without a restart. Its tables stay in the database when it is off. |
| `default_enabled` | State of an optional module at the first installation when `NOCT_MODULES` is not set. |
| `requires` | Hard dependency, declared in `module.toml`. A module can be on only if all the modules it requires are on. `noct-ctl validate` checks the graph (no cycles, no unknown names). |
| Soft integration | A module reads data of another module **only if** that module is on (`module_enabled(...)` or `to_regclass(...)`). There is no `requires`: each module works without the other. See [§5](#5-soft-integrations-between-modules). |
| Locked module | Module fixed by the operator with `NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED` (Helm: `modulesEnabled` / `modulesDisabled`). The environment wins over the web UI. |

State sources, from the weakest to the strongest:

```mermaid
flowchart LR
  A["default_enabled<br/>(module.toml)"] --> B["NOCT_MODULES<br/>(first install only)"]
  B --> C["web UI /admin/moduli<br/>(table noct_modules)"]
  C --> D["NOCT_MODULES_ENABLED / _DISABLED<br/>(every start, locked)"]
```

## 2. Core modules

The core modules are Rust crates in `crates/`. They form the minimum platform: users, Spaces, posts, media, sign-in,
administration.

| Module | Crate | Requires | Routes | Tables | Jobs (schedule) | Purpose |
| --- | --- | --- | ---: | ---: | --- | --- |
| `users` | `noct-users` | — | 0 | 1 | — | User entity. |
| `events` | `noct-events` | — | 0 | 2 | — | Transactional outbox and schedules (events and jobs written with the domain data). |
| `platform` | `noct-platform` | users | 3 | 5 | — | Platform settings (one row), module state (`noct_modules`, `noct_module_state`), site texts, instance settings, public `/config`. |
| `audit` | `noct-audit` | events, platform | 0 | 2 | `maintenance` (1d) | Append-only audit log of sensitive actions; retention and weekly archive. |
| `blogs` | `noct-blogs` | users, audit, platform, events | 20 | 4 | `purge_deleted` (1d) | Spaces (blogs, wikis, docs), collaborators, invitations, life cycle, presentation. |
| `auth` | `noct-auth` | users, events, audit, platform, blogs | 16 | 4 | `send_password_reset`, `send_reader_signup`, `purge_reader_signups` (15m) | Registration, login, sessions (JWT and refresh rotation), password reset, API tokens, reader accounts. |
| `posts` | `noct-posts` | users, blogs, events | 25 | 5 | — | Posts: drafts, review, publication and scheduling, translations, tags, cited media and links, SEO. |
| `media` | `noct-media` | users, blogs, posts, platform, audit | 14 | 1 | `relocate` (1h) | Images: upload, library, cover and favicon, quota per Space, WebP variants. |
| `profiles` | `noct-profiles` | users, blogs, posts, media, audit, events | 14 | 3 | `send_email_change_code` | User profile, avatar, social links, email change, user directory. |
| `admin` | `noct-admin` | users, audit, platform, blogs, posts, auth | 36 | 0 | — | Administration: overview, users, Spaces, posts, audit, settings, module toggles, infrastructure panel. |

Core layering (an arrow means "requires"):

```mermaid
flowchart BT
  events; users
  platform --> users
  audit --> events & platform
  blogs --> users & audit & platform & events
  auth --> users & events & audit & platform & blogs
  posts --> users & blogs & events
  media --> users & blogs & posts & platform & audit
  profiles --> users & blogs & posts & media & audit & events
  admin --> users & audit & platform & blogs & posts & auth
```

## 3. Optional modules

Columns:

- **Def.**: `default_enabled` (✅ on, ⬜ off).
- **Requires (core)**: hard dependencies on core modules. They are always on, so they never block a toggle.
- **Requires (opt.)** and **Required by (opt.)**: hard dependencies between optional modules. They decide the locks (see [§4](#4-dependencies)).
- **R / T**: routes / tables.

| Module | Def. | Requires (core) | Requires (opt.) | Required by (opt.) | R | T | Jobs (schedule) | Purpose |
| --- | :---: | --- | --- | --- | ---: | ---: | --- | --- |
| `auth_mfa` | ✅ | users, audit, auth | — | — | 6 | 2 | `send_mfa_email` | Two-factor authentication: TOTP app or email code. |
| `auth_sso` | ✅ | users, audit, auth | — | — | 2 | 2 | — | Sign-in with Google, Microsoft, GitHub, LinkedIn (OAuth2/OIDC with PKCE). |
| `backup` | ✅ | users, blogs, posts, events | — | — | 0 | 0 | `run` (1d) | Markdown of each published post to storage; daily Postgres dump and bucket mirror to an external S3. |
| `branding` | ✅ | users, audit, platform, media | — | — | 7 | 2 | — | Portal identity and SEO: icon, favicon, sharing image, titles, search engine verification, meta tags. |
| `comments` | ✅ | users, blogs, posts, audit | — | — | 13 | 6 | — | Comments: registered and anonymous (captcha) authors, replies, reports, blocked authors, mode per Space and per post. |
| `custom_domains` | ✅ | users, profiles, blogs, audit | — | — | 10 | 2 | `tls` (1m) | Personal domains verified by DNS TXT: user seal and Space served on its own domain (Ingress/TLS reconciler on Kubernetes). |
| `custom_fields` | ✅ | users, blogs, posts, audit | — | — | 5 | 2 | — | Typed custom fields per Space, filled in each post. |
| `directory` | ⬜ | — | **federation** | — | 4 | 2 | `snapshot` (5m), `housekeeping` (5m) | Directory authority: registers instances and publishes a signed snapshot. Platform mode only. |
| `discovery` | ✅ | users, blogs, posts | — | — | 18 | 4 | — | Portal feed, trends, global search, Space directory, follows, Space overview, reads, mentions. |
| `export` | ✅ | users, blogs, posts, media, audit, events | — | — | 4 | 1 | `run`, `purge` (1h) | ZIP export of a Space: WordPress, Ghost, Drupal, Joomla, XML, JSON, CSV. |
| `federation` | ⬜ | users, blogs, posts, audit, platform, events | — | **directory** | 30 | 9 | `reconcile` (5m), `keys_maintenance` (1d), `directory_sync` (15m) | Federation between Notturni instances: Ed25519 instance keys, links, federated search, directory replica. |
| `fragments` | ✅ | users, blogs, posts | — | — | 4 | 1 | — | Text fragments saved by readers on a published post. |
| `gdpr` | ✅ | users, audit | — | — | 7 | 2 | `retry_objects` (5m) | GDPR rights: data export (art. 20), erasure by anonymization (art. 17), request queue with legal deadline. |
| `git_sync` | ✅ | users, blogs, posts, audit, events | — | — | 7 | 2 | `dispatch` (1h), `run` | Export of the texts of a Space to a Git branch (HTTPS token or SSH deploy key). |
| `graph` | ✅ | users, blogs, posts | — | — | 2 | 0 | — | Link map: graph of posts, Spaces, tags, categories and links, computed by Postgres. |
| `image_moderation` | ✅ | media, platform | — | — | 0 | 0 | — | Classification of uploaded images with the `moderation/` service; fail open. |
| `import` | ✅ | users, blogs, posts, media, audit, events | — | — | 4 | 1 | `run` | Import from WordPress, Ghost, Drupal, Joomla, XML, JSON, CSV with field mapping. |
| `interests` | ✅ | — | — | — | 1 | 1 | — | Public list of interests, chosen in the profile, used as a filter in the user directory. |
| `layouts` | ✅ | users, blogs, audit | — | — | 9 | 2 | — | Visual builder: block layouts for the pages of Spaces and of the platform, newsletter frame, live preview. |
| `legal` | ✅ | users, audit, platform, blogs | **pages** | — | 9 | 2 | — | Privacy notice and cookie policy from multilingual templates that follow the active features. |
| `link_preview` | ✅ | — | — | — | 1 | 1 | — | Open Graph preview of links (server-side fetch, SSRF protected). |
| `newsletter` | ✅ | users, blogs, posts, events, audit | — | — | 26 | 7 | `send_confirmation`, `send_campaign`, `dispatch_due` (1m) | Newsletter of Spaces and platform digest: double opt-in, campaigns, notification of new posts, SMTP per Space. |
| `notes` | ✅ | users, blogs, posts | — | — | 10 | 2 | — | Footnotes, notes library per Space (BibTeX, duplicates, merge), bibliographies. |
| `pages` | ✅ | users, blogs, audit | — | **legal** | 14 | 3 | — | Static pages of the site (administrators) and of the Spaces that enable them. |
| `publications` | ✅ | blogs, posts | — | — | 7 | 2 | — | Publications: collections of posts as ordered chapters, public index. |
| `reports` | ✅ | users, blogs, posts, audit | — | — | 4 | 1 | — | Reports of Spaces and posts by registered readers. |
| `snippets` | ✅ | users, blogs, posts, audit | — | — | 10 | 2 | — | Short-tags `[[noct:name]]` in posts, pages and newsletters; sandboxed template engine. |
| `taxonomy` | ✅ | blogs, posts | — | — | 4 | 2 | — | Post categories per Space. |
| `wiki` | ✅ | users, blogs, posts, audit | — | — | 13 | 5 | — | Wiki and documentation Spaces: page tree, `[[page]]` links with backlinks, revisions with diff, doc versions. |

## 4. Dependencies

Only two hard dependencies exist between optional modules. All the other `requires` point to core modules, which are
always on.

```mermaid
flowchart LR
  legal -->|requires| pages
  directory -->|requires| federation
```

Effect on toggles and locks:

| Action | Effect |
| --- | --- |
| Web UI: switch `pages` off while `legal` is on | Refused (409): switch `legal` off first. |
| Web UI: switch `legal` on while `pages` is off | Refused (409): switch `pages` on first. |
| `NOCT_MODULES_ENABLED=legal` | `legal` **and** `pages` are switched on and locked. |
| `NOCT_MODULES_DISABLED=pages` | `pages` **and** `legal` are switched off and locked. |
| `NOCT_MODULES_ENABLED=directory` | `directory` **and** `federation` are switched on and locked. |
| `NOCT_MODULES_DISABLED=federation` | `federation` **and** `directory` are switched off and locked. |
| `NOCT_MODULES_ENABLED=legal` + `NOCT_MODULES_DISABLED=pages` | Conflict: the backend does not start. |

The closure is computed by `noct_core::locked_modules` (`crates/noct-core/src/catalog.rs`).

## 5. Soft integrations between modules

A soft integration does not block a toggle. When the other module is off, the feature is skipped, never an error.
The module matrix test (`bins/noct-api/tests/module_matrix.rs`) checks that no route answers 5xx when any optional
module is off.

| Module (reader) | Reads from | What changes when the other module is off |
| --- | --- | --- |
| `posts` (core, SEO) | `branding`, `pages`, `publications` | Sitemap and SEO data without portal branding, pages or publications. |
| `blogs` (core) | `branding` | Site name from the configuration instead of the branding table. |
| `media` (core) | `image_moderation` | No automatic classification of uploaded images. |
| `profiles` (core) | `discovery`, `interests` | No follower count or sorting in the user directory; no interests offered in the profile. |
| `admin` (core) | `auth_sso`, `backup`, `comments`, `reports` | The matching counters and settings are hidden in the overview. |
| `discovery` | `comments`, `taxonomy` | No comment counters; no category filter. |
| `graph` | `taxonomy`, `wiki` | No category nodes; no `[[page]]` edges. |
| `snippets` | `taxonomy`, `custom_fields` | The snippets that list categories or custom fields render empty. |
| `layouts` | `snippets`, `taxonomy` | Snippets in layout texts stay literal; no category pages. |
| `pages` | `snippets` | Snippets in pages stay literal. |
| `newsletter` | `snippets` | Snippets in newsletters stay literal. |
| `import` | `custom_fields`, `taxonomy` | Custom fields and categories in the source file are ignored. |
| `export` | `custom_fields`, `taxonomy` | Table check, not module state: the archive keeps the custom fields and categories already saved, also when the module is off now (no data loss in an export). It has none if the module was never on. |
| `git_sync` | `wiki` | Table check, not module state: the page tree is exported if the `wiki` tables exist; with no tables, a flat list. |
| `legal` | `federation`, `newsletter` | The privacy notice leaves out the sections about federation and newsletters. |
| `federation` | `directory` | The instance does not act as directory authority. |

## 6. Infrastructure needed by the modules

A module that needs a service it does not find stays on, but the feature that needs the service does nothing or
answers with a clear error. Variables: [PARAMETERS.md](PARAMETERS.md).

| Module | Needs | Without it |
| --- | --- | --- |
| `image_moderation` | `moderation/` service (`NOCT_MODERATION_SERVICE_URL`) | Fail open: images are accepted without classification. The solo profile removes the module from the list. |
| `newsletter`, `auth_mfa` (email code), `auth` (password reset, reader sign-up), `profiles` (email change), `gdpr` (notices) | SMTP (`NOCT_SMTP_*`, or SMTP per Space for the newsletter) | No email is sent; the reset is done with `noct-ctl`. |
| `comments` (anonymous authors), `auth` (reader sign-up) | Captcha (`NOCT_TURNSTILE_*`) | Anonymous comments and reader sign-up stay closed. |
| `auth_sso` | OAuth client per provider (`NOCT_OAUTH_*`) | The provider is not offered. |
| `backup` (infrastructure backup) | External S3 (`NOCT_BACKUP_S3_*`) | Only the Markdown copy of the posts in the main storage. |
| `custom_domains` | DNS resolution (`NOCT_DNS_*`); on Kubernetes cert-manager and RBAC (`NOCT_CUSTOM_DOMAINS_K8S_*`) | Domains are verified but not served with TLS. |
| `git_sync` | `git` and `ssh` binaries in the image | Synchronization fails with an error in the Space. |
| `federation` | `NOCT_SECRETS_KEY` (instance key), outbound HTTPS | The module does not start its key; the admin page shows the error. |
| `directory` | Platform mode, `federation` | Inactive in solo. |
| All modules with jobs | Worker: inline in solo; separate with NATS in platform | — |

## 7. Screens hidden when a module is off

The frontend reads the list of active optional modules from `GET /api/v1/config` (`modules` field). Hooks
`useModule(name)` / `useModules()` (client) and `isModuleActive(name)` / `getActiveModules()` (server). When the list
is unknown, nothing is hidden.

| Module | Admin (`/admin`) | Dashboard (`/dashboard`) | Space tabs | Public pages (404 when off) |
| --- | --- | --- | --- | --- |
| `pages` | Pagine | — | Pagine | `/[space]/pagina/[slug]`, `/p/[slug]` |
| `comments` | Moderazione commenti | — | Commenti | — |
| `legal` | Legale | — | — | — |
| `layouts` | Impaginazione | — | Layout | — |
| `custom_domains` | Domini | — | domain in Settings (platform only) | — |
| `snippets` | Snippet | — | Snippet | — |
| `newsletter` | Newsletter | — | Newsletter | — |
| `git_sync` | Git sync | — | Git | — |
| `federation` | Federazione | — | — | — |
| `gdpr` | GDPR | — | — | — |
| `publications` | — | Pubblicazioni | Pubblicazioni | `/[space]/pub`, `/[space]/pub/[name]` |
| `notes` | — | Bibliografia | Note | `/[space]/bibliografia` |
| `graph` | — | Mappa | — | `/[space]/mappa` |
| `fragments` | — | Frammenti | — | — |
| `discovery` | — | — | Panoramica | — |
| `wiki` | — | — | Indice | `/[space]/wiki` |
| `custom_fields` | — | — | Campi | — |
| `import` / `export` | — | — | Importa / Esporta | — |

The public header of a Space also hides the links to wiki, publications, bibliography and map.

## 8. Behavior in solo mode

| Module | Solo behavior |
| --- | --- |
| `interests` | Always off in solo (`OFF_IN_SOLO`): not listed in `/config`, not offered in the profile. |
| `fragments` | Routes answer 404 (GDPR export and erasure unchanged). |
| `directory` | Never acts as authority. |
| `federation` | Works; the instance is a "solo" peer with its own link limit (`NOCT_FEDERATION_MAX_SOLO_LINKS`); no directory replica. |
| `custom_domains` | Space domains are not served (only the user seal). The Space domain field is hidden. |
| `newsletter` | The SMTP of the owner is always allowed. |
| `legal` | The text covers the solo case (owner as controller, reader accounts when enabled). |
| `image_moderation` | Removed from the default solo list (no moderation service). |

## 9. How to update this page

Update this page in the same change that adds a module, changes a `requires`, or adds a cross-module read.

1. Counts and dependencies: `cargo run -q -p noct-ctl -- modules` (columns `kind`, `rotte`, `tabelle`, `requires`).
   Totals: `cargo run -q -p noct-ctl -- validate`.
2. Jobs and schedules: the `[jobs.*]` sections of each `module.toml`.
3. Soft integrations:
   `grep -rnE 'module_enabled\("|to_regclass\(' crates modules --include=*.rs`.
4. Screens: `ADMIN_ITEM_MODULES` (`frontend/src/app/admin/layout.tsx`), `DASHBOARD_ITEM_MODULES`
   (`frontend/src/app/dashboard/layout.tsx`), `TAB_MODULES` (`frontend/src/app/dashboard/blogs/[slug]/page.tsx`) and
   the `isModuleActive` guards in `frontend/src/app`.
5. Add the module to the matrix test (`bins/noct-api/tests/module_matrix.rs`) if it adds public or Space routes.
6. Update the version line at the top of the page.
