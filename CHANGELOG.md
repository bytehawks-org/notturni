# Changelog

All notable changes, grouped by the date of the commit. Entries are reconstructed from the Git history (2026-08-30 to 2026-10-25) and summarize themes; see the commit log for the full detail. Dates are ISO 8601.

Two phases shape the history:

- **Python v1** (2026-08-30 to 2026-09-20): FastAPI backend, Next.js frontend, Podman and K3s deployment.
- **Rust rewrite** (2026-10-22 onward): backend and workers rewritten in Rust; the Python code was removed on 2026-10-24.

For the product roadmap and status of each feature, see [ROADMAP.md](ROADMAP.md). For backend details, see [docs/BACKEND.md](docs/BACKEND.md).

## 2026-12-13 (0.3.32)

### Added
- Post preview before publishing: in the editor **Preview ↗** now shows for drafts, posts in review and scheduled posts. It opens `/anteprima/{token}`, the page a reader will see with a bar that tells the status, without comments, sharing, reports and read counts (`noindex`, `no-referrer`). The token comes from `POST /posts/{id}/preview` (who can write in the Space) and is valid 2 hours; `GET /post-previews/{token}` is public, so the link can be sent to a reviewer without an account (`crates/noct-posts/src/preview.rs`, HMAC signature with a key of its own, no table).

### Changed
- Editor: for a published post the header link is now **View ↗** instead of **Preview ↗**, and it opens in a new tab.

## 2026-12-13 (0.3.31)

### Changed
- Editor, code blocks: the language, the line numbers and a new **Copy** button are now in a bar inside each code block (`components/editor/CodeBlockNodeView.tsx`), no longer in the toolbar. The language field suggests common names (`bash`, `sql`, `python`, …) and stays free text; it is saved on Enter or when the field loses focus. In the line-number mode the editor shows the numbers in a gutter, as the public page does.

### Fixed
- Editor, code blocks: the language field in the toolbar updated the block and gave the focus back to the editor on every key, so a name like `bash` could not be typed.

### Added
- Public pages: inline code (`` `...` ``) has a small copy button, shown on hover or keyboard focus; not inside links and headings (`lib/markdown.ts::injectCopyButtons`, `CodeCopyProvider`).

## 2026-12-13 (0.3.30)

### Fixed
- Editor, code blocks: Tab moved the focus out of the editor and the text typed next was lost; inside a code block Tab now indents by two spaces and Shift+Tab removes the indentation. The **Diagram (Mermaid)** button inserted the block over the selected text, replacing it; it now inserts after the current block (an empty paragraph is replaced).

### Added
- Mermaid diagrams: in the editor, the **Diagram (Mermaid)** button inserts a `mermaid` code block with a sample; while the cursor is in the block a live preview shows the diagram or the syntax error. Public pages draw the diagram client-side (`mermaid` 12.4.1, MIT, loaded only on pages with a diagram, `securityLevel: "strict"`), in the light or dark theme of the reader; without JavaScript, in newsletters and in feeds the source stays a code block.
- Image galleries: the editor block of a gallery with two or more images offers **Display: Grid | Carousel**. The carousel (```` ```gallery carousel ````) shows one whole image at a time with CSS scroll-snap (swipe, scroll, arrow keys), previous/next buttons and a counter (`components/blog/CarouselProvider.tsx`), the lightbox and the blur of sensitive images. The backend accepts the new info string with the same 10-image limit (`noct_markdown::is_gallery_fence`, `validate_galleries`); newsletters, feeds and exports list the images as before.
- `/admin/moduli`: section **Experimental features** (`wiki`, `docs`), read-only. A feature that is off is dimmed and says how to switch it on (`NOCT_EXPERIMENTAL_FEATURES`, Helm `site.experimentalFeatures`, restart of backend and worker). Before, an admin saw the `wiki` module on but could create only blogs, with no hint why.

## 2026-12-12 (0.3.29)

### Changed
- Space dashboard: the menu groups its tabs so that it fits without a scroll bar. **Contenuti** (posts, outline, pages), **Aspetto** (theme and layout; the "Home" tab is now "Layout") and **Backup** (import, export, Git) show a second row with the tabs of the group. The `?tab=` values do not change, so the existing links keep working.
- The **Pagine** tab shows only when the Space turns on its static pages in the settings.
- Admin: every page shares one centered body, as wide as "Tutti gli spazi" (`max-w-6xl`). Before, some pages (privacy, modules, domains, Git, SEO…) were left-aligned and narrower.

### Fixed
- CI: on the first push of a branch, when `develop` already pointed to the same commit, the diff was empty and every job was skipped while the run showed green. With no base to compare with, `ci.yml` now checks every area.
- Space overview: the title of the "to do" card showed the translation key `Overview.attention`.
- Documentation: ROADMAP tables broken by blank lines inside them (their rows were shown as plain text); placeholders such as `<slug>` and `<nome>` in the book were dropped by the Markdown renderer and are now escaped; the book follows the new Space menu.

## 2026-12-12 (0.3.28)

### Fixed
- Infrastructure backup with a Unix-socket database URL (`postgres://u@%2Fvar%2Frun%2Fpostgresql/db` or `?host=/run/postgresql`): the socket directory reaches `pg_dump` as a plain path. Before, `pg_dump` got the percent-encoded host and failed.
- Tests `web_settings` (`the_supervisor_swaps_the_router…`, `a_job_published_after_a_settings_reload…`): they read a probe file from the content bucket, which `/storage` serves only for media of public Spaces (since 0.3.13), so the answer was always 404. They now use the avatars bucket. CI did not show the failure before: `cargo test` stopped at the first failing test binary.
- Frontend: `markdown-it` 15.0.1 → 15.0.3 (high severity advisories GHSA-r7fv-28h4-cvq7, GHSA-vfgh-jcmw-g37q, GHSA-gfr2-rv44-r23c). `npm audit --omit=dev` reports 0 vulnerabilities.

### Changed (CI)
- `ci.yml` starts only the jobs of the changed areas (`.github/scripts/ci-changes.sh`: Rust, frontend, Helm, dependencies). Pushes that change only Markdown, `docs/`, `monitoring/` or `observability/` do not run it.
- The PostgreSQL 16/17/18 matrix runs only when a component version changes (Rust toolchain, Node/Next/React/TypeScript, PostgreSQL, NATS, Redis, Garage, sqlx/async-nats/S3 clients), weekly and on release; otherwise PostgreSQL 16 only.
- Manifests, migrations (`plan`, `apply`, `verify`), OpenAPI and the Rust chart tests run in the test job and share its build; the `helm` job keeps `lint` and `template`.
- `cargo test --workspace --no-fail-fast`: a failing binary no longer hides the next ones.
- Dependencies: prebuilt `cargo-deny` with RustSec advisories replaces `rustsec/audit-check` (which compiled `cargo-audit` at every run and printed yanked-crate warnings of its own lockfile); `npm audit --omit=dev --audit-level=high` added. `deny.toml`: `[advisories]` with one documented ignore (RUSTSEC-2026-0620, nightly-only code), no warnings for unused allowed licenses or duplicate versions.
- New final job `CI completata`: the only check to require in branch protection.
- New `weekly.yml` (Monday 02:37 UTC, on `develop`): full CI, CodeQL and SBOM of sources and images. `develop.yml` keeps the source SBOM, images and chart; CodeQL leaves the develop pipeline.

## 2026-12-12 (documentation, no version change)

### Added
- `docs/MODULES.md`: module matrix: 10 core and 29 optional modules with routes, tables, jobs, hard dependencies (`legal` → `pages`, `directory` → `federation`) and their lock closure, soft integrations between modules, needed infrastructure, screens hidden per module, solo behavior, update procedure.
- `docs/PARAMETERS.md`: every environment variable mapped to its Helm value, grouped by scope, with secret, default, web-editable and required columns; Helm values without a variable; minimal sets per profile.
- `docs/RELEASE_PLAN.md`: maturity and value of each module, proposed priorities for the first production release (P0–P3), Helm values for it, work before the release, cross-cutting blockers. Proposal pending owner confirmation.
- `docs/MONITORING_STACK.md`: installation and configuration of Collector, Prometheus, Alertmanager, Grafana, Jaeger, Loki and Zabbix (server on Podman, active proxy in K3s), platform side and monitoring side, security and verification checklist.
- `monitoring/prometheus/notturni-alerts.yaml` (12 rules) with `promtool` unit tests, `monitoring/otel-collector/collector-full.yaml` (metrics, traces to Jaeger, logs to Loki), `monitoring/alertmanager/alertmanager.example.yaml`.

### Fixed (documentation)
- HELM.md: `modulesEnabled` / `modulesDisabled` in the values reference; default module list (26 modules).
- Admin book (it/en): module counts (30 optional, 27 on by default), `.env.example` module list, `/admin/moduli` as the module switch page.

## 2026-12-12 (0.3.27)

### Added (independent optional modules)
- `NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED` (Helm `modulesEnabled` / `modulesDisabled`): optional modules fixed by the operator, reapplied at every start over the state saved from the web UI. Dependencies follow (a required module is switched on, a dependent module is switched off). A name in both lists, an unknown name, a core module to disable or a dependency conflict stops the start with a clear error.
- `/admin/modules`: new field `locked`; `enable`/`disable` of a locked module answers `409`, and `/admin/moduli` shows it read-only with the reason.
- `GET /config` exposes `modules`, the active optional modules. The frontend hides the admin and dashboard menu entries, the Space dashboard tabs, the public Space navigation items and the domain section of the modules that are off; their public pages (`/{space}/mappa`, `/bibliografia`, `/pub`, `/wiki`, `/pagina/…`, `/p/…`) answer 404. With `discovery` off, the Space dashboard opens on the first available tab.

### Changed
- Sitemaps (`pages`, `publications`, `branding`), the link map (`taxonomy`, `wiki`) and the snippets (`taxonomy`, `custom_fields`) no longer read the tables of a module that was switched off after use. Export, backup and the media usage checks still read them, so no data is lost.

### Tests
- `module_matrix`: every optional module off (with its dependents), then all off, on a database migrated with all modules: core routes answer 200, nothing answers 5xx. `modules_env_lock`: precedence of the environment, dependencies, 409, start-up errors. Vitest for the hidden menus, tabs and pages.

## 2026-12-11 (0.3.26)

### Fixed (stabilization)
- Solo with subdomains: `{primary}.<host>/post/<slug>` answered `404` (the subdomain rewrite gave `/{primary}/post/<slug>`); it now answers `308` to the canonical `<host>/post/<slug>`.
- Newsletter: the automatic notification of a post went also to readers who confirmed the subscription after the publication, while the event was still being handled. It now goes only to the subscribers confirmed before `published_at`. This was the cause of the intermittent failure of the test `snippets_module`.

### Security
- `lettre` 0.11.24 → 0.11.26 (RUSTSEC-2026-0665, -0666, -0667, -0668, -0669: SMTP command and header injection, among others); minimum pinned in `Cargo.toml`. `serde` 1.0.229 (yanked) → 1.0.230. `cargo deny` and `cargo audit` are clean.

### Removed
- Unused dependencies: `tokio-util` (workspace) and `tracing` (`noct-mail`).

## 2026-12-11 (0.3.25)

### Added (personal domain of a Space, closing block)
- Apex domains: the Space domain answer carries `apex`, `a_records` and `aaaa_records`. For a registrable domain (`example.com`, `example.co.uk`), where DNS allows no CNAME, the dashboard card shows the A/AAAA records of the ingress (new settings `NOCT_CUSTOM_DOMAINS_APEX_IPV4`/`_IPV6`, Helm `customDomains.apexIpv4`/`apexIpv6`) in place of the CNAME.
- Admin view of the Space domains: `GET /admin/blog-domains` (search with `?q=`) and `DELETE /admin/blog-domains/{id}` (super admin, administrator; audit `blog.domain_removed_by_admin`), page **Domains** in the admin dashboard.
- Sign-in on the domain: `/login` on a Space domain goes to the platform sign-in, which hands the session over with a one-time code (`POST /auth/domain-handoff`, 60 s, bound to the domain) redeemed on the domain itself (`POST /auth/domain-handoff/redeem`, same origin only, audit `auth.domain_handoff`). The new session has host-only cookies on the domain; `/auth/refresh` and `/auth/logout` keep them host-only there.

### Changed
- The Ingress made by the domain reconciler routes `/api` of the domain to the backend (`NOCT_CUSTOM_DOMAINS_K8S_API_SERVICE`/`_PORT`, default `backend`/`8000`; `/api/v1/monitor` stays on the frontend); on a Space domain the frontend calls the API on the same origin.

## 2026-12-11 (0.3.24)

### Added (visual builder, closing block)
- Layouts for more pages: `category` (the home filtered by `?category=`, Space and platform), and on the platform `blogs` (Space directory), `users` (user directory) and `tag` (tag page). Every page but `home` holds one `content` block, which places the page's own content (directory with search and filters, posts of the tag or category).
- Space block `index`: the section index of a wiki or docs Space. A saved home layout now applies to wiki and docs Spaces too, in place of the index page.
- Page `newsletter`: the frame of the newsletter emails of a Space (and of the platform digest), with the email blocks `content`, `text`, `image`, `button`, `divider` and `posts` in one column. The newsletter job renders it on the backend as email-safe HTML (inline styles, tables) and plaintext, around every campaign and new-post notification; the unsubscribe footer is always added.
- Live preview: `POST /blogs/{slug}/layouts/{page}/preview` and `POST /admin/layouts/{page}/preview` store a validated draft for 10 minutes under a random token; `GET /layouts/previews/{token}` reads it. The pages show a draft with `?layout_preview={token}`; for the newsletter the answer holds the rendered email.
- Builder: one tab per page, a live preview panel that updates after every change (the page in a frame, or the email with its text version), a sample tag or category for those pages.

### Changed
- The frontend CSP keeps `frame-ancestors 'none'`, except for a request with a preview token: then the platform origin may frame the page (the builder preview).

## 2026-12-11 (0.3.23)

### Added (personal domain of a Space)
- The `custom_domains` module serves a Space on a domain of its owner: `GET/PUT/DELETE /blogs/{slug}/domain` and `POST /blogs/{slug}/domain/verify` (owner only, platform mode only), verified with the same TXT record as the profile domain. A verified domain of a public Space is active: the Space field `custom_domain`, public list `GET /domains`. Claims, verifications and removals are audited (`blog.domain_set`, `blog.domain_verified`, `blog.domain_removed`).
- The domain is the canonical address of the Space: the frontend proxy serves the Space there and answers `308` from `{slug}.<host>` and `<host>/{slug}`; sign-in, dashboard and profiles stay on the platform host. Canonical links, Open Graph URLs, feeds, sitemaps, `robots.txt` and newsletter links use the domain.
- The API accepts the active domains as CORS origins, without listing them in the configuration.
- Kubernetes: the worker job `custom_domains.tls` (opt-in `NOCT_CUSTOM_DOMAINS_K8S_ENABLED`) keeps one Ingress per active domain with the cert-manager annotation that issues its certificate (HTTP-01), and removes the ones no longer needed. New `k8s/custom-domains-rbac.yaml` (ServiceAccount and Role limited to `ingresses`) and Helm values `customDomains.ingress.*`.
- Dashboard: the **Domain** card of the Space settings, until now a disabled field, sets the domain, shows the TXT and CNAME records, verifies and removes it.

## 2026-12-11 (0.3.22)

### Added (visual builder, first block)
- New optional module `layouts` (on by default): the home page of a Space (owner) and of the platform (administrators) can be built from blocks in a main and a side column. Without a saved layout the default home is unchanged.
- Block types: `text` (Markdown, with the `[[noct:...]]` snippets expanded by the backend), `posts` (five views on a Space, four on the platform; tag, category and language filters; optionally following the page filters), `image`, `button`, `columns` (2-3, one level), `newsletter`, `divider`; Space only `identity`, `categories`, `archive`, `about`, `publications`; platform only `manifesto`, `trending`, `feed`, `blogs`, `start`. The backend validates and normalizes the layout (unknown keys refused, defaults filled in, safe addresses only) with limits of 30/15/40 blocks and 60,000 characters of text.
- API: `GET/PUT/DELETE /blogs/{slug}/layouts/{page}` and `GET /layouts/{page}`, `PUT/DELETE /admin/layouts/{page}` (`page` = `home`). Saving and resetting are audited (`layout.updated`, `layout.reset`) and invalidate the frontend cache of the page. The Space layouts are in the full export of the Space (`layouts.json`).
- Frontend: tab **Home** in the Space dashboard (owner) and page `/admin/impaginazione` (administrators, not in `solo`) with the builder: add, drag and drop or arrow buttons, duplicate, remove, options per block, wireframe of the page, start from the default layout or from an empty page, restore the default.

### Changed
- The Space home and the platform home are split into shared parts (`components/blog/BlogHomeParts.tsx`, `components/home/PlatformFeed.tsx`), used by the default page and by the block layouts. No visible change.

## 2026-12-11 (0.3.21)

### Added (snippets and short-tags)
- New optional module `snippets` (on by default). A tag `[[noct:name]]`, `[[noct:name:value]]` or `[[noct:name:key=value,...]]` in a post, a Space page, a platform page or a newsletter campaign is expanded by the backend into sanitized HTML and plain text. Tags in code are text; the escaped form saved by the WYSIWYG editor is accepted.
- Base snippets compiled in from TOML files (`field`, `latest_posts`, `latest_media`, `latest_links`, `button`, `divider`), Space snippets (owner, max 50) and platform snippets (administrators, max 100). Templates use minijinja (Apache-2.0) with no loader, a fuel limit, a 5 s timeout and data functions that read only public data of the Space (`posts`, `media`, `links`, `field`).
- API: `GET/POST /blogs/{slug}/snippets`, `PATCH/DELETE /blogs/{slug}/snippets/{snippet_id}`, `POST /blogs/{slug}/snippets/preview`, and the same under `/admin/snippets` for the platform. Post responses and single page responses gain `snippets` (`[{tag, name, html, text, error}]`). Audit `snippet.created/updated/deleted`; Space snippets in the full Space export.
- Newsletter: tags expanded at send time in both parts of the e-mail, with inline styles for the base snippets; the excerpt of post notifications never contains tags.
- Frontend: rendering of the results in posts, stream view, gated posts and pages; tab **Snippet** in the Space dashboard (catalog for writers, editor with preview for the owner), page `/admin/snippet`, panel with the tags to copy in the post editor.

### Changed
- `EntityExtension` has `enrich_state` (default: `enrich` with the pool), for extensions that need the application state; `Extensions::enrich` takes the state.
- `noct_markdown::plain_text` and the frontend excerpts leave out the snippet tags; the wiki links `[[page]]` ignore the `noct:` prefix (backend and frontend).

## 2026-12-11 (0.3.20)

### Added (password-protected posts)
- A post can have a **reading password**: `password` in post create and update (4-200 characters, stored as an Argon2id hash; on PATCH absent = unchanged, `null` or `""` = removed). `PostOut` gains `password_protected` and `locked`. A translation of a protected post gets the same password.
- New route `POST /posts/{post_id}/unlock` (public, 10 calls a minute per IP): a token valid 12 hours, sent back in the `x-noct-post-unlock` header of the post reads. A new or removed password invalidates the tokens already issued. Codes `password_wrong` (403) and `not_protected` (422).
- Owner and members of the Space always read the whole post. For the others it is locked in every read (single post, lists, feed, search, profile): no text, subtitle, hashtags or module fields. The text of a protected post is not searched and is left out of the media and link bibliographies, the federation, the public history of wiki pages, documentation snapshots and fragments; the newsletter notification has no excerpt.
- Frontend: password form in place of the body (token kept for the browser tab), unlock through `/api/gated-post`, which now also accepts the unlock token; reading-password field in the post editor.

### Added (archives)
- Server-side search, filters and pagination for the public bibliography, media and link pages: `GET /blogs/{slug}/bibliography/page`, `.../media-bibliography/page`, `.../links-bibliography/page` (`q`, `year`, `month`, `page`, `page_size`; `kind` and `sort=cited` for the bibliography). The full-list endpoints are unchanged.

### Added (administration)
- Page **Moduli** in the administration (`/admin/moduli`, super admin): optional modules turned on and off from the web, with the reason when a toggle is blocked by a dependency; core modules read-only.

### Added (custom fields in export and import)
- The export writes the custom field values in every format except Ghost: WordPress `wp:postmeta`, Drupal `field_<key>`, Joomla `fields`, generic CSV/JSON/XML `cf_<key>`.
- The import reads them back (public WordPress meta, `cf_`/`field_` fields, Joomla `fields`) for the fields defined in the target Space, validated per type; unknown keys and invalid values are dropped.

## 2026-12-10 (0.3.19)

### Added (custom fields)
- **New optional module `custom_fields`** (default on): the owner of a Space defines up to 30 typed fields for its posts (short text, long text, number, date, link, yes/no, choice), each public or private, with a stable key, a label, a help text and an order.
- Routes `GET/POST /blogs/{slug}/custom-fields`, `PATCH/DELETE /blogs/{slug}/custom-fields/{field_id}` (owner; listing for owner and members) and `GET /posts/{post_id}/custom-fields` (all fields and values of a post, owner and members). Audit `custom_field.created`, `custom_field.updated`, `custom_field.deleted`.
- Post create/update/translation accept `custom_fields` (key → value; a missing key leaves the value, `null` or `""` clears it, `custom_fields: null` clears all); values are validated per type and a translation inherits those of the original. The post response carries `custom_fields` with the public fields only.
- Dashboard: new **Fields** tab of the Space (owner), custom fields panel in the post editor, public fields under the post. The definitions are part of the full Space export (`custom_fields.json`).


### Added (export)
- **New optional module `export`** (default on): the owner of a Space downloads its posts and images as a ZIP archive. Formats: WordPress (WXR 1.2: attachments, categories, tags, covers, language of each post), Ghost (JSON; the category becomes the first tag), Drupal and Joomla (JSON with their field names), generic CSV, JSON and XML (Markdown or HTML text). Options: drafts and texts under review, image files of the library.
- Routes `POST /blogs/{slug}/exports` (`202`, one active export per Space), `GET /blogs/{slug}/exports`, `.../{export_id}` and `.../{export_id}/download` (`application/zip`, owner only).
- Worker jobs `export.run` and `export.purge` (hourly): archives in the private bucket, downloadable for `NOCT_EXPORT_RETENTION_DAYS` (default 7); image files within `NOCT_EXPORT_MAX_MEDIA_BYTES` (default 256 MiB), the others stay as absolute URLs, listed in `media/index.csv`. Audit `export.started` and `export.completed`; GDPR export and erasure of the user's exports and archives.
- Dashboard: new **Export** tab of the Space (owner only) with format, options, the list of archives and their download.

### Changed (import)
- A CSV, JSON or XML file whose fields already carry the target names (at least `title` and `content`, as in an export of Notturni) is mapped one to one without a mapping.
- WordPress: the language of each post is read from `_notturni_locale` when present.

## 2026-12-10 (0.3.17)

### Added (import)
- **New optional module `import`** (default on): the owner of a Space brings in the contents of another site from its export file. Formats: WordPress (WXR), Ghost (JSON), Drupal and Joomla (presets over CSV/JSON/XML exports), generic CSV, JSON and XML with a field mapping. Routes `POST /blogs/{slug}/imports/preview` (reads the file, saves nothing; a generic file without a mapping returns its fields), `POST /blogs/{slug}/imports` (`202`, one active import per Space), `GET /blogs/{slug}/imports` and `.../{import_id}`.
- The worker job `import.run` converts HTML to Markdown, keeps status and original dates (option: all as drafts), skips or renames slugs already used, creates categories (`taxonomy`), and copies images and covers into the media library of the Space (SSRF protection, redirects checked, at most `NOCT_IMPORT_MAX_MEDIA` per import). Each item is saved with the job counters in one transaction, so a restart resumes without duplicates. Item errors are listed in the job (at most 200).
- Imported posts do not trigger the newsletter (`posts.post.published` with `imported: true`). Audit `import.started` and `import.completed`; GDPR export and erasure of the user's imports.
- Dashboard: new **Import** tab of the Space (owner only) with format, options, field mapping built from the preview, the first converted items, and the list of imports with counters and errors.
- New variables `NOCT_IMPORT_ALLOW_PRIVATE` and `NOCT_IMPORT_MAX_MEDIA`. New dependencies: `quick-xml`, `csv`, `htmd`.

## 2026-12-10 (0.3.16)

### Changed (technical debt)
- **Comments**: the column `comments.author_email` is dropped (contract step of the 0.3.2 migration), with the job `comments.backfill_email_hash`. Blocking an anonymous author without a stored hash now answers `400` (`comments.author_unidentifiable`). The migration stops if a clear email is still stored: upgrade from a version before 0.3.2 through a release from 0.3.2 to 0.3.15 first.
- **Media**: a bulk delete that waits more than 5 s for the reference lock answers `503` `media_busy` with `Retry-After`, not a server error.
- **Create a Space**: slug errors carry the code `slug_invalid` (`400`) or `slug_taken` (`409`); the dashboard form shows them under the slug field in every mode.
- **Solo**: `/admin/modules` reports `interests` with `active: false` and the new field `off_in_solo: true`; `GET /admin/config` omits `interests`, and `PATCH` accepts only an empty list.
- **Solo primary blog**: the site name saved in `/admin/seo` wins over `NOCT_SITE_NAME` when the blog is created or created again.
- `docs/API_REFERENCE.md`: fixed the path of the private media route and the totals (320 routes, 314 from the manifests); a new test fails when a manifest route has no row.
- Removed the unused `noct_posts::rules::permalink`; fixed the flaky tamper test of the sealed secrets.

## 2026-12-10 (0.3.15)

### Added (wiki)
- **Translations in the same node**: the index of a wiki/docs Space (and of an integrated wiki) has one node per translation group. Moving a page moves its translations, each under the parent in its own language; a new translation takes the place of its group. `GET /blogs/{slug}/outline` adds `group_id` and `translations`; `PUT` takes one item per group. The dashboard Index shows the languages of each page; the public wiki pages show their languages.
- **Public history** (opt-in, `blogs.public_history_enabled`, default off): readers of a published wiki page read its revisions and differences, also at `/{space}/cronologia/{page}` (not indexed). Owner switch in Settings → Features.
- **Documentation versions** (wiki/docs Spaces): read-only snapshots of the published pages (`/blogs/{slug}/versions`, 7 routes, max 20 per Space, single pages fixable). Public pages `/{space}/versioni`, `/{space}/versioni/{v}` and `/{space}/versioni/{v}/{page}` (not indexed) with a version selector and a banner; management in the Index tab.
- `cronologia` and `versioni` are reserved post slugs and, in solo mode, reserved Space slugs.

## 2026-12-10 (0.3.14)

### Security (GDPR)
- Audit log retention, which holds IP addresses and user agents: default lowered from 105 to **35 days** in the database (installations still at 105 move to 35). The weekly archives on the private bucket now **expire** after `audit_archive_retention_days` (default **365 days**, 30-3650, never fewer than the database), deleted by the daily `audit.maintenance`; an expired week cannot be restored.
- Both values are set in **Platform settings** or, with precedence, by `NOCT_AUDIT_RETENTION_DAYS` / `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS` (Helm: `site.auditRetentionDays`, `site.auditArchiveRetentionDays`). A value from the environment is read-only in the panel (`409 retention_set_by_env`); a wrong value blocks the startup.
- The privacy notice states both effective values (`audit_days`, `audit_archive_days`).

## 2026-12-10 (0.3.13)

### Security (GDPR)
- Media of `members` and `private` Spaces are no longer publicly reachable, with S3 and with local storage. They are stored under `{site}/privdata/...` and served only by `GET /api/v1/media/private/{key}` after the Space visibility check; `<img>` requests use the new HttpOnly cookie `noct_media_token` (path `/api/v1/media/private`, 12 h, set at login/refresh, cleared at logout).
- Local storage: `/storage/{content}` serves only the media of public Spaces; before, it also served the post copies (`posts/*.md`).
- A visibility change between public and non-public moves the media (job `media.relocate`, also hourly) and rewrites their URLs in the Space contents. Deleting a Space also clears `privdata`.

### Added
- `NOCT_API_PUBLIC_URL` is read by the backend too (fallback `NOCT_SITE_URL`, then relative URLs): base of the private media URLs. Compose sets `http://localhost:8000`.

## 2026-12-10 (0.3.12)

### Security
- `X-Forwarded-For` is trusted only from TCP peers in `NOCT_TRUSTED_PROXY_CIDRS` (new, default loopback and private networks). A client that reaches the API port directly can no longer forge its address for rate limits, audit and the monitor allowlist. Helm: `site.trustedProxyCidrs`.
- Step-up is now required for module enable/disable, demotion and deactivation of an Administrator, admin password reset, Turnstile save/delete, and the first MFA enrolment of a Super Admin with a password.
- MFA confirm and disable calls use their own attempt counter: failures from a session no longer consume the login attempts.
- `GET /api/gated-post`: 60 calls a minute per address (`429` with `Retry-After`).
- Federated search: anonymous callers use at most 15 of the 25 searches a minute per peer.
- In-memory cache bounded to 64 MiB of values.
- Compose `observability`: `NOCT_GRAFANA_ADMIN_PASSWORD` is required (no `admin` default).

### Fixed
- An unreadable TOTP secret answers `503 mfa_totp_unreadable` instead of `500`; without a working mailer an email MFA code is refused with `503 mfa_email_unavailable` instead of a `202` with no mail.
- `solo`: `GET /api/v1/config` reports `registration_mode: closed` once the owner exists.
- API and worker no longer race (and log an ERROR) on the first Super Admin creation.

## 2026-12-10 (0.3.11)

### Added
- **Integrated wiki in blog Spaces.** A blog can turn on wiki pages next to its articles and publications (`wiki_enabled`, Settings → Features; experimental feature `wiki`). Wiki and docs Spaces stay "wiki only". See [docs/API.md](docs/API.md#wiki-and-documentation-spaces-wiki-module).
- `posts.content_kind` (`article` | `wiki`): input on post create/update, output in `PostOut`; `?content_kind=` filter on `GET /blogs/{slug}/posts`. Article ↔ page conversion applies to the whole translation group.
- Public `/{slug}/wiki` index and "Wiki" tab (root `/wiki` in solo); wiki pages of a blog use the wiki layout (tree, breadcrumbs, backlinks). Editor selector "Articolo / Pagina wiki".
- Git export: the pages of a blog's integrated wiki go under `wiki/{lang}/…` with their tree.
- Members-only blogs: the public pages show a "members-only content" page instead of `404`, with a **Sign up** link to `/register` when the instance accepts new accounts. The `/wiki` index uses the same gate.

### Changed
- The `wiki` module works on wiki pages (`content_kind = 'wiki'`) instead of the Space type: index, `PUT /outline` and revisions ignore articles; the articles of a blog with the wiki also record `[[links]]`.
- The feed (`kind=blog`), blog home, archive and RSS list only articles. A wiki page cannot be a chapter of a publication.
- Migration `posts` 0003 sets `content_kind = 'wiki'` on the existing posts of wiki and docs Spaces.
- The post slug `wiki` is reserved, and in `solo` also the Space slug `wiki`.
- Revision history (`GET /posts/{id}/revisions…`) is readable by owner, authors, co-authors and **reviewers**; other roles get `403 wiki.history_forbidden`. Restore stays for writers only.
- User manual (`docs/book`, chapters 4 and 7): integrated wiki, content type, members-only page.

## 2026-12-08 (0.3.10)

### Security
- `chrono` removed from the dependency graph (RUSTSEC-2026-0543, unmaintained). The `cargo-audit` gate no longer needs that advisory.

### Changed
- Dates and times now use `time` 0.3, wrapped in `noct_core::Timestamp`. The codegen `timestamp` type maps to it. See [docs/BACKEND.md](docs/BACKEND.md#dates-and-times).
- API, export and CLI date formats are unchanged: JSON timestamps stay RFC 3339 with `Z`, and the export and CLI output keep their previous strings.
- Parsing stays RFC 3339 with any offset, converted to UTC. A space instead of `T` as the date/time separator is still accepted; other non-RFC 3339 forms that `chrono` tolerated are now rejected.

## 2026-12-08 (0.3.9)

### Security
- `serde_json` 1.0.154 → 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659), which unblocks the `cargo-audit` CI gate. `pin-project-lite` 0.2.17 (yanked) → 0.2.19.

## 2026-12-08 (0.3.8)

### Added
- Space home views, chosen in **Appearance** under "Space home" (owner only): **List**, **Masonry**, **Stream**, **Featured** and **Chronological index**. Stored in `blog_configs` as `home_view` (see [docs/API.md](docs/API.md), `GET`/`PUT /api/v1/blogs/{slug}/config`).
- **Stream** view: the latest 5 or 10 posts (`stream_count`, default 5) shown in full, one after the other, with a "Latest posts" widget in the side column and a link to the archive.
- **Archive page** `/{space}/archivio` (`/archivio` for the primary space): text search, year and month filters and pagination, newest first.
- Archive widget in the side column of every space home view: years with post counts, the most recent year expanded by month, and a link to the archive page.
- Reserved slug `archivio`: refused as post slug (`RESERVED_POST_SLUGS`) and as solo space slug (`SOLO_ROUTE_COLLISIONS`).
- robots.txt: when the primary space opts out of search or AI crawling, `/archivio` is disallowed with the other root pages (`/archivio$`, `/archivio?`).

### Changed
- Appearance: the "Layout" control is replaced by "Space home". The card style (Standard or Minimal) applies to the List view only. The Stream view has its own size setting.
- A space saved with `layout: "magazine"` and no `home_view` now shows the **Masonry** view, which replaces the former magazine grid. Spaces saved with `layout: "standard"` or `"minimal"` keep the List view with the same card style.
- `layout` is written only from the List card style (`standard` or `minimal`).

## 2026-12-08 (0.3.7)

### Added
- Post subtitle on post cards (home feed, following feed, tag, search, profile, space home): under the title, serif italic, about 70% of the title size.
- Post summary rule for RSS/Atom items, meta description, Open Graph description and JSON-LD `description`: the subtitle when present, otherwise the content excerpt as before.

## 2026-12-08 (0.3.6)

### Added
- Optional post **subtitle**: a short line under the title, up to 255 characters, nullable. New field `subtitle` in `POST /api/v1/blogs/{blog_slug}/posts`, `POST /api/v1/posts/{post_id}/translations`, `PATCH /api/v1/posts/{post_id}` and in the post output (`PostOut.subtitle`). Blank values are stored as `null` and the value is trimmed. On PATCH, an absent field leaves the subtitle unchanged, and `null` or `""` removes it. Translations do not inherit the subtitle of the original post. The subtitle is included in the space export and in the GDPR export. Migration `noct-posts` 0002 only adds the column. See [docs/API.md](docs/API.md) (Post section).
- Frontend: the subtitle field in the new-post, edit-post and add-translation forms. The public post page shows it under the title in serif italic, at about 70% of the title size, in both layouts.

## 2026-12-06 (0.3.5)

### Added
- Per-space switches for the public **Bibliography** (`/bibliografia`), **Media** (`/media`) and **Links** (`/link`) pages. New boolean fields `public_bibliography_enabled`, `public_media_enabled` and `public_links_enabled`, default `true`, settable with `PATCH /api/v1/blogs/{slug}` (owner only) and returned in the blog JSON. With a switch off, its public endpoint answers `404`: `GET /blogs/{slug}/bibliography`, `GET /blogs/{slug}/media-bibliography` and `GET /blogs/{slug}/links-bibliography`. The **Features** card in Settings has the three switches. Migration `blogs` 0007 only adds the three columns. See [docs/API.md](docs/API.md#blog).
- Link map: `image_tag` edges. A post that uses an image with own tags is linked to each of those tags. The tags are shared with the tag nodes. The edges follow the **Tags** layer and have no layer of their own.
- Media: field `first_used_at` on the items of `GET /blogs/{slug}/media` and `GET /users/me/media`. It is the earliest `published_at` of a published post (content or cover) that uses the image, or `null`. The period filter and the card date of the dashboard media gallery use it, and fall back to the upload date.
- Public Media, Bibliography and Link pages: the search and filter controls are in a collapsible section. It opens by itself when a filter is active. The view switch of the media page stays outside it.

### Changed
- Sitemaps and menus of a space list the public Bibliography, Media and Link pages only when their switch is on.
- `solo`: the profile section **Verification** and its menu link are hidden. So is the **Custom domain** card in space settings. The API is unchanged, so the `custom_domains` endpoints still answer. Hiding the interface is not access control.

### Fixed
- Dashboard → Media: the owner of a space can edit the images of that space. Before, the save and edit controls were missing for an owner with no memberships.

## 2026-12-05 (0.3.4)

### Security
- Frontend: Next.js and `eslint-config-next` upgraded from 16.3.3 to 16.4.6. Next.js 16.0.0 to 16.4.4 has critical advisories (among them GHSA-vcvr-r3jv-pc5j, RCE in `next/og` `ImageResponse`, and GHSA-2464-fhr4-w9xw, RCE in the image optimization API with SVG files). They failed the grype gate (`--fail-on critical`) on the frontend SBOM in the `develop` pipeline.
- Frontend: `npm audit fix` updates `dompurify`, `sharp` and `undici` (high advisories) inside their declared ranges.
- Moderation service: Pillow upgraded from 12.3.0 to 13.0.0 (critical advisories, among them GHSA-v9pv-5gc8-w2m6; no fix in the 12.x line).
- Frontend image: the three build stages move from `node:22-slim` (Debian 12) to `node:22-trixie-slim` (Debian 13, as the backend image), which drops the critical `libc6` CVE-2026-5450. The runtime stage removes npm, npx and corepack: the server runs `node server.js` only, and the bundled npm carried a critical `cross-spawn` 7.0.6 advisory (GHSA-ghv9-86vm-4v8m).
- Known: `markdown-it` 15.0.0 to 15.0.2 (high, quadratic-time DoS), pulled in by `tiptap-markdown` and `prosemirror-markdown`, stays open. The fix needs a version outside the declared range of those packages; the grype gate fails on critical only.

### Changed
- CI: the grype gates in `sbom.yml` (sources and images) use `only-fixed: true`. They fail on a Critical vulnerability that has a fix available. Critical findings with no fix are left out of the gate and of the SARIF report: today these are `libcurl3t64-gnutls` and `openssh-client` in Debian 13, needed by `git_sync` in the backend image.

## 2026-12-05 (0.3.3)

### Added
- Localized API messages in Italian and English. The `detail` text of error and validation responses follows the `Accept-Language` header (`it` or `en`, q-values honored). Without a supported language the response is in Italian, as before. Every response carries `Vary: Accept-Language`. See [docs/API.md](docs/API.md#localized-api-messages).
- Message catalogs `locales/{it,en}.yml` in the crates and modules that return messages, through the `rust-i18n` crate (MIT). `noct_core::tr!` selects the catalog of the request language. Manifest messages in `api.toml` (`message`, `not_found`, conflict `message`) may be catalog keys. How to add a message: [docs/BACKEND.md](docs/BACKEND.md#localized-messages).
- Tests: `bins/noct-api/tests/i18n.rs` (language selection, `Vary`) and `bins/noct-api/tests/i18n_catalogs.rs` (key parity between `it` and `en`, `api.toml` keys and `tr!` keys exist in the catalogs).
- The web interface sends `Accept-Language` with the interface language on API calls. The search request on the server side does too; the cached public pages do not.

### Changed
- The Italian text of the converted messages is unchanged. Status codes and error `code` values are unchanged.
- The generic `Not authenticated` message of `noct-core` is now Italian (`Autenticazione richiesta.`) in the default language. In English it is still `Not authenticated`.
- Some messages have the same English text in the `it` catalog, because they were English before: `Not authenticated` (`blogs`, `media`, `posts`, `auth_mfa`), `Not Found` (`auth`), and the federation, directory and link messages. These read the same in both languages.

## 2026-12-05 (0.3.2)

### Added
- `GET /api/v1/blogs/{slug}/follow` (signed in, reader allowed): returns `{"following": bool}` for the caller. The web follow buttons read the state from this route, not from the public follower list.
- `PATCH /api/v1/users/me/follow-lists` with body `{"follow_lists_private": bool}`. `GET /api/v1/users/me` returns the field `follow_lists_private` (default `false`).
- Job `comments.backfill_email_hash` (`modules/comments`, every hour): converts the anonymous comment emails stored by earlier versions to a keyed hash and clears the emails. Batches of 500 rows, safe with several replicas, idempotent. The log holds counts only.
- Profile switch **Keep my followers and following lists private** and the notice **This user keeps these lists private.** on public profiles.

### Changed
- Anonymous comment emails are no longer stored. A comment keeps `author_email_hash`, an HMAC-SHA256 of the trimmed, lowercased email, and the column `comments.author_email` is left empty. Blocks of anonymous authors use the same hash. Migration `comments` 3 only adds the column; the `author_email` column stays until a later release.
- The HMAC key derives from `NOCT_SECRETS_KEY`, or from `NOCT_JWT_SECRET` when the dedicated key is not set. Rotating that secret makes the blocks of anonymous authors stop matching. Blocks of registered users are not affected. See [docs/CONFIGURATION.md](docs/CONFIGURATION.md).
- Public follower and following lists (`GET /users/{username}/followers`, `GET /users/{username}/following`, `GET /blogs/{slug}/followers`) no longer show readers, users with `directory_listed` off, or users who set their lists private. The owner of the profile or of the blog still sees the full list.
- A user who sets `follow_lists_private` gets `403` with `code = "follow_lists_private"` on the two user lists from anyone but themselves. The user is hidden from the lists of other people.
- The personal data export includes `follows.follow_lists_private`.
- Blog and user follow buttons in the web interface show the state from the viewer's own data. They are disabled until the state is known.

### Removed
- `PATCH /api/v1/fragments/{fragment_id}` (now `405`). Fragments have no visibility setting in the API: the request and response of fragments no longer carry `is_public`. The database column and the personal data export keep it.
- The fragment visibility button and the **Save (public)** option in the web interface.

## 2026-12-05 (0.3.1)

### Added
- CI/CD rework: feature-branch CI, a develop pipeline and a release pipeline with SAST, DAST and SBOM gates before images and chart are published, a guard for pull requests into `main` (only from `develop`), and channel-based tags (`X.Y.Z-develop` and `X.Y.Z`). Badges in `README.md`. See the CI section of the README. The workflows have not run on GitHub yet.
- User Manual and Administrator Manual in `docs/book/`, in English (`en/`) and Italian (`it/`). Start at [docs/book/README.md](docs/book/README.md). Screenshots are placeholders for now.
- The `README.md` and `docs/ABSTRACT.md` link to the manuals.
- `POST /api/v1/admin/comments/{comment_id}/dismiss-report` clears the platform report of a comment (the status does not change). The Reported queue has a **Dismiss report** button.
- `is_primary` in the blog JSON, and `default_locale` in `PATCH /api/v1/blogs/{slug}`. The **Settings** tab has a **Primary language** select.

### Changed
- Code comments in the Rust crates, bundled modules (`module.toml`, `api.toml` descriptions), and the frontend are in English. No behavior change.
- `noct-ctl --help` and its subcommand help now show English text (clap doc comments).
- `docs/API_REFERENCE.md` lists 309 routes (was 242) and the `POST /admin/step-up` route. It is hand-maintained; no generator exists in the repository.
- Public profile (`GET /api/v1/users/{username}`) returns `first_name` and `last_name` only when `post_author_name_style` is `full_name`.
- The newsletter confirmation email follows the space language: Italian for `it`, English otherwise.
- With anonymous comments turned off for the platform, the API refuses anonymous comments on every space (`403`), also on spaces already set to `everyone`.
- OpenAPI limits match the code: username 32 characters; password 1024 bytes on register, reader verification, password reset and password change.
- `scripts/gen-env.sh` prints the Super Admin email, not the username.
- Interface copy: the register page gives the 5-day username rule; the members comment policy text names the new reader accounts rule; signed-out visitors see no **Reply** button under **Registered readers only**; the infrastructure label `captcha` reads **Captcha**; the social link type reads **Website** in English; content warning categories follow the interface language.

### Fixed
- Docs: `docs/API.md` said that saving the backup destination needs no re-authentication. Saving and deleting it require a step-up token, and so does testing it when the request body has settings.
- Docs: `GET /api/v1/pages/{slug}` replaces the wrong `GET /api/v1/p/{slug}` path for the public page route.
- Docs: `/admin/modules` and `/admin/config` are not dashboard pages. The docs now name the API paths (`POST /api/v1/admin/modules/{name}/enable|disable`, `PATCH /api/v1/admin/config`) or the settings page `/admin/impostazioni`.
- Docs: `docs/CONFIGURATION.md` covers `NOCT_APP_ENV` (frontend only), and the Kubernetes/Helm and test-only variables. `docs/INSTALL.md` says the owner signs in by email and lists the `s3-public` port.
- Docs: `docs/BACKEND.md` module list and `noct-ctl` command list match the code.
- A slug longer than 63 characters returns `400`. It used to reach the database and fail there.
- In `solo`, the primary blog cannot be deleted: `DELETE /api/v1/blogs/{slug}` returns `409` and writes nothing.
- `total_followers` counted a person who followed both the username and a space twice. Each person now counts once.
- Anonymous comments were still accepted on `everyone` spaces after the platform switch was turned off.
- Content warning category labels were in Italian in every interface language.

### Known limits
- Manual screenshots are placeholders (`<!-- SCREENSHOT: ... -->`).
- The English user manual chapters 09, 10 and 12 were not re-read in full in the last review pass.
- `PATCH /api/v1/blogs/{slug}` with a new `default_locale` does not rewrite `extra_locales`. The list is normalized again only when it is sent in the same request.
- A dismissed report clears only the platform flag, note and date. Per-reporter rows in `comment_reports` are kept.
- The newsletter confirmation for a subscription without a space (platform digest) is in English.
- The create-space form has no language field. A new space takes the interface language.

## 2026-12-03 (0.3.0)

### Added
- GDPR export and erasure also cover the data of compiled modules that are disabled but whose migrations are applied. A disabled module with no applied migrations is skipped.
- GDPR erasure: storage objects that could not be deleted at once are recorded in `gdpr_pending_object_deletions` (migration `0002`) and retried by the job `gdpr.retry_objects`, every 5 minutes. Backoff goes from 1 minute up to 1 day. Closed rows are removed after 7 days.
- Members blogs: the frontend shows an access gate to anonymous visitors. A signed-in reader gets the post body from `GET /api/gated-post`. See [docs/API.md](docs/API.md#members-blogs-access_required).
- Login accepts `?next=<same-site path>` and returns the reader to that page.
- Helm default `resources` for the backend, frontend, worker and bundled PostgreSQL. See [docs/HELM.md](docs/HELM.md#resource-defaults).

### Changed
- Rust toolchain: the workspace sets `rust-version = "1.99"` (inherited by every crate), the `Dockerfile` builds with Rust 1.99 and `docs/INSTALL.md` installs 1.99.
- CI runs the `test` job on PostgreSQL 16, 17 and 18. The `pg_dump` client matches the server major version (PGDG packages).
- The personal graph shows non-hidden published posts in owned or member Spaces and excludes suspended and deleted Spaces. `drafts=true` also includes unpublished posts in Spaces where the caller can write.
- Wiki page positions are calculated within the current Space. At the PostgreSQL `int32` maximum, automatic placement uses that maximum and breaks ties by creation time and post ID. The revision diff matrix holds at most 4,000,000 cells, including its boundary row and column. Larger diffs use the coarse delete/insert result.
- Link preview retains at most 3 MiB of HTML and 64 KiB of YouTube oEmbed data while reading response chunks. DNS lookup has a 3-second timeout.
- Anonymous requests for existing, published content of a `members` blog get `401` with `code: access_required` and `requires: login`, instead of `404`. This applies to `GET /api/v1/blogs/{slug}`, `GET /api/v1/blogs/{slug}/posts`, `GET /api/v1/blogs/{slug}/posts/{post_slug}` and `GET /api/v1/posts/{post_id}`. Private, suspended, paused and deleted blogs, drafts and all other endpoints keep `404`.
- Frontend pages of a `members` blog no longer render the post or the blog list in the HTML for anonymous visitors. They send `noindex, nofollow`.
- `noct-worker` exits with an error when its supervisor stops before a shutdown signal. Before, it kept running without consumers.
- NATS consumers no longer let the server drop a message after `max_deliver`. The application decides when a message goes to the dead letter stream.

### Fixed
- A failed dead-letter write no longer drops the message. The message is redelivered after 30 seconds.
- GDPR export and erasure skipped the data of disabled modules, which left a gap for Art. 15, 17 and 20.
- Storage objects of an erased account could stay in storage when the first delete failed. The retry job now deletes them.

### Known limits
- No test covers a DLQ stream that is unavailable. During a DLQ outage a message is redelivered every 30 seconds with no limit on the number of attempts.
- The retry of a real pending deletion row is covered by integration tests only. It was not run on a live stack.
- The worker exit on supervisor failure is covered by unit tests only. It was not forced on a live stack.
- Gated content has no password protection. `requires` has only the value `login`.
- `GET /api/gated-post` has no per-IP rate limit. Rate limiting is left to the ingress.
- The `401` reveals that a `members` blog and its published posts exist.
- The Helm resource defaults are starting points. They were not measured on a cluster.

## 2026-12-02 (unreleased)

### Added
- Monitoring (E17): `GET /api/v1/monitor/status` (JSON: components, backlog, HTTP aggregates) and `GET /api/v1/monitor/metrics` (Prometheus text), both behind `NOCT_MONITORING_TOKEN`. CIDR allowlist with `NOCT_MONITORING_ALLOWED_CIDRS`. See [docs/MONITORING.md](docs/MONITORING.md).
- Crate `noct-telemetry`: JSON or text logs (`NOCT_LOG_FORMAT`), Prometheus recorder, optional OTLP traces (`NOCT_OTEL_*`), request ids (`x-request-id`).
- HTTP, database pool, job and outbox-relay metrics (`noct_http_*`, `noct_db_pool_connections`, `noct_worker_*`, `noct_outbox_relay_*`).
- Worker listener on `NOCT_WORKER_METRICS_ADDR` (platform): `GET /health` and `GET /metrics`.
- Frontend `GET /api/health` (shallow) and `GET /api/health?deep=1`.
- `monitoring` object in `GET /api/v1/admin/overview`, shown in an admin card.
- Probes for the worker and the frontend (`/api/health`) in compose, `k8s/` and Helm.
- Optional compose profile `observability`: OpenTelemetry Collector, Prometheus and Grafana, bound to loopback.
- Zabbix 7.0 templates in `monitoring/zabbix/`: "Notturni by HTTP" (API) and "Notturni Worker by HTTP" (platform).
- Helm values `monitoring.publicPath`, `monitoring.allowedCIDRs`, `monitoring.tokenFrom` and `observability.podMonitor.enabled` (off by default).

### Changed
- `NOCT_MONITORING_TOKEN` must be at least 32 characters and not the placeholder; startup fails otherwise. Unset keeps monitoring off.
- Compose publishes the backend on `127.0.0.1:8000` by default.
- Helm and `k8s/` ingress route `/api/v1/monitor` to the frontend (404) unless `monitoring.publicPath` is set.
- Frontend probes use `/api/health` instead of `/`.
- Failed monitor authentication is logged and counted (`noct_monitor_auth_failures_total{reason}`). Throttle per IPv4 address and per IPv6 /64, with a global cap.
- OTLP `https://` endpoints are supported (system root store).
- Storage objects (`/storage` with `localstorage`, and objects written to S3) get `Cache-Control: public, max-age=31536000, immutable` on 2xx and 304 responses. Other statuses (404, 416, 5xx) get no `Cache-Control`. Previously the header was `public, max-age=3600`. See [docs/API.md](docs/API.md#media-and-backup).
- New WebP variants are encoded at quality 72 (was 80). Existing variants and stored images are not re-encoded.

### Fixed
- Accessibility: in-text links to the privacy and cookie policies are underlined in the sign-up and newsletter forms. `SensitiveImage` uses the alt text as fallback and no longer sets an `aria-label`.

### Known limits
- Monitoring: the PodMonitor, the k8s and Helm probes, the ingress deny and the Traefik allowlist were rendered or dry-run only, not tested on a cluster. API trace export to the Collector was not asserted live. See [docs/MONITORING.md](docs/MONITORING.md#14-verification-status).
- Monitoring: the Grafana admin password defaults to `admin` when `NOCT_GRAFANA_ADMIN_PASSWORD` is unset.
- S3 objects written before this change keep their old metadata when served directly from S3.
- Existing images keep variants at quality 80. There is no backfill.
- The JavaScript size and polyfill saving were not measured. No `browserslist` was added.
- The 500 font weight is unchanged, pending an owner decision.
- The S3 storage path (object metadata and the S3 contract test) was not verified against a live S3 endpoint.

## 2026-12-01 (unreleased)

### Added
- Reader accounts on `solo` (off by default, `reader_signup_enabled` in `/admin/config`). Two-step sign-up: email and captcha, then a 6-digit code (valid 30 minutes) with username and password. It needs SMTP and the captcha secret. Routes `POST /api/v1/auth/reader/signup` and `/verify`; `is_reader` in `GET /api/v1/auth/me`. Readers reach only the account routes, reports, follow and social links, and can comment in `members` spaces; their comments wait for moderation until three are approved (5 comments per 10 minutes). Readers are not listed in the user directory and can delete the account and export their data. See [docs/API.md](docs/API.md#reader-accounts-solo-only) and [docs/CONFIGURATION.md](docs/CONFIGURATION.md#reader-accounts-in-solo-mode).
- Comment reports open to any signed-in user on approved comments they can see, once per user and comment.
- Solo federation: two-way links between solo instances, one-way links from solo to platforms (a platform never links to a solo instance). `accept_solo_joins` setting on solo, off by default. Federated search answers on solo (empty without links).
- Default privacy notice (it/en) has a reader-account block, shown when reader sign-up is on.
- Turnstile secret is a platform setting (`NOCT_TURNSTILE_SECRET_KEY`, also web-configurable). Sign-up uses it even with the `comments` module off.

### Changed
- Sharing of a space in federation is always an explicit choice of its owner. A solo instance that joins or accepts a link no longer shares its primary space by default. Audit entries of new sharing changes have source `owner`.
- Social links on public profiles carry `rel="nofollow ugc noopener noreferrer"`.

### Known limits
- Instances that already share through the old solo default keep sharing until the owner turns sharing off.
- A solo instance with solo links must publish its privacy page again to get the federated-search sentences. Existing published texts are not rewritten.
- The reader sign-up widget needs the Turnstile site key (`NOCT_TURNSTILE_SITE_KEY` or the web section) as well as the secret. The backend checks only the secret.
- Not verified on a live stack or in a browser.

## 2026-11-30 (unreleased)

### Added
- Optional module `federation` (off by default; `/admin/modules`): search of the public posts of linked instances. Platforms and solo installations link to each other; remote content is linked, not stored or proxied. Operator guide: [docs/CONFIGURATION.md](docs/CONFIGURATION.md#federation); API: [docs/API.md](docs/API.md#federation-between-instances-federation-module).
- Instance keys (Ed25519) with pending, active, retiring and compromised states, a rotation and a compromise procedure, and the DNS TXT record `_notturni-federation.<host>` to publish. Admin page `/admin/federazione`.
- Signed requests between instances (HTTP Message Signatures with `Content-Digest`), with replay protection and per-peer limits.
- Links one-way or two-way, with caps; block with notices to linked peers (applied only after confirmation); owner opt-in per space, public posts only.
- Federated search on a platform, with `partial` results, a per-peer circuit breaker and a cache (15 minutes in memory, 60 minutes with Redis/Valkey). Search UI on `/search` with a source badge and external links.
- Privacy notice: federation sections (processing, recipients, cache retention), shown only when the instance has an active federation link.
- Environment variables: `NOCT_FEDERATION_ALLOW_PRIVATE` (development only), `NOCT_FEDERATION_MAX_FANOUT`, `NOCT_FEDERATION_MAX_LINKS`, `NOCT_FEDERATION_MAX_PLATFORM_LINKS`, `NOCT_FEDERATION_MAX_SOLO_LINKS`, `NOCT_FEDERATION_MAX_JOINS`.
- Optional module `directory` (off by default, requires `federation`, platform mode only): a directory of platform instances. An authority registers platforms that opt in and publishes a signed snapshot (Ed25519, 7-day validity, 2000 entries, 2 MiB). Every platform with `federation` keeps a verified copy of it, shown on `/admin/federazione` with the registration state, the copy age and the entries. Entries can be searched and filtered, and "Request link" fills the link form. Operator guide and owner actions: [docs/CONFIGURATION.md](docs/CONFIGURATION.md#directory-of-instances-directory-module); API: [docs/API.md](docs/API.md#directory-of-instances).
- Directory takeover: a super admin moves the authority role to a platform that keeps a copy (step-up; the copy must parse; blocked, local and listed instances are skipped; the per-domain cap applies).
- Setup wizard (platform only): an opt-in question "list this platform in the directory", with optional description and languages, written as `NOCT_DIRECTORY_*`.
- Environment variables: `NOCT_DIRECTORY_URL` (default `https://directory.notturni.eu`; empty disables the copy and the registration), `NOCT_DIRECTORY_REGISTER` (default `false`), `NOCT_DIRECTORY_DESCRIPTION`, `NOCT_DIRECTORY_LANGUAGES`, `NOCT_DIRECTORY_AUTHORITY_KEY` (optional key pin), `NOCT_DIRECTORY_MAX_PER_DOMAIN` (default 5).
- Helm values `federation.directory.{url,register,description,languages,authorityKey,maxPerDomain}` (platform mode; defaults change nothing), and `federation.dnsServer`, `federation.limits.{maxLinks,maxPlatformLinks,maxSoloLinks,maxJoins}`, `federation.maxFanout`, each written only when set. The k8s `configmap.yaml` lists the directory and federation keys as comments.
- Migration `federation` `0008_directory_replica` (copy, sync state and registration state tables); migrations `directory` `0001` and `0002` (entries, snapshots, block trigger).
- Blog cover format (`panoramic`, `standard` or `tall`) and vertical focus (0 to 100), set in the blog settings under the cover. The public home uses the format ratio and the focus as `object-position`. `PATCH /api/v1/blogs/{slug}/cover-image` accepts `format` and `focus_y`; `BlogOut` returns `cover_image_format` and `cover_image_focus_y`. Migration `blogs` `0006_schema_update` (two additive columns). API: [docs/API.md](docs/API.md#blog).
- Helm value `ingress.aliases`: alias host names answer with a permanent (301) redirect to `ingress.host`, and join the cert-manager certificate. Traefik only. The setup wizard collects the aliases. See [docs/HELM.md](docs/HELM.md#ingress-and-tls).
- Lightbox: with more than one image, a strip of thumbnails below the image jumps to any image. The counter moves to the top.
- Map page: the three selectors are boxes next to their labels (one stacked box on phones). The whole-platform selector is hidden in `solo`.
- Image editor: "Edit image" in the media library and "Edit cover image" in the blog settings rotate, flip and crop a PNG, JPEG or WebP image (no crop, free, 1:1, 4:3, 16:9, 21:9). The result is saved as a copy; the original is unchanged. The cover action also sets the copy as the cover. Route `POST /api/v1/blogs/{slug}/media/{media_id}/edit` ([docs/API.md](docs/API.md#blog-media-library)).
- Upload option `keep_original` (multipart field, default `false`): a "keep original" checkbox in the media library, the image picker and the blog cover settings. Post cover and newsletter uploads keep the default.
- Frontend dependency `react-image-crop` 11.1.2 (ISC).
- Image tags: up to 5 own tags per library image (`tags` in `PATCH /blogs/{slug}/media/{media_id}`), and `inherited_tags` from the posts that use the image. Shown in the media library, on the public media page (as search links), in `media.json` of the blog export, and in the media bibliography. Migration `noct-media` 0003 (additive).
- Citation dates: `used_at` on the bibliography, link and media citations, the personal views included.
- Search, filters and pagination on the public `/bibliografia`, `/link` and `/media` pages, and on the dashboard bibliography, links, fragments and media lists: text search (case and accent insensitive, all words must match), year and month filters, 20 items per page (24 for media). The filters run in the browser on the full list; the API is unchanged.
- Upload option `keep_metadata` (multipart field, default `false`) for the user avatar, the blog favicon and the portal share image: private metadata is removed unless it is `true`.

### Changed
- `NOCT_DNS_SERVER` also applies to the federation TXT lookups.
- Image uploads: limit 25 MiB (was 10 MiB) and 60 megapixels (was 40). A long side over 2500 px is stored resized, in the same format, unless `keep_original=true`. Without that option, EXIF (including GPS), XMP, IPTC and comments are also removed from JPEG, PNG and WebP files that need no resize, without re-encoding them (only the orientation tag is kept; GIF is unchanged). Animated WebP and APNG are stored unchanged and get no variants. The moderation service receives the largest WebP variant for stored files over 4 MiB.
- Outbound requests (link preview, Git sync, tenant SMTP, federation) block more special-purpose address ranges (`192.88.99.0/24`, `100::/64`, `2001:2::/48`, `3fff::/20`, `5f00::/16`).
- Admin sidebar: the link to the dashboard moves to the top; the footer keeps the theme and sign-out only.
- Follow button: no follower count in `solo`.
- Cover `PATCH`: `categories` is optional. A body without it returned `422` before. Changing only `format` or `focus_y` keeps the content warning. Upload and delete reset the focus to `50`; the format is kept.

### Known limits
- Image tags and archives: checked by unit, API and frontend tests only, with no browser check at 360 px and no check on a running stack. The blog export lists only images used in post content, so tags of unused or cover-only images are not exported. GIFs and images uploaded before the metadata rule keep their metadata.
- Public archive lists have no server-side pagination: the API returns the full list.
- Image editor and upload options: checked by unit and API tests and frontend tests only. No browser check at phone width, no drag or keyboard crop check, and no check on a running stack.
- Edit copies and resized uploads are re-encoded and can be smaller or larger than the source. A resized 16-bit or palette PNG can grow (palette becomes RGB). The ICC profile is lost on WebP.
- The cover layout, the alias redirects, the lightbox strip and the map toggles were checked by unit tests, rendering and `helm lint`/`helm_chart.rs` only. Not checked in a browser at phone width, and not on a running cluster.
- The settings preview of the cover reuses the public reveal labels. Keyboard focus on the focus slider saves once per key press.
- The fix that makes a newly accepted link searchable at once, and the TXT record name shown for a host with a port, are not verified on running stacks.
- A blocked peer keeps its link active until the link is removed. Switching sharing off does not purge cached results, which expire after at most 60 minutes.
- After a key compromise, search can stop for up to about 5 minutes.
- The privacy text has no GDPR Art. 6 legal basis for the federation sentences and does not mention peers outside the EEA.
- Solo-to-platform content migration is not built.
- The reverse proxy access logs record the search text in the query string.
- The directory is not verified on a running stack: only tests and rendering checks were run. The 10 s startup delay and the job schedule are not covered by tests.
- The directory copy keeps one stored snapshot. Switching authority A -> B -> A loses the sequence floor of A.
- Removals sent to an authority that is gone for good are retried every 15 minutes, stay in `pending_removals`, and cannot be discarded from the API. Switching to `solo` sends no removal.
- A rotation of the authority key can delay copy updates for up to the verification cache lifetime (1 h).
- A full snapshot is cut at 2 MiB, so fewer than 2000 large entries can be published. A registration with a display name over 120 characters gets 400.
- After a block or a change, the authority's public snapshot route can serve the old snapshot for up to 5 minutes.
- The admin directory answer returns all entries (up to 2000) without pagination. The "own entry" check compares hosts in the browser, and "already linked" counts any link not closed.
- Registration and maintenance checks have separate global budgets but share the 5 per minute per-peer budget with inbound verification.
- The owner actions for `directory.notturni.eu` (TXT record, DNSSEC) are not done by the code.

## 2026-11-29 (0.2.2)

### Added
- `NOCT_SECRETS_SALT` (optional, at least 16 characters, requires `NOCT_SECRETS_KEY`; startup fails otherwise): the dedicated key is derived with HKDF-SHA256 from the key and the salt. New values use it; older values stay readable. Changing or removing it makes the salted values unreadable.
- Step-up authentication for sensitive admin actions: `POST /api/v1/admin/step-up` (password, plus the MFA code when MFA is active) returns a 5-minute token sent in the `X-Noct-Step-Up` header. Protected: web SMTP, storage, backup and SSO (save, delete, tests with settings), `PATCH /admin/config`, promotion to `amministratore`, changes of Super Admin role or status, disabling `auth_mfa`, MFA setup and confirm for a Super Admin with active MFA, and `deactivate_owner` on a Super Admin owner. Limits: 10 attempts per user and 20 per IP in 5 minutes. The admin UI shows a "Confirm your identity" dialog and retries the action once.
- Privacy: fact `tenant_smtp`. The newsletter section of the IT and EN privacy texts names the tenant SMTP providers when the fact is true (in `solo`: only with a saved blog or user row).

### Changed
- Web settings and tenant SMTP secrets use the `enc:v2:` format, bound to the section or scope, the record id and the destination fields. A secret opens only in the row it was saved for. A row edited by hand shows `secrets_unreadable`; save it again. `enc:v1:` rows of these stores are rejected.
- `endpoint_url` of storage and backup may use `http` for the origin of `NOCT_S3_ENDPOINT_URL` (for example `http://garage:3900`), as well as for localhost. `public_url` keeps its rule (`http` only for the origin of `NOCT_S3_PUBLIC_URL`).
- `NOCT_MFA_DISABLE_REQUIRES_CODE=false` is ignored for `super_admin`: disabling MFA always needs the code.
- A Super Admin with active MFA needs a step-up for the MFA setup and confirm routes. The first enrolment and the other roles are unchanged.

### Known limits
- The browser dialog and the per-IP step-up limit were not verified on a running stack. Tests and API checks passed on an isolated compose stack (2026-11-29).
- Changing or removing the salt with a salted `storage` row stops the API and the worker at startup. Recover with `noct-ctl settings reset storage`.
- Saving the same values again does not re-seal them with a new salt: change a value, or delete the section and save it again.
- A `super_admin` without MFA can enrol a factor with the session alone. Not protected: module enable and disable (except `auth_mfa`), demotion and deactivation of an `amministratore`, admin password reset, Turnstile settings.
- Step-up tokens are bearer tokens for 5 minutes and survive logout.
- With an unreadable TOTP secret, `/auth/mfa/verify` answers `500`. With an unreadable saved SMTP row, email-MFA step-up answers `202` but no mail is sent.

## 2026-11-28

### Added
- Settings from the web (super admin, `/admin/impostazioni`; API `/api/v1/admin/settings/...`): global SMTP, S3 storage, Turnstile, SSO client credentials per provider, and the backup destination. A saved section replaces the matching `NOCT_*` group, and deleting it returns to the environment. Secrets are write-only and sealed with `NOCT_SECRETS_KEY`. Storage changes are refused while objects exist unless the new settings reach the same data. Applied by API and worker within about 5 seconds, no restart. Table `instance_settings` (`crates/noct-platform/migrations/0006_schema_update.sql`). CLI: `noct-ctl settings show` and `noct-ctl settings reset <section>`.
- Tenant SMTP: a blog owner can set the SMTP of a blog, and every user can set their own (`/api/v1/blogs/{slug}/newsletter/smtp`, `/api/v1/me/newsletter/smtp`, with `/test` for each). Campaigns use blog SMTP, then owner SMTP, then global SMTP. Account mail always uses global SMTP. Platform: switch `custom_smtp_allowed` (default off; always on in `solo`). Migration `modules/newsletter/migrations/0002_schema_update.sql` (`ADD` tables and column). Ports 25, 465, 587 and 2525 only, TLS or STARTTLS mandatory.
- `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` (newsletter module, default `false`): allows tenant SMTP to private networks and IP literals. Development only.
- Admin UI: cards for SMTP, storage, Turnstile, SSO and backup destination; blog newsletter tab and profile card for tenant SMTP.
- GDPR: the account export has a `newsletter_smtp` section without passwords. Erasure deletes the user's SMTP row and the blog rows they configured.
- Public link map per Space: `GET /api/v1/blogs/{slug}/graph` (no login) and the page `/{blog}/mappa` (on the primary blog of `solo`: `/mappa`). The owner enables it with the blog field `public_map_enabled` (default `false`, owner only), in Settings > Features. With the setting off, both return `404`. Only published, visible posts of that Space are shown. `limit` 1 to 800, default 300. Rate limit 120 requests per minute per IP. When enabled, the page is listed in the sitemaps and has a nav entry. Migration `crates/noct-blogs/migrations/0005_schema_update.sql` (`ADD COLUMN`). Code: `modules/graph`, `frontend/src/app/[blogSlug]/mappa/page.tsx`.
- Media library: title per image (`media_files.title`, max 200 characters, trimmed; migration `crates/noct-media/migrations/0002_schema_update.sql`, `ADD COLUMN`). Editable with `PATCH /api/v1/blogs/{slug}/media/{media_id}`.
- Media library: `POST /api/v1/blogs/{slug}/media/delete` deletes several unused images at once (`{ids}`, 1 to 100). It returns `deleted` and `blocked` (`reason`: `in_use` or `not_found`, with `used_in`). Audit event `media.deleted`.
- Media library: `used_in` lists every reference with `kind` (for example `post`, `post_cover`, `revision`, `blog_cover`, `page`, `newsletter`, `legal`, `avatar`). Code: `crates/noct-media/src/usage.rs`.
- Media manager UI, shared by `/dashboard/media` and the blog Media tab: search, filters (unused, no alt, with warning, blog), sort, a detail panel with copy URL and copy Markdown, and bulk delete of unused images. Images in use cannot be selected.
- Image metadata: single posts (by id and by permalink, and in create and update responses) and single static pages return `image_metadata`, a map `{url: {title, caption, alt_text}}`. Lists do not carry it. Images with no metadata are omitted.
- Media bibliography entries expose `title` and `caption`. `alt_text` falls back to the library alt when the content has none.
- Lightbox: shows the image title and caption. Alt text written in the content wins over the library alt.
- Public index pages (`bibliografia`, `link`, `media`, `mappa`) share a new header and toolbar (`frontend/src/components/blog/PublicIndexHeader.tsx`, `PublicIndexParts.tsx`). Bibliography entries are cards with one filter and sort bar. Link entries are grouped by domain with citation counts. Media tiles are 4:3 with 1 to 4 columns.
- Dashboard and admin menus are grouped under headings. The mobile tab bar shows four tabs and an "Altro" (More) sheet that lists every item.

### Changed
- SMTP: `NOCT_SMTP_USE_TLS=true` with port 465 now means implicit TLS. Before, it used STARTTLS, which failed on 465. Ports other than 465 keep STARTTLS. Each send and each health check stops after 15 seconds.
- SSRF guard: IPv4-compatible (`::/96`) and IPv4-translated IPv6 addresses are blocked, and so are 6to4 and Teredo addresses whose embedded IPv4 is blocked. Applies to link preview, Git sync and tenant SMTP.
- Setting `NOCT_SECRETS_KEY` later no longer breaks TOTP secrets and Git credentials sealed with the JWT-derived key: they still open, and new values use the dedicated key (no re-encryption). Git sync uses `NOCT_SECRETS_KEY` even when `auth_mfa` is off. Web settings require the dedicated key.
- `Config` `Debug` redacts the database, Redis and NATS URLs, the JWT secret, `revalidate`, and the SMTP and S3 credentials.
- `noct-ctl dead-letters` needs the database.
- Solo: fragments are off. Every fragment route (`/posts/{id}/fragments`, `/users/me/fragments`, `/fragments/{id}`) returns `404`. The fragments page `/dashboard/frammenti` returns not found, and the reader shows the post body without highlights. Saved fragments stay in the database. The GDPR export and account erasure still handle them.
- Solo: the "Segnala" (Report) button is hidden for logged-in users in the UI. Anonymous readers and platform mode are unchanged. The report API is unchanged.
- Media delete (`DELETE /api/v1/blogs/{slug}/media/{media_id}`): any reference blocks deletion with `409`, in any Space, in a post or page content or cover, a revision, a comment, a newsletter campaign, a legal text, a profile or avatar, or the blog cover. One post can appear once per kind.
- Forms: long help texts are shown under the field with `FieldHelp`, not inside the label.
- Solo sitemaps and crawl rules: the primary blog's `/mappa` is listed when the map is enabled. Its `robots.txt` `Disallow` list includes `/mappa` when the primary blog opts out.

### Security
- Web secrets are write-only in the API, sealed at rest, and never logged or audited. Each change is audited (field names only).
- Tenant SMTP and the web SMTP refuse link-local addresses on save and test. Tenant SMTP pins the resolved address for each job and blocks private addresses unless `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` is set.

### Fixed
- Solo (in-memory bus): background jobs and events were lost after a module toggle or a web settings change, because the consumer restart left a dead consumer registered. Events published during the restart now reach the new consumer.

### Known limits
- The media delete takes share locks on the searched tables (5 seconds `lock_timeout`). A timeout returns a server error, not `409`. An editor who still holds the image URL can save it after the delete commits.
- Substring match on URLs: an external URL that contains an image URL blocks its deletion. Percent-encoded URLs are not found.
- The public map has no search and no list view. It loads only the posts of the requested Space.
- Image metadata in posts and bibliographies reads only the library of the same Space. Raw HTML `<img>` and the blog cover are not resolved.
- Public index pages have no pagination (the API returns full lists).
- Visual and live checks at 375, 768 and 1280 px are pending.
- Web settings: no MFA or re-authentication step before changing the backup destination (closed in 0.2.2 by the step-up, but a `super_admin` without MFA can still enrol a factor; see above). No key rotation tool: changing `NOCT_SECRETS_KEY` makes the saved secrets unreadable (re-enter them). `noct-ctl settings reset storage` skips the object guard.
- Web settings: a replica can apply a change up to about 5 seconds after the others. The runtime SMTP mailer resolves the saved host again without a check. Tenant SMTP: no successful TLS send is covered by tests (no trusted test server).
- Memory bus (solo): a process restart still loses queued messages. A consumer name that never comes back keeps a queue that grows until restart.
- Web settings verified live on compose (solo and platform) through the HTTP API. Not verified: K3s, the browser forms, tenant SMTP delivery over TLS, use of the web Turnstile and SSO keys, a successful backup destination test and backup run.
- Web storage settings accept `http` for localhost only: the compose endpoint `http://garage:3900` cannot be saved from the web.

## 2026-11-27

### Security
- Updated `ammonia` (4.2.5, mutation XSS in SVG/MathML), `lettre` (0.11.24, SMTP injection and denial of service), `pulldown-cmark` (0.13.6, quadratic parsing) and `url` (2.5.9, stack overflow).
- CI: `cargo audit` ignores two advisories on crates that are in `Cargo.lock` but never compiled (`libsqlite3-sys`, `rsa`), see `.cargo/audit.toml`. The supply-chain job has `checks: write`, needed to publish the audit report.

### Added
- Live search: a search modal with suggestions while typing (2 to 100 characters, 8 suggestions, 300 ms debounce). Results pages are paginated at 20 per page, up to page 1000. Frontend: `frontend/src/components/SearchModal.tsx`, `frontend/src/lib/search*.ts`.
- Search API: `q` longer than 200 characters returns `422`; `GET /search/posts` and `GET /blogs/{slug}/search` are rate-limited to 120 requests per minute per IP (`429` with `Retry-After`). See [docs/API.md](docs/API.md#search).

### Changed
- Solo mode: the primary blog's sub-pages are served at the domain root: `/pagina/...`, `/pub/...`, `/bibliografia`, `/media`, `/link`, `/search`. The old `/<primary-slug>/...` addresses of those pages and of the feed files answer `308` to the root path. With `NOCT_SUBDOMAINS_ENABLED=true` the root routing applies to the apex host only; with `false` it applies to every host. Routing: `frontend/src/proxy.ts` and `frontend/src/lib/solo-routing.ts`.
- Solo mode: the root sitemap and the per-Space sitemap list the primary blog's `/pagina/` and `/pub/` entries at their root paths.
- Solo mode: a primary blog that opts out of search or AI crawling gets `Disallow` lines for its root routes (never `Disallow: /`). Code: `PRIMARY_ROOT_DISALLOW` in `crates/noct-posts/src/seo.rs`.
- Solo mode: slugs `bibliografia`, `link`, `media`, `pagina` and `pub` are site routes. New Spaces cannot take them (`400`). The primary blog gets a suffixed slug (`-2`, `-3`, ...) when its title matches one of them.
- Solo mode: at startup the backend logs one warning line with the existing Spaces whose slug collides with a site route. It does not rename or delete them. Code: `warn_route_collisions` in `crates/noct-blogs/src/primary.rs`. Upgrade note: owners of such a Space must rename it by hand.
- Solo mode: the primary blog's address and links never include its slug in the server-rendered home and blog directory.
- Frontend: the per-Space sitemap is read without cache, so a Space that turns indexing off leaves the sitemaps and `robots.txt` at once. Cost: one backend call per request.
- Backend: the paths of a Space's sub-pages come from one helper, `space_path_for` in `crates/noct-core/src/permalink.rs` (`/` for the primary blog's home in `solo`, root paths for its sub-pages).

### Fixed
- Editor: a multi-image upload closed the picker without adding anything. The paragraph inserted after the gallery replaced the gallery node. Both nodes are now inserted in one operation. Regression test: `insertGalleryBlock`.

## 2026-11-25

### Added
- Image gallery in posts (E04, code complete; live and browser checks pending). Markdown format: a fenced block with info string `gallery`, one image per line, max 10 lines. A gallery with one image is saved as a plain image. Sensitive tiles use the `sensitive` or `sensitive:<categories>` title, as single images do.
- Backend: `POST` and `PATCH` of a post return `400` when a `gallery` block has more than 10 image lines (`rules::validate_galleries`, `MAX_GALLERY_IMAGES = 10`). Drafts are checked too.
- Public post: gallery layouts for 1, 2, 3 and 4 or more images. With more than 4 images, the fourth tile shows "+N" (N = images beyond four). The lightbox moves through the whole gallery (arrows, Home/End, Escape, focus back to the opener). Sensitive tiles are skipped until revealed.
- Editor: gallery block with a multi-file picker (1 to 10 files per upload, one `POST /blogs/{slug}/media` per file, per-file errors and retry), alt text, move up/down and remove for each image. Alt text loses `[` and `]` on save.
- Newsletter: the gallery is sent as a sequence of plain images.
- Tests: unit tests for `validate_galleries`, `expand_gallery_fences`, the frontend gallery helpers, renderer, lightbox, editor node view, and a backend integration test for `post_media` with a gallery.
- Solo personal site: one primary blog per instance, created at the first registration and at backend startup (idempotent). Marker `platform_config.primary_blog_id` (migration `0005`, nullable, no foreign key). Title from the new optional `NOCT_SITE_NAME` or else the owner's username; audit event `blog.primary_created`. A blog removed by the purge job is recreated at the next restart. `GET /api/v1/config` returns `primary_blog_slug`. See [docs/API.md](docs/API.md#solo-mode-primary-blog-and-personal-site-routes) and [docs/CONFIGURATION.md](docs/CONFIGURATION.md#solo-personal-site).
- Frontend: `/` shows the primary blog in `solo`; `/post/<slug>` serves its posts; `/<primary>` and `/<primary>/<post>` redirect (308) to `/` and `/post/<post>`; root `feed.xml` and `atom.xml` serve the primary blog.
- Backend helpers: `AppState::is_solo()` and the permalink helper `noct-posts::permalink` (primary blog at `/post/<slug>`, others at `/<blog>/<slug>`).
- Tests: `solo_primary_blog`, `solo_primary_permalink`, `solo_slugs`, `solo_admin_config`, `solo_interests`, `solo_site_texts` (backend, against PostgreSQL) and Vitest tests for the solo UI.
- Workflow `publish-chart.yml`: publishes the Helm chart as an OCI artifact to `oci://ghcr.io/bytehawks-org/charts/notturni`. Pushes to `develop` publish `<chart version>-develop` and `<chart version>-develop.<sha7>` with `appVersion: develop` (default images tagged `develop`); `vX.Y.Z` tags publish that version. See [docs/HELM.md](docs/HELM.md#installing-from-the-oci-registry-no-clone).

### Changed
- CI and image publishing no longer reference the removed `migration/rust` branch (workflows `ci`, `codeql`, `sbom`, `publish-images`; the fixed `0.2.0-rust` image tag is gone). Images, chart `appVersion` and the Kubernetes manifests now use `0.2.1`, published by pushing the `v0.2.1` git tag. `docs/INSTALL.md` section 3.4 updated.
- Solo: the primary blog no longer counts toward `max_blogs_per_user` (creation and ownership transfer). Platform mode is unchanged, also when a marker is left over from a switch from `solo`. Tests: `solo_primary_blog` (solo limit, platform limit, leftover marker).
- Solo: the primary blog cannot be transferred. `POST /api/v1/blogs/{slug}/transfer` returns `400` ("Il blog primario non può essere trasferito."); the owner stays unchanged. Other blogs transfer as before. Platform mode is unchanged. Tests: `solo_primary_blog`.
- Solo: space slugs are checked only for format and collisions with site routes (no minimum length, no reserved list); create-space form shows the path address and no minimum length.
- Solo: `reserved_blog_names` is rejected by `PATCH /admin/config` (`400`) and returned as `[]`; the admin settings page hides the reserved-names and interests editors.
- Solo: user interests are off (`GET /api/v1/interests` returns `[]`, profile `PATCH` with a non-empty list returns `400`, UI hidden). Stored values stay in the database and in the GDPR export.
- Solo: `PUT /api/v1/admin/site-texts/{locale}` returns `403`; the `/admin/testi` page redirects to `/admin`. Footer texts stay editable.
- Texts in `.env.example` and the Helm chart now show the path address of a space as `/<slug>` (they said `/blog/<slug>`).
- Platform behaviour is unchanged.

### Fixed
- Frontend `getPrimaryBlogSlug()` revalidates every 5 seconds instead of using a long cache. A cached `null` from before the first registration no longer delays the home page and the redirects.
- Solo: the global sitemap and the per-Space sitemap list the primary blog as `/` and its posts as `/post/<slug>`, instead of the `/<slug>/<post>` addresses that redirect.

### Verified
- Live check on podman compose, solo and platform (2026-11-25): stack start, primary blog and routes, API restrictions, sitemaps. Not yet checked: the browser redirect of `/admin/testi` and the visual check of the solo UI. See [ROADMAP.md](ROADMAP.md).

## 2026-11-23

### Added
- Lean **solo** install profile: PostgreSQL, backend and frontend only, with local storage on a volume, in-memory cache and bus, and no image moderation. `.env.example` now defaults to it. See [docs/CONFIGURATION.md](docs/CONFIGURATION.md#deployment-profiles-solo-and-platform).
- `NOCT_SUBDOMAINS_ENABLED` (default `true`; solo sets `false`). The backend exposes it in the public config and in the admin infrastructure block, together with `worker_inline`, `local_storage_public_url`, `modules`, `bus` and `cache`; the frontend drops the wildcard CSP origin and the subdomain rewrite and shows path addresses when it is `false`.
- Compose profiles: `compose.yaml` starts the solo stack; `compose.platform.yaml` with `--profile platform` adds Redis, NATS, Garage, `s3-public`, moderation and the worker; `mail-relay` and `dev-mail` profiles for the SMTP relay and MailHog. The local storage lives in a named volume.
- `noct-ctl user create` and `POST /api/v1/admin/users` (Super Admin only), plus an admin form (`/admin/utenti/nuovo`): collaborator accounts in solo mode, where registration is closed. Generated passwords are shown once.
- `noct-ctl user reset-password`: password recovery without SMTP; revokes sessions and writes an audit event.
- Admin infrastructure panel (read-only) in `/admin/impostazioni` and a first-run wizard at `/admin/setup` that only prints `.env` and Helm values.
- Helm chart `helm/notturni` (solo by default, platform through values), a `helm` job in CI (`helm lint`, `helm template`, Helm 3.19.0) and chart tests. See [helm/notturni/README.md](helm/notturni/README.md), which also holds the manual smoke-test checklist. Deployment guide: [docs/HELM.md](docs/HELM.md).
- Files served from `/storage/` (local storage) now carry `X-Content-Type-Options: nosniff` and `Cache-Control: public, max-age=3600`; the former `no_store_sensitive` middleware is now `response_hardening`.
- Vitest and Testing Library for the frontend, with a CI job; tests for the in-memory bus across a restart (`solo_membus.rs`).

### Changed
- In solo the UI hides the verification seal and role labels, and replaces the automatic-moderation line of the media library with a manual-marking hint. Permissions and API fields are unchanged.
- `k8s/configmap.yaml` sets `NOCT_DEPLOYMENT_MODE=platform` and `NOCT_SUBDOMAINS_ENABLED=true` explicitly.
- The frontend allows the local storage origin in `img-src` (`NOCT_LOCAL_STORAGE_PUBLIC_URL`) and reads `NOCT_DEPLOYMENT_MODE` at runtime.
- Public media bibliography blurs images that are flagged sensitive or carry categories (marking by hand without the moderation module).
- Breaking for compose users: `podman compose up -d --build` no longer starts Redis, NATS, Garage, moderation or the worker. Use `-f compose.yaml -f compose.platform.yaml --profile platform`, and `scripts/gen-env.sh --platform` (new option) to generate and uncomment the S3 and Garage secrets.

### Documentation
- Solo and platform profiles, how to switch components on, MemoryBus limits, image moderation off (operator responsibility, GDPR and NIS2), collaborators and their roles, password recovery, the module-table caveat, Helm and compose installation, and the roadmap rows: [docs/CONFIGURATION.md](docs/CONFIGURATION.md), [docs/INSTALL.md](docs/INSTALL.md), [GETTING_STARTED.md](GETTING_STARTED.md), [ROADMAP.md](ROADMAP.md).

## 2026-10-25

### Added
- Spaces for blogs, wiki and docs, with a file tree, revisions, display modes and Git synchronization.
- Optional wiki and docs spaces (opt-in), synchronized over Git, also through SSH.
- Privacy and cookie policy pages, portal identity and SEO settings, sitemap, link map, and a list of known SSH hosts.
- Tag page and post actions.

### Changed
- Site URL, API URL and platform name are configurable at runtime in the frontend.
- Uploaded images are stored in WebP variants.
- Repository cleaned up after the Rust migration; Kubernetes manifests updated.
- A GitHub Action workflow was modified.

### Fixed
- Notes, tags and link cards rendering; full cache invalidation.
- Findings from Lighthouse audits.

## 2026-10-24

### Changed
- Backend and workers rewritten from Python to Rust in phases: declarative module system, core infrastructure, authentication and audit, blog, post and image core, categories, publications, notes, fragments, comments, discovery, follow and author views, two-factor authentication, external identity providers, profiles, newsletter, reports, custom domains and GDPR.
- The migration ends with removal of the legacy Python code, operational hardening and NATS JetStream for events and work queues.
- Migration plan revised toward a greenfield, declarative and modular design; decisions recorded, including hot activation of modules.
- Frontend fonts are self-hosted with Fontsource packages instead of `next/font/google`.
- GitHub Actions updated to runtimes on Node.js 24.
- Multi-architecture images are built on native runners and combined into one manifest. QEMU is no longer used.

### Added
- Images published from the `migration/rust` branch with the image tag `0.2.0-rust`. Kubernetes manifests point to this tag.

### Security
- Security review: example secrets are rejected at startup, Kubernetes hardening, and an installation guide.
- Rust core rule: no `unsafe` code.

## 2026-10-22

### Changed
- Object storage migrated from MinIO to Garage (S3-compatible).

## 2026-09-20

Tag `0.1.4-alpha` points to the Kubernetes image tag commit (`b5c1569`).

### Added
- Super Admin is excluded from the user directory. Per-blog storage quota and gold, silver and blue verification seals.
- Editor: text alignment and underline, code block syntax highlighting, monospace font, a two-row toolbar, and images picked from the media library (own blogs or all blogs).
- Dashboard links and languages for user interests.
- SSO sign-in buttons.
- Tests for the user directory, storage quota, verification seals and monospace font.

### Changed
- Gold and silver seal assignment inverted.
- Kubernetes: `local-path` storage class, MinIO image pulled from Quay, first-release configuration, central image tag through Kustomize `images`.
- MinIO exposed read-only on the `s3` host; `s3` added to the reserved blog names.
- Pull requests #43 and #44 merged (public release fixes on K3s).

### Fixed
- Content Security Policy with a per-request nonce, which unblocks login and registration in production.
- The SSO callback always ends with a redirect, never with raw JSON.
- SMTP: `SMTP_SSL` on port 465; STARTTLS only for other ports.

## 2026-09-19

Tag `0.1.1` points to the merge of pull request #42.

### Added
- Global search, user directory, user interests, and admin-initiated password reset.
- Newsletter and mailing list with double opt-in: subscription, management and sending, in backend and frontend. Campaign editing and cancellation, a rich editor, and alt text for cover images.
- Homepage languages with post counts, username availability check, password change, and multi-blog views.
- Kubernetes manifests for the worker and moderation services; cert-manager and production TLS.

### Fixed
- Infinite loop in the newsletter worker; the newsletter toggle shows the real state.
- Two diverging Alembic heads merged; `schema.sql` realigned.
- Six defects found in the review of pull requests #38 to #42, before the public release.

### Documentation
- ROADMAP and API reference updated.

## 2026-09-18

### Fixed
- Backend: security and correctness fixes from the post-merge review.
- Frontend and Kubernetes: accessibility, security and bug fixes.
- Compile errors in the reference frontend kit.
- Domain verification keeps its `failed` state after a page refresh.
- Remaining issues from the review pass; ROADMAP and API reference updated.

## 2026-09-17

Tags `0.1.2-aplha` and `0.1.3-aplha` (sic: tag names kept as they are in the repository) point to the merge of pull request #35.

### Added
- Subdomain-per-blog routing on K3s.

### Security
- CodeQL findings fixed: server-side request forgery (SSRF), polynomial regular expression (ReDoS), and URL sanitization.
- Security hardening for the alpha release.
- SAST and DAST fixes merged (pull request #37).

## 2026-09-16

### Added
- Public profile shows the verified domain as handle and signature. Avatar and favicon shown everywhere; post index with an H1 heading.
- Bibliography feature merged (pull request #32); profile fields and checks merged (pull request #31).

### Changed
- Performance and SEO: fixed N+1 queries for comments, server-side rendered public profile, `next/image`, lazy-loaded editor.

## 2026-09-15

### Added
- Profile verification: email confirmation with double check, username change cooldown, custom domain through DNS, badges, Fediverse ID, fixed sidebar.
- Structured notes in the editor, with a modal and optional bibliographic fields.
- Bibliography fields compatible with BibTeX (type, publisher or journal, year and date, URL).

### Changed
- Editor refinements: image lightbox, automatic slug, always-visible rail, collapsible sidebar.

## 2026-09-14

### Added
- Blog typography and layout applied to the public rendering.
- SEO: JSON-LD on posts; metadata on public profile and blog pages.
- Role-based access to the blog settings tabs.
- Optional blog cover image and favicon.
- Configurable audit log retention in the admin settings.
- RSS 2.0 and Atom 1.0 feeds, for the platform and for each blog.
- Link preview cache in Redis and in persistent storage, deduplicated by URL.
- Audit log entries for blog invitations, memberships and static pages.
- Pull request #30 merged (new UX and UI). Remaining hard-coded Italian strings moved to the i18n catalogs.

### Changed
- Three-column footer and bottom bar on every public page. Link back to the portal in the blog top bar.

## 2026-09-13

### Added
- Interface i18n with next-intl and 1:1 alignment with the design mockups (blocks A0 to A10): login and MFA, editor chrome, user profile, fragments shelf.
- Backend endpoints for the redesign: overviews, per-user lists, followed feed, directory with counts.
- Blog settings with a danger zone: pause, transfer, export, and deletion with a grace period.
- Extended comment queue: blocked users per blog, reporting to the platform, automatic closing.
- Reader reports, admin reports panel, and a mandatory audit note.
- Blog media library, blog notes as entities (type, URL or DOI, duplicates, merge, BibTeX export), and publications (post series as chapters, public index).
- Persisted platform settings, GDPR request queue, and per-account interface language.

## 2026-09-12

### Changed
- UI redesign, phases 1 to 5 (partial): new colour palette and fonts (Lora and Source Sans 3), primitive components, layout shell (dashboard shell, site header and footer, blog header), public blog directory at `/blogs`, restyle of the blog dashboard tabs (partial).
- Desktop sidebar of the dashboard and admin is always full height.

## 2026-09-07

### Added
- GitHub Actions workflow publishes images to GHCR.
- Kubernetes manifests adapted for a first test on K3s without domain or TLS.

### Security
- User session moved from `localStorage` to an httpOnly cookie, with CSRF protection.

### Changed
- SAST, DAST and SBOM reports are visible without blocking the pipeline.

## 2026-09-06

Tag `v0.1.0` points to the merge of pull request #13.

### Added
- Interface to create and revoke user API tokens.
- Rate limiting through Redis on login and link preview.
- Moderator role linked to a cross-blog comment moderation panel.
- Real SMTP delivery for the email OTP MFA code; containerized SMTP service for Podman and Kubernetes.
- Periodic backup of PostgreSQL and MinIO to an external S3 bucket.
- Self-service GDPR export and account deletion.
- Public comments: three modes, threads, and CAPTCHA for anonymous users.
- Fragments can be public or private, chosen at save time or later.
- QR code for TOTP setup, generated by the backend.
- Crawler opt-in, separately for search engines and AI or LLM crawlers, per blog and per post.
- SEO: `metadataBase`, canonical URLs, Open Graph, `sitemap.xml`.
- GitHub Actions for SAST, DAST and SBOM.
- Public homepage for each blog.

### Changed
- URL structure: platform pages under `/p/{slug}`, admin sections under `/admin/*`, post permalinks without date (`/{blog}/{slug}`).
- Audit log records the web or API channel, blog alias and comment moderation.
- Blog typography and palette limited to the product aesthetic guidelines.

### Documentation
- Internal link audit documented after the URL restructuring.

## 2026-09-05

### Added
- Audit log system: writes, retention, archive and query.
- Local filesystem storage backend (`localstorage`).

### Changed
- Storage client naming generalized from MinIO to S3.
- Delivery optimizations and code reorganization (ROADMAP.md section 6).
- Pull requests #9, #10 and #11 merged (administration, local storage, audit log).

## 2026-09-04

### Added
- Fragments: highlighting and a personal collection of text excerpts.
- Platform administration as a separate app, with a blog section and search.
- Post moderation in the administration area.
- Super Admin bootstrap through environment variables, without manual database steps.

### Changed
- Administration moved into a separate frontend app (`frontend/admin/`), then brought back into a single frontend app.
- Pull requests #7 and #8 merged (fourth batch and fragments).

## 2026-09-03

### Added
- Multilingual static pages, user identity, and a Bluesky-style composer.

### Fixed
- Blur, link card and blank line issues after media and links.

## 2026-09-02

### Changed
- Feature branches merged into the main line: pull requests #1 (WYSIWYG editor), #2 (second batch) and #3 (third batch).

## 2026-09-01

### Added
- Blog, user and editor features: visibility and invitations, user mentions, footnotes.

### Documentation
- Internal development guidelines revised for block-based work sessions.

## 2026-08-31

### Added
- Readable permalinks and a public post page, without subdomain.
- Homepage: chronological feed of posts from all blogs, with a trending section.
- Tags on posts (maximum 5), with hashtag extraction from the text.
- Categories per blog and a category filter in the feed.
- Extended user profile: name, country, mother tongue and fallback languages.
- Blog pen name and default author display name; configurable social links.
- Editor: H1 to H3 headings, tables, image alt text, language picker for translations, and tag labels on the public post page.
- Self-hosted image moderation service (`moderation/`), with an NSFW classifier. Sensitive images are blurred and revealed on click.

### Changed
- Editor restyled: no borders, larger serif title, and actions moved to the top.

### Documentation
- README updated with implemented features and open work.

## 2026-08-30

### Added
- First commit of the project.
- Rich text editor (Tiptap) and cover image for posts.
