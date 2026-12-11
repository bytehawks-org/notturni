# 1. Architecture

This chapter describes the parts of a Notturni instance, how a request and a background job move
through them, and where each setting and each piece of state lives. Read it before you install or
change an instance. The next chapters use these terms: [Deployment modes](02-deployment-modes.md),
[Installation](03-installation.md) and [Configuration](04-configuration.md).

The chapter describes the code as it is in the repository (version `0.3.21`). Where a feature is
partial or experimental, the text says so.

## Contents

- [1.1 Components](#11-components)
- [1.2 Binaries](#12-binaries)
- [1.3 Request path](#13-request-path)
- [1.4 Data stores](#14-data-stores)
- [1.5 Messages, outbox and jobs](#15-messages-outbox-and-jobs)
- [1.6 Background jobs](#16-background-jobs)
- [1.7 Modules](#17-modules)
- [1.8 Where settings live](#18-where-settings-live)
- [1.9 Security boundaries](#19-security-boundaries)
- [1.10 Health, logs, metrics and traces](#110-health-logs-metrics-and-traces)
- [1.11 Deployment modes at a glance](#111-deployment-modes-at-a-glance)
- [1.12 Limits of the current architecture](#112-limits-of-the-current-architecture)

## 1.1 Components

A Notturni instance is a set of processes and external services. The table lists each part, what
it does, and whether a deployment needs it.

| Component | What it does | Platform mode | Solo mode |
| --- | --- | --- | --- |
| **`noct-api`** (backend binary) | HTTP API under `/api/v1`. Handles authentication, authorization, the public read API, the dashboard API and the admin API. Serves local files under `/storage` when `NOCT_STORAGE_BACKEND=localstorage`. Default listen address `0.0.0.0:8000`. | Required | Required |
| **`noct-worker`** (backend binary) | Relays the outbox to the message bus, runs the periodic jobs, and runs the event consumers (email, newsletters, backups, maintenance, and so on). It has no public port. Its metrics listener is off unless `NOCT_WORKER_METRICS_ADDR` is set. | Required, as a separate process | Not needed: the API runs the worker in the same process (`NOCT_WORKER_INLINE`) |
| **`noct-ctl`** (backend binary) | Command-line tool for the operator: migrations, module manifests, settings, users, tokens, audit maintenance, dead letters and Garage bootstrap. It reads the same environment as the API. | Used by the operator | Used by the operator |
| **Frontend** (Next.js, App Router) | Public site, user dashboard and admin dashboard. It renders pages on the server and in the browser. Default port `3000`. | Required | Required |
| **PostgreSQL** | Primary data store. CI tests PostgreSQL 16, 17 and 18. | Required | Required |
| **Redis** | Shared rate limits, cache and locks across replicas. Without it, each process keeps its own in-memory state. | Recommended (Helm and compose enable it) | Not used (in-memory cache) |
| **NATS JetStream** | Message bus for events and jobs. Without it, the API uses an in-memory bus. | Required for at-least-once delivery | Not used (in-memory bus) |
| **Object storage** (S3-compatible: Garage, AWS S3, Cloudflare R2, others) | Avatars, media and the Markdown backup copies of posts. Selected with `NOCT_STORAGE_BACKEND=s3`. | Required | Not used |
| **Local filesystem storage** | Same objects, written to a directory and served by `noct-api`. Selected with `NOCT_STORAGE_BACKEND=localstorage` (the default). | Not recommended for several replicas | Default |
| **Garage** | S3-compatible object store used in the compose and Kubernetes platform profiles. | Optional (bundled) | Not used |
| **`s3-public` proxy** | Read-only nginx proxy that exposes only the public object prefixes of Garage. | Optional (bundled with Garage) | Not used |
| **Image moderation service** (`moderation/`, Python) | Classifies each uploaded image for nudity and sensitive content. It runs inside the platform, and no image leaves the infrastructure. It fails open: a service error never blocks an upload. Compose port `8100`. | Optional | Off by default |
| **SMTP server** | Sends transactional email (MFA codes, password reset, reader sign-up codes, newsletters, digest). Without SMTP, no email is sent. | Required for MFA and reset by email | Optional |
| **`smtp-relay`** (Postfix container) | Optional smarthost in front of the SMTP provider. Compose profile `mail-relay`. | Optional | Optional |
| **MailHog** | Test mail catcher for development. Compose profile `dev-mail`. Not for production. | Not for production | Not for production |
| **Reverse proxy or ingress** | Terminates TLS and routes `/api/*`, `/storage/*` and the rest of the traffic. Caddy, nginx or Traefik on a host; Traefik on K3s. | Required | Required |
| **cert-manager** (Kubernetes only) | Issues Let's Encrypt certificates with DNS-01 for the wildcard domain. | Required on K3s | Required on K3s |

The **platform** and **solo** columns describe the reference deployments. The mode itself is set by
`NOCT_DEPLOYMENT_MODE`. See [Deployment modes](02-deployment-modes.md) for the full comparison.

> **Note:** The compose file publishes the PostgreSQL, Redis and NATS ports on the host for
> development. Do not keep those ports open in production. See [Installation](03-installation.md).

## 1.2 Binaries

The backend is a Rust workspace. One container image contains the three binaries. The container
command selects the role.

| Binary | Start command | Ports | Role |
| --- | --- | --- | --- |
| `noct-api` | `noct-api` | HTTP on `NOCT_BIND_ADDR` (default `0.0.0.0:8000`) | API. Runs pending migrations at start (unless `NOCT_AUTO_MIGRATE=false`). Creates the first Super Admin from `NOCT_SUPER_ADMIN_*`. Starts the consumers inline when no NATS is configured. Reloads the saved settings and the module state every 5 seconds. |
| `noct-worker` | `noct-worker` | Metrics and `/health` on `NOCT_WORKER_METRICS_ADDR` only when set | Outbox relay, periodic jobs, NATS consumers. Exits with a non-zero code if its consumer supervisor stops, so the orchestrator restarts it. |
| `noct-ctl` | `noct-ctl <command>` | none | Operator commands. See [Maintenance and upgrades](13-maintenance-and-upgrades.md) for the full list. Commands that change data act on the database in `NOCT_DATABASE_URL`. |

Examples of operator commands, run in the API container (compose) or the API pod (Kubernetes):

```bash
podman compose exec backend noct-ctl validate
podman compose exec backend noct-ctl migrate status
podman compose exec backend noct-ctl modules
podman compose exec backend noct-ctl settings show
```

The frontend is a separate Node.js process (`server.js` from the Next.js standalone build). It has
no database connection. It reads its public settings at runtime from the environment and from the
public configuration endpoint of the API.

## 1.3 Request path

A browser request follows one of three routes, decided by the reverse proxy or the ingress:

```text
browser ──► reverse proxy (TLS) ──┬─ /api/*      ──► noct-api :8000 ──┬─► PostgreSQL
                                  ├─ /storage/*  ──► noct-api          ├─► Redis (optional)
                                  └─ all others  ──► frontend :3000    ├─► NATS JetStream (optional)
                                                                       └─► S3 or local storage

noct-worker (no public port) ──► PostgreSQL (outbox), NATS, S3, SMTP
```

Rules that follow from this layout:

- **`/api/*` goes to the API.** The browser calls the API at the same origin, unless
  `NOCT_API_PUBLIC_URL` points to another origin. Then the origin must be listed in
  `NOCT_CORS_ORIGINS`.
- **`/storage/*` goes to the API only in local storage mode.** The API serves the `avatars` and
  `content` buckets from disk. The audit archive is never served. Responses carry
  `X-Content-Type-Options: nosniff`. With S3, the public objects come from `NOCT_S3_PUBLIC_URL`
  instead, which is a separate origin (in the bundled platform profile, the `s3-public` proxy).
- **Everything else goes to the frontend.** The frontend renders pages on the server. For that work,
  it calls the API at `NOCT_BACKEND_INTERNAL_URL` (for example `http://backend:8000` on compose). The
  browser does not need to reach this internal address.
- **Subdomains (platform only).** With `NOCT_SUBDOMAINS_ENABLED=true`, each blog is also served on
  `<slug>.<domain>`. The wildcard DNS record, the wildcard certificate and `NOCT_CORS_ORIGIN_REGEX`
  must all match this setting. With `false`, blogs are reached by path only (`/<slug>`).

### 1.3.1 Cache refresh after a change

When public content changes, the API can ask the frontend to refresh its server-side cache. It does
this with a POST to `NOCT_FRONTEND_REVALIDATE_URL` (for example `http://frontend:3000/api/revalidate`),
authenticated with the shared secret `NOCT_REVALIDATE_SECRET`, which must have the same value in both processes. If the
variable is empty, the frontend cache is time-based only, and a change appears after the cache expires.

### 1.3.2 Trusted proxies and client addresses

The API takes the client address for rate limits, audit records and the monitor allowlist from the
TCP peer. When `NOCT_TRUSTED_PROXIES` is greater than zero, it takes the address from the last
`X-Forwarded-For` value. Set `NOCT_TRUSTED_PROXIES` to the number of proxies in front of the API. Set it to `0` when clients reach the API directly. If the API is reachable without
a proxy, and the value is greater than `0`, a client can send its own `X-Forwarded-For` and choose
the address that the rate limits use. The reference value is `1` for one reverse proxy. Keep the
API port bound to `127.0.0.1` in that case.

The API accepts `X-Forwarded-For` only from a TCP peer inside `NOCT_TRUSTED_PROXY_CIDRS` (default:
loopback and private networks, which include the K3s pod network). From any other peer it removes the
header and uses the peer address. Set the variable to the network of your proxy for a tighter rule.

## 1.4 Data stores

### 1.4.1 PostgreSQL

- The database is the source of truth. Each entity uses a UUID primary key.
- Schema changes are versioned migrations. Each module ships its own migrations, generated from its
  `db.toml`. Migrations are checksummed: an applied migration must not be edited.
- Migrations of the active modules run at API start, under a PostgreSQL advisory lock. Several
  replicas can start at the same time. Set `NOCT_AUTO_MIGRATE=false` to run them outside the API
  (`noct-ctl migrate apply`). The worker manifests set it to `false`.
- `noct-ctl migrate status` shows each migration as applied, pending or modified. `noct-ctl migrate
  verify` compares the manifests with the database.
- The application needs no PostgreSQL extension and no superuser.

Pending and applied migrations are recorded in the `noct_migrations` table. The module state (active
or not, and the last load error) is in `noct_module_state`. Scheduled-job state is in
`noct_schedules`.

### 1.4.2 Redis

Redis holds state that every replica must share:

- rate-limit counters (for example the reader sign-up limits and the search limit per IP);
- the cache;
- locks.

Without `NOCT_REDIS_URL` or `NOCT_REDIS_HOST`, the cache and rate limits live in process memory. With
several API replicas, each replica then counts on its own. Where a limit fails closed or open depends
on the feature. For reader sign-up, the limits are not applied when the cache does not answer (fail
open, see [Configuration](04-configuration.md#47-message-bus-and-cache)).

### 1.4.3 Object storage

Two backends exist. The choice is `NOCT_STORAGE_BACKEND`.

| Backend | Where objects go | Who serves them | Used by |
| --- | --- | --- | --- |
| `localstorage` (default) | `NOCT_LOCAL_STORAGE_BASE_PATH` (default `./data/storage`; `/data/storage` in the image) | `noct-api` under `/storage` | Solo installs, single-VM installs |
| `s3` | The buckets `NOCT_S3_BUCKET_AVATARS`, `NOCT_S3_BUCKET_CONTENT`, `NOCT_S3_BUCKET_AUDIT` in the endpoint `NOCT_S3_ENDPOINT_URL` | The public URL `NOCT_S3_PUBLIC_URL` (the proxy or the CDN); the audit bucket is private | Platform installs: Garage, AWS S3, Cloudflare R2 or another S3-compatible service |

The three buckets hold:

- `avatars` (public): profile avatars.
- `content` (public): media embedded in posts, and the Markdown copy of each published post (used by
  the backup).
- `audit` (private): archives of the audit log, written by the audit maintenance job.

The S3 endpoint is always set by configuration. It is never hard-coded. Credentials come from
`NOCT_S3_ACCESS_KEY_ID` and `NOCT_S3_SECRET_ACCESS_KEY`. When both are empty, the AWS default
credential chain applies (for example an IAM role).

The storage backend can also be saved from the web. See [Configuration](04-configuration.md#416-web-settings-precedence-secrets-and-operations).

### 1.4.4 Local storage limits

`localstorage` keeps everything on one filesystem. It has these consequences:

- The API must run as a single replica on a single node: the volume is read-write for one pod. The
  Helm chart refuses more than one backend replica with local storage.
- Backups must copy the storage directory as well as the database. See [Backup and restore](11-backup-and-restore.md).
- The public URL of local files (`NOCT_LOCAL_STORAGE_PUBLIC_URL`) must be a real URL that the
  browser can reach through the proxy. The default `http://localhost:8000/storage` works only on a
  developer machine.

## 1.5 Messages, outbox and jobs

The backend uses a **transactional outbox**. A change that must produce an event or a job writes a
row to the outbox table in the same database transaction as the change itself. A separate relay then
publishes the row to the bus. This way a crash after the database commit does not lose the event.

The flow is:

1. An API request changes data and writes an outbox row in one transaction.
2. The relay in `noct-worker` reads the pending outbox rows and publishes them to the bus.
3. A consumer (in `noct-worker`, or inline in `noct-api` without NATS) handles each message. It
   runs the module handler: for example it sends an email, dispatches a newsletter, writes a backup
   or deletes a file.
4. Periodic jobs are enqueued the same way. Only one replica enqueues a periodic job per interval.

### 1.5.1 NATS JetStream (platform)

With `NOCT_NATS_URL` set:

- Delivery is at least once. Consumers are created with server-side `max_deliver = -1`. The
  application enforces the limit of each message. A delivery beyond the limit goes to the dead-letter
  stream.
- A message is acknowledged (`TERM`) only after its copy is confirmed on the `DLQ` stream (30-day
  retention). If the copy is not confirmed, the message is redelivered after 30 seconds.
- The stream and subject prefix is `NOCT_NATS_PREFIX` (default `noct`).

Known gap: no test covers an unavailable `DLQ` stream. During such an outage, the redelivery goes on
every 30 seconds with no attempt limit.

### 1.5.2 In-memory bus (solo)

Without `NOCT_NATS_URL`, the bus is in memory (`MemoryBus`), and the consumers run inside the API
process (`NOCT_WORKER_INLINE` defaults to `true` in this case). The effects are:

- Jobs still waiting in the outbox survive a restart. They are processed at the next start.
- A job that was handed to the in-memory bus but not yet consumed is lost if the process stops. It is
  not redelivered. Such jobs are best-effort (for example emails and notifications).
- Dead letters stay in process memory and are lost on restart.

Use NATS when you need at-least-once delivery for email, newsletters and backups.

### 1.5.3 Dead letters

Messages that reach the dead-letter stream are listed with:

```bash
podman compose exec backend noct-ctl dead-letters
```

`noct-ctl outbox` shows the outbox rows that are still waiting. For the
procedure to investigate and clear a dead letter, see [Monitoring](12-monitoring.md) and
[Maintenance and upgrades](13-maintenance-and-upgrades.md).

## 1.6 Background jobs

The table lists the periodic jobs that the platform runs. The time is the interval set in the
module manifest (`schedule`).

| Job | Module | Schedule | What it does |
| --- | --- | --- | --- |
| `newsletter.campaigns.dispatch` | `newsletter` | Every minute | Sends the newsletter campaigns that are due. |
| `gdpr.retry_objects` | `gdpr` | Every 5 minutes | Retries the storage-object deletions that failed when an account was erased. The backoff goes from 1 minute up to 1 day. After 7 days, closed rows are removed. Table `gdpr_pending_object_deletions`. |
| Directory maintenance | `directory` | Every 5 minutes | Checks 20 directory entries not checked for 24 hours. Platform only, and only on the authority. |
| `audit.maintenance` | `noct-audit` (core) | Daily | Archives each completed ISO week to storage (if `NOCT_AUDIT_ARCHIVE_ENABLED=true`), then deletes records older than the retention in days, never past the last archived week. |
| `blogs.purge_deleted` | core blogs | Daily | Removes the blogs deleted more than 30 days ago, with their files. |
| `backup.run` | `backup` | Daily | Runs `pg_dump` and mirrors the buckets to the external S3 storage (`NOCT_BACKUP_S3_*`). Without an external bucket, only the Markdown copy of the posts is kept. |
| Federation copy refresh | `federation` | Every 6 hours, or 1 hour after a failure | Refreshes the stored copy of the directory snapshot. |

Other work runs on events, not on a schedule. For example, the MFA email code is sent asynchronously
by the worker.

The settings reload is not a job. The API and the worker compare the settings version every 5 seconds
and apply a new version without a restart.

## 1.7 Modules

Notturni is built from modules. A module adds a feature, such as comments, a newsletter or two-factor
authentication. Each module lives in `modules/<name>/` and has three declarative files:

| File | Content |
| --- | --- |
| `module.toml` | Identity (name, version), dependencies, events, jobs, configuration options and hooks. |
| `api.toml` | Routes and request/response types. |
| `db.toml` | The database schema. |

The code generator (`noct-codegen`) produces the request and response types, the routers and the
migrations from these files. Logic that is not plain CRUD lives in hand-written handlers.

### 1.7.1 Module state

Which modules are active is a runtime state, not a build option:

- All modules that are compiled into the binary are listed by `noct-ctl modules` and by
  `GET /api/v1/admin/modules`.
- `NOCT_MODULES` sets the modules that are active at the **first** installation only. After that, the
  database state applies. Changing the variable later has no effect. This includes a database that
  was first used in platform mode and is then pointed to a solo instance.
- Active modules are changed through the admin API, with no restart. `POST
  /api/v1/admin/modules/{name}/enable` and `POST /api/v1/admin/modules/{name}/disable` (Super Admin
  only). The API and the worker converge in about 5 seconds.
- A disabled module keeps its tables and its data. Re-enabling it restores the feature with the old
  data.

> **Note:** The admin dashboard has no page to enable or disable a module. The `/admin/impostazioni`
> page shows the active modules as part of the read-only infrastructure panel. Use the API or the
> `noct-ctl` commands for module state. See [Modules](08-modules.md).

<!-- SCREENSHOT: Super Admin on /admin/impostazioni, scrolled to the read-only infrastructure panel, showing the deployment mode, subdomains, active modules, bus, cache, inline worker and local storage URL -->
<!-- ![Infrastructure panel in the platform settings page](../../images/en/01-architecture-1.png) -->

### 1.7.2 Dependencies and personal data

- A module can depend on other modules. The manifest declares the dependencies, and `noct-ctl
  validate` checks the relations between modules, including drift between manifests and the schema.
- A module can declare **personal data providers**. The GDPR export and erasure run the providers of
  every active module. They also run the providers of a compiled module that is disabled, if all of
  that module's migrations were applied. This keeps the data of a disabled module in scope for an
  export or an erasure. A disabled module with no migrations is skipped.
- A module can add settings to the public configuration, sections to the admin dashboard, login
  checks and fields to blogs and posts.

### 1.7.3 Module families

The 25 module directories in `modules/` fall into these groups. The full list is in
[Modules](08-modules.md).

| Group | Modules |
| --- | --- |
| Authentication | `auth_mfa` (TOTP and email codes), `auth_sso` (Google, Microsoft, GitHub, LinkedIn) |
| Content | `pages`, `publications`, `taxonomy` (categories), `notes` (footnotes and bibliographies), `fragments`, `wiki` (experimental), `git_sync` |
| Readers and engagement | `comments`, `reports`, `newsletter`, `discovery` (feed, trends, search), `interests`, `graph` (link map) |
| Safety and privacy | `image_moderation`, `gdpr`, `legal` (privacy notice and cookie policy), `link_preview` (SSRF-protected fetch) |
| Identity and branding | `branding` (portal icon, SEO defaults), `custom_domains` (personal domain verification) |
| Operations | `backup` |
| Federation (platform) | `federation`, `directory` (platform only) |
| Reference | `sandbox` (test module, not a product feature) |

## 1.8 Where settings live

A setting can live in four places. The table shows the order of precedence and who changes each one.

| Source | Examples | Who changes it | When it applies |
| --- | --- | --- | --- |
| Environment variables (`NOCT_*`) | `NOCT_DATABASE_URL`, `NOCT_JWT_SECRET`, `NOCT_BIND_ADDR`, `NOCT_NATS_URL` | The operator, in `.env`, the compose file, the ConfigMap or the Helm values | At process start. Restart required. |
| First-installation values | `NOCT_REGISTRATION_MODE`, `NOCT_DEFAULT_LOCALE`, `NOCT_MODULES`, `NOCT_DEFAULT_INTERESTS` | The operator, once | Read only when the database has no value. Later changes are made in the admin dashboard or the admin API. |
| Platform settings in the database | registration mode, default language, audit retention, reserved names, footer, verification lists, reader sign-up | Platform administrators, in `/admin/impostazioni` and the admin API | Immediately, with the next read. |
| Web infrastructure settings (`instance_settings`) | SMTP, object storage, Turnstile, SSO providers, backup destination, tenant SMTP | Super Admin, in `/admin/impostazioni` | Within about 5 seconds, without a restart. A saved section replaces the whole environment group of that section. |

The web infrastructure settings are a special case. A saved section replaces all of its environment
variables. No field is merged with the environment. Deleting the section returns to the environment
values. The secrets inside these sections are sealed with `NOCT_SECRETS_KEY`. See
[Configuration](04-configuration.md#416-web-settings-precedence-secrets-and-operations).

> **Warning:** Losing or changing `NOCT_SECRETS_KEY` makes the sealed secrets unreadable. It also
> makes the TOTP secrets and the Git credentials unreadable when they were sealed with that key. Keep
> a copy of the key outside the database and outside the cluster.

## 1.9 Security boundaries

This section describes the controls that the architecture provides. Their configuration is in
[Configuration](04-configuration.md) and their operation is in [Security](10-security.md).

### 1.9.1 Authentication

- Passwords are hashed with Argon2.
- Login uses the email address, not the username: `POST /api/v1/auth/login` with an `email` field.
- The browser session is an access token (JWT, default lifetime 15 minutes) and a refresh token
  (default lifetime 30 days, rotated on each use). The refresh token travels in an HTTP-only cookie
  (`NOCT_SESSION_COOKIE_SECURE`, `NOCT_SESSION_COOKIE_SAMESITE`).
- MFA (module `auth_mfa`) uses TOTP or an email code. TOTP secrets are encrypted at rest.
- SSO (module `auth_sso`) uses OAuth2 and OpenID Connect. An SSO login that matches an existing email
  requires the second factor of that account before the new provider is linked.
- API tokens start with `noct_`. The database keeps only the SHA-256 hash. The core-engine token
  (`noct-ctl token create --name core-engine`) is for machine-to-machine access.

### 1.9.2 Authorization

- Platform roles: `super_admin`, `amministratore` (Admin), `moderatore` (Moderator) and `utente`
  (User). The Admin and Moderator roles are the stored values; the interface shows the translated
  labels. Admin pages are open to `super_admin` and `amministratore`. Moderation pages are also open
  to `moderatore`.
- Blog roles are per blog: owner, co-author (`co_autore`), mediator (`mediatore`), reviewer and
  author. A role on one blog gives no right on another blog.
- Super Admin only: saving the global SMTP, storage, backup and SSO settings, enabling or disabling
  modules, and creating accounts in solo mode. Some of these actions also require a step-up
  (password and, when MFA is active, the code).
- Reader accounts (solo only) are denied by default on every authenticated route. A route opens to
  readers only when its manifest declares `reader = true`.

### 1.9.3 Network and browser

- **CORS.** `NOCT_CORS_ORIGINS` lists the origins that can call the API from a browser. An origin
  that is not listed receives neither the response nor the cookie. `NOCT_CORS_ORIGIN_REGEX` matches
  the per-blog subdomains.
- **Security headers.** The ingress adds the security headers (`Middleware` in Kubernetes, Helm
  option `ingress.traefik.securityHeaders`). The frontend sets a content security policy. The
  `img-src` directive includes the storage origin.
- **Monitor endpoints.** `/api/v1/monitor/*` and the worker `/metrics` require the bearer token
  `NOCT_MONITORING_TOKEN` (at least 32 characters). `NOCT_MONITORING_ALLOWED_CIDRS` restricts the
  client addresses. Without the token, the endpoints answer `404`.
- **Worker listener.** `NOCT_WORKER_METRICS_ADDR` must never be published through an ingress.

### 1.9.4 Content and uploads

- Every image upload is classified by the image moderation service when `image_moderation` is active.
  Flagged images stay blurred until the reader clicks them. A problem in the service never blocks an
  upload (fail open).
- Without the moderation module, nothing is classified automatically. Authors mark sensitive images
  by hand. See [Configuration](04-configuration.md#4106-image-moderation-off).
- Link previews and private network access are protected against server-side request forgery (SSRF).
  The `*_ALLOW_PRIVATE` switches disable this protection and are for development only.

## 1.10 Health, logs, metrics and traces

| Endpoint or output | Process | Access | Use |
| --- | --- | --- | --- |
| `GET /api/v1/health` | API | Public | Liveness probe. |
| `GET /api/v1/health/ready` | API | Public | Readiness probe. Checks the database, the cache, the bus and the storage. Returns `status` and one entry per service. |
| `GET /api/v1/monitor/status`, `GET /api/v1/monitor/metrics` | API | Bearer `NOCT_MONITORING_TOKEN` | Detailed status and Prometheus metrics. |
| `GET /health` | Worker | Public, on `NOCT_WORKER_METRICS_ADDR` | Liveness of the worker. The heartbeat proves the runtime runs. It does not prove that the consumers work. |
| `GET /metrics` | Worker | Bearer token | Prometheus metrics of the worker. |
| Frontend health | Frontend | Public | `GET /api/health`, and `GET /api/health?deep=1` for a deeper check. |
| Logs | API, worker | stdout | Text by default. `NOCT_LOG_FORMAT=json` for log shippers. An invalid value stops startup. |
| Traces | API, worker | OTLP gRPC | Off unless `NOCT_OTEL_ENDPOINT` is set. `NOCT_OTEL_SAMPLE_RATIO` sets the sampled fraction (default `0.1`). |

The database pool metrics (`noct_db_pool_connections`) are sampled every 15 seconds in the API
process, and only when the monitoring token is set. The full metric list and the Zabbix templates are
in [Monitoring](12-monitoring.md) and in the reference [MONITORING.md](../../../MONITORING.md).

## 1.11 Deployment modes at a glance

`NOCT_DEPLOYMENT_MODE` selects one of two profiles. The code is the same. The profile decides which
components run and which defaults apply.

| | `platform` | `solo` |
| --- | --- | --- |
| Users | Many users, open or invite-only registration | One owner, collaborators created by the Super Admin, optional reader accounts |
| Blog addresses | `<slug>.<domain>` and `/<slug>` | `/<slug>` only; the primary blog is the home page `/` |
| Bus and cache | NATS JetStream and Redis, separate worker | In memory, inline worker |
| Storage | S3-compatible | Local filesystem |
| Image moderation | Available, normally on | Off by default |
| Replicas | Several API and worker replicas | One API replica |

The full comparison, the compose profiles and the switch-by-switch list are in
[Deployment modes](02-deployment-modes.md).

## 1.12 Limits of the current architecture

These limits are facts of the current code. Plan around them.

- **Single API replica with local storage.** A local volume is read-write for one pod. Scale out
  only with S3 storage.
- **In-memory bus in solo.** Jobs that were handed to the bus but not yet consumed are lost on a
  crash. Dead letters are lost on restart. See [1.5.2](#152-in-memory-bus-solo).
- **Dead-letter outage.** If the `DLQ` stream is unavailable, a message is redelivered every 30
  seconds with no attempt limit. This case has no test.
- **Experimental spaces.** The wiki and documentation spaces are behind `NOCT_EXPERIMENTAL_FEATURES`
  (`wiki`, `docs`). They are off by default and are marked experimental in the interface.
- **Federation and directory.** These are limited in form. Remote content is not copied or proxied,
  and the directory has not yet been run on a live stack. See [Federation and directory](15-federation-and-directory.md).
- **Settings reload.** Replicas can apply a web setting at different moments, within about 5 seconds.
- **No module toggle page in the dashboard.** Module state is changed through the admin API or the
  operator shell only.
- **No automatic image filtering in solo.** Without the moderation service, sensitive images are not
  filtered. The operator decides whether that is acceptable for the hosted content.

---

Previous: none · [Index](../README.md) · [Next: 2. Deployment modes](02-deployment-modes.md)
