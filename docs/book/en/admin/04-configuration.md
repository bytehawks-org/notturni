# 4. Configuration

This chapter explains how to configure a Notturni instance. Most settings are environment variables
(`NOCT_*`). A few settings can also be saved from the web by the Super Admin, and some of them become
active without a restart. The chapter groups the variables by area, gives the rules that apply to them,
and shows how to set them safely.

The complete reference table, with every variable, its scope and its exact default, is in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md). This chapter does not repeat all of it. Use the
reference when you need a variable that is not listed here. The sample file is [.env.example](../../../../.env.example).
The map of each variable to its Helm value, grouped by scope, is in [docs/PARAMETERS.md](../../../PARAMETERS.md).

## Contents

- [4.1 How the configuration is loaded](#41-how-the-configuration-is-loaded)
- [4.2 Instance identity](#42-instance-identity)
- [4.3 First Super Admin](#43-first-super-admin)
- [4.4 Secrets and sessions](#44-secrets-and-sessions)
- [4.5 Browser: CORS and frontend](#45-browser-cors-and-frontend)
- [4.6 Database](#46-database)
- [4.7 Message bus and cache](#47-message-bus-and-cache)
- [4.8 Object storage](#48-object-storage)
- [4.9 Backup and audit](#49-backup-and-audit)
- [4.10 Email, moderation and captcha](#410-email-moderation-and-captcha)
- [4.11 External identity providers (SSO)](#411-external-identity-providers-sso)
- [4.12 Other modules](#412-other-modules)
- [4.13 Federation and directory](#413-federation-and-directory)
- [4.14 Monitoring and telemetry](#414-monitoring-and-telemetry)
- [4.15 Kubernetes, Helm and test-only variables](#415-kubernetes-helm-and-test-only-variables)
- [4.16 Web settings: precedence, secrets and operations](#416-web-settings-precedence-secrets-and-operations)
- [4.17 Settings that live in the database](#417-settings-that-live-in-the-database)
- [4.18 Startup refusals](#418-startup-refusals)
- [4.19 Examples](#419-examples)
- [4.20 Checklist before go-live](#420-checklist-before-go-live)

## 4.1 How the configuration is loaded

### 4.1.1 Sources and precedence

| Source | Where it is | Read by | When it applies |
| --- | --- | --- | --- |
| `.env` file | Repository root (compose), or `/etc/notturni/notturni.env` (VM) | Compose, `systemd` `EnvironmentFile` | At process start |
| Compose `environment:` block | `compose.yaml`, `compose.platform.yaml` | The container | At container start. Overrides `.env` for the services it names. |
| Kubernetes ConfigMap | `k8s/configmap.yaml` (non-sensitive values) | The Deployments | At pod start. A change needs a restart of the Deployment. |
| Kubernetes Secret | `k8s/secret.yaml` or the Secret named in Helm `secrets.existingSecret` | The backend and worker through `envFrom` | At pod start |
| Helm values | `values.yaml` and the file you pass with `-f` | The chart templates | At render time |
| Database (`platform_config`, `instance_settings`, module state) | The database | The API and the worker | Immediately, or within about 5 seconds for the web infrastructure settings |

Rules:

- **An empty value is the same as an unset variable.** For a variable with a default, an empty value
  gives the default. For a variable with no default, it gives "not configured".
- **A change takes effect after a restart** of the affected process. Change `.env` or the ConfigMap, then
  restart the process. The frontend reads `NOCT_SITE_URL`, `NOCT_API_PUBLIC_URL` and `NOCT_SITE_NAME` at
  runtime, so a domain change needs no rebuild. In compose, use `podman compose up -d --force-recreate <service>`. In
  Kubernetes, use `kubectl rollout restart`.
- **Compose overrides.** The compose file sets some variables to the names of the internal services
  (for example `NOCT_POSTGRES_HOST=postgres`). Those values win over `.env` for that container.
- **Some values are read only at the first installation.** The list is in [4.17](#417-settings-that-live-in-the-database).
  Changing the variable later has no effect.

### 4.1.2 Scope of each variable

The reference table marks each variable with its scope:

| Scope | Meaning |
| --- | --- |
| `core` | Read by the platform code (`crates/noct-core/src/config.rs`). |
| `auth`, `auth_mfa`, `auth_sso`, `backup`, `comments`, `newsletter`, `custom_domains`, `federation`, `directory`, `link_preview`, `git_sync`, `interests`, `garage`, `smtp-relay`, `s3-public`, `compose`, `frontend`, `noct-ctl` | Read by that module, or by that component. |

A variable belongs to one module only. The module is active or inactive at runtime. An inactive module
does not read its variables, and its saved web settings are not applied. See [4.16](#416-web-settings-precedence-secrets-and-operations).

### 4.1.3 Secret variables

A variable marked **Secret** must not be committed, logged or shown in a screenshot. In Kubernetes it
goes in a Secret. `scripts/gen-env.sh` generates random values for the secrets it knows. The backend
never writes a secret to its logs or to the audit log.

## 4.2 Instance identity

| Variable | Default | What it sets |
| --- | --- | --- |
| `NOCT_INSTANCE_FQDN` | `notturni.eu` | The public domain. It is the base of the links in emails, the base of the federation identifiers and the email domain of the verification seal. The link map uses it to recognize links between posts of this instance. It must match `NOCT_SITE_URL`. Use a host name without a port. |
| `NOCT_SITE_SLUG` | `notturni` | The namespace of object paths on S3. Use it to keep several installations on one bucket apart. Lowercase letters, digits and `-` only. Example: `staging`. |
| `NOCT_DEPLOYMENT_MODE` | `platform` in code; `solo` in `.env.example` and the Helm chart | `platform` (multi-user) or `solo` (one owner). The frontend reads it at runtime. See [Deployment modes](02-deployment-modes.md). |
| `NOCT_SUBDOMAINS_ENABLED` | `true` | `true`: blogs are also served on `<slug>.<domain>`. `false`: path addresses only (`/<slug>`). The API only reports this flag. The frontend changes its routing and its content security policy. `.env.example` sets `false`. `k8s/configmap.yaml` sets `true`. |
| `NOCT_REGISTRATION_MODE` | `open` | The **first** value of the registration mode: `open`, `invite` or `closed`. Change it later in `/admin/impostazioni`. |
| `NOCT_DEFAULT_LOCALE` | `it` | The first interface language: `it` or `en`. Change it later in `/admin/impostazioni`. |
| `NOCT_DEFAULT_INTERESTS` | 16 built-in interests | JSON list of interests used at the first installation. An empty value uses the default list. Example: `[{"key":"music","translations":{"it":"Musica","en":"Music"}}]`. |
| `NOCT_EXPERIMENTAL_FEATURES` | empty (all off) | A comma-separated list of `wiki` and `docs`. It enables the creation of Spaces of those types. Off: the platform offers blogs only, and the API answers `400` for the other types. Turning a feature off does not delete or hide the Spaces already created. An unknown name stops the startup. Example: `wiki,docs`. |
| `NOCT_MODULES` | default module list | The modules active at the **first** installation, comma-separated. After that, the database state applies. See [Modules](08-modules.md). |
| `NOCT_BIND_ADDR` | `0.0.0.0:8000` | The listen address of the API. Use `127.0.0.1:8000` behind a proxy on the same host. |
| `NOCT_TRUSTED_PROXIES` | `1` | The number of trusted proxies in front of the API. It sets the client address used for rate limits, audit and the monitor allowlist. See [Architecture, 1.3.2](01-architecture.md#132-trusted-proxies-and-client-addresses). |
| `NOCT_APP_ENV` | unset | A label. The frontend reads it. With `production`, the default site URL is `https://$NOCT_INSTANCE_FQDN`. The backend does not read it. |

> **Warning:** `NOCT_TRUSTED_PROXIES=0` when the API is reachable without a proxy. A value above the real
> number of proxies lets a client choose its own address with `X-Forwarded-For`.

## 4.3 First Super Admin

The Super Admin is created at API start, if it does not exist. The creation is idempotent: a second
start does nothing.

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_SUPER_ADMIN_USERNAME` | unset | The username of the Super Admin. If any of the three variables is missing, the creation is disabled. |
| `NOCT_SUPER_ADMIN_EMAIL` | unset | The email address. Login uses this address. |
| `NOCT_SUPER_ADMIN_PASSWORD` | unset | **Secret.** The backend refuses the placeholder of `.env.example`. Use a generated value: `scripts/gen-env.sh` writes one. |

Example in `.env`:

```dotenv
NOCT_SUPER_ADMIN_USERNAME=superadmin
NOCT_SUPER_ADMIN_EMAIL=admin@example.com
NOCT_SUPER_ADMIN_PASSWORD=<generated by gen-env.sh>
```

Change the Super Admin password in the interface after the first sign-in.

> **Note:** On solo, the first registration also becomes the Super Admin.

## 4.4 Secrets and sessions

### 4.4.1 Signing and encryption keys

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_JWT_SECRET` | none (**required**) | **Secret.** Signs the access tokens, the derived one-time codes and the signed links. At least 32 random bytes. The backend refuses short values and the placeholder. Generate: `openssl rand -base64 48`. |
| `NOCT_SECRETS_KEY` | derived from `NOCT_JWT_SECRET` | **Secret.** The dedicated key that encrypts, at rest, the TOTP secrets, the Git credentials (tokens and SSH keys) and every secret saved from the web. Required before you save any web setting (the API answers `409` without it). At least 32 characters. Generate: `openssl rand -base64 32`. |
| `NOCT_SECRETS_SALT` | unset | **Secret.** An optional salt of the dedicated key. At least 16 characters. It works only together with `NOCT_SECRETS_KEY`; without the key, startup fails. The key is derived from the salt with HKDF-SHA256. Keep it with the key. |

Read the following carefully before you set these keys:

- **If `NOCT_SECRETS_KEY` is empty**, the TOTP and Git values use a key derived from `NOCT_JWT_SECRET`.
  Rotating the JWT secret then makes those values unreadable. Set `NOCT_SECRETS_KEY` on every production
  instance.
- **Changing or removing `NOCT_SECRETS_KEY` makes the sealed values unreadable.** The web settings report
  `problem: secrets_unreadable`. There is no rotation command. Restore the old key, or delete the section and
  enter its secrets again.
- **Changing or removing `NOCT_SECRETS_SALT`** has effects in four places. A salted `storage` row stops the
  API and the worker at startup (exit code `1`). Other salted sections report `secrets_unreadable`. TOTP
  secrets sealed with the salt cannot be read: the MFA verify route answers `500`, and the log says
  `segreto TOTP illeggibile` (unreadable TOTP secret). Values sealed before the salt was set still work.
- **Adding the salt does not re-seal the stored values.** An identical save writes nothing. To seal a value
  with the salt, change it, or delete its section and save it again.
- **Keep a copy of both keys outside the database and outside the server.** A database dump holds the sealed
  values. A dump stored with the key is not protected.

### 4.4.2 Token and session lifetimes

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES` | `15` | Lifetime of the access token. |
| `NOCT_JWT_REFRESH_TOKEN_TTL_DAYS` | `30` | Lifetime of the refresh token (session cookie). The refresh token rotates on use. |

A password reset revokes every active session. A reset from `noct-ctl user reset-password` also invalidates
the access tokens already issued. An access token issued in the same second as the reset stays valid until
it expires, because the comparison uses seconds.

### 4.4.3 Session cookie

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_SESSION_COOKIE_SECURE` | `true` | The `Secure` attribute of the refresh cookie. Use `false` only for development over http. |
| `NOCT_SESSION_COOKIE_SAMESITE` | `lax` | The `SameSite` attribute. |
| `NOCT_SESSION_COOKIE_DOMAIN` | unset | Set it only when the frontend and the API share a parent domain. Example: `.example.com`. |

> **Warning:** With `NOCT_SESSION_COOKIE_SECURE=true`, the browser does not send the cookie over http. A
> trial over http needs `false`.

### 4.4.4 Multi-factor authentication

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_MFA_DISABLE_REQUIRES_CODE` | `true` | Disabling MFA requires a valid code. With `false`, the older behavior applies, **except for `super_admin`**, who always needs the code. |

## 4.5 Browser: CORS and frontend

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_CORS_ORIGINS` | `http://localhost:3000` | Comma-separated list of origins allowed to call the API from a browser. List every origin the frontend is served from. An origin that is not listed gets neither the response nor the cookie. Example: `https://example.com`. |
| `NOCT_CORS_ORIGIN_REGEX` | unset | A regular expression for per-blog subdomains. It matches the whole origin. Example: `https://([a-z0-9-]+\.)?example\.com`. In a systemd `EnvironmentFile`, write `[.]` instead of `\.`. |
| `NOCT_FRONTEND_REVALIDATE_URL` | unset | The URL the API calls to refresh the frontend cache after a change, for example `http://frontend:3000/api/revalidate`. Empty: the frontend cache is time-based only. |
| `NOCT_REVALIDATE_SECRET` | unset | **Secret.** The shared secret of the revalidation call. It must be the same in the API and in the frontend. Generate: `openssl rand -hex 24`. |
| `NOCT_BACKEND_INTERNAL_URL` | `NEXT_PUBLIC_API_URL`, then `http://localhost:8000` | Frontend only. The API URL for server-side rendering. Use the internal service name (`http://backend:8000` on compose) so that server requests stay inside the cluster or the host. |
| `NOCT_SITE_NAME` | `Notturni` in the frontend; unset in the API | The platform name in the header, login page, dashboard, titles, feed and manifest. The name saved in `/admin/seo` takes precedence in the frontend. The API uses it for the title of the primary blog in solo, and derives its slug from it. If it is empty, the owner's username is used. |
| `NOCT_SITE_URL` | `https://$NOCT_INSTANCE_FQDN` with `NOCT_APP_ENV=production`; otherwise `NEXT_PUBLIC_SITE_URL`, then `http://localhost:3000` | Frontend only. The public site URL. Used for the canonical links, the sitemap, the blog subdomains and the content security policy. Read at runtime. |
| `NOCT_API_PUBLIC_URL` | `NEXT_PUBLIC_API_URL`, then the site URL | Frontend only. The API URL the browser uses. Empty: same origin as the site, which is the normal case behind the proxy. Read at runtime. |
| `NEXT_PUBLIC_API_URL`, `NEXT_PUBLIC_SITE_URL` | empty | Frontend build arguments for local development. They are embedded in the bundle. In production, use the `NOCT_*` variables: they take effect without a rebuild. |

> **Note:** `NOCT_SITE_URL` and `NOCT_API_PUBLIC_URL` are read at runtime by the frontend. A change of
> domain needs only a restart of the frontend.

## 4.6 Database

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_DATABASE_URL` | none | A single connection URL. It overrides the separate variables. Example: `postgres://notturni:<password>@postgres:5432/notturni`. Required unless the four `NOCT_POSTGRES_*` variables are set. |
| `NOCT_POSTGRES_USER` | none | The database user. |
| `NOCT_POSTGRES_PASSWORD` | empty | **Secret.** The database password. |
| `NOCT_POSTGRES_DB` | none | The database name. |
| `NOCT_POSTGRES_HOST` | `localhost` | The host. On compose, `postgres`. |
| `NOCT_POSTGRES_PORT` | `5432` | The port. |
| `NOCT_AUTO_MIGRATE` | `true` | Applies the migrations of the active modules at API start, under a PostgreSQL advisory lock. `false`: apply them with `noct-ctl migrate apply`. The worker manifests set `false`. |

Example, the separate variables:

```dotenv
NOCT_POSTGRES_HOST=127.0.0.1
NOCT_POSTGRES_USER=notturni
NOCT_POSTGRES_PASSWORD=<generated>
NOCT_POSTGRES_DB=notturni
```

Create the role and the database on a VM with:

```bash
sudo -u postgres psql -c "CREATE ROLE notturni LOGIN PASSWORD '<generated>'"
sudo -u postgres psql -c "CREATE DATABASE notturni OWNER notturni"
```

PostgreSQL 16 or later is required. CI tests PostgreSQL 16, 17 and 18. The application needs no extension
and no superuser role.

## 4.7 Message bus and cache

### 4.7.1 Message bus

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_NATS_URL` | unset (in-memory bus) | NATS JetStream for events and jobs. Empty: the in-memory bus, for development or solo. With NATS, the consumers run in `noct-worker`. Example: `nats://nats:4222`. |
| `NOCT_NATS_PREFIX` | `noct` | The prefix of the streams and subjects. |
| `NOCT_WORKER_INLINE` | `true` without NATS; `false` with NATS | Runs the consumers inside the API process. Set it explicitly only when you need a different layout. |

Startup on the in-memory bus has the limits described in [Architecture, 1.5.2](01-architecture.md#152-in-memory-bus-solo).

### 4.7.2 Cache and rate limits

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_REDIS_URL` | unset | A single Redis URL. It overrides host and port. Example: `redis://redis:6379/0`. |
| `NOCT_REDIS_HOST` | unset (in-memory cache) | The Redis host. Empty: the cache and the rate limits are in memory, per process. |
| `NOCT_REDIS_PORT` | `6379` | The port. |
| `NOCT_REDIS_DB` | `0` | The database number. |

Redis holds the rate-limit counters, the cache and the locks. With several API replicas, use Redis so that
the limits are shared. For reader sign-up, if Redis does not answer, the limits are not applied (fail open).

## 4.8 Object storage

### 4.8.1 Choosing the backend

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_STORAGE_BACKEND` | `localstorage` | `s3` (Garage, AWS S3, Cloudflare R2 and other S3-compatible services) or `localstorage` (filesystem, served by the API under `/storage`). A saved web setting (`storage`) replaces the whole S3 group, including this variable. |

### 4.8.2 S3 settings

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_S3_ENDPOINT_URL` | none (required with `s3`) | The S3 API endpoint. Never hard-coded. Web settings accept `https`, or `http` only for `localhost` or the same origin. Example: `http://garage:3900`. |
| `NOCT_S3_PUBLIC_URL` | none (required with `s3`) | The public URL of the objects (avatars and media), served by the `s3-public` proxy or a CDN. It differs from the endpoint on AWS S3. Example: `https://media.example.com`. |
| `NOCT_S3_REGION` | unset | The region. Garage checks it: it must match `s3_region` in `garage/garage.toml` (`garage`). |
| `NOCT_S3_ACCESS_KEY_ID` | unset (AWS credential chain) | The access key ID. With Garage: `GK` followed by 24 hex characters. |
| `NOCT_S3_SECRET_ACCESS_KEY` | unset | **Secret.** With Garage: 64 hex characters. |
| `NOCT_S3_BUCKET_AVATARS` | `avatars` | The public avatar bucket. |
| `NOCT_S3_BUCKET_CONTENT` | `notturni-content` | The bucket of the media embedded in posts, and of the Markdown copy of the posts. |
| `NOCT_S3_BUCKET_AUDIT` | `notturni-audit` | The private bucket of the audit archives. |
| `NOCT_S3_PUBLIC_ACCESS` | `website` | The public exposure mode of the Garage buckets. Used by `compose.yaml` only. |

If both `NOCT_S3_ACCESS_KEY_ID` and `NOCT_S3_SECRET_ACCESS_KEY` are empty, the AWS SDK default credential
chain applies. On AWS, that means an IAM role.

### 4.8.3 Local storage

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_LOCAL_STORAGE_BASE_PATH` | `./data/storage` (`/data/storage` in the image) | The directory for the files. |
| `NOCT_LOCAL_STORAGE_PUBLIC_URL` | `http://localhost:8000/storage` | The public URL of the local storage, **as the browser reaches it**. Behind an ingress, use the real URL, for example `https://example.com/storage`. The Helm chart derives it from `ingress.host`. The frontend also reads it, to allow the origin in the content security policy. |

Only the `avatars` and `content` buckets are served. The audit archive is never served. Responses carry
`X-Content-Type-Options: nosniff` and a cache header.

> **Warning:** The default public URL works only on a developer machine. A public instance with local
> storage needs `NOCT_LOCAL_STORAGE_PUBLIC_URL` set to its real address, and the proxy must route `/storage`
> to the API.

### 4.8.4 Garage (bundled object storage)

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_GARAGE_RPC_SECRET` | none (required with Garage) | **Secret.** The Garage RPC secret: 64 hex characters. Generate: `openssl rand -hex 32`. |
| `NOCT_GARAGE_ADMIN_TOKEN` | none (required with Garage) | **Secret.** The Garage admin API token. The port is not published. Generate: `openssl rand -base64 32`. |
| `NOCT_GARAGE_ADMIN_URL` | `http://garage:3903` | Used by `noct-ctl garage-bootstrap`. On a VM, use `http://127.0.0.1:3903`. |
| `NOCT_GARAGE_NODE_CAPACITY_BYTES` | `1073741824` (1 GiB) | The capacity assigned to the Garage node at bootstrap. |
| `NOCT_GARAGE_WEB_UPSTREAM` | `garage:3902` | The upstream of the `s3-public` proxy. |

`noct-ctl garage-bootstrap` sets up the Garage layout, the key and the buckets. It is idempotent. The
compose platform profile runs it as the `garage-bootstrap` service.

## 4.9 Backup and audit

### 4.9.1 External backup

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_BACKUP_S3_BUCKET` | unset (backup disabled) | The bucket of the **external** storage. Without it, only the Markdown copy of the posts is kept. A saved web setting (`backup_s3`) replaces all the `NOCT_BACKUP_S3_*` variables. |
| `NOCT_BACKUP_S3_ENDPOINT_URL` | unset | The external S3 endpoint. Example: `https://s3.example.com`. |
| `NOCT_BACKUP_S3_REGION` | unset | The region. Example: `eu-central-1`. |
| `NOCT_BACKUP_S3_ACCESS_KEY_ID` | unset | The access key. |
| `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | unset | **Secret.** |

The backup module (`backup`) runs a daily `pg_dump` and mirrors the buckets to this destination. The
`pg_dump` binary comes from the `postgresql-client` package, which the image and the VM install. Use a provider outside
the server, preferably in the EU. The backup contains personal data. See [Backup and restore](11-backup-and-restore.md).

### 4.9.2 Audit log

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_AUDIT_ARCHIVE_ENABLED` | `true` | Archives the completed ISO weeks of the audit log to storage before the retention deletes them. The retention in days is set in `/admin/impostazioni`. |
| `NOCT_AUDIT_RETENTION_DAYS` | — | Days in the database (7-3650). When set it wins over the panel value (default 35), which becomes read-only. |
| `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS` | — | Days of the weekly archives on storage (30-3650, never fewer than the database). When set it wins over the panel value (default 365). |

The audit maintenance job runs daily. It archives the completed weeks, then deletes the records older than
the retention, never past the last archived week. Restore an archived week with `noct-ctl audit restore 2026w36`.

## 4.10 Email, moderation and captcha

### 4.10.1 SMTP

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_SMTP_HOST` | unset (no email is sent) | The SMTP server for MFA codes, password reset, reader sign-up codes, newsletters and the digest. Empty: no email is sent. A saved web setting (`smtp`) replaces the whole `NOCT_SMTP_*` group. |
| `NOCT_SMTP_PORT` | `587` | The SMTP port. |
| `NOCT_SMTP_USER` | unset | The SMTP user. |
| `NOCT_SMTP_PASSWORD` | unset | **Secret.** |
| `NOCT_SMTP_USE_TLS` | `true` | `true`: implicit TLS on port 465, mandatory STARTTLS on other ports. `false`: plaintext. Use `false` only for MailHog or another local test server. |
| `NOCT_SMTP_FROM_EMAIL` | `no-reply@notturni.eu` | The sender address. Set it to an address of your domain. |
| `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` | `false` | Allows the SMTP servers of blogs and users to be on private networks. It **disables the SSRF protection**: development and tests only. Global SMTP is not affected. |

Each send and each health check stops after 15 seconds. Without SMTP, the password reset must use
`noct-ctl user reset-password` (see [4.10.5](#4105-password-recovery-without-smtp)).

The sender domain must publish SPF, DKIM and DMARC records. Notturni does not check them.

### 4.10.2 SMTP relay (compose only)

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_SMTP_RELAY_HOST` | unset (direct sending) | The smarthost of the containerized `smtp-relay` service. Direct sending needs SPF, DKIM and a matching reverse DNS record. |
| `NOCT_SMTP_RELAY_USERNAME` | unset | The credentials of the smarthost. |
| `NOCT_SMTP_RELAY_PASSWORD` | unset | **Secret.** |

Start the relay with `podman compose --profile mail-relay up -d` when you use it.

### 4.10.3 Image moderation

Requires the `image_moderation` module. Setting the URL alone does not classify images.

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_MODERATION_SERVICE_URL` | unset (no classification) | The URL of the image moderation service. Example: `http://moderation:8100`. Empty, or the `image_moderation` module off, means uploads are never classified. |

The service fails open: an error in the service never blocks an upload. See [4.10.6](#4106-image-moderation-off)
for the rules when moderation is off.

### 4.10.4 Turnstile captcha

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_TURNSTILE_SITE_KEY` | unset | The public site key of Cloudflare Turnstile. The frontend reads it from `GET /api/v1/config`. The comment widget and the reader sign-up widget need it, with the secret. A saved web setting (`turnstile`) replaces both Turnstile keys. |
| `NOCT_TURNSTILE_SECRET_KEY` | unset | **Secret.** Read at platform level. Reader sign-up uses it even when the `comments` module is off. Without it, the option "comments open to everyone" cannot be selected, and reader sign-up stays off. It can also be saved from the web (write-only). |
| `NOCT_TURNSTILE_VERIFY_URL` | the Cloudflare endpoint | Changes only in tests. |

The backend checks the captcha on each request with the secret. The widget in the browser needs the site key.

### 4.10.5 Password recovery without SMTP

Without SMTP, no reset email leaves the server. The recovery path uses the shell of the deployment:

```bash
printf '%s\n' "$NEW_PASSWORD" | podman compose exec -T backend noct-ctl user reset-password --email admin@example.com
printf '%s\n' "$NEW_PASSWORD" | kubectl -n notturni exec -i deploy/notturni-backend -- noct-ctl user reset-password --email admin@example.com
```

The password is read from the first line of standard input, never from an argument. The command sets the
password, deletes every session, and writes the audit event `admin.user_password_reset` (actor `system`,
no password in the payload). Unknown or inactive users get a generic error. SSO-only accounts are refused.

### 4.10.6 Image moderation off

With `image_moderation` inactive (the solo default), no upload is classified. `is_sensitive` stays `false`.

Authors mark images by hand:

- category chips in the media library;
- the content-warning dialog for the cover image (`cover_image_is_sensitive`, which works only in the same
  request that sets a new `cover_image_url`);
- the `sensitive:<category>` title on an inline image.

The public pages blur an image that is flagged or has a category.

> **Warning:** Without the moderation service, nothing filters sensitive images automatically. Under GDPR
> and NIS2, the operator decides whether this is acceptable for the hosted content. State in the terms of
> use that authors must mark sensitive images. The `moderation_threshold` setting is hidden in the admin
> page while the module is off. Post and comment moderation (reports, hide and show) is not affected.

### 4.10.7 Reader sign-up

Reader sign-up exists only in solo. Its switch is `reader_signup_enabled` in `/admin/impostazioni`. It is
refused unless SMTP, a Turnstile secret and a Turnstile site key are set. See
[Deployment modes, 2.6.2](02-deployment-modes.md#262-reader-accounts). The limits are:

| Check | Limit |
| --- | --- |
| Sign-up request | 10 requests per 10 minutes per IP address; 3 per 10 minutes per email |
| Code check | 20 per 10 minutes per IP address; 5 per 10 minutes per email and IP pair |
| Wrong codes | 50 wrong codes close a request |

The code is 6 digits and is valid for 30 minutes. Pending sign-ups are kept for at most 30 minutes and
purged every 15 minutes.

## 4.11 External identity providers (SSO)

Requires the `auth_sso` module. The `auth_sso` module provides sign-in with Google, Microsoft, GitHub and LinkedIn. A provider is enabled
when its client ID is set. The redirect base URL and the frontend URL are environment-only.

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_OAUTH_REDIRECT_BASE_URL` | `http://localhost:8000` | The public origin of the API. It is the base of the `redirect_uri` you register with each provider. Example: `https://example.com`. |
| `NOCT_FRONTEND_URL` | `http://localhost:3000` | The frontend origin. The user returns here after the login. |
| `NOCT_OAUTH_GOOGLE_CLIENT_ID`, `NOCT_OAUTH_GOOGLE_CLIENT_SECRET` | empty | Enables Google when set. The secret is **secret**. Web setting: `sso_google`. |
| `NOCT_OAUTH_MICROSOFT_CLIENT_ID`, `NOCT_OAUTH_MICROSOFT_CLIENT_SECRET` | empty | Enables Microsoft. Web setting: `sso_microsoft`. |
| `NOCT_OAUTH_GITHUB_CLIENT_ID`, `NOCT_OAUTH_GITHUB_CLIENT_SECRET` | empty | Enables GitHub. Web setting: `sso_github`. |
| `NOCT_OAUTH_LINKEDIN_CLIENT_ID`, `NOCT_OAUTH_LINKEDIN_CLIENT_SECRET` | empty | Enables LinkedIn. Web setting: `sso_linkedin`. |
| `NOCT_OAUTH_ENDPOINT_BASE` | empty | Tests and local trials only. Each provider endpoint becomes `<base>/<provider>/...`. |

Register the callback address with each provider. It has the form
`<NOCT_OAUTH_REDIRECT_BASE_URL>/api/v1/auth/sso/<provider>/callback`. Check the exact path in
[API.md](../../../API.md) before you register it with a provider.

SSO in solo never creates accounts. In platform, an SSO login whose email matches an existing account
needs that account's second factor, if it has one, before the new provider is linked.

## 4.12 Other modules

| Variable | Module | Default | Notes |
| --- | --- | --- | --- |
| `NOCT_DNS_SERVER` | `custom_domains`, `federation` | system resolver | The DNS server for the TXT checks, as `ip` or `ip:port`. Example: `1.1.1.1:53`. |
| `NOCT_DNS_TIMEOUT_MS` | `custom_domains` | `5000` | The timeout of a domain verification. The federation lookups use a fixed 5-second timeout. |
| `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` | `link_preview` | `false` | Allows link previews to private networks. It **disables the SSRF protection**: development only. |
| `NOCT_GIT_SYNC_ALLOW_PRIVATE` | `git_sync` | `false` | Allows Git repositories on private hosts, and `file://`. It **disables the SSRF protection**: development and tests only. |
| `NOCT_GIT_SYNC_GIT_BIN` | `git_sync` | `git` | The `git` executable. Present in the image. |
| `NOCT_GIT_SYNC_SSH_BIN` | `git_sync` | `ssh` | The SSH client that `git` uses. Change it only for a non-standard path. |
| `NOCT_GIT_SYNC_KEYSCAN_BIN` | `git_sync` | `ssh-keyscan` | The scanner that detects the SSH host key, which is pinned at setup. Change it only for a non-standard path. |

> **Warning:** The `*_ALLOW_PRIVATE` switches are development tools. In production they stay `false`.

## 4.13 Federation and directory

Requires the `federation` module (and `directory` for the authority role). The `federation` module links an instance with other instances. The `directory` module is an authority
that lists platform instances. Both are off by default. The full reference, with the directory variables
and the owner actions for the official directory, is in [CONFIGURATION.md, Federation](../../../CONFIGURATION.md#federation).
The operation of both modules is in [Federation and directory](15-federation-and-directory.md).

### 4.13.1 Federation

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_FEDERATION_ALLOW_PRIVATE` | `false` | Allows private addresses, plain `http` and `host:port` peers. It **disables the SSRF protection**: development and tests only. |
| `NOCT_FEDERATION_MAX_FANOUT` | `25` | The most peers that one federated search asks. Values are limited to 0 to 25. `0` sends no search. |
| `NOCT_FEDERATION_MAX_LINKS` | `10` | The open links of a platform, in either direction. `0` allows none. An invalid value stops the startup. |
| `NOCT_FEDERATION_MAX_PLATFORM_LINKS` | `5` | The open links of a platform with other platforms. |
| `NOCT_FEDERATION_MAX_SOLO_LINKS` | `5` | The open links of a platform with solo instances. |
| `NOCT_FEDERATION_MAX_JOINS` | `5` | The platforms that a solo instance joins. |

The federation module needs `NOCT_SECRETS_KEY` (its instance key is sealed with it) and `NOCT_INSTANCE_FQDN`.
Without a usable secrets key, the instance document and the admin key routes answer `409`.

Publish a `TXT` record at `_notturni-federation.<NOCT_INSTANCE_FQDN>` with the value shown in
`/admin/federazione` (Keys card), or in `GET /api/v1/admin/federation/keys`. Use a low TTL when you plan a
key rotation. The reverse proxy must forward the `Host` header unchanged. Its access logs record the search
text in the query string of `GET /api/v1/federation/search`. Turn off query logging for that path, or keep
the logs short.

### 4.13.2 Directory

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_DIRECTORY_URL` | `https://directory.notturni.eu` | The directory authority for the copy and the registration. Empty disables both. Platform only. |
| `NOCT_DIRECTORY_REGISTER` | `false` | `true` lists this platform in the directory. Platform only. |
| `NOCT_DIRECTORY_DESCRIPTION` | empty | The public description sent with the registration, at most 300 characters. |
| `NOCT_DIRECTORY_LANGUAGES` | empty | Comma-separated language tags sent with the registration, at most 10. Example: `it,en`. |
| `NOCT_DIRECTORY_AUTHORITY_KEY` | empty | Pins the public key of the authority (unpadded base64url). A copy signed with another key is refused. |
| `NOCT_DIRECTORY_MAX_PER_DOMAIN` | `5` | The most entries per registrable domain. Authority only. |

## 4.14 Monitoring and telemetry

| Variable | Default | Notes |
| --- | --- | --- |
| `NOCT_MONITORING_TOKEN` | unset (monitoring off) | **Secret.** The bearer token of `/api/v1/monitor/*` and of the worker `/metrics`. At least 32 characters; the placeholder is refused at startup. Unset: those endpoints answer `404`. The value is never logged. Generate: `openssl rand -hex 32`. |
| `NOCT_MONITORING_ALLOWED_CIDRS` | unset (no restriction) | Comma-separated CIDRs allowed to call the monitor endpoints. A client outside the list gets `403`. Example: `192.168.0.0/16,10.0.0.0/8`. |
| `NOCT_LOG_FORMAT` | `text` | `text` or `json`. An invalid value stops the startup. Use `json` for log shippers. |
| `NOCT_OTEL_ENDPOINT` | unset (no traces) | The OTLP gRPC endpoint, for example `http://otel-collector:4317`. An invalid value is logged, and the process starts without traces. |
| `NOCT_OTEL_SERVICE_NAME` | `noct-api` or `noct-worker` | The `service.name` of the traces. |
| `NOCT_OTEL_SAMPLE_RATIO` | `0.1` | The fraction of root traces sampled, from `0.0` to `1.0`. An invalid value stops the startup. |
| `NOCT_WORKER_METRICS_ADDR` | unset (listener off) | The address of the worker listener: `GET /health` (no authentication) and `GET /metrics` (bearer token). Example: `0.0.0.0:9464`. Never publish it through an ingress. |
| `NOCT_GRAFANA_ADMIN_PASSWORD` | none, required (compose only) | The password of the Grafana `admin` user, in the `observability` profile. Unset or `admin`: Grafana exits at start. Generate: `openssl rand -hex 16`. |

The monitor endpoints check the token first, then the allowlist. The client address comes from the TCP peer,
or from `X-Forwarded-For` when `NOCT_TRUSTED_PROXIES` is set. The endpoints and the metrics are in
[Monitoring](12-monitoring.md) and [MONITORING.md](../../../MONITORING.md).

## 4.15 Kubernetes, Helm and test-only variables

These variables are read outside the backend process, or only for tests. A normal installation does not need them.

| Variable | Read by | Default | Notes |
| --- | --- | --- | --- |
| `NOCT_CLOUDFLARE_API_TOKEN` | cert-manager (`k8s/cert-manager-issuer.yaml`, the Helm chart) | none | The Cloudflare API token for the DNS-01 solver of the wildcard certificate. It lives in the Kubernetes Secret. The backend does not read it. |
| `NOCT_TEST_DATABASE_URL`, `NOCT_TEST_REDIS_URL`, `NOCT_TEST_NATS_URL`, `NOCT_TEST_S3_ENDPOINT` | `cargo test` | none | Endpoints of the test services. See [BACKEND.md](../../../BACKEND.md#development). |
| `NOCT_HELM_BIN` | `cargo test` (`helm_chart.rs`) | `helm` | The Helm binary for the chart tests. |

The `sandbox` module reads `NOCT_SANDBOX_*` variables only in tests. They are not documented here.

## 4.16 Web settings: precedence, secrets and operations

The Super Admin can save some infrastructure settings from the web, in `/admin/impostazioni`. The
environment stays the initial value and the fallback for those settings.

### 4.16.1 What can be set from the web

<!-- SCREENSHOT: Super Admin on /admin/impostazioni, the SMTP section of the web settings, and the step-up dialog that asks for the password (and the MFA code when MFA is active) -->
<!-- ![SMTP section with step-up dialog](../../images/en/04-configuration-1.png) -->

| Section (name for `noct-ctl`) | Replaces this group as a whole | Who edits | Solo | Platform |
| --- | --- | --- | --- | --- |
| `smtp` | `NOCT_SMTP_*` (global email) | Super Admin | Yes | Yes |
| `storage` (S3 only) | `NOCT_STORAGE_BACKEND`, `NOCT_S3_*`, `NOCT_S3_BUCKET_*` | Super Admin | Yes | Yes |
| `turnstile` | `NOCT_TURNSTILE_SITE_KEY`, `NOCT_TURNSTILE_SECRET_KEY` | Super Admin | Yes | Yes |
| `sso_google`, `sso_microsoft`, `sso_github`, `sso_linkedin` | `NOCT_OAUTH_<PROVIDER>_CLIENT_ID` and `_CLIENT_SECRET` | Super Admin | Yes | Yes |
| `backup_s3` | `NOCT_BACKUP_S3_*` | Super Admin | Yes | Yes |
| Tenant SMTP of a blog or a user | none (new tables `newsletter_smtp_blog`, `newsletter_smtp_user`) | Blog owner, or the user | Yes | Only if `custom_smtp_allowed` is on (default off). `security = none` only if `custom_smtp_plaintext_allowed` is on (default off). |

These cannot be set from the web. They stay in the environment:

- `NOCT_LOCAL_STORAGE_*` (the server path and the public URL of local storage);
- the Turnstile verify URL;
- `NOCT_OAUTH_REDIRECT_BASE_URL` and `NOCT_FRONTEND_URL`;
- the public URLs and every variable that the process needs to start.

`NOCT_SECRETS_KEY` itself is never set from the web.

### 4.16.2 Precedence

- **Global sections.** A saved row replaces the whole environment group. No field is merged with the
  environment. A stored password is never sent to a host that came from another source. Deleting the row
  (`DELETE` in the API, or `noct-ctl settings reset`) returns to the environment values.
- **Tenant SMTP.** The order is the blog row, then the blog owner's user row, then the global SMTP (web row,
  then `NOCT_SMTP_*`). The fallback moves only when a row is absent. A blog row whose author is no longer the
  owner is ignored. A row that cannot be read (for example a password that cannot be decrypted) fails the
  campaign or the confirmation. There is no fallback in that case.
- **Account email** (password reset, MFA, email change) and the digest always use the global SMTP. Subscriber
  confirmations use the global SMTP on platform, and the cascade above on solo.
- **Disabled modules.** The environment values of a disabled module (for example `auth_sso`, `comments`,
  `backup`) are not read. The API shows `none`. A saved value applies when the module is enabled.

### 4.16.3 Secrets in web settings

- Every save of a web setting requires `NOCT_SECRETS_KEY`. Without it the API answers `409`. This also holds for
  a section that has no secrets. The key must be at least 32 characters and must not be the placeholder.
- The web settings use **only** `NOCT_SECRETS_KEY`. They never fall back to a key derived from `NOCT_JWT_SECRET`.
- Secrets are sealed in the database (`instance_settings.secrets` and `password_sealed` in the tenant tables).
  The API never returns them. It reports `password_set` or `secret_set`. Secrets never appear in logs or in the
  audit log.
- A saved secret stays when a later save omits it, but only while the identity of the record does not change
  (host, port, user, endpoint, access key ID or client ID). Otherwise the save is refused. The environment secret
  is never copied into the saved record.
- The sealed values use the `enc:v2:` format, bound to their section, their record and their fields. A secret
  opens only in the row it was saved for. Rows in the older `enc:v1:` format are rejected.
- A row edited by hand shows `secrets_unreadable`. Save it again with its secret.

### 4.16.4 Changing the keys

- **Changing or removing `NOCT_SECRETS_KEY`** makes the saved secrets unreadable. The affected sections report
  `problem: secrets_unreadable`. There is no rotation command. Put the key back, or delete the section and enter
  the secrets again with `noct-ctl settings reset <section>`, which does not need the key.
- **Salt**: see [4.4.1](#441-signing-and-encryption-keys) for the effects of `NOCT_SECRETS_SALT`.
- **Losing the key** means losing the web secrets. Keep a copy outside the database and outside the cluster.

### 4.16.5 Apply, failures and startup

- The API and the worker check the settings version every 5 seconds. They rebuild the storage and the mailer
  when it changes. No restart is needed. Replicas can apply a change at slightly different moments, within
  about 5 seconds.
- A failed reload keeps the previous state, writes `last_error` in `noct_module_state`, and retries the same
  version after 30 seconds. A new version is tried at once.
- **Storage** that cannot be used at boot (a saved row that is unreadable or invalid): the process stops. The log
  names `noct-ctl settings reset storage`. Reset it only after you check what the environment points to.
- **SMTP** that cannot be used at boot: the process starts without mail and logs an error. It never falls back
  to `NOCT_SMTP_*`.
- **Other sections** (Turnstile, SSO, backup): a saved record that cannot be read disables that feature. It does
  not block the boot or the reload, and there is no fallback to the environment.

### 4.16.6 Step-up for changes

Saving or deleting the global SMTP, storage, backup and SSO settings needs a step-up: the password, and the MFA
code when MFA is active. The admin interface asks for it in a dialog. The routes and error codes are in
[API.md](../../../API.md#step-up-authentication).

The protection is not complete. Turnstile settings are not protected. Enabling and disabling modules (except
`auth_mfa`) is not protected. A `super_admin` without MFA can enrol a factor from an existing session.

### 4.16.7 Storage change guard

`PUT` and `DELETE` on the `storage` section answer `409` when the database refers to stored files, when a bucket
holds objects, or when the buckets cannot be listed. The change is accepted only when:

- the backend stays `s3`;
- the three bucket names and the public URLs do not change;
- a marker written with each storage can be read with the other one (for example after a credential rotation to
  an equivalent endpoint).

No object is copied and no stored URL is rewritten. Moving data to another storage is a manual operation.

### 4.16.8 Operations with `noct-ctl`

Run these commands where `NOCT_DATABASE_URL` points to the instance:

```bash
podman compose exec backend noct-ctl settings show               # sections and secret presence; never values
podman compose exec backend noct-ctl settings reset smtp         # back to NOCT_SMTP_*
podman compose exec backend noct-ctl settings reset storage      # back to NOCT_STORAGE_BACKEND and NOCT_S3_*
```

- `settings show` lists every section, including the sections not saved (they show the environment). It never
  prints a value.
- `settings reset <section>` accepts `smtp`, `storage`, `turnstile`, `sso_google`, `sso_microsoft`, `sso_github`,
  `sso_linkedin` and `backup_s3`. It does not need `NOCT_SECRETS_KEY`. It does not check the storage change guard,
  so use it with care on an instance that has files. It does not notify the running processes. They read the new
  version within about 5 seconds.
- `settings reset` writes the audit action `platform.settings_reset`.

Every change to a web setting is audited (`platform.*_settings_updated`, `_deleted`, `_tested` and `_refused`).
The audit payload holds field names, never values.

### 4.16.9 SMTP operations

- **Port and TLS.** For the global SMTP (web or environment), the web form accepts any port from 1 to 65535.
  With `NOCT_SMTP_USE_TLS=true`, port 465 uses implicit TLS and other ports require STARTTLS. For tenant SMTP,
  only ports 25, 465, 587 and 2525 are accepted. TLS or STARTTLS is mandatory, and the host must be a domain name
  (IDN as punycode, no trailing dot).
- **Test.** `POST .../smtp/test` sends a message to the caller's own address. It is limited to 5 requests per
  hour per user.
- **SSRF checks** run on save and on test. The runtime mailer resolves the saved host again at each send. For
  the global SMTP, a name that resolves to a private address after the check is not blocked. Tenant SMTP pins the
  address for each job.

## 4.17 Settings that live in the database

Some values come from the environment only at the first installation. After that they live in the database, and
you change them without a restart:

| Setting | Where to change it | Environment variable (first installation only) |
| --- | --- | --- |
| Registration mode | `/admin/impostazioni` | `NOCT_REGISTRATION_MODE` |
| Default interface language | `/admin/impostazioni` | `NOCT_DEFAULT_LOCALE` |
| Audit retention | `/admin/impostazioni` | none |
| Active modules | The admin API `POST /api/v1/admin/modules/{name}/enable` and `.../disable` (Super Admin). No page in the dashboard. | `NOCT_MODULES` |
| Default interests | `/admin/impostazioni` | `NOCT_DEFAULT_INTERESTS` |

Changing the environment variable after the first installation has **no** effect on these values.

The web infrastructure settings (SMTP, storage, Turnstile, SSO, backup) are in [4.16](#416-web-settings-precedence-secrets-and-operations).

## 4.18 Startup refusals

The backend stops at startup, or refuses to run a feature, when a value is unsafe or invalid. The table lists
the refusals. Read the log of the process to see the message.

| Condition | Result |
| --- | --- |
| `NOCT_JWT_SECRET` is the `.env.example` placeholder, or shorter than 32 bytes | Startup stops. |
| `NOCT_SUPER_ADMIN_PASSWORD` is the placeholder | The Super Admin is not created. |
| `NOCT_MONITORING_TOKEN` is shorter than 32 characters, or is the placeholder | Startup stops. |
| `NOCT_LOG_FORMAT` is not `text` or `json` | Startup stops. |
| `NOCT_OTEL_SAMPLE_RATIO` is outside `0.0` to `1.0` | Startup stops. |
| `NOCT_EXPERIMENTAL_FEATURES` contains an unknown name | Startup stops. |
| `NOCT_FEDERATION_MAX_LINKS` is invalid | Startup stops. |
| `NOCT_SECRETS_SALT` is set without a usable `NOCT_SECRETS_KEY` | Startup stops. |
| `NOCT_OTEL_ENDPOINT` is invalid | The process starts without traces, and the error is logged. |
| A saved `storage` row is unreadable or invalid | The API and the worker stop, and the log names `noct-ctl settings reset storage`. |
| A saved `smtp` row is unusable | The process starts without mail, and logs an error. |
| A web setting is saved without `NOCT_SECRETS_KEY` | The save is refused (`409`). |

## 4.19 Examples

### 4.19.1 Solo, lean (the `.env.example` defaults)

```dotenv
NOCT_DEPLOYMENT_MODE=solo
NOCT_SUBDOMAINS_ENABLED=false
NOCT_STORAGE_BACKEND=localstorage
NOCT_LOCAL_STORAGE_PUBLIC_URL=https://example.com/storage
# no Redis, NATS, moderation or S3 variables
# NOCT_MODULES without image_moderation
```

### 4.19.2 Local development, everything in memory

No external service runs. The API uses the in-memory bus and cache.

```dotenv
NOCT_POSTGRES_USER=admin
NOCT_POSTGRES_PASSWORD=foo
NOCT_POSTGRES_DB=notturni
NOCT_JWT_SECRET=<openssl rand -base64 48>
NOCT_STORAGE_BACKEND=localstorage
NOCT_SESSION_COOKIE_SECURE=false
```

### 4.19.3 Platform on one host, public

```dotenv
NOCT_DEPLOYMENT_MODE=platform
NOCT_INSTANCE_FQDN=example.com
NOCT_SUBDOMAINS_ENABLED=true
NOCT_CORS_ORIGINS=https://example.com
NOCT_CORS_ORIGIN_REGEX=https://([a-z0-9-]+[.])?example[.]com
NOCT_SESSION_COOKIE_SECURE=true
NOCT_TRUSTED_PROXIES=1
NOCT_SECRETS_KEY=<openssl rand -base64 32>
NOCT_NATS_URL=nats://nats:4222
NOCT_REDIS_URL=redis://redis:6379/0
NOCT_STORAGE_BACKEND=s3
NOCT_S3_ENDPOINT_URL=http://garage:3900
NOCT_S3_PUBLIC_URL=https://s3.example.com
NOCT_S3_REGION=garage
NOCT_SMTP_HOST=smtp.example.com
NOCT_SMTP_USE_TLS=true
NOCT_SMTP_FROM_EMAIL=no-reply@example.com
NOCT_MODERATION_SERVICE_URL=http://moderation:8100
NOCT_BACKUP_S3_BUCKET=notturni-backup
NOCT_BACKUP_S3_ENDPOINT_URL=https://s3.provider.example
NOCT_BACKUP_S3_REGION=eu-central-1
```

The backup endpoint must be an external provider. Replace the example values with the real ones.

### 4.19.4 Production on K3s

In the Secret (`k8s/secret.yaml`): `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY`, `NOCT_POSTGRES_PASSWORD`,
`NOCT_S3_ACCESS_KEY_ID`, `NOCT_S3_SECRET_ACCESS_KEY`, `NOCT_GARAGE_RPC_SECRET`, `NOCT_GARAGE_ADMIN_TOKEN`,
`NOCT_SUPER_ADMIN_PASSWORD`, `NOCT_CLOUDFLARE_API_TOKEN`, and the SMTP and backup credentials.

In the ConfigMap (`k8s/configmap.yaml`): `NOCT_INSTANCE_FQDN`, `NOCT_CORS_ORIGINS`,
`NOCT_CORS_ORIGIN_REGEX`, `NOCT_OAUTH_REDIRECT_BASE_URL`, `NOCT_S3_PUBLIC_URL`, the `NOCT_SMTP_*` values,
`NOCT_TURNSTILE_SITE_KEY`, and the `NOCT_BACKUP_S3_*` values that point to a truly external provider.

Apply the changes with `kubectl apply -k k8s/` and restart the Deployments that read the changed values. See
[Installation, 3.7](03-installation.md#37-method-d-k3s-with-the-kustomize-manifests).

### 4.19.5 Values in Helm

Helm values set the same variables through the chart. For example, `ingress.host`, `mode`, `smtp.host` and
`secrets.existingSecret` are chart values. The reference of the values is in [HELM.md, section 4](../../../HELM.md#4-values-reference).

## 4.20 Checklist before go-live

Before you open the instance to users, check every item:

1. `NOCT_INSTANCE_FQDN` and `NOCT_SITE_URL` name the same public host.
2. `NOCT_CORS_ORIGINS` lists the frontend origin. The regex matches the blog subdomains, if you use them.
3. `NOCT_SESSION_COOKIE_SECURE=true` and the site uses https.
4. `NOCT_TRUSTED_PROXIES` matches the number of proxies in front of the API.
5. `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY` and the Super Admin password are random, and not the placeholders.
6. A copy of `NOCT_SECRETS_KEY` (and of `NOCT_SECRETS_SALT`, if set) is stored outside the database and the server.
7. SMTP works: a test email arrives. The sender domain has SPF, DKIM and DMARC.
8. `NOCT_BACKUP_S3_*` points to an external provider, and a backup has run.
9. The API port and the worker metrics port are not reachable from the internet. The PostgreSQL, Redis and NATS
   ports are not published.
10. `NOCT_MONITORING_TOKEN` is set if you use the monitor endpoints. The `ALLOWED_CIDRS` restrict them.
11. `NOCT_LOCAL_STORAGE_PUBLIC_URL` (local storage) or `NOCT_S3_PUBLIC_URL` (S3) is a real URL that the browser can reach.
12. `NOCT_EXPERIMENTAL_FEATURES` is empty, unless you have chosen to offer wiki or docs spaces.
13. Every `*_ALLOW_PRIVATE` switch is `false`.
14. The modules you need are active, and the modules you do not need are off. See [Modules](08-modules.md).

---

Previous: [3. Installation](03-installation.md) · [Index](../README.md) · [Next: 5. First start](05-first-start.md)
