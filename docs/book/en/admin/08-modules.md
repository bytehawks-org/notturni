# 8. Modules

Notturni is split into core crates and optional modules. The core crates are always active. Each optional
module adds a feature: routes, scheduled jobs, event consumers, database tables and settings. An
administrator can switch a module off. The instance then stops serving its routes and running its jobs,
and its data stays in the database.

This chapter lists the modules and explains how the switch works. It gives, for each optional module, its
purpose, its default state, its dependencies, its settings, its main routes and the effect of switching it
off. The Super Admin switches modules from the page `/admin/moduli` or with the admin API (see 8.3).

The module matrix (core and optional modules, dependencies, cross-module reads, hidden screens) is in
[docs/MODULES.md](../../../MODULES.md). The proposed priority of each module for the first release is in
[docs/RELEASE_PLAN.md](../../../RELEASE_PLAN.md).

## Contents

- [8.1 Core and optional modules](#81-core-and-optional-modules)
- [8.2 How the active set is decided](#82-how-the-active-set-is-decided)
- [8.3 Switch a module on or off](#83-switch-a-module-on-or-off)
- [8.4 Dependencies](#84-dependencies)
- [8.5 Effects of switching a module off](#85-effects-of-switching-a-module-off)
- [8.6 Module reference](#86-module-reference)
  - [8.6.1 `auth_mfa`](#861-auth_mfa) · [8.6.2 `auth_sso`](#862-auth_sso) · [8.6.3 `backup`](#863-backup)
  - [8.6.4 `branding`](#864-branding) · [8.6.5 `comments`](#865-comments) · [8.6.6 `custom_domains`](#866-custom_domains)
  - [8.6.7 `custom_fields`](#867-custom_fields)
  - [8.6.8 `directory`](#868-directory) · [8.6.9 `discovery`](#869-discovery) · [8.6.10 `export`](#8610-export) · [8.6.11 `federation`](#8611-federation)
  - [8.6.12 `fragments`](#8612-fragments) · [8.6.13 `gdpr`](#8613-gdpr) · [8.6.14 `git_sync`](#8614-git_sync)
  - [8.6.15 `graph`](#8615-graph) · [8.6.16 `image_moderation`](#8616-image_moderation) · [8.6.17 `import`](#8617-import) · [8.6.18 `interests`](#8618-interests)
  - [8.6.19 `layouts`](#8619-layouts) · [8.6.20 `legal`](#8620-legal) · [8.6.21 `link_preview`](#8621-link_preview) · [8.6.22 `newsletter`](#8622-newsletter)
  - [8.6.23 `notes`](#8623-notes) · [8.6.24 `pages`](#8624-pages) · [8.6.25 `publications`](#8625-publications)
  - [8.6.26 `reports`](#8626-reports) · [8.6.27 `sandbox`](#8627-sandbox) · [8.6.28 `snippets`](#8628-snippets)
  - [8.6.29 `taxonomy`](#8629-taxonomy) · [8.6.30 `wiki`](#8630-wiki)
- [8.7 Common tasks](#87-common-tasks)

## 8.1 Core and optional modules

**Core crates** are always active. They cannot be switched off. A request to disable one returns HTTP 400
with the message `A core module is always active and cannot be disabled.`

| Core crate | Role |
| --- | --- |
| `admin` | Administration API and the admin sections |
| `audit` | Audit register and its retention |
| `auth` | Sign-in, sessions, registration and Super Admin bootstrap |
| `blogs` | Spaces |
| `events` | Event dispatch and the job queue |
| `media` | Upload and file storage |
| `platform` | Platform settings (`platform_config`) |
| `posts` | Posts |
| `profiles` | Public profiles |
| `users` | Accounts and roles |

**Optional modules** live under `modules/`. There are 30 of them (29 product modules and the `sandbox` test bench), all at version 0.3.30. Each one has a
`module.toml` file. It declares the module name, `kind = "optional"`, `default_enabled`, the `requires`
list, the configuration keys (with their environment variables), the jobs, the events and the lifecycle
hooks. The `modules/sandbox` module is a test bench and is not a product feature.

Three optional modules are off by default: `directory`, `federation` and `sandbox`. The other 27 optional
modules are on by default.

## 8.2 How the active set is decided

Four sources set the active set. The lists fixed by the operator (item 0) always win. For the other
modules, the table in the database has the highest precedence after the first start.

0. **`NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED` at every start** (Helm: `modulesEnabled` /
   `modulesDisabled`). Two comma-separated lists of optional modules. At every start the backend writes
   these modules into `noct_modules`, over the value saved from the web UI, and the other replicas follow
   within seconds. Dependencies follow the lists. A module that a module of the first list requires is
   switched on. A module that requires a module of the second list is switched off. These modules show
   `locked: true` in `GET /api/v1/admin/modules`. In `/admin/moduli` their toggle is disabled, and
   `enable`/`disable` answers `409`. These cases stop the start with a clear error: a name in both lists,
   an unknown name, a core module in `NOCT_MODULES_DISABLED`, or two lists that the dependencies make
   incompatible. Remove a name from the list to give the module back to the web UI: it keeps its last
   state. Details and dependency table:
   [CONFIGURATION](../../../CONFIGURATION.md#modules-fixed-by-the-operator).

1. **Desired state in the database.** The table `noct_modules` holds the `enabled` flag of each optional
   module. The admin API writes this table. Each replica (API and worker) reads it and applies the change.
2. **`NOCT_MODULES` at start-up.** The variable is a comma-separated list of module names. At start-up the
   backend checks every name. An unknown name stops the start, and the error lists the known modules.
   The backend then makes sure that each optional module has a row in `noct_modules`. For a module
   without a row, the value is `true` if the module is in `NOCT_MODULES`, otherwise `false`. A module
   that already has a row keeps its stored value. Changing `NOCT_MODULES` later therefore does not switch
   a module that already has a row. Use the admin API to change a module after the first start.
3. **`default_enabled` in each `module.toml`.** Used when `NOCT_MODULES` is not set and a module has no
   row yet.

Core modules are always in the active set. A module that is listed as enabled in the database but has a
required module that is off stops the start, with the message `moduli non attivabili`. The API cannot
produce this state, because it checks the dependencies before it writes (see 8.4).

A row in `noct_modules` for a module that the binary does not contain is ignored, and a warning is logged.

Read the result with `GET /api/v1/admin/modules` (8.3). Each entry has two states:

- `enabled`: the desired state, as stored in the database.
- `active`: whether this replica runs the module now.
- `pending`: `true` while `enabled` and `active` differ.
- `error`: the last error of the module change, if one is recorded. It is shown only while `pending` is
  `true`.

Every replica checks the desired state every 5 seconds. The API replica that receives the request is
notified at once. A change rebuilds the router and the consumers of the replica. It also applies the
database migrations that the module needs. If a replica cannot apply a change, the module state records the
error, and the entry shows it in `error` while `pending` is `true`.

## 8.3 Switch a module on or off

Both routes need a token of a user with the platform role `super_admin`. Administrators with the role
`amministratore` cannot switch modules. The routes are called under the API prefix `/api/v1`.

| Method | Route | Effect |
| --- | --- | --- |
| `GET` | `/api/v1/admin/modules` | List all modules (core and optional) with their state |
| `POST` | `/api/v1/admin/modules/{name}/enable` | Set `enabled` to `true` |
| `POST` | `/api/v1/admin/modules/{name}/disable` | Set `enabled` to `false` |

From the web interface: **Administration → Modules** (`/admin/moduli`, `super_admin` only). Each optional module has a
toggle. A blocked toggle shows the reason (a required module is off, or an active module requires it). Core modules
are read-only. While a change is being applied, the page refreshes every 3 seconds.
The section **Experimental features** at the top lists `wiki` and `docs` (the Space types). They are read-only: an
experimental feature that is off is dimmed and says how to switch it on, with `NOCT_EXPERIMENTAL_FEATURES` (Helm
`site.experimentalFeatures`, for example `"wiki,docs"`) and a restart of backend and worker. Wiki and docs Spaces also
need the `wiki` module.

Each entry of the list has these fields: `name`, `version`, `kind`, `description`, `requires`,
`default_enabled`, `enabled`, `active`, `pending`, `error` and `required_by`. `required_by` lists the
enabled modules that require this module.

A change writes an audit entry: `module.enabled` or `module.disabled`, with the module name. A call that
does not change the state (for example `enable` on a module that is already on) returns the current state
and writes no audit entry.

Errors:

| Status | When |
| --- | --- |
| 400 | The module is core, a required module is off (enable), or an enabled module requires this one (disable) |
| 401 | The request has no valid token |
| 404 | The module name does not exist |
| 403 | A step-up is required and missing (`step_up_required`), or the caller does not have the `super_admin` role |

> **Note:** Turning off `auth_mfa` requires a step-up. No other switch requires one. Step-up is described in
> [6.16](06-admin-dashboard.md#616-step-up-confirming-sensitive-actions). The step-up token goes in the
> `X-Noct-Step-Up` header. It is valid for 300 seconds.

Example: enable the `newsletter` module. Replace the token values with your own.

```bash
curl -s -X POST "https://notturni.example.com/api/v1/admin/modules/newsletter/enable" \
  -H "Authorization: Bearer $TOKEN"
```

Example: disable `auth_mfa`, which needs a step-up token first:

```bash
# 1. Obtain a step-up token with the password (and the MFA code, if MFA is active)
curl -s -X POST "https://notturni.example.com/api/v1/admin/step-up" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"password": "<your-password>", "code": "123456"}'

# 2. Disable the module, with the token in the header
curl -s -X POST "https://notturni.example.com/api/v1/admin/modules/auth_mfa/disable" \
  -H "Authorization: Bearer $TOKEN" \
  -H "X-Noct-Step-Up: $STEP_UP_TOKEN"
```

The response of step 1 contains the field `step_up_token`. Use its value as `$STEP_UP_TOKEN`.

The `auth_mfa` module provides the second factor at sign-in. Turning it off removes that check from sign-in,
so accounts with MFA no longer need a second factor. For this reason the switch needs a step-up. Its setting
`NOCT_MFA_DISABLE_REQUIRES_CODE` controls a different action: disabling MFA on one account (see 8.6.1).

## 8.4 Dependencies

Each optional module lists the modules it needs in `requires`. Core modules are always active, so a
requirement on a core module is always met.

The admin API applies these rules when it changes the state:

- **Enable** is refused if a required module is off. The error names the missing modules and reads
  `` `<name>` richiede i moduli <list>: attivali prima. `` Enable the required modules first.
- **Disable** is refused if an enabled module requires the module. The error lists the dependent modules
  and reads `` `<name>` serve ai moduli attivi <list>: disattivali prima. `` Disable the dependent modules
  first.

The dependencies of all optional modules, from their `module.toml` files:

| Module | Requires |
| --- | --- |
| `auth_mfa` | `users`, `audit`, `auth` |
| `auth_sso` | `users`, `audit`, `auth` |
| `backup` | `users`, `blogs`, `posts`, `events` |
| `branding` | `users`, `audit`, `platform`, `media` |
| `comments` | `users`, `blogs`, `posts`, `audit` |
| `custom_domains` | `users`, `profiles`, `blogs`, `audit` |
| `custom_fields` | `users`, `blogs`, `posts`, `audit` |
| `directory` | `federation` (which requires `users`, `blogs`, `posts`, `audit`, `platform`, `events`) |
| `discovery` | `users`, `blogs`, `posts` |
| `export` | `users`, `blogs`, `posts`, `media`, `audit`, `events` |
| `federation` | `users`, `blogs`, `posts`, `audit`, `platform`, `events` |
| `fragments` | `users`, `blogs`, `posts` |
| `gdpr` | `users`, `audit` |
| `git_sync` | `users`, `blogs`, `posts`, `audit`, `events` |
| `graph` | `users`, `blogs`, `posts` |
| `image_moderation` | `media`, `platform` |
| `import` | `users`, `blogs`, `posts`, `media`, `audit`, `events` |
| `interests` | none |
| `layouts` | `users`, `blogs`, `audit` |
| `legal` | `users`, `audit`, `platform`, `blogs`, `pages` |
| `link_preview` | none |
| `newsletter` | `users`, `blogs`, `posts`, `events`, `audit` |
| `notes` | `users`, `blogs`, `posts` |
| `pages` | `users`, `blogs`, `audit` |
| `publications` | `blogs`, `posts` |
| `reports` | `users`, `blogs`, `posts`, `audit` |
| `sandbox` | `blogs`, `posts`, `events` |
| `snippets` | `users`, `blogs`, `posts`, `audit` |
| `taxonomy` | `blogs`, `posts` |
| `wiki` | `users`, `blogs`, `posts`, `audit` |

The `directory` module requires `federation`. Enabling `directory` therefore needs `federation` on first.
Disabling `federation` needs `directory` off first.

`legal` requires `pages`. Enabling `legal` needs `pages` on first, and disabling `pages` needs `legal` off
first.

## 8.5 Effects of switching a module off

The effects below come from the module framework and the tests of the admin API.

- **Routes.** The module's routes are removed from the router at the next reload. A request to a removed
  route returns 404. For example, with `pages` off, `GET /api/v1/pages` returns 404.
- **Menu and pages.** `GET /api/v1/config` lists the active optional modules (`modules`). The interface hides
  the entries of the modules that are off: admin and dashboard menus, tabs of the Space dashboard, items of
  the public Space navigation (wiki, publications, bibliography, map). The public pages of a module that is off
  (for example `/{space}/mappa` or `/p/{page}`) answer 404. With `discovery` off, the Space dashboard opens
  on the first available tab instead of the Overview.
- **Content of other modules.** Sitemaps, the link map and snippets no longer read the data of a module that
  is off (pages, publications, categories, custom fields, wiki links). Export, backup and the media usage
  checks still read it, so nothing is lost or deleted while the module is off.
- **Jobs and consumers.** The scheduled jobs and the event consumers of the module stop.
- **Data.** The module's tables stay in the database. Switching the module on again uses the same data.
  The tests check that the `pages` tables remain after a disable.
- **Lifecycle hooks.** A module contributes to the platform only through the hooks in `[lifecycle]`:
  - `extensions`: fields on blogs and posts (for example `category_id` for `taxonomy`). They are attached
    only while the module is active.
  - `login_gates`: a check at sign-in (only `auth_mfa` provides a second factor).
  - `personal_data`: the module's part of the GDPR export and erasure. **The export and erasure run
    only over the active modules.** Data of a module that is off is not included in an export or an
    erasure. Check this before you switch off a module that holds personal data (see
    [14. GDPR and compliance](14-gdpr-and-compliance.md)).
  - `admin_sections`: the module's section in the admin settings and overview.
  - `startup`: a hook that runs when the module starts (for example `interests`, `federation`, `directory`).
- **Image checks.** With `image_moderation` off, uploads are not classified. They are stored as not sensitive.

## 8.6 Module reference

Each sub-section describes one optional module. The tables list the settings that the module reads. The
environment variables are the names in the `env` field of each `module.toml`. Secrets belong in the
environment or in the secret store of the deployment, not in the database. The sections use these labels:

- **Default**: the value of `default_enabled`.
- **Requires**: the value of `requires` (see 8.4).
- **Mode**: **Platform mode only** or **Solo mode only** marks a module or feature that works in one mode.
  The mode is set by `NOCT_DEPLOYMENT_MODE`.

### 8.6.1 `auth_mfa`

**Purpose.** Two-factor sign-in. The user can add a TOTP app or an email code as a second factor. The module
provides the login challenge.

**Default:** on. **Requires:** `users`, `audit`, `auth`. **Mode:** both.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `secrets_key` | `NOCT_SECRETS_KEY` | unset | Key that encrypts the TOTP secrets at rest. If unset, the key is derived from the JWT secret. Changing the JWT secret then makes the stored TOTP secrets unreadable. Use a long random value, for example from `openssl rand -base64 32`. |
| `disable_requires_code` | `NOCT_MFA_DISABLE_REQUIRES_CODE` | `true` | Disabling MFA on an account needs a valid code (TOTP or email). `false` restores the v1 behavior, where no code is needed. Super Admins always need a code. |

**Routes.** `POST /auth/mfa/verify` (completes sign-in), `POST /auth/mfa/totp/setup`,
`POST /auth/mfa/totp/confirm`, `POST /auth/mfa/email/setup`, `POST /auth/mfa/email/confirm`,
`POST /auth/mfa/disable`. The disable route returns 202 without a `code`. With the email method, it sends
the code. It returns 204 with a valid `code`.

**Jobs.** `send_mfa_email` sends the email code. It retries up to 5 times, with waits of 10 seconds,
1 minute and 5 minutes.

**Lifecycle.** `login_gates`, `personal_data`.

**When off.** The module no longer provides the sign-in challenge, and the `/auth/mfa/*` routes return 404. The
switch-off needs a step-up (8.3).

**Related.** [10. Security](10-security.md).

### 8.6.2 `auth_sso`

**Purpose.** Sign-in with external providers: Google, Microsoft, GitHub and LinkedIn. An account is linked by
its email address. If the email matches an existing account, the callback asks for the second factor of that
account (`auth_mfa`) before it links the accounts.

**Default:** on. **Requires:** `users`, `audit`, `auth`. **Mode:** both.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `redirect_base_url` | `NOCT_OAUTH_REDIRECT_BASE_URL` | `http://localhost:8000` | Public origin of the backend. Register `<origin>/api/v1/auth/sso/{provider}/callback` at each provider. |
| `frontend_url` | `NOCT_FRONTEND_URL` | `http://localhost:3000` | Where the sign-in flow ends. |
| `google_client_id` / `google_client_secret` | `NOCT_OAUTH_GOOGLE_CLIENT_ID` / `NOCT_OAUTH_GOOGLE_CLIENT_SECRET` | empty | Google credentials. |
| `microsoft_client_id` / `microsoft_client_secret` | `NOCT_OAUTH_MICROSOFT_CLIENT_ID` / `NOCT_OAUTH_MICROSOFT_CLIENT_SECRET` | empty | Microsoft credentials. |
| `github_client_id` / `github_client_secret` | `NOCT_OAUTH_GITHUB_CLIENT_ID` / `NOCT_OAUTH_GITHUB_CLIENT_SECRET` | empty | GitHub credentials. |
| `linkedin_client_id` / `linkedin_client_secret` | `NOCT_OAUTH_LINKEDIN_CLIENT_ID` / `NOCT_OAUTH_LINKEDIN_CLIENT_SECRET` | empty | LinkedIn credentials. |
| `endpoint_base` | `NOCT_OAUTH_ENDPOINT_BASE` | empty | Tests only. Replaces the provider endpoints with `<base>/<provider>/...`. Leave it empty in production. |

The admin settings can also store the provider credentials (`PUT /api/v1/admin/settings/sso/{provider}`, which
needs a step-up).

**Routes.** `GET /auth/sso/{provider}/login` starts the flow. It redirects to the provider, and it stores the
state and the PKCE verifier in an httpOnly cookie. `GET /auth/sso/{provider}/callback` completes the flow.
It starts a session and redirects to the frontend, or it starts the second-factor challenge.

**Lifecycle.** `admin_sections`, `personal_data`, `login_gates`.

**When off.** The `/auth/sso/*` routes return 404. The provider buttons do not work. Accounts linked to a
provider keep their password and their other sign-in methods.

**Related.** [10. Security](10-security.md).

### 8.6.3 `backup`

**Purpose.** Two kinds of backup:

- A copy of the Markdown of each post, written to the content bucket when the post is published (event
  `posts.post.published`). The copy is not served publicly.
- A daily infrastructure backup: a Postgres dump (`pg_dump`, included in the image) and a mirror of the
  bucket, written to an external S3-compatible destination.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `events`. **Mode:** both.

| Setting | Environment variable | Meaning |
| --- | --- | --- |
| `s3_bucket` | `NOCT_BACKUP_S3_BUCKET` | Bucket of the external destination. Without it, the infrastructure backup is off. The post copies are still made. |
| `s3_endpoint_url` | `NOCT_BACKUP_S3_ENDPOINT_URL` | Endpoint of the destination. Set it for any S3-compatible service. |
| `s3_region` | `NOCT_BACKUP_S3_REGION` | Region of the destination. |
| `s3_access_key_id` | `NOCT_BACKUP_S3_ACCESS_KEY_ID` | Access key of the destination. |
| `s3_secret_access_key` | `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | Secret key of the destination. Secret. |

The destination can also be saved from the web, in `/admin/settings/backup-s3`. Saving, deleting and testing it
need a step-up. The saved destination is stored in the database. The backup contains all personal data, so
protect the destination. See [11. Backup and restore](11-backup-and-restore.md).

**Jobs.** `run` runs once a day. It retries once, after 30 minutes.

**Lifecycle.** None.

**When off.** No post copies are made and the daily job stops. The copies already in the bucket stay.

### 8.6.4 `branding`

**Purpose.** The identity of the portal and its search engine and sharing metadata: site name, icon and
favicon, sharing image, title and description per language, search engine verification codes, extra meta
tags and the indexing block.

**Default:** on. **Requires:** `users`, `audit`, `platform`, `media`. **Mode:** both.

The module has no environment variables. Its settings are in the admin page `/admin/seo`. See
[6.10](06-admin-dashboard.md#610-identity-and-seo-adminseo).

| Upload | Limits |
| --- | --- |
| Icon (`POST /admin/branding/icon`) | One square image, PNG, JPEG or WEBP, at most 2 MiB, at least 128 px. The module derives the 16, 32, 48, 180, 192 and 512 px sizes. |
| Sharing image (`POST /admin/branding/social`) | PNG, JPEG or WEBP, at most 2 MiB, at least 600 px wide. 1200×630 is recommended. Metadata is removed unless `keep_metadata=true`. |

`PUT /admin/seo` replaces the whole set of settings. A field that is not sent is cleared.

**Routes.** `GET /seo/site` (public, in the language given by `?locale=`), `GET /admin/seo`,
`PUT /admin/seo`, `POST` and `DELETE` of `/admin/branding/icon` and `/admin/branding/social`.

**Lifecycle.** None.

**When off.** `/seo/site` returns 404. The portal uses its default title, description and icons.

### 8.6.5 `comments`

**Purpose.** Comments on posts. A reader can comment, reply, report a comment, and block an author in a space.
Anonymous visitors can comment after a captcha, and their comments are moderated.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `audit`. **Mode:** both.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `turnstile_secret_key` | `NOCT_TURNSTILE_SECRET_KEY` | empty | Cloudflare Turnstile secret for the captcha. Without it, comments from anonymous visitors cannot be enabled. |
| `turnstile_verify_url` | `NOCT_TURNSTILE_VERIFY_URL` | Cloudflare `siteverify` URL | Verification endpoint of the captcha. |

**Who is published at once.** A registered account (not a reader account) publishes its comment at once. A
reader account (`is_reader`) has its comments held as `pending` until it has 3 approved comments. A reader
account is also rate-limited to 5 comments per window, on top of the per-IP limit. Comments from anonymous visitors
go to moderation.

**Routes.** Create with `POST /posts/{post_id}/comments`. Read the approved comments with
`GET /posts/{post_id}/comments` and `GET /users/{username}/comments`. Moderate with
`POST /comments/{comment_id}/approve`, `.../reject`, `.../report` and `.../block-author`. The blog list is
`GET /blogs/{slug}/comments` (default `status=pending`, `?reported=true`). The blocked authors of a blog are
`GET /blogs/{slug}/blocked`, and an author is unblocked with `DELETE /blogs/{slug}/blocked/{block_id}`. The
cross-blog panel is `GET /admin/comments`, for `moderatore` and above.

**Lifecycle.** `admin_sections`, `personal_data`, `extensions`.

**When off.** The comment routes return 404. The comments of a post are not shown. The moderation panel
(see [7](07-moderation.md)) has no comments to show.

### 8.6.6 `custom_domains`

**Purpose.** A user can attach a personal domain to the profile. The owner proves control of the domain with a
TXT record in DNS. A verified domain gives the "bronze" verification seal, and the profile is also reachable
from that domain. The owner of a Space can also serve the Space on a domain of their own (`platform` mode only):
verified with the same TXT record, the domain becomes the canonical address of the public Space, and the platform
addresses answer `308` to the domain.

**Default:** on. **Requires:** `users`, `profiles`, `blogs`, `audit`. **Mode:** both (Space domains: `platform` only).

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `dns_server` | `NOCT_DNS_SERVER` | empty (system resolver) | DNS server to query, as `ip` or `ip:port`. Use it when the instance has an internal resolver. |
| `dns_timeout_ms` | `NOCT_DNS_TIMEOUT_MS` | `5000` | Maximum time for one verification, in milliseconds. |
| `k8s_enabled` | `NOCT_CUSTOM_DOMAINS_K8S_ENABLED` | `false` | On Kubernetes, the job `custom_domains.tls` creates one Ingress with a cert-manager certificate (HTTP-01) per active Space domain and removes the ones no longer active. |
| `k8s_namespace` | `NOCT_CUSTOM_DOMAINS_K8S_NAMESPACE` | empty (pod namespace) | Namespace of the Ingress resources. |
| `k8s_cluster_issuer` | `NOCT_CUSTOM_DOMAINS_K8S_CLUSTER_ISSUER` | `letsencrypt-prod` | cert-manager ClusterIssuer. |
| `k8s_ingress_class` | `NOCT_CUSTOM_DOMAINS_K8S_INGRESS_CLASS` | `traefik` | IngressClass of the generated Ingress resources. |
| `k8s_service`, `k8s_service_port` | `NOCT_CUSTOM_DOMAINS_K8S_SERVICE`, `..._SERVICE_PORT` | `frontend`, `3000` | Frontend Service. |
| `k8s_api_service`, `k8s_api_service_port` | `NOCT_CUSTOM_DOMAINS_K8S_API_SERVICE`, `..._API_SERVICE_PORT` | `backend`, `8000` | Backend Service that answers `/api` on the domains (sign-in on the domain). |
| `k8s_middlewares` | `NOCT_CUSTOM_DOMAINS_K8S_MIDDLEWARES` | empty | Traefik middlewares of the generated Ingress resources. |
| `apex_ipv4`, `apex_ipv6` | `NOCT_CUSTOM_DOMAINS_APEX_IPV4`, `..._APEX_IPV6` | empty | Public addresses of the ingress, comma separated: the A/AAAA records shown to the owner of an apex domain (`example.com`). |

**Routes.** `POST /users/me/domain` registers or replaces the domain (pending) and returns the TXT record to
publish. `POST /users/me/domain/verify` queries DNS and verifies the domain if the record matches.
`DELETE /users/me/domain` removes the domain, also when verified.
`GET`, `PUT`, `DELETE /blogs/{slug}/domain` and `POST /blogs/{slug}/domain/verify` manage the domain of a Space (owner only).
`GET /domains` lists the active domains with the Space slug (public: the frontend proxy reads it).
`GET /admin/blog-domains` and `DELETE /admin/blog-domains/{id}` (super admin, administrator; page **Domains** of the
admin dashboard) list the domains of every Space and remove one. Sign-in on a Space domain uses
`POST /auth/domain-handoff` and `/auth/domain-handoff/redeem` (core `auth`): with Podman or another reverse proxy route
`/api` of each domain to the backend, as the generated Ingress does.

**Job.** `custom_domains.tls` (every minute): reconciles the Ingress resources of the Space domains. It does nothing with
`k8s_enabled` off. The pod that runs the jobs (the worker, or the API without NATS) needs the ServiceAccount of
`k8s/custom-domains-rbac.yaml` (Helm: `customDomains.ingress.enabled`). Outside Kubernetes the route and the certificate of
each domain are configured by hand.

**Lifecycle.** `startup` (loads the list of active domains accepted by the API CORS and refreshes it every 30 seconds), `personal_data` (the module takes part in the GDPR export and erasure), `extensions` (adds the pending
domain status to the private profile in `GET /users/me` and the `custom_domain` field to the Spaces).

**When off.** The domain routes return 404. The stored domain data stays in the database.

### 8.6.7 `custom_fields`

**Purpose.** Custom fields per space. The owner defines typed fields (short text, long text, number, date, link, yes/no,
choice) in the **Fields** tab of the space; writers fill them in the post editor. Public fields appear below the post
and in the `custom_fields` list of the post response; private fields are visible only to the owner and the members.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `audit`. **Mode:** both. No settings.

A space has at most 30 fields. The key of a field (`^[a-z][a-z0-9_]*$`, max 40 characters) is stable: label, help,
choices, visibility and position can change, key and type cannot. Removing a choice clears the posts with that value;
deleting a field deletes its values in every post.

**Routes.** `GET /blogs/{slug}/custom-fields` (owner and members), `POST /blogs/{slug}/custom-fields`,
`PATCH` and `DELETE /blogs/{slug}/custom-fields/{field_id}` (owner, audited), `GET /posts/{post_id}/custom-fields`
(all fields and values of a post, owner and members). The values are written with the `custom_fields` object of
`POST /blogs/{slug}/posts`, `PATCH /posts/{post_id}` and `POST /posts/{post_id}/translations`; a translation inherits
the values of the original.

**Lifecycle.** `extensions` (the `custom_fields` field of posts), `admin_sections` (the definitions in the full export of
the space).

**When off.** The routes return 404, the post responses have no `custom_fields` field and the editor hides the panel.
The stored definitions and values stay in the database.

### 8.6.8 `directory`

**Purpose.** The directory authority of a network of Notturni platforms. The authority accepts the registrations
of platform instances and publishes a signed snapshot of the list. Other instances copy the snapshot.

**Default:** **off**. **Requires:** `federation`. **Mode:** **Platform mode only**. On a solo instance, the module
is inactive, and its platform-only routes return 404 with the code `directory_inactive`.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `max_per_domain` | `NOCT_DIRECTORY_MAX_PER_DOMAIN` | `5` | Most instances listed under one registrable domain. |

**Jobs.**

- `snapshot` runs every 5 minutes. It publishes a new snapshot when the entries changed, or when the latest
  snapshot is older than one hour. It retries up to 3 times.
- `housekeeping` runs every 5 minutes. It checks again the entries that were not checked for a day, in small
  batches. It retries up to 3 times.

**Routes.** `POST /admin/federation/directory/takeover` (the instance becomes the authority from its verified
copy; step-up; 409 `directory_no_replica` without a copy). `POST /federation/authority/registrations` and
`DELETE /federation/authority/registrations/self` (signed requests from platform instances).
`GET /federation/authority/snapshot` (the latest signed snapshot).

**Lifecycle.** `startup`.

**When off.** The authority routes return 404 and the jobs stop. The instances that copied the snapshot keep
their copy until they synchronize again. See [15. Federation and directory](15-federation-and-directory.md).

### 8.6.9 `discovery`

**Purpose.** Finding content: the portal feed, trends, global search, the directory of spaces, follows of spaces
and users, the overview of a space, read counts and mentions.

**Default:** on. **Requires:** `users`, `blogs`, `posts`. **Mode:** both. No environment variables.

**Routes.**

- Feed and search: `GET /feed/posts` (by default only posts of `blog` spaces; `kind`, `locale`, `tag`,
  `category`, `following=true`, `limit` up to 50), `GET /feed/locales`, `GET /feed/trending` (`days` up to 90),
  `GET /search/posts` (`q` up to 200 characters).
- Spaces: `GET /blogs` (`kind` = `blog`, `wiki` or `docs`; `sort` = `active`, `new` or `followers`).
- Follows: `POST` and `DELETE` of `/blogs/{slug}/follow` and `/users/{username}/follow`. The lists are
  `GET /blogs/{slug}/followers`, `GET /users/{username}/followers` and `GET /users/{username}/following`.
  `GET /users/me/follow-stats` counts the people who follow the user and the followers of the user's spaces.
- Space overview: `GET /blogs/{slug}/overview` (counts, reads of the last 30 days; owner and members).
- Mentions: `GET /blogs/{slug}/mentionable-users`.
- Reads: `POST /posts/{post_id}/read` counts one read. Reads are aggregated per day. The module stores no reader data.

**Lifecycle.** `personal_data` (follows and mentions of the user are removed on erasure).

**When off.** The feed, search, directory, follow and overview routes return 404.

### 8.6.10 `export`

**Purpose.** Export the posts and images of a space as a ZIP archive: WordPress (WXR), Ghost (JSON), Drupal and Joomla
(JSON with their field names), and generic CSV, JSON and XML files. Only the owner of the space can export, from the
**Backup** → **Export** tab of the space in the dashboard. Each format can be imported again with `import`.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `media`, `audit`, `events`. **Mode:** both.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `max_media_bytes` | `NOCT_EXPORT_MAX_MEDIA_BYTES` | `268435456` | Most bytes of image files in one archive. The worker builds the archive in memory: size the worker memory for it. The other images stay as URLs. |
| `retention_days` | `NOCT_EXPORT_RETENTION_DAYS` | `7` | Days an archive stays downloadable. |

The archives are kept in the private audit bucket until they expire. The synchronous ZIP export of the space
(`GET /blogs/{slug}/export`, see 4.11.3 in the user manual) is a different feature and does not need this module.

**Routes.** Owner: `POST /blogs/{slug}/exports` (starts an export; one at a time per space), `GET /blogs/{slug}/exports`,
`GET /blogs/{slug}/exports/{export_id}` and `GET /blogs/{slug}/exports/{export_id}/download`.

**Jobs.** `run` prepares one archive. It retries once, after 1 minute. `purge` runs every hour and deletes the archives
past their expiry.

**Lifecycle.** `personal_data`.

**When off.** The export routes return 404 and the dashboard tab shows that export is not active. Archives already stored
stay until the module is on again and the purge runs.

### 8.6.11 `federation`

**Purpose.** Links between Notturni installations. Each instance has an Ed25519 instance key, kept encrypted,
and a public instance document. Two instances can link, share the public posts of a space, and search each
other's shared posts. On a platform, the module also reads the directory copy and can register with the
directory.

**Default:** **off**. **Requires:** `users`, `blogs`, `posts`, `audit`, `platform`, `events`. **Mode:** both.
The directory part is **Platform mode only**. The instance key needs `NOCT_SECRETS_KEY`. Without it,
`GET /federation/instance` returns 409.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `allow_private` | `NOCT_FEDERATION_ALLOW_PRIVATE` | `false` | Development and tests only. Allows private addresses, plain HTTP and `host:port` peers. Keep it `false` in production. |
| `max_fanout` | `NOCT_FEDERATION_MAX_FANOUT` | `25` | Most peers asked by one federated search (0 to 25). |
| `directory_url` | `NOCT_DIRECTORY_URL` | `https://directory.notturni.eu` | Platform only. Directory authority whose snapshot is copied. An empty value disables the copy and the registration. |
| `directory_register` | `NOCT_DIRECTORY_REGISTER` | `false` | Platform only. Opt-in: list this platform in the directory. |
| `directory_description` | `NOCT_DIRECTORY_DESCRIPTION` | empty | Platform only. Public description sent with the registration, at most 300 characters. |
| `directory_languages` | `NOCT_DIRECTORY_LANGUAGES` | empty | Platform only. Comma-separated language tags sent with the registration, at most 10. |
| `directory_authority_key` | `NOCT_DIRECTORY_AUTHORITY_KEY` | empty | Platform only. Pins the one authority public key (unpadded base64url) accepted for the copy. |

**Jobs.**

- `reconcile` runs every 5 minutes. It reads decisions and remote revocations, expires pending requests and
  retries the revocation notices.
- `keys_maintenance` runs daily. It erases the private part of retired keys after their overlap ends.
- `directory_sync` runs every 15 minutes. Inside the job, the registration renews once a day, the copy of the
  snapshot refreshes every 6 hours, and a failed attempt retries after 1 hour.

**Routes.** Public and signed: `GET /federation/instance`, `GET /federation/search`,
`GET /federation/search/posts`, `GET /federation/spaces`, `POST /federation/links`,
`GET /federation/links/{id}`, `POST /federation/links/{id}/revoke`, `POST /federation/notices/block`.
Per space: `GET` and `PUT /blogs/{slug}/federation` (the owner only; sharing a space that cannot be shared
returns 409 `space_not_shareable`). Administration (`super_admin`): the routes under
`/admin/federation/*`, for keys, links, blocks, notices and settings. Some changes need a step-up, for example key
rotation, blocks and settings.

**Lifecycle.** `startup`, `admin_sections`.

**When off.** The federation routes return 404, and the admin menu hides **Federazione**. See [15. Federation and directory](15-federation-and-directory.md).

### 8.6.12 `fragments`

**Purpose.** A reader saves a passage of a published post as a fragment, and keeps it in a personal collection.
A fragment is always private to the user who saved it. There is no visibility setting (removed in 0.3.2).

**Default:** on. **Requires:** `users`, `blogs`, `posts`. **Mode:** **Platform mode only**. In solo mode every fragment
route returns 404 (`Fragments are not available in solo mode.`). Data saved before the instance changed to solo
stays in `post_fragments`, and the GDPR export and erasure still cover it.

**Routes.** `POST /posts/{post_id}/fragments` (save), `GET /posts/{post_id}/fragments` (the user's fragments on
the post), `GET /users/me/fragments` (the collection, newest first), `DELETE /fragments/{fragment_id}`. `PATCH /fragments/{fragment_id}` answers `405`.

**Lifecycle.** `personal_data`.

**When off.** The fragment routes return 404. The collection page `/dashboard/frammenti` shows no fragments.

### 8.6.13 `gdpr`

**Purpose.** The data subject rights: a copy of the user's data (GDPR art. 20), the erasure of the account (art. 17),
and the request queue with its legal deadline. Administrators record requests that arrive outside the platform,
and approve or reject them. A deletion is approved by an administrator other than the one who recorded it.

**Default:** on. **Requires:** `users`, `audit`. **Mode:** both. No environment variables.

**Routes.** User: `GET /users/me/export-data` (JSON copy), `DELETE /users/me` (erasure). Administration (`super_admin`
and `amministratore`): `GET /admin/gdpr` (the register, by `status`), `POST /admin/gdpr` (record a request),
`POST /admin/gdpr/{request_id}/approve`, `.../reject` (with a reason), `.../execute`. Execution of an export
returns the JSON. Execution of an approved deletion anonymizes the account.

**Jobs.** `retry_objects` runs every 5 minutes. It deletes again the storage objects of erased accounts whose
first delete failed. It retries up to 3 times.

**Lifecycle.** None of its own. The module is the consumer of the `personal_data` hooks of all active modules.

**When off.** The GDPR routes return 404. The user cannot export or delete the account from the platform, and the
admin register is not available. Use [14. GDPR and compliance](14-gdpr-and-compliance.md) for the procedure.

> **Warning:** The export and the erasure cover only the active modules (see 8.5). Switch `gdpr` off only when you
> have another procedure for the requests.

### 8.6.14 `git_sync`

**Purpose.** Export the texts of a space to a branch of a remote Git repository (GitHub, GitLab, Forgejo and others).
The sync is one way: the platform writes to the repository and never reads changes back. The owner chooses the
repository, the branch and the access method:

- **HTTPS** with a personal access token, which the owner gives to the platform.
- **SSH** with a deploy key that the platform generates. The host key is pinned.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `audit`, `events`. **Mode:** both.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `allow_private_hosts` | `NOCT_GIT_SYNC_ALLOW_PRIVATE` | `false` | Development and tests only. Allows hosts in private networks and `file://` URLs. Keep it `false` in production (SSRF protection). |
| `git_bin` | `NOCT_GIT_SYNC_GIT_BIN` | `git` | Git executable. It is in the image. |
| `ssh_bin` | `NOCT_GIT_SYNC_SSH_BIN` | `ssh` | SSH client used by Git. It is in the image (`openssh-client`). |
| `keyscan_bin` | `NOCT_GIT_SYNC_KEYSCAN_BIN` | `ssh-keyscan` | Host key scanner. It is in the image. |

Known SSH host keys are managed by the administrator in `/admin/git-sync` (see 6.14). For a host in the list, the platform
pins the key it detects only if the key matches the expected fingerprint. For a host that is not in the list, the
platform trusts the key on first use, unless the user gives an expected fingerprint.

**Routes.** Owner: `GET`, `PUT` and `DELETE` of `/blogs/{slug}/git-sync` (the token is never returned),
`POST /blogs/{slug}/git-sync/run` (queue a sync now; the outcome is in `last_status`). Administration (`super_admin`):
`GET` and `PUT /admin/git-sync/known-hosts`, `DELETE /admin/git-sync/known-hosts/{host}/{port}`.

**Jobs.** `dispatch` runs every hour. It queues a sync for each active configuration whose content changed. `run` runs
one sync. It retries once, after 1 minute. A failed sync is recorded on the configuration. It is not retried after
that, and the next dispatch takes it again.

**Lifecycle.** `personal_data`.

**When off.** The git sync routes return 404 and no sync runs. The remote repository is not changed by switching off.

### 8.6.15 `graph`

**Purpose.** A link map of posts, spaces, tags, categories and the links between posts. A user sees the map of the
user's own spaces. An administrator sees the map of everything that is public.

**Default:** on. **Requires:** `users`, `blogs`, `posts`. **Mode:** both. No environment variables.

**Routes.**

- `GET /graph` (user): `scope=mine` returns the user's spaces. Drafts appear only in the spaces where the user can
  write, and only with `drafts=true`. `scope=platform` (administrators) returns everything that is public.
- `GET /blogs/{slug}/graph` (public): the map of one space. The owner must enable it, otherwise the route returns 404.
  It shows only published posts that are not hidden. `limit` is at most 800.

**Lifecycle.** None.

**When off.** The graph routes return 404. The map pages `/dashboard/mappa` and `/[blogSlug]/mappa` cannot load their data.

### 8.6.16 `image_moderation`

**Purpose.** Automatic classification of the uploaded images (nudity and sensitive content). `media` sends each new image
to the `moderation/` service. An image above the threshold is marked as sensitive. Readers see it blurred, and a
moderator reviews it (see [7. Moderation](07-moderation.md)).

**Default:** on. **Requires:** `media`, `platform`. **Mode:** both. The module has no `module.toml` settings. It reads:

| Setting | Environment variable or field | Default | Meaning |
| --- | --- | --- | --- |
| Service URL | `NOCT_MODERATION_SERVICE_URL` | unset | URL of the `moderation/` service. Without it, no image is classified. The Compose and Helm files set it for their stacks. |
| Threshold | `platform_config.moderation_threshold` (admin settings) | `0.80` | Score from `0.50` to `0.99`. Above it, the image is sensitive. Set in `/admin/impostazioni` (see 6.8.2). |

**Fail open.** The client always fails open. If the service does not answer, the upload is accepted and is not marked
as sensitive.

**Lifecycle.** None.

**When off, or without a service URL.** Uploads are not classified and are stored as not sensitive.

### 8.6.17 `import`

**Purpose.** Import the contents of another site into an existing space, from its export file: WordPress (WXR), Ghost
(JSON), Drupal and Joomla (presets over their CSV, JSON or XML exports), and generic CSV, JSON and XML files with a field
mapping. Only the owner of the space can import, from the **Backup** → **Import** tab of the space in the dashboard.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `media`, `audit`, `events`. **Mode:** both.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `allow_private_hosts` | `NOCT_IMPORT_ALLOW_PRIVATE` | `false` | Development and tests only. Allows image downloads from hosts in private networks. Keep it `false` in production (SSRF protection). |
| `max_media` | `NOCT_IMPORT_MAX_MEDIA` | `500` | Most images that one import downloads. The other images keep their original URL. |

The uploaded file (at most 50 MiB and 10,000 items) is kept in the private audit bucket only until the import ends.
Imported posts do not send a newsletter.

**Routes.** Owner: `POST /blogs/{slug}/imports/preview` (reads the file, saves nothing), `POST /blogs/{slug}/imports`
(starts an import; one at a time per space), `GET /blogs/{slug}/imports` and `GET /blogs/{slug}/imports/{import_id}`.

**Jobs.** `run` imports one file. It retries twice (after 1 and 5 minutes) and resumes from the first item not saved.

**Lifecycle.** `personal_data`.

**When off.** The import routes return 404 and the dashboard tab shows that import is not active. Posts already imported
stay.

### 8.6.18 `interests`

**Purpose.** A public list of interests that a user can choose in the profile. The list is used to filter the user
directory.

**Default:** on. **Requires:** none. **Mode:** both. In solo mode the list is always empty.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `default_interests` | `NOCT_DEFAULT_INTERESTS` | empty (built-in list) | JSON array for the first start, for example `[{"key": "music", "translations": {"it": "Musica"}}]`. |

The list is stored in `interests_settings`. It is edited in `/admin/impostazioni` (see 6.8.3). Without a row (a new
installation), the list is empty.

**Routes.** `GET /interests` (public).

**Lifecycle.** `startup`, `admin_sections`.

**When off.** `GET /interests` returns 404.

### 8.6.19 `layouts`

**Purpose.** Visual builder: block layouts of the pages of a Space (home page, home page filtered by category and the
newsletter frame; the owner builds them in the **Appearance** → **Layout** tab of the dashboard) and of the platform pages (home page, Space
directory, user directory, tag page, home page filtered by category and the digest frame; administrators build them in
**Admin → Home page**). The page has a main column and an
optional side column; blocks are added, dragged or moved with the arrows, duplicated and removed. Without a saved layout the
home page stays the default one; **Restore the default** goes back to it.

**Default:** on. **Requires:** `users`, `blogs`, `audit`. **Mode:** both. No settings.

Common blocks: Markdown text (with snippets, when the `snippets` module is on), posts (views and filters), image, button,
columns (2 or 3, one level), newsletter signup, divider. Spaces only: header, categories, archive, about, publications.
Platform only: manifesto, trending tags, feed, list of Spaces, sign-up invitation. Every page but the home page holds the **Page content** block once: it places the page's own content (the directory with its
search and filters, the posts of the tag or category, the body of the email). The **Index** block (Spaces only) places the
section index of wiki and documentation Spaces. The newsletter frame takes only text, posts, image, button, divider and
content, in one column: the backend renders it as email-safe HTML and as plain text around every campaign and every new-post
notification, and always adds the footer with the unsubscribe link. The **live preview** of the builder stores the draft for
10 minutes under a random token and shows the page (or the email) with it, without saving it. The backend validates and
normalizes the layout: unknown keys are refused, default values are filled in, addresses are only `http(s)://`, `mailto:` or paths that start
with `/`. Limits: 30 blocks in the main column, 15 in the side column, 40 in all, 60,000 characters of text.

In `solo` mode with a primary blog the home page `/` is the blog home: the **Admin → Home page** page is not shown, and the
**Appearance** → **Layout** tab of the Space is used. Wiki and documentation Spaces show the page index as home page until they save a home page
layout (with the **Index** block).

**Routes.** `GET /blogs/{slug}/layouts/{page}` (public; 404 if the Space is not visible), `PUT` and `DELETE
/blogs/{slug}/layouts/{page}` (owner), `GET /layouts/{page}` (public), `PUT` and `DELETE /admin/layouts/{page}` (super admin,
administrator), `POST /blogs/{slug}/layouts/{page}/preview` and `POST /admin/layouts/{page}/preview` (draft for the preview),
`GET /layouts/previews/{token}` (public). `{page}` is `home`, `category`, `newsletter` for Spaces, and also `blogs`, `users`,
`tag` for the platform. Changes are audited (`layout.updated`, `layout.reset`) and invalidate the frontend cache.

**Lifecycle.** `admin_sections` (the layouts in the full export of the Space, `layouts.json`).

**When off.** The routes return 404, the pages go back to the default ones and newsletter emails are sent without a frame. The saved layouts stay in the database.

### 8.6.20 `legal`

**Purpose.** The privacy notice and the cookie policy. The module provides multilingual templates. The templates adapt
to the features that are active on the instance (for example, the reader sign-up or the federation). The
administrator sets the controller data, edits the texts, and publishes them as site pages at `/p/privacy` and
`/p/cookie-policy`.

**Default:** on. **Requires:** `users`, `audit`, `platform`, `blogs`, `pages`. **Mode:** both. The templates use the mode:
the federation text differs between solo and platform instances. No environment variables.

**Routes.** Public: `GET /legal/public` (the published documents, in the language given by `?locale=`, or the best
available). Administration (`super_admin` and `amministratore`): `GET /admin/legal`, `PUT /admin/legal/settings`
(controller data), `GET`, `PUT`, `DELETE` of `/admin/legal/{doc}/{locale}` (`doc` is `privacy` or `cookie`),
`POST /admin/legal/{doc}/{locale}/reset`, `.../publish`, `.../unpublish`.

**Rules.**

- Saving does not publish. Publishing needs the controller data and a valid template. The API refuses the publish if
  a required field is empty or the template has errors.
- Changing the controller data rewrites the published documents with the new values. The API refuses a change that
  would leave a field empty that a document uses.
- The languages `it` and `en` come from the template. A reset restores them. A language that you add is deleted by the
  delete route. A reset of another language copies its text, to start a translation.

**Lifecycle.** None.

**When off.** `/legal/public` returns 404, so the footer links to the published documents cannot load. Site pages that
the module already published are stored in the `pages` module and stay there. See [6.11](06-admin-dashboard.md#611-privacy-and-cookies-adminlegale).

### 8.6.21 `link_preview`

**Purpose.** Previews of the links pasted in the editor and of the link cards in posts. The backend fetches the page and
reads its Open Graph tags.

**Default:** on. **Requires:** none. **Mode:** both.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `allow_private_hosts` | `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` | `false` | Local tests only. Allows previews from private and loopback addresses. Keep it `false` in production (SSRF protection). |

**Routes.** `GET /link-preview?url=` (public).

**When off.** `GET /link-preview` returns 404.

### 8.6.22 `newsletter`

**Purpose.** A newsletter for each space and a platform digest. A reader subscribes with double opt-in: the
subscriber confirms by a link in an email. The subscriber can unsubscribe or delete its data without a login, with a
signed link. Notifications of new posts are sent automatically. The owner can also create manual campaigns, now or
scheduled.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `events`, `audit`. **Mode:** both. The sender can differ by mode,
see the SMTP rules below.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `allow_private_smtp_hosts` | `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` | `false` | Development and tests only. Allows SMTP hosts that are literal IP addresses or in private networks. Ports and TLS stay required. Keep it `false` in production (SSRF protection). |

**Events and jobs.**

- On publication of a post (`posts.post.published`), the module creates one notification campaign for the subscribers.
  It creates it only once for each post.
- `send_confirmation` sends the double opt-in email. It retries up to 5 times, with waits of 10 seconds, 1 minute and
  5 minutes.
- `send_campaign` sends a campaign. It retries up to 5 times, with waits of 30 seconds, 5 minutes and 30 minutes.
- `dispatch_due` runs every minute. It starts the scheduled campaigns that are due.

**Sender and SMTP.**

- The platform SMTP is the default sender. The admin settings configure it (see [9.5](09-storage-and-email.md#95-smtp-configuration)).
- A space can use its own SMTP (`/blogs/{slug}/newsletter/smtp`, owner only). A user can use their own SMTP
  (`/me/newsletter/smtp`). The password is never returned. A test email is limited to 3 per hour per user.
- **Solo mode:** space SMTP is always allowed. **Platform mode:** space SMTP is allowed only when the super admin enables it
  (the platform switch in `newsletter_platform_settings`, `custom_smtp_allowed`).
- Campaigns of a space use the space SMTP when it is allowed. The confirmation emails use the space SMTP only in solo
  mode. In platform mode they always use the platform SMTP. The digest uses the platform SMTP.

**Routes.** Public: `POST /newsletter/subscribe` (always the same response, so the addresses cannot be listed),
`GET /newsletter/confirm?token=` (idempotent), `POST /newsletter/unsubscribe`, `POST /newsletter/unsubscribe/delete`
(GDPR art. 17). Space (owner and writers): `GET /blogs/{slug}/newsletter/stats`, `.../campaigns` (`GET`, `POST`,
`PATCH`, `DELETE`), `.../settings` (`GET`, `PATCH`), `.../smtp` (`GET`, `PUT`, `DELETE`, `.../test`). User: `/me/newsletter/smtp`.
Digest (`super_admin` and `amministratore`): `GET /admin/newsletter/stats`, `GET` and `PATCH /admin/newsletter/settings`,
`GET` and `POST /admin/newsletter/campaigns`, `PATCH` and `DELETE /admin/newsletter/campaigns/{campaign_id}`.

**Lifecycle.** `personal_data`.

**When off.** The newsletter routes return 404. No confirmation or campaign is sent, and the queued campaigns stop. The
subscriber lists stay in the database. See [6.12](06-admin-dashboard.md#612-newsletter-adminnewsletter).

### 8.6.23 `notes`

**Purpose.** Three features for scholarly writing: footnotes of a post, a library of notes for each space (with
duplicate detection, merge and BibTeX import and export), and bibliographies built from the notes of the posts.

**Default:** on. **Requires:** `users`, `blogs`, `posts`. **Mode:** both. No environment variables.

**Routes.** `GET` and `POST /blogs/{slug}/notes` (library; `GET` shows the notes and the duplicates; `?q=` filters the text),
`PATCH` and `DELETE /blogs/{slug}/notes/{note_id}` (a note used by a post cannot be deleted: 409),
`POST /blogs/{slug}/notes/{note_id}/merge` (the citations move to the target note),
`GET /blogs/{slug}/notes/export.bib` (BibTeX), `POST /blogs/{slug}/notes/import` (BibTeX; existing entries are skipped),
`GET /blogs/{slug}/bibliography` (public, grouped by identical text), `GET /users/me/bibliography` (all notes of the user's spaces).

**Lifecycle.** `admin_sections`, `extensions`.

**When off.** The notes routes return 404, and the bibliography pages (`/dashboard/bibliografia`, `/[blogSlug]/bibliografia`)
cannot load their data. The notes data stays in the database.

### 8.6.24 `pages`

**Purpose.** Static pages, in two scopes:

- **Site pages** (`/p/{slug}`), for the whole platform. Only administrators create them.
- **Space pages** (`/[blogSlug]/pagina/{slug}`), for each space that enables them. The space field `static_pages_enabled`
  controls this.

Pages have one translation per language.

**Default:** on. **Requires:** `users`, `blogs`, `audit`. **Mode:** both.

**Routes.** Site pages: `GET /pages?locale=` (`q` searches the title and the slug), `GET /pages/{key}`,
`GET /pages/{key}/translations` (public); `POST /pages`, `POST /pages/{key}/translations`, `PATCH /pages/{key}`
(`super_admin` and `amministratore`). Space pages: `GET /blogs/{slug}/pages?locale=`, `GET /blogs/{slug}/pages/{key}`
(public); `GET /blogs/{slug}/pages/by-id/{page_id}` (includes drafts), `POST /blogs/{slug}/pages`,
`POST`, `GET`, `PATCH` and `DELETE /blogs/{slug}/pages/{key}` (`blog_write`).

**Lifecycle.** `admin_sections`, `extensions`.

**When off.** The page routes return 404. The site page list in `/admin/pagine` does not load. The `legal` module
publishes its documents as site pages, so `legal` needs `pages`.

### 8.6.25 `publications`

**Purpose.** A publication is a collection of posts used as chapters. It has a public index and an explicit chapter order.
A post belongs to a publication through the fields `publication_id` and `chapter_order`.

**Default:** on. **Requires:** `blogs`, `posts`. **Mode:** both.

**Routes.** Public: `GET /blogs/{slug}/publications` (with the chapter counts), `GET /blogs/{slug}/publications/{ref}` (the index).
Space (`blog_write`): `POST /blogs/{slug}/publications`, `PATCH /blogs/{slug}/publications/{ref}`,
`PUT /blogs/{slug}/publications/{ref}/order`, `DELETE /blogs/{slug}/publications/{ref}` (the posts stay, without a publication).
User: `GET /users/me/publications`.

**Lifecycle.** `extensions`.

**When off.** The publication routes return 404, and the index pages `/[blogSlug]/pub` and `/dashboard/pubblicazioni`
cannot load their data.

### 8.6.26 `reports`

**Purpose.** A registered reader reports a space or a published post. A report is made once for each target. The
administrators close the reports from the admin panel.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `audit`. **Mode:** both.

**Routes.** `POST /blogs/{slug}/report` (not your own space), `POST /posts/{post_id}/report` (a published post, not your own).
Administration (`super_admin` and `amministratore`): `GET /admin/blogs/{blog_id}/reports` (the open reports of a space and its
posts, with the reason, the note and the reporter), `POST /admin/blogs/{blog_id}/action` (an action with a mandatory note;
it closes the open reports of the space).

**Lifecycle.** `admin_sections`, `personal_data`.

**When off.** The report routes return 404. See [7. Moderation](07-moderation.md).

> **Note:** A report does not send an email to the owner of the reported content.

### 8.6.27 `sandbox`

**Purpose.** A reference module and test bench for the module system. It shows how a module declares routes, types,
events, jobs and lifecycle hooks. It is not a product feature.

**Default:** **off**. **Requires:** `blogs`, `posts`, `events`. **Mode:** both. Do not enable it in production.

| Setting | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `greeting` | `NOCT_SANDBOX_GREETING` | `ciao` | Text of the greeting route. |
| `max_title` | `NOCT_SANDBOX_MAX_TITLE` | `80` | Maximum length of a note title. |

**Routes.** Example notes under `/blogs/{slug}/sandbox/notes` (public read, `blog_write` write), `GET /sandbox/echo/{word}`
(user), `GET /sandbox/admin-ping` (administrators), `GET /blogs/{slug}/sandbox/request`.

**Lifecycle.** `extensions`. Events `sandbox.note.created` and `sandbox.note.deleted`. Job `cleanup`.

**When off.** The sandbox routes return 404.

### 8.6.28 `snippets`

**Purpose.** Snippets and short-tags in text. An author writes `[[noct:name]]`, `[[noct:name:value]]` (positional parameter)
or `[[noct:name:k1=v1,k2=v2]]` (named parameters) in a post or a page; the backend expands the tag into HTML and text.
There are three levels: **base** snippets (in the code: `field`, `latest_posts`, `latest_media`, `latest_links`, `button`,
`divider`), **space** snippets (the owner creates them in the **Snippets** tab) and **platform** snippets (administrators
create them in **Admin → Snippets**). When two levels have the same name, base wins, then space, then platform. Base names
are reserved.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `audit`. **Mode:** both. No settings.

Templates use sandboxed minijinja: no `include`/`import`, no file or network access, a compute limit (fuel), at most 64 KiB
of output, 20 data reads per document, 5 seconds per document. Only public data is available: published, unprotected posts of
the space, media, links, public custom fields. The output always goes through the HTML sanitizer. Limits: 20 tags per document
(the others stay as text), no recursion (a tag in the output of a snippet is not expanded), 50 snippets per space, 100 for the
platform. The output stays in a cache for 60 seconds; a change to a snippet clears the cache.

In newsletters (campaigns) the tags are expanded in both parts of the message (`multipart/alternative`): the HTML part has
inline styles for mail clients, the text part uses the text template of the snippet. New-post notifications and excerpts
remove the tags. Wiki links `[[page]]` ignore `noct:` tags.

**Routes.** `GET`, `POST /blogs/{slug}/snippets`, `PATCH` and `DELETE /blogs/{slug}/snippets/{snippet_id}` (owner; `GET` also
for members), `POST /blogs/{slug}/snippets/preview` (preview of a text and a draft snippet; 60 per minute).
The same routes under `/admin/snippets` for platform snippets (super admin, administrator). Changes are audited
(`snippet.created`, `snippet.updated`, `snippet.deleted`).

**Lifecycle.** `extensions` (the `snippets` field of posts), `admin_sections` (the snippets in the full export of the space).

**When off.** The routes return 404, posts and pages have no `snippets` field, newsletters remove the tags. The tags stay in the
text and the frontend shows them as text.

### 8.6.29 `taxonomy`

**Purpose.** Categories for each space. A post in a space can have one category. The post fields are `category_id` and
`category`.

**Default:** on. **Requires:** `blogs`, `posts`. **Mode:** both.

**Routes.** `GET /blogs/{slug}/categories` (public), `POST /blogs/{slug}/categories`, `PATCH` and `DELETE
/blogs/{slug}/categories/{category_id}` (`blog_write`).

**Lifecycle.** `admin_sections`, `extensions`.

**When off.** The category routes return 404. The `category_id` and `category` fields are attached only while the
module is active (see 8.5).

### 8.6.30 `wiki`

**Purpose.** Wiki and documentation spaces (`kind` = `wiki` or `docs`). A page tree, internal links `[[page]]` with
backlinks, and a revision history with diffs.

**Default:** on. **Requires:** `users`, `blogs`, `posts`, `audit`. **Mode:** both.

**Routes.** `GET /blogs/{slug}/outline` (public; readers see published posts, writers see all of them).
`PUT /blogs/{slug}/outline` (reorder and move pages; only in `wiki` and `docs` spaces; 409 if the list does not match the posts of the space).
`GET /posts/{post_id}/revisions` (newest first), `GET /posts/{post_id}/revisions/{revision}` (full content),
`GET /posts/{post_id}/revisions/{revision}/diff` (`against=` selects the revision to compare; the default is the previous one).
`GET /posts/{post_id}/backlinks` (public; only the pages the caller can see).

**Lifecycle.** `extensions`, `personal_data`.

**When off.** The outline, revision and backlink routes return 404. The `[[page]]` links stay in the text of the posts.

## 8.7 Common tasks

**List the modules and their state**

```bash
curl -s "https://notturni.example.com/api/v1/admin/modules" \
  -H "Authorization: Bearer $TOKEN"
```

Read the `enabled` and `active` fields. A `pending: true` entry means that a replica has not applied the change yet. The
`error` field then shows the reason.

**Enable the newsletter**

1. Check the dependencies in 8.4. `users`, `blogs`, `posts`, `events` and `audit` are core modules, so no action is needed.
2. Configure the platform SMTP in the admin settings (see [9.5](09-storage-and-email.md#95-smtp-configuration)).
3. Call `POST /api/v1/admin/modules/newsletter/enable` with a `super_admin` token.
4. Check the state with `GET /api/v1/admin/modules`. Wait until `pending` is `false`.

**Disable a module that other modules require**

1. Read the `required_by` field of the module, or the dependency table in 8.4.
2. Disable the dependent modules first. For example, disable `legal` before `pages`, and `directory` before `federation`.
3. Then disable the module you want.

**Check the configuration before a start**

```bash
cargo run --locked -q -p noct-ctl -- validate
```

Run it in the repository. It prints the number of modules, active modules, routes and tables, and it fails on schema drift.
Use `cargo run --locked -q -p noct-ctl -- modules` to list the modules with their active state.

---

Previous: [7. Moderation](07-moderation.md) · [Index](../README.md) · [Next: 9. Storage and email](09-storage-and-email.md)
