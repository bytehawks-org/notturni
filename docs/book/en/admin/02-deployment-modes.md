# 2. Deployment modes

Notturni runs in one of two modes. The mode is set with `NOCT_DEPLOYMENT_MODE` and decides who can
use the instance, which components run, and which features are on. The code base is the same in
both modes. Nothing is removed from the code: a mode changes defaults and switches features off.

This chapter explains the two modes, the lean profile that compose and Helm start by default, and the
switches that turn each optional component on. Read [Architecture](01-architecture.md) first for the
components themselves.

## Contents

- [2.1 Choosing a mode](#21-choosing-a-mode)
- [2.2 Platform mode](#22-platform-mode)
- [2.3 Solo mode](#23-solo-mode)
- [2.4 What changes per mode](#24-what-changes-per-mode)
- [2.5 Solo personal site](#25-solo-personal-site)
- [2.6 Solo collaborators and readers](#26-solo-collaborators-and-readers)
- [2.7 The lean profile](#27-the-lean-profile)
- [2.8 Compose profiles and overrides](#28-compose-profiles-and-overrides)
- [2.9 Switching a component on](#29-switching-a-component-on)
- [2.10 Changing the mode of an existing instance](#210-changing-the-mode-of-an-existing-instance)
- [2.11 Scaling per mode](#211-scaling-per-mode)

## 2.1 Choosing a mode

Choose the mode before you install. Changing it later is possible but has side effects (see
[2.10](#210-changing-the-mode-of-an-existing-instance)).

| Choose | When |
| --- | --- |
| `solo` | One owner publishes on a personal site. The owner may invite a few collaborators. The installation runs on one host with few resources and no object-storage or message-bus administration. |
| `platform` | Many users have their own blogs, with open or invite-only registration, and the instance needs a separate worker, shared cache and object storage. |

The value is read by the backend, the worker and the frontend. Set the same value in all of them. The
frontend reads `NOCT_DEPLOYMENT_MODE` at runtime, so the admin interface follows the mode without a
rebuild.

The default value depends on the file you use:

| Source | Default `NOCT_DEPLOYMENT_MODE` |
| --- | --- |
| Code (`auth.deployment_mode` in the code) | `platform` |
| `.env.example` (copied by `scripts/gen-env.sh`) | `solo` |
| Helm chart (`mode` in `values.yaml`) | `solo` |
| `k8s/` Kustomize manifests | Platform reference (see [2.7](#27-the-lean-profile)) |

> **Warning:** A mode set in the environment does not match the default of the code. If the variable
> is missing, the backend runs in `platform` mode. Set it explicitly in every installation.

## 2.2 Platform mode

**Platform mode only.** Platform mode is the multi-user mode. Each user can own up to five blogs (the platform setting
`max_blogs_per_user`), and each blog has its own address, its own members and its own settings.

Platform mode gives you:

- **Registration.** Three modes, set in `/admin/impostazioni` (the first value comes from
  `NOCT_REGISTRATION_MODE`):
  - `open`: anyone with the link can create an account.
  - `invite`: accounts are created only through an invitation.
  - `closed`: no new accounts.
- **Blog addresses.** Each blog is served at `https://<slug>.<domain>` when subdomains are on
  (`NOCT_SUBDOMAINS_ENABLED=true`), and always at `/<slug>`.
- **Platform roles.** Super Admin, Admin, Moderator and User. Blog roles are separate.
- **Shared infrastructure.** Redis for cache and rate limits, NATS JetStream for the bus, a separate
  `noct-worker`, and S3-compatible storage (Garage, AWS S3, Cloudflare R2 or another provider).
- **Image moderation.** The `image_moderation` module and its service are available and are normally on.
- **Verification seals.** Profile verification (bronze from a DNS record, and the silver, gold and
  blue lists) is shown. Its lists are edited in `/admin/impostazioni`.
- **Federation and directory.** The `federation` module can link the instance to other installations.
  The `directory` module can make the instance an authority for the directory of platforms. Both are
  described in [Federation and directory](15-federation-and-directory.md).
- **Tenant SMTP.** A blog owner can configure its own SMTP server for newsletters, if the Super Admin
  allows it (`custom_smtp_allowed`, default off).

Platform mode needs these services at a minimum: PostgreSQL, the API, the worker, the frontend, Redis,
NATS and an S3-compatible store. The reference setup is in [Installation](03-installation.md).

## 2.3 Solo mode

**Solo mode only.** Solo mode is the one-owner mode. The instance becomes a personal site.

- **First user is the owner.** The first registration creates the owner account. The owner becomes
  Super Admin. Registration then closes. The Super Admin can still create accounts directly, and reader
  sign-up can be switched on (see [2.6](#26-solo-collaborators-and-readers)).
- **One primary blog.** The first registration also creates the primary blog. Its title is
  `NOCT_SITE_NAME`, or the owner's username when the variable is empty. The blog is the home page `/`.
  See [2.5](#25-solo-personal-site).
- **Path addresses only.** `NOCT_SUBDOMAINS_ENABLED=false` is the `.env.example` default. Other blogs,
  when they exist, are at `/<slug>`.
- **In-memory services.** The cache is in memory, the bus is in memory and the consumers run inside the
  API process (`NOCT_WORKER_INLINE` defaults to `true` when NATS is not set). See
  [Architecture, 1.5.2](01-architecture.md#152-in-memory-bus-solo) for the consequences.
- **Local storage.** `NOCT_STORAGE_BACKEND=localstorage` writes files to a directory served by the API.
- **Image moderation off.** Sensitive images are marked by hand. See [Configuration](04-configuration.md#4106-image-moderation-off).
- **Smaller feature set.** Some features are off in solo. The list is in [2.4](#24-what-changes-per-mode).

Solo mode is a good fit for a personal site or a small publication run by one team on one host. It is
not a fit for a shared community with many blogs, because the bus and the cache are per process and
the storage is local.

## 2.4 What changes per mode

The table lists the behavior of each mode. Entries marked **Solo only** or **Platform only** are the
only ones that differ.

| Area | Platform | Solo |
| --- | --- | --- |
| Account creation | `NOCT_REGISTRATION_MODE` (`open`, `invite`, `closed`) in `/admin/impostazioni` | Closed after the first user. The Super Admin creates collaborators. Reader sign-up is optional and off by default. |
| Blog creation by users | Each user creates blogs, up to `max_blogs_per_user` (default 5) | Creating Spaces for other users is refused (`POST /api/v1/admin/blogs` returns `400`, and the admin form is hidden). |
| Primary blog | None | One primary blog, created automatically. |
| Blog address | `<slug>.<domain>` (with subdomains) and `/<slug>` | `/<slug>` only. The primary blog is `/`. |
| Reserved blog names | Applied (`reserved_blog_names`, editable in `/admin/impostazioni`) | Not applied. |
| Minimum slug length | Applied | Not applied. |
| User interests | On (`interests` module) | Off: no selector, no filter, no profile values. Stored values stay in the database. |
| Fragments (reader highlights) | On (`fragments` module) | Off. |
| Site texts editing | `PUT /api/v1/admin/site-texts/{locale}` works | Returns `403`; the admin page is hidden. Footer texts stay editable in `/admin/impostazioni`. |
| Verification seals and role labels | Shown in the interface | Hidden in the interface. The API still returns `verification_tier` and roles. Permissions do not change. |
| Profile **Verification** section and space **Custom domain** card | Shown | Hidden in the interface. The `custom_domains` API is unchanged and still answers. Hiding is not access control. |
| Public Bibliography, Media and Link pages of a space | Shown, unless the owner turns them off | Same. The owner's switches (`public_bibliography_enabled`, `public_media_enabled`, `public_links_enabled`) apply in both modes. |
| Infrastructure panel | Read-only block in `/admin/impostazioni` | Same block. The interface never changes infrastructure. |
| Setup wizard | Not shown | `/admin/setup` for the Super Admin: prints a `.env` snippet and a Helm `values.yaml` for the chosen setup. It applies nothing. |
| Collaborator accounts | Created by normal registration | Created by the Super Admin (`/admin/utenti/nuovo`, or `noct-ctl user create`). |
| Reader accounts | Not available (sign-up routes answer `404`) | Optional (`reader_signup_enabled`, off by default). |
| Message bus | NATS JetStream, at least once | In memory |
| Cache and rate limits | Redis, shared by all replicas | In memory, per process |
| Object storage | S3-compatible | Local filesystem |
| Worker | Separate `noct-worker` | Inline in the API |
| Image moderation | Available (normally on) | Off by default |
| Replicas | Several API and worker replicas | One API replica |
| Tenant SMTP | Only if the Super Admin allows it | Always available to the owner |
| Federation | Available | Available; solo instances can link to each other two ways and to platforms one way |
| Directory | Available (authority and copy) | Inactive: routes answer `404 directory_inactive` and no job runs |

Also true in both modes:

- The modules that are active are stored in the database and can be changed with the admin API (see
  [Architecture, 1.7.1](01-architecture.md#171-module-state)).
- Post comments, reports, newsletters, legal pages and GDPR routes are available. Their settings are
  shared.

## 2.5 Solo personal site

**Solo mode only.** In solo mode, the instance is a personal site. The primary blog is its main content. The rules that
follow come from the code (`crates/noct-blogs/src/primary.rs` and the permalink rules in
`crates/noct-posts`).

- **Creation.** The primary blog is created in the same transaction as the first registration. It is
  also created at API start, after the `NOCT_SUPER_ADMIN_*` bootstrap, for the oldest active Super
  Admin. The creation is idempotent: a second start does not create a second blog.
- **Title and slug.** The title is the site name saved in **Administration → SEO** (`/admin/seo`), then
  `NOCT_SITE_NAME`, or the owner's username when both are empty or blank. The slug is derived from the title. On a collision, the slug gets a suffix (`-2`, `-3`, and so
  on).
- **Where content lives.**
  - The site root `/` shows the primary blog.
  - Posts are at `/post/<slug>`.
  - Sub-pages are at the root: `/pagina/...`, `/pub/...`, `/bibliografia`, `/media`, `/link`, `/archivio` and `/search`.
  - The feed files `/feed.xml` and `/atom.xml` are at the root.
  - Other blogs, if they exist, are at `/<slug>/`.
- **Name change.** Changing `NOCT_SITE_NAME` or the SEO site name after the primary blog exists does not
  rename it: the name is read only when the blog is created (or created again after a final deletion).
  Rename the blog from its own settings instead.
- **Deleted primary blog.** Account erasure keeps the blogs that the owner owns, so the marker stays
  valid. A blog in its 30-day grace period keeps the marker. The public configuration then returns
  `primary_blog_slug` as `null` until the blog is restored. After the purge job removes the blog, the
  next start recreates the primary blog. In solo mode the owner cannot delete the primary blog:
  `DELETE /api/v1/blogs/{slug}` answers `409` and writes nothing.

<!-- SCREENSHOT: Super Admin on /admin/setup in a solo instance, showing the setup wizard answers and the generated .env snippet and Helm values -->
<!-- ![Setup wizard in a solo instance](../../images/en/02-deployment-modes-1.png) -->

> **Note:** The solo route names are a fixed list (`SOLO_ROUTE_COLLISIONS`). A slug that matches one
> of these names is refused, because the frontend already has a static route with that name.

## 2.6 Solo collaborators and readers

Solo mode has two groups of users besides the owner.

### 2.6.1 Collaborators

Registration is closed after the first user. Invitations need an existing account. The Super Admin
therefore creates the account first, then invites it.

1. Create the account in one of three ways:
   - the admin form `/admin/utenti/nuovo` (the menu entry **Collaborators** is shown in solo);
   - the admin API `POST /api/v1/admin/users` (Super Admin only, rate limit 20 requests per 5 minutes);
   - the shell: `printf '%s\n' "$PW" | noct-ctl user create --email bob@example.com --username bob`.
2. The account is active at once. No email verification exists in solo.
3. Send the password through a secure channel. The password is optional in the form and in the API.
   If it is omitted, the server generates one and returns it once. There is no forced change at the
   first login.
4. Invite the user from the blog's collaborators tab, by username, with the role `co_autore` (co-author)
   or `mediatore` (mediator). The user accepts the invitation from the dashboard.

SSO does not bypass this rule. In solo, SSO never creates accounts. The only account sources are the
Super Admin bootstrap and the paths above.

| Blog role | Can | Cannot |
| --- | --- | --- |
| `co_autore` (co-author) | Create, edit, submit, publish, unpublish and delete posts. Manage media, pages, categories, notes, publications, the newsletter and the wiki outline. | Change the blog settings. Manage members or invitations (owner only). Moderate comments. |
| `mediatore` (mediator) | Moderate comments: list the pending ones, approve, reject, block authors, see the blocked list. See the members-only blogs. | Write to the blog. |

> **Note:** The solo interface does not display these roles. The invitation sentence in the dashboard
> still names the role.

### 2.6.2 Reader accounts

**Solo mode only.** Readers are visitors who sign up on a solo instance. They can comment, report content, follow people
and blogs, and manage their own profile. Reader sign-up is **off by default**.

To switch it on, the instance needs all of these:

- SMTP. Sign-up sends a 6-digit code by email, valid for 30 minutes.
- A Cloudflare Turnstile secret key (`NOCT_TURNSTILE_SECRET_KEY`, or the web setting `turnstile`).
- A Turnstile site key (`NOCT_TURNSTILE_SITE_KEY`, or the web setting), for the widget in the browser.

Then the Super Admin turns on **Reader sign-up** in `/admin/impostazioni`. The switch is refused when
one of the three is missing. The interface shows an alert when SMTP or the captcha is missing.

Rules for readers:

- Access is denied by default on every authenticated route. A route opens to readers only when its
  manifest declares `reader = true`.
- Readers are not listed in the user directory.
- Readers can delete their account and export their data.
- A reader's comments wait for moderation until three of them are approved.

Reader accounts do not exist on a platform. The sign-up routes answer `404` there.

## 2.7 The lean profile

The **lean profile** is the smallest working installation. It is the default of `.env.example`, of
`compose.yaml` and of the Helm chart. It runs:

- PostgreSQL 16;
- the API with the inline worker (no separate worker process);
- the frontend;
- local filesystem storage on a named volume (compose) or a PersistentVolumeClaim (Helm).

It does not run Redis, NATS, Garage, the image moderation service, the SMTP relay or MailHog. The
`.env.example` file sets `NOCT_MODULES` to 26 modules: `link_preview`, `gdpr`, `auth_mfa`, `auth_sso`,
`pages`, `backup`, `comments`, `discovery`, `fragments`, `git_sync`, `graph`, `import`, `export`, `interests`,
`legal`, `newsletter`, `notes`, `publications`, `reports`, `taxonomy`, `wiki`, `branding`, `custom_domains`,
`custom_fields`, `snippets` and `layouts`.

Modules that are **not** in that list: `image_moderation`, `federation`, `directory` and `sandbox`. Enable
them through the admin API when you need them.

> **Note:** `NOCT_MODULES` applies only at the first installation. After that, the database state
> applies, and the list above is only the starting point.

### 2.7.1 Kubernetes manifests (platform reference)

The Kustomize manifests in `k8s/` are the reference for the **platform** deployment. They include Redis,
NATS, the worker, Garage, the moderation service and per-blog subdomains. They target K3s on one node
first. The Helm chart in `helm/notturni/` is the alternative: it has a solo default and the same
components behind values.

## 2.8 Compose profiles and overrides

`compose.yaml` defines the whole local stack. Services that belong to a profile start only when you
name the profile. The table lists them.

| Profile | Services | Purpose |
| --- | --- | --- |
| (none) | `postgres`, `backend`, `frontend` | Lean solo stack. |
| `platform` | `redis`, `nats`, `garage`, `garage-bootstrap`, `s3-public`, `moderation`, `worker` | Platform components. |
| `mail-relay` | `smtp-relay` | Postfix smarthost container. |
| `dev-mail` | `mailhog` | Test mail catcher (development only). |
| `observability` | `otel-collector`, `prometheus`, `grafana` | Traces and dashboards (development and monitoring trials). |

The `platform` profile needs a second file. `compose.platform.yaml` points the backend at the platform
services: S3 storage, Redis, NATS and the moderation URL. It also adds the dependencies of the backend
and the worker. The reason is a limit of `podman-compose` 1.6: it fails on a `depends_on` with a
`condition` that points to a service of an inactive profile.

The correct command for the platform stack:

```bash
podman compose -f compose.yaml -f compose.platform.yaml --profile platform up -d --build
```

`--profile platform` alone starts the containers but leaves the backend in its solo form.

Set the mode in `.env` as well: `NOCT_DEPLOYMENT_MODE=platform`, `NOCT_SUBDOMAINS_ENABLED=true` and
`NOCT_STORAGE_BACKEND=s3`. `scripts/gen-env.sh --platform` generates the S3 and Garage secrets. See
[Installation](03-installation.md#34-method-a-compose-solo-lean).

> **Warning:** The compose file publishes ports on the host (PostgreSQL `5432`, Redis `6379`, NATS
> `4222`, MailHog `1025` and `8025`, the moderation service `8100`, the frontend `3000`, and the backend
> `127.0.0.1:8000`). It is a development file. For a public instance, remove or bind the ports to
> `127.0.0.1` as described in [Installation](03-installation.md#36-method-c-compose-on-one-host-public).

## 2.9 Switching a component on

Each optional component has its own switch. The table lists the variable or the value that turns it on
in each setup.

| Component | Environment (`.env`, `k8s/configmap.yaml`) | Compose | Helm values |
| --- | --- | --- | --- |
| Redis | `NOCT_REDIS_URL` or `NOCT_REDIS_HOST` | `--profile platform` plus the override file | `redis.enabled=true` |
| NATS and separate worker | `NOCT_NATS_URL`; the API then runs without the inline worker | `--profile platform` plus the override file | `nats.enabled=true` (also deploys the `worker`) |
| S3 storage | `NOCT_STORAGE_BACKEND=s3` and the `NOCT_S3_*` variables | `--profile platform` (Garage) | `storage.type=s3` with `storage.s3.*`, or `storage.s3.garage.enabled=true` |
| Subdomains | `NOCT_SUBDOMAINS_ENABLED=true`, `NOCT_CORS_ORIGIN_REGEX`, a wildcard DNS record and certificate | `.env` only | `subdomains.enabled=true` (needs `mode=platform`) |
| Image moderation | `NOCT_MODERATION_SERVICE_URL` and `image_moderation` in the active modules | `--profile platform` plus the override file | `moderation.enabled=true` |
| SMTP | `NOCT_SMTP_HOST` and the related variables | `.env`; `--profile mail-relay` for `smtp-relay`; `--profile dev-mail` for MailHog | `smtp.host`, or `smtp.relay.enabled=true` |

Two rules apply to all of these:

- Turning a component on does not turn on the module that uses it. Activate the module in the admin
  API (or `NOCT_MODULES` for a first installation). For example, image moderation needs both the URL and
  the `image_moderation` module.
- The Helm chart refuses some combinations at render time. For example, it refuses more than one backend
  replica with local storage, or more than one replica without NATS.

## 2.10 Changing the mode of an existing instance

The mode is read from `NOCT_DEPLOYMENT_MODE` when the process starts. The database keeps its data
across a change. The repository documents no tool that converts the data of one mode into the other.
Before a change, decide what happens to the existing users and blogs, and export their data.

- **Module state** is stored in the database and survives a mode change. `image_moderation` stays
  active after a switch from platform to solo until you turn it off in the admin API, whatever
  `NOCT_MODULES` says.
- **Components** (Redis, NATS, S3 storage, subdomains) follow the environment of the new setup. See
  [2.9](#29-switching-a-component-on).

> **Warning:** Before any mode change, take a database dump and a copy of the storage. See
> [Backup and restore](11-backup-and-restore.md).

## 2.11 Scaling per mode

| Mode | Replicas | Requirement |
| --- | --- | --- |
| Solo, local storage | One API replica | Local storage is a single read-write volume. |
| Solo, S3 storage and NATS | Several API replicas possible | Redis for shared rate limits. Keep the worker separate or inline, as your setup requires. |
| Platform | Several API and worker replicas | Redis, NATS and S3 storage. The worker uses atomic leader election for periodic jobs, so several replicas do not run a job twice. |

The Kubernetes manifests scale with `kubectl scale`. The Helm chart uses `strategy: Recreate` for the
backend with local storage, because the volume is mounted by one pod. An upgrade then causes a short
downtime. With S3 storage the backend uses a rolling update.

---

Previous: [1. Architecture](01-architecture.md) · [Index](../README.md) · [Next: 3. Installation](03-installation.md)
