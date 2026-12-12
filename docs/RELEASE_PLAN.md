# First production release: module assessment and priorities

This page assesses each module for completeness and proposes which modules go into the first production release,
and in which state. It is a **proposal**: the owner decides the release content. Update it when a module changes
status in [ROADMAP.md](../ROADMAP.md), which stays the source of truth for the status of each feature.

Assessment date: 2026-12-12, version **0.3.28**. Module data: [MODULES.md](MODULES.md).

## Contents

1. [Method](#1-method)
2. [Priority levels](#2-priority-levels)
3. [Core modules](#3-core-modules)
4. [Optional modules](#4-optional-modules)
5. [Value and maturity map](#5-value-and-maturity-map)
6. [Proposed release configuration](#6-proposed-release-configuration)
7. [Work before the release](#7-work-before-the-release)
8. [Cross-cutting release blockers](#8-cross-cutting-release-blockers)

## 1. Method

Each module gets two scores from 1 (low) to 5 (high).

| Score | Based on |
| --- | --- |
| **Maturity** | Status in ROADMAP.md (✅ / 🟡); size of the code; unit tests in the module; API integration tests that use it (`bins/noct-api/tests`); live check on a running stack; dependency on external services that were never tested for real. |
| **Value** | Weight in the product vision ([ABSTRACT.md](ABSTRACT.md)): microblogging and newsletters, multilingual, GDPR and EU focus, clean editor, moderation. Legal duties (GDPR, ePrivacy, DSA notice and action) count as high value. |

Evidence columns: **LOC** = lines of Rust in `src/`; **UT** = unit tests in the module; **IT** = API test files that
use the module; **Live** = verified on a running stack (✅ yes, ◐ partly, ✗ no).

## 2. Priority levels

| Level | Meaning | State in the release |
| --- | --- | --- |
| **P0** | Needed for the release: legal duty or core of the product. | On, locked with `modulesEnabled`. |
| **P1** | Complete and useful. Low risk. | On by default; the admin can switch it off. |
| **P2** | Works, but has open checks or depends on services never tested for real. Released as **beta**. | Off by default (not in `modules`); the admin can switch it on. |
| **P3** | Not ready, or outside the scope of the first release. | Off, locked with `modulesDisabled`. |

```mermaid
flowchart LR
  P0["P0<br/>on + locked"] --> P1["P1<br/>on, can be switched off"] --> P2["P2 beta<br/>off, can be switched on"] --> P3["P3<br/>off + locked"]
```

## 3. Core modules

Core modules are always on. Their release state depends on the cross-cutting items in [§8](#8-cross-cutting-release-blockers).

| Module | Status | Open points for the release |
| --- | --- | --- |
| `users`, `events`, `platform` | ✅ | — |
| `audit` | 🟡 | Event coverage is partial (see the ROADMAP row "Audit log of sensitive actions"). Retention and archive are done. |
| `auth` | ✅ | Reader accounts in solo: live check open. |
| `blogs` | 🟡 | The physical rename blog → Space is postponed (only terminology). Not a blocker. |
| `posts`, `media`, `profiles` | ✅ | Performance pass partial (see ROADMAP §6). |
| `admin` | 🟡 | The admin dashboard is partial (ROADMAP §1). The help texts under form fields still need a visual check. |

## 4. Optional modules

| Module | LOC | UT | IT | ROADMAP | Live | Maturity | Value | **Priority** | Reason |
| --- | ---: | ---: | ---: | :-: | :-: | :-: | :-: | :-: | --- |
| `gdpr` | 480 | 0 | 7 | ✅ | ✅ | 4 | 5 | **P0** | Legal duty (art. 17, 20). Add unit tests for the deadline logic. |
| `legal` | 1235 | 15 | 5 | ✅ | ◐ | 4 | 5 | **P0** | Privacy notice and cookie policy are mandatory. Brings `pages` with it. |
| `pages` | 550 | 0 | 15 | ✅ | ✅ | 4 | 5 | **P0** | Needed by `legal`; site pages (About, Contact). |
| `comments` | 1213 | 3 | 17 | ✅ | ✅ | 5 | 5 | **P0** | MVP criterion: comments with moderation. |
| `reports` | 378 | 0 | 7 | ✅ | ✅ | 4 | 5 | **P0** (platform) / P1 (solo) | DSA notice-and-action mechanism on a multi-user platform. |
| `auth_mfa` | 733 | 4 | 8 | ✅ | ✅ | 5 | 5 | **P0** | MVP criterion: MFA TOTP. |
| `newsletter` | 2528 | 18 | 15 | ✅ | ✅ | 5 | 5 | **P0** | Core of the product (microblogging **and** newsletters). Needs SMTP. |
| `backup` | 206 | 1 | 4 | ✅ | ◐ | 4 | 5 | **P0** | MVP criterion: S3 backup. Needs an external S3 for the infrastructure backup. |
| `discovery` | 712 | 0 | 7 | ✅ | ✅ | 4 | 5 | **P0** (platform) / P1 (solo) | Portal feed, search, follows: the "aggregator" of the vision. |
| `image_moderation` | 8 | 0 | 3 | 🟡 | ✅ | 4 | 4 | **P0** (platform) / n.a. (solo) | Platform with uploads from strangers. Solo has no moderation service. |
| `branding` | 701 | 6 | 7 | ✅ | ✅ | 5 | 4 | **P1** | Portal identity and SEO. |
| `link_preview` | 411 | 7 | 2 | ✅ | ✅ | 5 | 3 | **P1** | Editor feature, small, SSRF protected. |
| `taxonomy` | 141 | 0 | 13 | ✅ | ✅ | 5 | 4 | **P1** | Categories: basic blog feature. |
| `notes` | 1170 | 7 | 8 | ✅ | ✅ | 5 | 3 | **P1** | Footnotes and bibliographies. |
| `publications` | 415 | 0 | 8 | ✅ | ✅ | 4 | 4 | **P1** | Series and book-style collections. |
| `fragments` | 246 | 1 | 5 | ✅ | ✅ | 4 | 3 | **P1** (platform) | Off in solo by design. |
| `interests` | 236 | 1 | 5 | ✅ | ✅ | 4 | 3 | **P1** (platform) | Off in solo by design. |
| `export` | 1378 | 4 | 7 | 🟡 | ✗ | 3 | 4 | **P1** | Data portability and trust ("you can leave"). Live check of the archives in the target CMS open. |
| `import` | 2161 | 11 | 5 | 🟡 | ✗ | 3 | 4 | **P1** (beta label) | Onboarding from WordPress and Ghost is an adoption driver. Live check open; mark the screen as beta. |
| `custom_fields` | 668 | 2 | 3 | 🟡 | ✗ | 3 | 2 | **P2** | Niche for a first release; "required" fields and filters open. |
| `snippets` | 1469 | 7 | 3 | 🟡 | ✗ | 3 | 2 | **P2** | Power-user feature; live check open. |
| `layouts` | 1140 | 9 | 2 | ✅ | ✗ | 3 | 3 | **P2** | Large surface (builder, preview, newsletter frame); live check open. Without layouts the default pages are shown. |
| `graph` | 559 | 8 | 4 | 🟡 | ◐ | 3 | 2 | **P2** | 800-post limit, no cache. |
| `wiki` | 1487 | 9 | 8 | ✅ | ◐ | 4 | 3 | **P2** | Tied to the experimental Space types (`NOCT_EXPERIMENTAL_FEATURES`). Release together with that flag. |
| `auth_sso` | 842 | 6 | 6 | 🟡 | ✗ | 2 | 3 | **P2** | Never tested end to end with real providers. Enable one provider at a time after a real test. |
| `custom_domains` | 1266 | 7 | 5 | 🟡 | ◐ | 3 | 3 | **P2** (platform) | DNS and TLS reconciler not checked on a real cluster. User seal works. |
| `git_sync` | 1601 | 11 | 2 | 🟡 | ✗ | 2 | 2 | **P2** | Not verified against a real SSH server, GitHub or GitLab. |
| `federation` | 5634 | 29 | 9 | 🟡 | ✗ | 3 | 2 | **P3** | Off by default; large surface; not verified between live instances. After the release. |
| `directory` | 890 | 2 | 2 | 🟡 | ✗ | 2 | 1 | **P3** | Needs `federation`; authority only for the project instance. |
| `sandbox` | — | — | — | — | — | — | — | **excluded** | Test bench, not compiled in the product. |

Count: P0 = 10 (platform), P1 = 9, P2 = 8, P3 = 2.

## 5. Value and maturity map

```mermaid
quadrantChart
  title Value vs maturity (optional modules)
  x-axis Low maturity --> High maturity
  y-axis Low value --> High value
  quadrant-1 Release now
  quadrant-2 Finish first
  quadrant-3 Postpone
  quadrant-4 Release, low priority
  gdpr: [0.75, 0.95]
  legal: [0.72, 0.93]
  comments: [0.92, 0.9]
  auth_mfa: [0.9, 0.88]
  newsletter: [0.88, 0.96]
  backup: [0.7, 0.85]
  reports: [0.74, 0.82]
  discovery: [0.76, 0.8]
  export: [0.5, 0.72]
  import: [0.52, 0.7]
  auth_sso: [0.3, 0.55]
  layouts: [0.48, 0.5]
  wiki: [0.66, 0.52]
  custom_domains: [0.45, 0.48]
  git_sync: [0.28, 0.32]
  federation: [0.42, 0.3]
  directory: [0.25, 0.15]
  snippets: [0.5, 0.3]
  graph: [0.52, 0.28]
  custom_fields: [0.5, 0.25]
  taxonomy: [0.9, 0.7]
  notes: [0.88, 0.55]
  link_preview: [0.92, 0.45]
```

## 6. Proposed release configuration

Helm values for a **platform** release. P2 modules are absent from `modules`, so they start off and the admin can
switch them on as beta. P3 modules are locked off.

```yaml
mode: platform
moderation:
  enabled: true          # image_moderation (P0 on platform)
modules:                 # P0 + P1 (first install)
  - gdpr
  - legal
  - pages
  - comments
  - reports
  - auth_mfa
  - newsletter
  - backup
  - discovery
  - branding
  - link_preview
  - taxonomy
  - notes
  - publications
  - fragments
  - interests
  - export
  - import
modulesEnabled:          # P0: locked on (legal brings pages)
  - gdpr
  - legal
  - comments
  - reports
  - auth_mfa
modulesDisabled:         # P3: locked off (federation brings directory)
  - federation
```

For a **solo** release, use the same lists without `fragments`, `interests` (always off in solo) and `reports` in
`modulesEnabled` (a single author has less need for reports). Keep `newsletter` and `backup` on only when SMTP and
an external S3 are set.

`newsletter`, `backup` and `discovery` are P0 but are not in `modulesEnabled`: they depend on SMTP, external S3 and
the platform mode. Lock them only on an installation where these services exist.

## 7. Work before the release

| Priority | Module | Work | Size |
| --- | --- | --- | --- |
| P0 | `gdpr` | Unit tests for the request deadline and the anonymization steps. | S |
| P0 | `legal` | Legal review of the it/en templates (owner and DPO). | M (non-technical) |
| P0 | `backup` | Restore drill from the external S3 on a clean stack (see `docs/book/*/admin/11-backup-and-restore.md`). | M |
| P0 | `newsletter` | Delivery test with a real SMTP provider (SPF, DKIM, DMARC); bounce handling review. | M |
| P0 | `reports` | Check the DSA notice-and-action flow end to end (report → admin action → audit). | S |
| P0 | all | Live run of the module matrix on the compose stack (switch each module off and browse the screens). | M |
| P1 | `import`, `export` | Round trip WordPress → Notturni → WordPress on a real site; beta label on the import screen. | M |
| P1 | `taxonomy`, `pages`, `publications`, `discovery` | Unit tests (today only API tests). | S |
| P2 | `auth_sso` | Real test per provider before enabling it. | M |
| P2 | `custom_domains` | Real domain and certificate on the cluster. | M |
| P2 | `git_sync` | Real test with GitHub/GitLab over HTTPS and SSH. | S |
| P2 | `layouts`, `snippets`, `custom_fields` | Live check on compose. | M |

Size: S < 1 day, M = 1–3 days.

## 8. Cross-cutting release blockers

These items are not tied to a module, but they block or condition a production release.

| Item | ROADMAP status | Why it matters |
| --- | --- | --- |
| Helm chart: platform profile smoke test on a real cluster | partial | Only solo was verified by the owner. |
| Resource requests and limits measured on a cluster | to-do | The defaults are estimates. |
| Live compose check of the blocks from 0.3.19 to 0.3.27 | open | Several modules are verified by tests only. |
| Admin and user dashboards complete and responsive | 🟡 | MVP criterion. |
| Performance pass (Lighthouse, mobile first) | 🟡 | Public pages are the first impression. |
| Monitoring in production (token, scraping, alerts) | ✅ code, not verified on a cluster | See [MONITORING_STACK.md](MONITORING_STACK.md). |
| Clustering and HA | ⚪ | Acceptable for a single-node first release; document the RPO and RTO of the backups. |
| `blog.notturni.eu` official blog | ⚪ | Can be a normal Space at the start. |
| Grafana license (AGPL-3.0) | owner decision | Only if Grafana is offered to users or changed. |
