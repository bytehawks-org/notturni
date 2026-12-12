# Configuration: environment variables

Reference for all `NOCT_*` variables (plus the two `NEXT_PUBLIC_*` variables of the frontend). The template is `.env.example`. With
`podman compose up`, `compose.yaml` overrides many values with the internal service names. In Kubernetes, they live in
`k8s/configmap.yaml` (non-sensitive values) and `k8s/secret.yaml` (secrets).

- The map of each variable to its Helm value, grouped by scope, is in [PARAMETERS.md](PARAMETERS.md). The modules and their dependencies are in [MODULES.md](MODULES.md).
- The **Scope** column shows who reads the variable: `core` (platform, `crates/noct-core/src/config.rs`) or the module that declares it in the `[config]` section of its `module.toml`. A name belongs to one module only.
- **Secret**: do not commit it, do not log it. In Kubernetes, it goes in the `Secret`. `scripts/gen-env.sh` generates random values.
- An empty value is the same as an unset variable.
- `cargo run -p noct-ctl -- modules` lists the compiled modules. `noct-ctl validate` checks manifests and schema.
- At startup, the backend rejects the placeholders of `.env.example` (`NOCT_JWT_SECRET`, the Super Admin password).
- The test module `sandbox` (`NOCT_SANDBOX_*`) exists only in tests and is not documented here.


## Instance identity

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_INSTANCE_FQDN` | core | `notturni.eu` | no | Public domain: base of the links in emails and of the federation identifiers, email domain of the verification seal, and the domain that the link map uses to recognize internal links between posts (must match `NOCT_SITE_URL`). | `notturni.example.com` |
| `NOCT_SITE_SLUG` | core | `notturni` | no | Namespace of the paths on S3: prevents collisions between several installations on the same bucket. Lowercase letters, digits and `-` only. | `staging` |
| `NOCT_DEPLOYMENT_MODE` | auth | `platform` | no | `platform` = multi-user. `solo` = one owner: the first user becomes Super Admin, and registration closes (further accounts: see [Collaborators in solo mode](#collaborators-in-solo-mode) and [Reader accounts in solo mode](#reader-accounts-in-solo-mode)). The frontend reads it at runtime too. `.env.example` and the Helm chart default to `solo`. See [Deployment profiles](#deployment-profiles-solo-and-platform). | `solo` |
| `NOCT_SUBDOMAINS_ENABLED` | core + frontend | `true` | no | `true` = blogs are also served on `<slug>.<domain>` (platform behavior). `false` = path addresses only (`/<slug>`): the frontend drops the wildcard CSP origin and the subdomain rewrite, and shows path addresses. The backend only reports the flag (public config and admin infrastructure block); it does not enforce path-only routing. `.env.example` sets `false`; `k8s/configmap.yaml` sets `true`. | `false` |
| `NOCT_REGISTRATION_MODE` | auth | `open` | no | **Initial** value (first installation) of `platform_config`: `open` · `invite` · `closed`. Change it later in `/admin/impostazioni` (Super Admin). | `invite` |
| `NOCT_DEFAULT_LOCALE` | auth | `it` | no | Initial interface language (`it` · `en`). Change it later in `/admin/impostazioni` (Super Admin). | `en` |
| `NOCT_DEFAULT_INTERESTS` | interests | list of 16 entries | no | JSON with the initial list of interests. Empty = default. | `[{"key":"music","translations":{"it":"Musica","en":"Music"}}]` |
| `NOCT_EXPERIMENTAL_FEATURES` | core | empty (all off) | no | **Experimental, opt-in.** Comma-separated list of `wiki` and/or `docs`: enables the creation of Spaces of that type and their display mode. When off, the platform offers only blogs (the API answers `400` and the interface does not offer the types). Turning a feature off later does not delete or hide the Spaces already created. An unknown name prevents startup. In Kubernetes, it lives in the ConfigMap `notturni-config`; backend and worker must be restarted. | `wiki,docs` |
| `NOCT_MODULES` | core | default modules | no | Optional modules active at the **first** installation (comma-separated). After that, the state in the database applies: see the [caveat](#existing-database-moved-to-solo). Change it with `POST /api/v1/admin/modules/{name}/enable` or `.../disable` (Super Admin). The solo list in `.env.example` is the default set without `image_moderation`. | `wiki,git_sync,newsletter` |
| `NOCT_MODULES_ENABLED` | core | empty | no | Optional modules always **on** (comma-separated). Reapplied at **every** start over the state saved from the web UI, and locked in `/admin/modules` (`locked: true`, enable/disable answer 409). The modules they require are switched on and locked too. See [Modules fixed by the operator](#modules-fixed-by-the-operator). | `wiki,graph` |
| `NOCT_MODULES_DISABLED` | core | empty | no | Optional modules always **off** (comma-separated), with the same rules. The modules that require them are switched off and locked too. A module in both lists, a core module, an unknown name or a dependency conflict between the two lists stops the start-up. | `newsletter,comments` |
| `NOCT_BIND_ADDR` | core | `0.0.0.0:8000` | no | API listen address. | `127.0.0.1:8000` |
| `NOCT_TRUSTED_PROXIES` | core | `1` | no | Number of trusted proxies in front of the API (real IP in rate limiting and audit). | `2` |
| `NOCT_TRUSTED_PROXY_CIDRS` | api | `127.0.0.0/8,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,100.64.0.0/10,::1/128,fc00::/7` | no | Comma-separated networks of the proxies allowed to send `X-Forwarded-For`. From any other TCP peer the header is removed, so a client that reaches the API port directly cannot forge its address. Empty value: no peer is trusted. | `10.42.0.0/16` |
| `NOCT_APP_ENV` | frontend | — | no | Environment label (`production` in the ConfigMap). The frontend reads it in `frontend/src/lib/site.ts`: with `production`, the default site URL is `https://$NOCT_INSTANCE_FQDN` (see `NOCT_SITE_URL`). The backend does not read it. | `production` |

## First Super Admin

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_SUPER_ADMIN_USERNAME` | auth | — | no | Created at startup if it does not exist (idempotent). If one of the three variables is missing, the creation is disabled. | `superadmin` |
| `NOCT_SUPER_ADMIN_EMAIL` | auth | — | no | Email of the Super Admin (login is by email). | `admin@example.com` |
| `NOCT_SUPER_ADMIN_PASSWORD` | auth | — | no | **Secret.** The backend rejects the placeholder of `.env.example`. | `<long random password>` |

## Secrets and sessions

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_JWT_SECRET` | core | — | **yes** | **Secret.** Signs JWTs, derived OTPs and signed links: at least 32 random bytes. The backend rejects short values or the placeholder. | `openssl rand -base64 48` |
| `NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES` | core | `15` | no | Lifetime of the access token. | `15` |
| `NOCT_JWT_REFRESH_TOKEN_TTL_DAYS` | auth | `30` | no | Lifetime of the refresh token (session cookie). | `30` |
| `NOCT_SECRETS_KEY` | core (read by auth_mfa, git_sync, federation) | derived from `NOCT_JWT_SECRET` | recommended; **required** to save web settings and by the `federation` module (instance signing key) | **Secret.** Dedicated key that encrypts at rest the TOTP secrets, the Git sync credentials (HTTPS tokens and SSH deploy keys) and every secret saved from the web. If empty, the TOTP and Git values use a key derived from the JWT secret, and rotating the JWT secret would make them unreadable. At least 32 characters; the `.env.example` placeholder is refused for web settings. It also derives the HMAC key of the anonymous comment authors' email hashes (`comments` module): changing it stops the blocks of anonymous authors from matching (registered-user blocks are not affected). See [Web settings](#web-settings-precedence-secrets-and-operations). | `openssl rand -base64 32` |
| `NOCT_SECRETS_SALT` | core (read by noct-admin, auth_mfa, git_sync) | — | no | **Secret.** Optional salt of the dedicated key: at least 16 characters, not the placeholder, and only together with `NOCT_SECRETS_KEY` (startup fails otherwise). The key is derived from it with HKDF-SHA256. Values sealed after it is set use the salted key; older values stay readable. Changing or removing it makes the salted values unreadable: keep a copy with the key. | `openssl rand -base64 24` |
| `NOCT_MFA_DISABLE_REQUIRES_CODE` | auth_mfa | `true` | no | Disabling MFA requires a valid code. `false` = the v1 behavior, **except for `super_admin`**: that role always needs the code. | `true` |
| `NOCT_SESSION_COOKIE_SECURE` | auth | `true` | no | `Secure` attribute of the refresh cookie. Use `false` only in development over http. | `false` |
| `NOCT_SESSION_COOKIE_SAMESITE` | auth | `lax` | no | `SameSite` attribute of the cookie. | `lax` |
| `NOCT_SESSION_COOKIE_DOMAIN` | auth | — | no | Set only if the frontend and the backend share a parent domain. | `.notturni.example.com` |

## Browser: CORS and frontend

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_CORS_ORIGINS` | core | `http://localhost:3000` | no | Allowed origins (comma-separated) for browser calls. Must include every origin the frontend is served from. An origin that is missing neither receives nor sends the cookie. | `https://notturni.example.com` |
| `NOCT_CORS_ORIGIN_REGEX` | core | — | no | Additional wildcard for the per-blog subdomains. The match is on the whole origin. | `https://([a-z0-9-]+\.)?notturni\.example\.com` |
| `NOCT_FRONTEND_REVALIDATE_URL` | core | — | no | On-demand invalidation of the SSR cache after a change to public content. Empty = time-based cache only. | `http://frontend:3000/api/revalidate` |
| `NOCT_REVALIDATE_SECRET` | core + frontend | — | no | **Secret.** Must match between backend and frontend. | `openssl rand -base64 32` |
| `NOCT_BACKEND_INTERNAL_URL` | frontend | `NEXT_PUBLIC_API_URL`, then `http://localhost:8000` | recommended | Internal backend URL used by server-side rendering (avoids leaving the cluster network). | `http://backend:8000` |
| `NOCT_SITE_NAME` | frontend, auth | `Notturni` (frontend); unset (auth) | no | Frontend: platform name in the header, login, dashboard, titles, feed, manifest and interface texts. The name set in `/admin/seo` takes precedence. Read at runtime. Auth (backend, `module.toml` option `site_name`): in `solo` it is the title of the primary blog, and its slug is derived from it. If unset or blank, the owner's username is used. The backend does not read `/admin/seo`, so the primary blog keeps the name it got at creation. See [Solo personal site](#solo-personal-site). | `Blue Inks` |
| `NOCT_SITE_URL` | frontend | `https://$NOCT_INSTANCE_FQDN` if `NOCT_APP_ENV=production`, then `NEXT_PUBLIC_SITE_URL`, then `http://localhost:3000` | no | Public site URL (canonical, sitemap, blog subdomains, CSP). Read at runtime. | `https://notturni.example.com` |
| `NOCT_API_PUBLIC_URL` | core, frontend | backend: `NOCT_SITE_URL`, then empty (relative URLs); frontend: see `frontend/src/lib/site.ts` | no | Public origin of the API as the browser reaches it. The backend uses it as the base of the URLs of the media of `members` and `private` Spaces (`{base}/api/v1/media/private/{key}`), which the browser loads with the HttpOnly cookie `noct_media_token`: frontend and API must be on the same site (same registrable domain) for the cookie to travel. Empty is right behind an Ingress that routes `/api` on the site host. The frontend also adds a plain-HTTP origin of it to the CSP `img-src`. Changing it later leaves the URLs already stored in the contents unchanged. | `https://example.com` |
| `NOCT_API_PUBLIC_URL` | frontend | `NEXT_PUBLIC_API_URL`, then the site URL | no | API URL used by the browser. Empty = same origin as the site (the Ingress routes `/api` to the backend). Read at runtime. | `https://api.example.com` |
| `NEXT_PUBLIC_API_URL` / `NEXT_PUBLIC_SITE_URL` | frontend | empty | no | Local development fallback only (build args, embedded in the bundle; `compose.yaml` sets them). In production, use the `NOCT_*` variables above: no rebuild is needed to change the domain. | `http://localhost:8000` |

## Database

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_DATABASE_URL` | core | — | yes (or the `NOCT_POSTGRES_*` variables) | Single URL. Takes precedence over the separate variables. | `postgres://utente:password@postgres:5432/notturni` |
| `NOCT_POSTGRES_USER` | core | — | yes (if the URL is missing) | User. | `admin` |
| `NOCT_POSTGRES_PASSWORD` | core | empty | no | **Secret.** | `<password>` |
| `NOCT_POSTGRES_DB` | core | — | yes (if the URL is missing) | Database name. | `notturni` |
| `NOCT_POSTGRES_HOST` | core | `localhost` | no | Host. | `postgres` |
| `NOCT_POSTGRES_PORT` | core | `5432` | no | Port. | `5432` |
| `NOCT_AUTO_MIGRATE` | api / worker | `true` | no | Applies the migrations of the active modules at startup (advisory lock, safe with several replicas). `false` = they are applied elsewhere (`noct-ctl migrate apply`). On the worker it is `false` in the manifests. | `false` |

## Message bus and cache

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_NATS_URL` | core | — (in-memory bus) | no | NATS JetStream for events and jobs. Empty = in memory (development only, one process). With NATS, the consumers run in `noct-worker`. | `nats://nats:4222` |
| `NOCT_NATS_PREFIX` | core | `noct` | no | Prefix for streams and subjects. | `noct` |
| `NOCT_WORKER_INLINE` | core | `true` without NATS, otherwise `false` | no | Runs the consumers inside the API process (needed with the in-memory bus: see [limits](#no-nats-memorybus-limits)). | `false` |
| `NOCT_REDIS_URL` | core | — | no | Single Redis URL (rate limiting, cache, locks). Takes precedence over host and port. | `redis://redis:6379/0` |
| `NOCT_REDIS_HOST` | core | — (in-memory cache) | no | Redis host. Empty = in memory. | `redis` |
| `NOCT_REDIS_PORT` | core | `6379` | no | Port. | `6379` |
| `NOCT_REDIS_DB` | core | `0` | no | Database number. | `0` |

## Object storage

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_STORAGE_BACKEND` | core | `localstorage` | no | `s3` (Garage, AWS S3, R2…) or `localstorage` (filesystem, served by the backend on `/storage`, for `solo` installations). A saved web setting (`storage`, super admin) replaces the whole S3 group, including this variable. | `s3` |
| `NOCT_S3_ENDPOINT_URL` | core | — | with `s3` | S3 API endpoint. Never hard-coded in the code. Web settings accept `https`, or `http` only for localhost or for this same origin (for example `http://garage:3900`). The same origin also allows `http` for a saved backup endpoint. | `http://garage:3900` |
| `NOCT_S3_PUBLIC_URL` | core | — | with `s3` | Public URL of the objects (avatars, media), served by the `s3-public` proxy. On real AWS S3, it does not match the endpoint. | `https://media.example.com` |
| `NOCT_S3_REGION` | core | — | no | Garage validates the region: it must match `s3_region` in `garage.toml`. | `garage` |
| `NOCT_S3_ACCESS_KEY_ID` | core | — (AWS role) | no | With Garage: `GK` + 24 hex characters. If both this and the secret key are empty, the SDK default credential chain applies. | `GK0123456789abcdef01234567` |
| `NOCT_S3_SECRET_ACCESS_KEY` | core | — | no | **Secret.** 64 hex characters with Garage. | `openssl rand -hex 32` |
| `NOCT_S3_BUCKET_AVATARS` | core | `avatars` | no | Avatar bucket (public). | `avatars` |
| `NOCT_S3_BUCKET_CONTENT` | core | `notturni-content` | no | Media embedded in posts, and copy of the posts' Markdown. | `notturni-content` |
| `NOCT_S3_BUCKET_AUDIT` | core | `notturni-audit` | no | Audit log archives (private). | `notturni-audit` |
| `NOCT_S3_PUBLIC_ACCESS` | compose | `website` | no | Public exposure mode of the Garage buckets (`compose.yaml` only). | `website` |
| `NOCT_LOCAL_STORAGE_BASE_PATH` | core | `./data/storage` | no | Local storage directory (in the image: `/data/storage`). | `/data/storage` |
| `NOCT_LOCAL_STORAGE_PUBLIC_URL` | core | `http://localhost:8000/storage` | no | Public URL of the local storage, as the **browser** reaches it. Behind an Ingress it must be a real URL that routes `/storage` to the backend, for example `https://example.com/storage`; the default only works on a developer machine. The Helm chart derives it from `ingress.host`. The frontend reads it too, to allow the origin in the CSP `img-src`. Only the `avatars` bucket and, of the `content` bucket, the media of public Spaces (`{site}/userdata/{owner}/{space}/media/{file}`) are served; the audit archive, the post copies and the `privdata` area of non-public Spaces never are. Responses carry `X-Content-Type-Options: nosniff` and `Cache-Control: public, max-age=3600`. In the local compose stack the default URL points at the backend port (8000), not at the frontend (3000). | `https://example.com/storage` |
| `NOCT_GARAGE_RPC_SECRET` | garage | — | yes (with Garage) | **Secret.** 64 hex characters, daemon RPC. | `openssl rand -hex 32` |
| `NOCT_GARAGE_ADMIN_TOKEN` | garage | — | yes (with Garage) | **Secret.** Admin API token (port 3903, not published). | `openssl rand -base64 32` |
| `NOCT_GARAGE_ADMIN_URL` | `noct-ctl` | `http://garage:3903` | no | Admin endpoint used by `garage-bootstrap`. | `http://garage:3903` |
| `NOCT_GARAGE_NODE_CAPACITY_BYTES` | `noct-ctl` | `1073741824` | no | Capacity assigned to the Garage node at bootstrap. | `10737418240` |
| `NOCT_GARAGE_WEB_UPSTREAM` | s3-public | `garage:3902` | no | Garage web upstream for the `s3-public` proxy. | `garage:3902` |

## Backup and audit

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_BACKUP_S3_BUCKET` | backup | — (backup disabled) | no | Bucket of the **external** storage. Without it, only the Markdown copy of the posts remains. A saved web setting (`backup_s3`) replaces all the `NOCT_BACKUP_S3_*` variables. | `notturni-backup` |
| `NOCT_BACKUP_S3_ENDPOINT_URL` | backup | — | no | External S3 endpoint. | `https://s3.example.com` |
| `NOCT_BACKUP_S3_REGION` | backup | — | no | Region. | `eu-central-1` |
| `NOCT_BACKUP_S3_ACCESS_KEY_ID` | backup | — | no | Access key. | `<key id>` |
| `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | backup | — | no | **Secret.** | `<secret>` |
| `NOCT_AUDIT_ARCHIVE_ENABLED` | audit | `true` | no | Archives the completed ISO weeks of the log to storage before deleting them (the retention in days is set in `/admin/config`). | `true` |
| `NOCT_AUDIT_RETENTION_DAYS` | audit | — (panel value, default `35`) | no | Days the audit events (IP addresses, user agents) stay in the database, 7-3650. When set it wins over `/admin/config`, which shows the field read-only. A wrong value blocks the startup. | `35` |
| `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS` | audit | — (panel value, default `365`) | no | Days the weekly audit archives stay on the private bucket, counted from the end of the week, 30-3650 and never fewer than the database retention; then the daily job deletes them. Same precedence rule. The copies in the external backup follow `NOCT_BACKUP_*` rules, not this one. | `365` |

## Email, moderation, captcha

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_SMTP_HOST` | core | — (emails not sent) | no | SMTP server for MFA, password reset, reader sign-up codes, newsletters and the digest. Empty = no emails are sent: no MFA or reset codes, no newsletter; password recovery then uses `noct-ctl` (see [below](#password-recovery-without-smtp)). A saved web setting (`smtp`) replaces the whole `NOCT_SMTP_*` group. | `smtp.example.com` |
| `NOCT_SMTP_PORT` | core | `587` | no | SMTP port. | `587` |
| `NOCT_SMTP_USER` | core | — | no | SMTP user. | `no-reply@example.com` |
| `NOCT_SMTP_PASSWORD` | core | — | no | **Secret.** | `<password>` |
| `NOCT_SMTP_USE_TLS` | core | `true` | no | `true`: implicit TLS on port 465, mandatory STARTTLS on other ports. `false`: plaintext. Before 2026-11-28, port 465 with `true` used STARTTLS and failed. Each send and each health check stops after 15 seconds. | `true` |
| `NOCT_SMTP_FROM_EMAIL` | core | `no-reply@notturni.eu` | no | Sender address. | `no-reply@example.com` |
| `NOCT_SMTP_RELAY_HOST` | smtp-relay | — (direct sending) | no | Smarthost of the containerized `smtp-relay` service. Empty = direct sending (requires SPF/DKIM/rDNS). | `smtp.example.com` |
| `NOCT_SMTP_RELAY_USERNAME` | smtp-relay | — | no | Smarthost credentials (user). | `relay-user` |
| `NOCT_SMTP_RELAY_PASSWORD` | smtp-relay | — | no | **Secret.** | `<password>` |
| `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` | newsletter | `false` | no | Allows the SMTP of blogs and users (tenant SMTP) to private networks and IP literals. Ports (25, 465, 587, 2525) and TLS stay mandatory. Global SMTP is not affected. **Disables the SSRF protection**: development and tests only. | `false` |
| `NOCT_MODERATION_SERVICE_URL` | core | — (no classification) | no | Image moderation service. Empty, or the `image_moderation` module off, means uploads are never classified: see [Image moderation off](#image-moderation-off). | `http://moderation:8100` |
| `NOCT_TURNSTILE_SITE_KEY` | core | — | no | Public site key of Cloudflare Turnstile (read by the frontend from `GET /api/v1/config`). The comment widget and the reader sign-up widget both need it, next to the secret. A saved web setting (`turnstile`) replaces both Turnstile keys. | `0x4AAAA…` |
| `NOCT_TURNSTILE_SECRET_KEY` | core | — | no | **Secret.** Read at platform level, so the reader sign-up uses it even with the `comments` module off. Without it, the mode «commenti aperti a tutti» (comments open to everyone) cannot be selected and the reader sign-up stays off. Also settable from the web (write-only). | `0x4AAAA…` |
| `NOCT_TURNSTILE_VERIFY_URL` | core | Cloudflare endpoint | no | Verification endpoint of the captcha (comments and reader sign-up). Changes only in tests. | — |

## External identity providers (auth_sso)

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_OAUTH_REDIRECT_BASE_URL` | auth_sso | `http://localhost:8000` | no | Public origin of the backend. Base of the `redirect_uri` registered with the providers. | `https://api.example.com` |
| `NOCT_FRONTEND_URL` | auth_sso | `http://localhost:3000` | no | Frontend origin, where the user returns after login. | `https://notturni.example.com` |
| `NOCT_OAUTH_GOOGLE_CLIENT_ID / _CLIENT_SECRET` | auth_sso | empty | no | Enables Google when set (the secret is **secret**). Settable per provider from the web (`sso_google`). | `<client id>` |
| `NOCT_OAUTH_MICROSOFT_CLIENT_ID / _CLIENT_SECRET` | auth_sso | empty | no | Enables Microsoft. Web: `sso_microsoft`. | `<client id>` |
| `NOCT_OAUTH_GITHUB_CLIENT_ID / _CLIENT_SECRET` | auth_sso | empty | no | Enables GitHub. Web: `sso_github`. | `<client id>` |
| `NOCT_OAUTH_LINKEDIN_CLIENT_ID / _CLIENT_SECRET` | auth_sso | empty | no | Enables LinkedIn. Web: `sso_linkedin`. The redirect base URL and the frontend URL stay environment-only. | `<client id>` |
| `NOCT_OAUTH_ENDPOINT_BASE` | auth_sso | empty | no | Tests and local trials only: each provider's endpoints become `<base>/<provider>/…`. | — |

## Other modules

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_DNS_SERVER` | custom_domains, federation | — (system resolver) | no | DNS server (`ip` or `ip:port`) for the TXT verification of personal domains and of federation peers. Read by the core, used by both. | `1.1.1.1:53` |
| `NOCT_DNS_TIMEOUT_MS` | custom_domains | `5000` | no | DNS verification timeout. The federation lookups have a fixed 5 s timeout. | `5000` |
| `NOCT_CUSTOM_DOMAINS_K8S_ENABLED` | custom_domains | `false` | no | Kubernetes reconciler of the Space personal domains (job `custom_domains.tls`): one Ingress + cert-manager certificate (HTTP-01) per active domain. Needs the Role of `k8s/custom-domains-rbac.yaml` on the pod that runs the jobs. | `true` |
| `NOCT_CUSTOM_DOMAINS_K8S_NAMESPACE` | custom_domains | — (namespace of the pod service account) | no | Namespace of the generated Ingress resources. | `notturni` |
| `NOCT_CUSTOM_DOMAINS_K8S_CLUSTER_ISSUER` | custom_domains | `letsencrypt-prod` | no | cert-manager ClusterIssuer of the certificates. | `letsencrypt-prod` |
| `NOCT_CUSTOM_DOMAINS_K8S_INGRESS_CLASS` | custom_domains | `traefik` | no | IngressClass of the generated Ingress resources. | `traefik` |
| `NOCT_CUSTOM_DOMAINS_K8S_SERVICE`, `NOCT_CUSTOM_DOMAINS_K8S_SERVICE_PORT` | custom_domains | `frontend`, `3000` | no | Frontend Service that serves the Spaces. | `frontend` |
| `NOCT_CUSTOM_DOMAINS_K8S_API_SERVICE`, `NOCT_CUSTOM_DOMAINS_K8S_API_SERVICE_PORT` | custom_domains | `backend`, `8000` | no | Backend Service that answers `/api` on the domains (`/api/v1/monitor` stays on the frontend): the sign-in on a Space domain keeps its session cookies on the domain itself. | `backend` |
| `NOCT_CUSTOM_DOMAINS_APEX_IPV4`, `NOCT_CUSTOM_DOMAINS_APEX_IPV6` | custom_domains | — | no | Public addresses of the ingress or reverse proxy, comma separated. For an apex domain (`example.com`, no CNAME allowed) they are shown as the A/AAAA records to create; invalid entries are ignored. | `192.168.1.10` |
| `NOCT_CUSTOM_DOMAINS_K8S_MIDDLEWARES` | custom_domains | — | no | Traefik middlewares of the generated Ingress resources (`router.middlewares` annotation). | `notturni-security-headers@kubernetescrd` |
| `NOCT_FEDERATION_ALLOW_PRIVATE` | federation | `false` | no | Allows private addresses, plain `http` and `host:port` peers (all peer traffic then uses `http`), and single-label or IPv4 peer names. A warning is logged at module startup. **Disables the SSRF protection**: development and tests only. | `false` |
| `NOCT_FEDERATION_MAX_FANOUT` | federation | `25` | no | Most linked peers asked by one federated search. Values are clamped to 0-25; `0` sends no search. | `25` |
| `NOCT_FEDERATION_MAX_LINKS` | core | `10` | no | Open links of a platform, whatever their direction (active links and own pending requests). `0` allows none. Invalid values stop the startup. | `10` |
| `NOCT_FEDERATION_MAX_PLATFORM_LINKS` | core | `5` | no | Open links of a platform with other platforms. | `5` |
| `NOCT_FEDERATION_MAX_SOLO_LINKS` | core | `5` | no | Open links of a platform with solo installations. | `5` |
| `NOCT_FEDERATION_MAX_JOINS` | core | `5` | no | Platforms that a solo installation joins. | `5` |
| `NOCT_DIRECTORY_URL` | federation | `https://directory.notturni.eu` | no | Directory authority for the copy and the registration. Empty disables both. Platform only. | `https://directory.notturni.eu` |
| `NOCT_DIRECTORY_REGISTER` | federation | `false` | no | Lists this platform in the directory. Platform only. | `false` |
| `NOCT_DIRECTORY_DESCRIPTION` | federation | empty | no | Public description sent with the registration (at most 300 characters). | `<description>` |
| `NOCT_DIRECTORY_LANGUAGES` | federation | empty | no | Comma separated language tags sent with the registration (at most 10). | `it,en` |
| `NOCT_DIRECTORY_AUTHORITY_KEY` | federation | empty | no | Pins the public key of the directory authority (unpadded base64url, the `p=` value of its TXT record). Applies to the copy only. | `<public key>` |
| `NOCT_DIRECTORY_MAX_PER_DOMAIN` | directory | `5` | no | Most entries per registrable domain in the directory. Authority only. | `5` |
| `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` | link_preview | `false` | no | Allows previews to private networks. **Disables the SSRF protection**: development only. | `false` |
| `NOCT_GIT_SYNC_ALLOW_PRIVATE` | git_sync | `false` | no | Allows repositories on private hosts (HTTPS and SSH) and `file://`. **Disables the SSRF protection**: development and tests only. | `false` |
| `NOCT_GIT_SYNC_GIT_BIN` | git_sync | `git` | no | `git` executable (present in the image). | `/usr/bin/git` |
| `NOCT_GIT_SYNC_SSH_BIN` | git_sync | `ssh` | no | SSH client used by `git` (package `openssh-client`, present in the image). Change it only for non-standard paths and in tests. | `/usr/bin/ssh` |
| `NOCT_GIT_SYNC_KEYSCAN_BIN` | git_sync | `ssh-keyscan` | no | Scanner that detects the SSH host key during configuration, to pin it. Change it only for non-standard paths and in tests. | `/usr/bin/ssh-keyscan` |
| `NOCT_IMPORT_ALLOW_PRIVATE` | import | `false` | no | Allows image downloads from private and loopback hosts during an import. **Disables the SSRF protection**: development and tests only. | `false` |
| `NOCT_IMPORT_MAX_MEDIA` | import | `500` | no | Most images downloaded by one import; the others keep their original URL. | `500` |
| `NOCT_EXPORT_MAX_MEDIA_BYTES` | export | `268435456` | no | Most bytes of image files put in one export archive (the archive is built in memory by the worker); the other images stay as URLs in the exported file. | `536870912` |
| `NOCT_EXPORT_RETENTION_DAYS` | export | `7` | no | Days an export archive stays downloadable (1–365); then the hourly purge deletes it from the private bucket. | `3` |

## Federation

Operational requirements of the `federation` module. The protocol and the API are in [API.md](API.md#federation-between-instances-federation-module).

- **Enable**: `federation` through `POST /api/v1/admin/modules/federation/enable` (Super Admin; off by default). `NOCT_MODULES` applies only at the first installation. The
  module needs `NOCT_SECRETS_KEY` (the instance key is sealed with it) and `NOCT_INSTANCE_FQDN`. Without a usable secrets key,
  the instance document and the admin keys routes answer `409`.
- **Identity**: `NOCT_INSTANCE_FQDN` is the public name of the instance and the base of every federated identifier. Changing it
  changes the federated identifiers; the design accepts that breakage. Use a host name without port in production.
- **DNS**: publish a `TXT` record at `_notturni-federation.<host>` with the value shown in the admin keys view
  (`/admin/federazione`, Keys card, or `GET /api/v1/admin/federation/keys`). Use a low TTL when you plan a rotation. The
  resolver can be set with `NOCT_DNS_SERVER`.
- **Reverse proxy**: route `/api/v1/*` to the backend, as for the rest of the API. Forward the `Host` header unchanged: the
  signature covers `@authority`. The repository has no reverse proxy for `compose.yaml`; the Caddy example in
  [INSTALL.md](INSTALL.md#49-reverse-proxy-and-tls) is a starting point.
- **Access logs**: the search text is in the query string of `GET /api/v1/federation/search` (and of the origin search
  routes). A proxy with access logs records it, on both the hub and the origin side. Turn query logging off for that path,
  or keep the logs short. The application itself does not log the text.
- **URLs**: federated URLs use `NOCT_INSTANCE_FQDN`. A site served on another host (`NOCT_SITE_URL`) is not reflected in them.
- **Production**: peers are reached over `https` on port 443 only, at public addresses, with no redirects and no system proxy.

**Local two-stack test (development only).** `NOCT_FEDERATION_ALLOW_PRIVATE=true` is needed for `host:port` names and private
addresses. Give each stack its own `NOCT_INSTANCE_FQDN` (for example `a.nfed.test:8080`) and a shared Podman network, with one
reverse proxy per stack aliased to the instance host name. Each stack needs its own `NOCT_SITE_URL`, `NOCT_API_PUBLIC_URL`,
`NOCT_CORS_ORIGINS`, `NOCT_FRONTEND_URL` and `NOCT_LOCAL_STORAGE_PUBLIC_URL` set to its origin. The repository's `compose.yaml`
does not pass `NOCT_SITE_URL`, `NOCT_API_PUBLIC_URL`, `NOCT_SITE_NAME` or `NOCT_INSTANCE_FQDN` to the frontend, so an override is
needed. A solo instance can join a platform only when the platform has `accept_solo_joins` on
(`PATCH /api/v1/admin/federation/settings`; off by default). A platform never requests a link with a solo instance.
On a solo instance the same setting (off by default) lets other solo instances request a link, which is accepted as two-way
only. A solo instance links to a platform one way only. Joining does not share any space: the owner enables sharing per
space (see [API.md](API.md#space-sharing)).

### Directory of instances (`directory` module)

The directory has two roles. Both work on platforms only; in `solo` they are inactive (routes answer 404 `directory_inactive`, no job runs).

- **Copy and registration** (any platform with `federation`): the platform stores a verified copy of the signed snapshot of
  the directory authority and, with the opt-in, registers itself with it.
- **Authority** (module `directory`, off by default, requires `federation`): the platform accepts registrations from other
  platforms and publishes a signed snapshot. Its routes and job are listed in [API.md](API.md#directory-of-instances).

Operator notes:

- **Copy URL**: `NOCT_DIRECTORY_URL` takes `https://host` (a trailing `/` is accepted). `http` and `host:port` need
  `NOCT_FEDERATION_ALLOW_PRIVATE`. A bad value shows as `url_invalid` in the admin view and changes nothing. Naming the
  instance itself gives `url_is_local`: it counts as no authority.
- **Registration**: `NOCT_DIRECTORY_REGISTER=true` opts in. Invalid description or languages give `config_invalid` and nothing
  is sent. The registration is renewed every 24 h and retried after 1 h on failure. Turning the opt-in off, or changing the
  URL, sends a removal to the old authority at each run until it is accepted. Removals that the old authority never accepts
  are retried every 15 minutes and stay listed under `pending_removals`.
- **Pinning**: with `NOCT_DIRECTORY_AUTHORITY_KEY` set, a copy signed with any other key is refused (`key_pin_mismatch`) and
  the stored copy is kept. The pin does not affect the registration.
- **Copy refresh**: every 6 h, or 1 h after a failure, plus 0-30 min of jitter. A refused update keeps the stored copy. The
  admin page shows its age and warns when it is stale.
- **Per-domain cap** (`NOCT_DIRECTORY_MAX_PER_DOMAIN`, authority only): counted per registrable domain, using the Public
  Suffix List compiled into the binary (updated only with a dependency update). With `NOCT_FEDERATION_ALLOW_PRIVATE`, IP
  addresses and single-label names count as their own domain. Updates of an existing entry are never refused by a cap.
- **Maintenance** (authority, every 5 min): 20 entries not checked for 24 h are verified again. An entry failing for 7 days
  is listed as `unreachable`; after 30 days it is removed. A solo instance, a blocked instance or a display name over
  120 characters is removed at once.
- **Blocks**: a block of an instance on the authority marks its entry through a database trigger. Unblocking does not
  restore the entry.
- **Takeover** (authority role moves to another platform, super admin with step-up, `/admin/federazione` or
  `POST /api/v1/admin/federation/directory/takeover`): (1) on the new platform, keep a copy with `federation` only; (2) enable
  `directory` there; (3) take over. Then every other platform sets `NOCT_DIRECTORY_URL` to the new authority and restarts.
  A platform that started with `directory` active has no copy and must run once with the module off before it can take
  over. Takeover skips blocked, local and already listed instances. It keeps the first entries of the copy in snapshot order
  (oldest registrations) when the per-domain cap is reached.
- **Owner actions for `directory.notturni.eu`** (not done by the code):
  1. Publish the TXT record `_notturni-federation.directory.notturni.eu` with the `p=` value of the active authority key.
     Platforms verify the authority through that record and its instance document. Without it, the copy is refused as
     `authority_unverified`.
  2. Enable DNSSEC on the DNS zone that holds `directory.notturni.eu`. Notturni reads the resolver's AD flag only as a
     signal; it does not validate DNSSEC.

Audit events: `directory.registered`, `directory.delisted`, `directory.removed` and `directory.takeover` on the authority;
`federation.directory_registered` (first accepted registration per authority) and `federation.directory_unregistered` on
the registering platform.

## Monitoring and telemetry

These variables are read by `TelemetryConfig` in `crates/noct-core/src/config.rs`. Endpoints, the access model and the
metric names are in [MONITORING.md](MONITORING.md). `NOCT_TRUSTED_PROXIES` also changes the client address used by the
monitor allowlist (see [Security and GDPR/NIS2](#security-and-gdprnis2)).

| Variable | Scope | Default | Required | Description | Example |
|---|---|---|---|---|---|
| `NOCT_MONITORING_TOKEN` | api, worker | unset (monitoring off) | no | **Secret.** Bearer token for `/api/v1/monitor/*` and for the worker `/metrics`. Trimmed. At least 32 characters; the `.env.example` placeholder is refused at startup. Unset: those endpoints answer 404. Never logged. | `openssl rand -hex 32` |
| `NOCT_MONITORING_ALLOWED_CIDRS` | api, worker | unset (no restriction) | no | Comma-separated CIDRs allowed to call the monitor endpoints. Checked after the token: a client outside the list gets 403. The client address is the TCP peer, or the `X-Forwarded-For` address when `NOCT_TRUSTED_PROXIES` is set. | `192.168.0.0/16,10.0.0.0/8` |
| `NOCT_LOG_FORMAT` | api, worker | `text` | no | Log output: `text` or `json` (for log shippers). Invalid values stop startup. | `json` |
| `NOCT_OTEL_ENDPOINT` | api, worker | unset (no traces) | no | OTLP gRPC endpoint. `https://` works with the system root store (the image has `ca-certificates`). An invalid value is logged and the process starts without traces. | `http://otel-collector:4317` |
| `NOCT_OTEL_SERVICE_NAME` | api, worker | `noct-api` / `noct-worker` | no | `service.name` on traces. | `noct-api` |
| `NOCT_OTEL_SAMPLE_RATIO` | api, worker | `0.1` | no | Fraction of root traces sampled, from `0.0` to `1.0`. Invalid values stop startup. | `0.1` |
| `NOCT_WORKER_METRICS_ADDR` | worker | unset (listener off) | no | Address of the worker listener: `GET /health` (no auth) and `GET /metrics` (Bearer token). Never publish it through an ingress. | `0.0.0.0:9464` |
| `NOCT_GRAFANA_ADMIN_PASSWORD` | compose `observability` profile only | none | **yes** (profile only) | Password of the Grafana `admin` user. When it is unset or `admin`, the Grafana container exits at start. | `openssl rand -hex 16` |

Startup fails when `NOCT_MONITORING_TOKEN` is shorter than 32 characters or is the placeholder.

## Kubernetes/Helm and test-only variables

Read outside the backend process. They are not needed for a normal installation.

| Variable | Read by | Default | Description |
|---|---|---|---|
| `NOCT_CLOUDFLARE_API_TOKEN` | cert-manager (`k8s/cert-manager-issuer.yaml`, Helm chart) | — | Cloudflare API token for the DNS-01 solver of the wildcard certificate. It lives in the Kubernetes Secret, and the backend does not read it. |
| `NOCT_TEST_DATABASE_URL`, `NOCT_TEST_REDIS_URL`, `NOCT_TEST_NATS_URL`, `NOCT_TEST_S3_ENDPOINT` | `cargo test` | — | Endpoints of the test services. See [BACKEND.md](BACKEND.md#development). |
| `NOCT_HELM_BIN` | `cargo test` (`bins/noct-api/tests/helm_chart.rs`) | `helm` | Helm binary used by the chart tests. |

## Deployment profiles: solo and platform

One code base, two ways to run it. Nothing is removed from the code: the profile only decides which components run and which defaults apply.

| | `solo` (default of `.env.example` and the Helm chart) | `platform` (reference: `k8s/`, `compose.platform.yaml`) |
|---|---|---|
| Who | One owner, plus collaborators created by the Super Admin | Multi-user, open or invite-only registration |
| Services | PostgreSQL, backend (inline worker), frontend | Adds Redis, NATS JetStream and a separate worker, Garage with `s3-public`, image moderation, optional SMTP relay |
| Object storage | `localstorage`: a volume mounted in the backend, served on `/storage` | S3-compatible (Garage, AWS S3, R2) |
| Cache and rate limits | In memory, per process | Redis |
| Message bus | In memory (`MemoryBus`) | NATS JetStream, at-least-once |
| Blog addresses | `/<slug>` only (`NOCT_SUBDOMAINS_ENABLED=false`); the primary blog is the home `/`, its posts are `/post/<slug>`, and its sub-pages (`/pagina/...`, `/pub/...`, `/bibliografia`, `/media`, `/link`, `/search`) are at the root (see [Solo personal site](#solo-personal-site)) | `<slug>.<domain>` and paths |
| Verification seal and role labels, verification card in `/admin/impostazioni` | Hidden in the UI (the API still returns `verification_tier` and roles; permissions are unchanged; the `verification_*` fields are not sent) | Shown |
| Email | An existing SMTP server, optionally through the `smtp-relay` container; none if unset | Same |
| Image moderation | Off; sensitive images are marked by hand | On |
| Scaling | One backend replica (RWO volume, in-process bus) | Several replicas |

### Switching a component on

| Component | Env (`.env`, `k8s/configmap.yaml`) | Compose | Helm values |
|---|---|---|---|
| Redis | `NOCT_REDIS_URL` or `NOCT_REDIS_HOST` | `--profile platform` | `redis.enabled=true` |
| NATS and separate worker | `NOCT_NATS_URL`, `NOCT_WORKER_INLINE=false` on the API | `--profile platform` | `nats.enabled=true` (deploys the `worker`) |
| S3 storage | `NOCT_STORAGE_BACKEND=s3`, `NOCT_S3_*` | `--profile platform` (Garage) | `storage.type=s3`, `storage.s3.*` or `storage.s3.garage.enabled=true` |
| Subdomains | `NOCT_SUBDOMAINS_ENABLED=true`, `NOCT_CORS_ORIGIN_REGEX`, wildcard DNS and certificate | `.env` only | `subdomains.enabled=true` (needs `mode=platform`) |
| Image moderation | `NOCT_MODERATION_SERVICE_URL` and `image_moderation` in `NOCT_MODULES` | `--profile platform` | `moderation.enabled=true` |
| SMTP | `NOCT_SMTP_HOST` and related | `.env`; `--profile mail-relay` for `smtp-relay`; `--profile dev-mail` for MailHog | `smtp.host`, or `smtp.relay.enabled=true` |

With compose, `--profile platform` alone starts the services but does not wire the backend to them: use `podman compose -f compose.yaml -f compose.platform.yaml --profile platform up -d --build` (see [INSTALL.md](INSTALL.md#2-podman-and-docker-compose)). The Helm chart refuses inconsistent combinations at render time (for example more than one backend replica with local storage or without NATS).

### Existing database moved to solo

`NOCT_MODULES` applies only at the first installation. After that, the module table in the database wins. If you point a solo install at a database that already ran as `platform`, `image_moderation` stays active until you turn it off in `/admin/modules`, whatever `NOCT_MODULES` says.

### Modules fixed by the operator

Each optional module can be switched on or off in two ways:

| Way | Where | When it applies | In `/admin/modules` |
| --- | --- | --- | --- |
| Web UI | `/admin/modules` (Super Admin, step-up) | at once, on every replica | editable |
| Environment | `NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED`, Helm `modulesEnabled` / `modulesDisabled` | at **every** start | `locked: true`, read-only (409) |

The environment wins: at start-up the backend writes these modules into the module table, and the other replicas follow within seconds. Remove a name from the lists to give the module back to the web UI; it keeps its last state.

Dependencies follow the lists. A module that an enabled one requires is enabled and locked too. A module that requires a disabled one is disabled and locked too. The start-up stops with a clear error for a name in both lists, an unknown name, a core module in `NOCT_MODULES_DISABLED`, or two lists that contradict each other through the dependencies.

A switched-off module keeps its tables and data. Its routes answer 404. `GET /api/v1/config` lists the active modules (`modules`), and the frontend hides the menus, tabs and public pages of the others. Export, backup and the media usage checks still read the data of a switched-off module, so nothing is lost or deleted while it is off.

Dependencies between optional modules (the core modules are always on):

| Module | Requires | Needed by |
| --- | --- | --- |
| `legal` | `pages` | — |
| `directory` | `federation` | — |
| `pages` | — | `legal` |
| `federation` | — | `directory` |
| all the others | — | — |

`noct-ctl modules` lists the modules compiled into the binary.

### Solo personal site

In `solo` the instance is a personal site with one primary blog. The behaviour is set by the code, with no extra variable, except `NOCT_SITE_NAME`:

- **Primary blog.** Created at the first registration and at backend startup (idempotent), for the first user or the oldest active Super Admin. Its title is the site name saved in `/admin/seo`, then `NOCT_SITE_NAME`, or the owner's username if neither is set. Its slug is derived from the title (`-2`, `-3`, ... on a collision). The site root `/` shows it, and its posts are at `/post/<slug>`, and its sub-pages (`/pagina/...`, `/pub/...`, `/bibliografia`, `/media`, `/link`, `/search`, and the feed files `/feed.xml`, `/atom.xml`) are at the root too. The old `/<slug>/...` addresses of those pages answer `308` to the root. `GET /api/v1/config` returns its slug as `primary_blog_slug`. If the blog was removed by the purge of deleted blogs, the next backend restart creates a new one.
- **Spaces.** Other blogs are reached by path only (`/<slug>/`). Subdomains are off (`NOCT_SUBDOMAINS_ENABLED=false`, the `.env.example` default).
- **Off in solo:** the creation of Spaces for other users (`POST /api/v1/admin/blogs` returns `400`; the admin form is hidden), the reserved-names list (`reserved_blog_names`), the minimum slug length, the user interests (selector, filter and profile values; stored values stay in the database), and the editing of site texts (`PUT /api/v1/admin/site-texts/{locale}` returns `403`; the admin page is hidden). Footer texts stay editable in the admin settings page (`/admin/impostazioni`).

The full list of routes and rules is in [API.md](API.md#solo-mode-primary-blog-and-personal-site-routes).

### No NATS: MemoryBus limits

In solo mode the message bus is in-memory. Jobs still waiting in the outbox survive a restart and are processed on the next start. A job already handed to the in-memory bus but not yet consumed is lost if the process stops, and is not redelivered. Such jobs are best-effort (emails, notifications); run NATS for at-least-once delivery. The window is small, and lost jobs are not retried. Behavior is covered by `bins/noct-api/tests/solo_membus.rs`. The inline worker and the in-process bus also mean the backend must run as a single replica.

### Image moderation off

With `image_moderation` inactive (the solo default), uploads are not classified and `is_sensitive` stays `false`. Authors mark images by hand: category chips in the media library, the content-warning dialog on the cover image (`cover_image_is_sensitive`, honored only in the same PATCH that sets a new `cover_image_url`) and on inline images (the `sensitive:<category>` image title). The public pages blur an image when it is flagged or has categories.

Operator responsibility: automatic filtering is absent. Under GDPR and NIS2 the operator decides whether that is acceptable for the content hosted, and should state in the terms of use that authors must mark sensitive images. The `moderation_threshold` setting is hidden in the admin panel while the module is off. Post and comment moderation (reports, hide/show) are unaffected.

### Collaborators in solo mode

Registration stays closed after the first user, and invitations need an existing account. The Super Admin therefore creates the account, then invites it by username.

1. Create the account, active at once (no email verification exists):
   - Admin form: `/admin/utenti/nuovo` (nav entry "Collaboratori" in solo), or `POST /api/v1/admin/users` (Super Admin only, `201`, rate limit 20 per 5 minutes). The password is optional; when omitted the server generates one and returns it **once** in `generated_password`. The form keeps it in component state only. The response carries no `Cache-Control: no-store`.
   - Shell: `printf '%s\n' "$PW" | noct-ctl user create --email bob@example.com --username bob`. It prints the id. With an empty stdin it generates a password and prints `generated_password=...` once.
   - Hand the password over through a secure channel. There is no forced change at first login.
2. Invite the user by username from the blog's collaborators tab, as `co_autore` or `mediatore`. The user accepts from the dashboard.
3. SSO does not bypass the restriction: it never auto-provisions in solo. The only other account sources are the `NOCT_SUPER_ADMIN_*` bootstrap and the paths above.

| Role | Can | Cannot |
|---|---|---|
| `co_autore` | Create, edit, submit, publish, unpublish and delete posts; media, pages, categories, notes, publications, newsletter, wiki outline | Change blog settings, manage members or invitations (owner only); moderate comments |
| `mediatore` | Moderate comments (list pending, approve, reject, block authors, blocked list); see members-only blogs | Write to the blog |

The table comes from reading `authz.rs` and the call sites of `can_write_blog`; only the invite and accept flow was run end to end. Roles are not displayed in the solo UI (the invitation sentence in the dashboard still names the role).

### Reader accounts in solo mode

Readers are visitors who sign up on a `solo` instance and can comment, report, follow and manage their own profile. The
feature is **off by default**. The API and the rules are in [API.md](API.md#reader-accounts-solo-only).

- **Switch on**: `reader_signup_enabled` in `/admin/impostazioni` (the "Reader sign-up" setting, or `PATCH /api/v1/admin/config`).
  The switch is refused unless all of these are set; the effective value is shown by `GET /api/v1/config`:
  - SMTP (`NOCT_SMTP_*` or the web `smtp` section): sign-up sends a 6-digit code by email, valid for 30 minutes.
  - A captcha secret: `NOCT_TURNSTILE_SECRET_KEY` or the web `turnstile` section. Sign-up checks every request against it.
  - The site key `NOCT_TURNSTILE_SITE_KEY` (or the web `turnstile` section) for the widget in the browser. The widget needs
    it too; the backend checks only the secret.
- **Limits**: sign-up 10 requests per 10 minutes per IP and 3 per 10 minutes per email; code checks 20 per 10 minutes per IP and
  5 per 10 minutes per email and IP pair; 50 wrong codes close a request. With Redis the limits are shared by all replicas;
  without it they are per process. If the cache does not answer, the limits are not applied (fail open). See
  [Message bus and cache](#message-bus-and-cache).
- **Platform**: the feature does not exist there (the sign-up routes answer `404`, the setting is always `false`).
- **Moderation**: a reader's comments wait for approval until three of them are approved. Readers can report comments; the
  reports go to the platform moderators.
- **Data**: pending sign-ups are kept in the `reader_signups` table for at most 30 minutes (purged every 15 minutes). Accounts
  follow the usual GDPR routes (export and erasure).

### Password recovery without SMTP

Without `NOCT_SMTP_HOST` no reset email leaves the server. The recovery path needs shell access to the deployment:

```bash
printf '%s\n' "$NEW_PASSWORD" | podman compose exec -T backend noct-ctl user reset-password --email admin@example.com
printf '%s\n' "$NEW_PASSWORD" | kubectl -n notturni exec -i deploy/notturni-backend -- noct-ctl user reset-password --email admin@example.com
```

The command sets the password, deletes every session, bumps the credentials timestamp and writes the audit event `admin.user_password_reset` (actor `system`, no password in the payload). Unknown or inactive users get a generic error; SSO-only accounts are refused. Caveat: an access token issued in the same second as the reset stays valid until it expires (default 15 minutes, `NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES`), because the comparison is in seconds.

### Admin wizard and infrastructure panel

- `/admin/impostazioni` shows a read-only infrastructure block (mode, subdomains, modules, bus `memory|nats`, cache `memory|redis`, inline worker, local storage public URL). The GUI never changes infrastructure.
- `/admin/setup` (a banner for the Super Admin in solo points to it) is a first-run wizard. It asks for mode, storage, cache, SMTP, subdomains, moderation and NATS, and only **prints** a `.env` snippet and a Helm `values.yaml`, with placeholders instead of secrets. Nothing is applied. The dismissal of the banner is stored per browser.

## Web settings: precedence, secrets and operations

The super admin can save some infrastructure settings from the web (`/admin/impostazioni` in the interface,
`/api/v1/admin/settings/...` in the API). The environment stays the initial value and the fallback.

### What can be set from the web

| Section (`noct-ctl` name) | Replaces these variables as a group | Editor | Solo | Platform |
|---|---|---|---|---|
| `smtp` | `NOCT_SMTP_*` (global mail) | super admin | yes | yes |
| `storage` (`S3` only) | `NOCT_STORAGE_BACKEND`, `NOCT_S3_*`, `NOCT_S3_BUCKET_*` | super admin | yes | yes |
| `turnstile` | `NOCT_TURNSTILE_SITE_KEY`, `NOCT_TURNSTILE_SECRET_KEY` | super admin | yes | yes |
| `sso_google`, `sso_microsoft`, `sso_github`, `sso_linkedin` | `NOCT_OAUTH_<PROVIDER>_CLIENT_ID`, `_CLIENT_SECRET` | super admin | yes | yes |
| `backup_s3` | `NOCT_BACKUP_S3_*` | super admin | yes | yes |
| Tenant SMTP of a blog or a user | none: new tables `newsletter_smtp_blog`, `newsletter_smtp_user` | blog owner, own user | yes | only if `custom_smtp_allowed` is on (default off); `security = none` only if `custom_smtp_plaintext_allowed` is on (default off) |

Not web-configurable (environment only): `NOCT_LOCAL_STORAGE_*` (server filesystem path and URL), the Turnstile
verify URL, `NOCT_OAUTH_REDIRECT_BASE_URL`, `NOCT_FRONTEND_URL`, the public URLs and every boot-critical variable.
`NOCT_SECRETS_KEY` itself is never set from the web.

### Precedence

- **Global sections** (table above): a saved row replaces the whole environment group. No field is merged
  with the environment, so a stored password is never sent to a host from another source. Deleting the row
  (`DELETE` in the API, or `noct-ctl settings reset`) returns to the environment.
- **Tenant SMTP** (campaigns and, in `solo`, confirmations): blog row, then the blog owner's user row, then the
  global SMTP (web row, else `NOCT_SMTP_*`). The cascade moves only when a row is absent. A blog row whose author
  is no longer the owner is ignored. A row that cannot be read (for example a password that cannot be
  decrypted) fails the campaign or confirmation: there is no fallback.
- **Account mail** (password reset, MFA, email change) and the digest always use the global SMTP. Subscriber
  confirmations use the global SMTP on platform and the cascade on solo.
- **Disabled modules**: the environment values of a disabled module (for example `auth_sso`, `comments`,
  `backup`) are not read, and the GET shows `none`. A saved value applies when the module is enabled.

### Secrets

- Every save of a web setting requires `NOCT_SECRETS_KEY` (`409` otherwise, also for a section without
  secrets). The key must have at least 32 characters and must not be the `.env.example` placeholder.
  Generate it with `openssl rand -base64 32`.
- The web settings use **only** `NOCT_SECRETS_KEY`. They never fall back to a key derived from `NOCT_JWT_SECRET`.
- Secrets are sealed in the database (`instance_settings.secrets`, `password_sealed` in the tenant tables). The API
  never returns them: it reports `password_set` or `secret_set`. Secrets never appear in logs or audit entries.
- A secret is kept when a save omits it, but only while the identity of the record does not change (host, port,
  user, endpoint, access key ID or client ID). Otherwise the save is refused. The environment secret is never copied
  into the saved record.
- **Changing or removing `NOCT_SECRETS_KEY` makes the saved secrets unreadable.** The affected sections report
  `problem: secrets_unreadable`. There is no rotation command: put the key back, or delete the section and enter
  the secrets again. Reset the section with `noct-ctl settings reset <section>`, which does not need the key.
- **`NOCT_SECRETS_SALT`** (optional) is part of the key. Web settings and tenant SMTP secrets are sealed in the
  `enc:v2:` format, bound to their section or scope, record id and destination fields: a secret opens only with the
  row it was saved for. A row edited by hand shows `secrets_unreadable` (no fallback): save it again with its secret.
  `enc:v1:` rows of these two stores are rejected.
  - Adding the salt does not re-seal the saved values. An identical save writes nothing. To seal a value with the
    salt, change it or delete the section and save it again.
  - Changing or removing the salt with a salted `storage` row stops the API and the worker at startup (exit 1). Recover
    with `noct-ctl settings reset storage`, then restore the salt to get the old values back. Other salted sections
    (SMTP, backup, Turnstile, tenant SMTP) report `secrets_unreadable`. Values sealed before the salt keep working.
  - TOTP secrets sealed with the salt cannot be read after a change: `/auth/mfa/verify` answers `500` and the log
    says `segreto TOTP illeggibile`. Git credentials and TOTP values sealed with the JWT-derived key keep working.
- Losing the key means losing the web secrets. Keep a copy **outside the database and the cluster**: a database dump
  holds the sealed values, and a dump stored with the key is not protected.
- TOTP secrets and Git sync credentials: values sealed before `NOCT_SECRETS_KEY` was set still open with the
  derived key. Changing `NOCT_JWT_SECRET` breaks those values while `NOCT_SECRETS_KEY` is empty.
- Anonymous comment authors: the `comments` module hashes their email for blocks with a key derived from the same
  material (`NOCT_SECRETS_KEY`, or `NOCT_JWT_SECRET` when the dedicated key is empty). Rotating that material stops the
  existing blocks of anonymous authors from matching. Blocks of registered users keep working. The hashes are not
  re-keyed by any tool; a blocked anonymous author must be blocked again.

### Apply, failures and boot

- The API and the worker check the settings version every 5 seconds and rebuild the storage and the mailer. No
  restart is needed. Replicas can apply a change at different moments, within about 5 seconds.
- A failed reload keeps the previous state, sets `last_error` in `noct_module_state`, and retries the same version
  after 30 seconds. A new version is tried at once.
- **Storage** unusable at boot (saved row unreadable or invalid): the process stops, and the log names
  `noct-ctl settings reset storage`. Reset it only after checking what the environment points to.
- **SMTP** unusable at boot: the process starts without mail and logs an error. It never falls back to `NOCT_SMTP_*`.
- **Other sections** (Turnstile, SSO, backup): a saved record that cannot be read disables that feature. It does not
  block boot or reload, and there is no fallback to the environment.

### Step-up for changes

Saving or deleting the global SMTP, storage, backup and SSO settings requires a step-up (password, plus the MFA code
when MFA is active), and so do the tests that carry settings. The admin UI asks for it in a dialog. The routes and
error codes are in [docs/API.md](API.md#step-up-authentication). Gaps still open: Turnstile settings are not
protected, module enable and disable (except `auth_mfa`) are not protected, and a `super_admin` without MFA can enrol
a factor from a session.

### Storage change guard

`PUT` and `DELETE` on `storage` are refused (`409`) when the database refers to stored files, a bucket holds
objects, or the buckets cannot be listed. The change is accepted then only when the backend stays S3, the three
bucket names and the public URLs stay the same, and a marker written with each storage can be read with the other
one (credential rotation, equivalent endpoint). The API details are in [docs/API.md](API.md#storage-settings-web).
No object is copied and no stored URL is rewritten. Moving data to another storage is a manual operation.

### Operations with `noct-ctl`

Run them where `NOCT_DATABASE_URL` points to the instance:

```bash
podman compose exec backend noct-ctl settings show               # sections: date, secrets present; no values
podman compose exec backend noct-ctl settings reset smtp         # back to NOCT_SMTP_*
podman compose exec backend noct-ctl settings reset storage      # back to NOCT_STORAGE_BACKEND / NOCT_S3_*
```

- `show` lists every section, including the unsaved ones (they show the environment). It never prints values.
- `reset <section>` accepts `smtp`, `storage`, `turnstile`, `sso_google`, `sso_microsoft`, `sso_github`,
  `sso_linkedin` and `backup_s3`. It does not need `NOCT_SECRETS_KEY`, and it does not check the storage change
  guard: use it with care on an instance that has files. It does not notify running processes; they read the new
  version within about 5 seconds.
- `reset` writes the audit action `platform.settings_reset`.

### SMTP operations

- **Port and TLS.** Global SMTP (web or environment): any port from 1 to 65535 in the web form; `NOCT_SMTP_USE_TLS=true`
  uses implicit TLS on 465 and requires STARTTLS on any other port. Tenant SMTP: only ports 25, 465, 587 and 2525,
  TLS or STARTTLS mandatory, domain name only (IDN as punycode, no trailing dot).
- **Timeouts.** Each send and each health check stops after 15 seconds.
- **SPF, DKIM and DMARC.** Notturni does not verify the `From` address of a tenant. The tenant must publish SPF,
  DKIM and DMARC for its domain. For the global SMTP, the operator does the same for `NOCT_SMTP_FROM_EMAIL`.
- **Tests.** `POST .../smtp/test` sends to the caller's own address. It is limited to 5 requests per hour per user.

## Hot configuration (not environment)

Some values come from the environment only at the first installation. After that, they live in the database and can be changed without a restart:
registration mode, default language, audit retention (`PATCH /api/v1/admin/config`), and active modules
(`POST /api/v1/admin/modules/{name}/enable` and `.../disable`, Super Admin only). Changing the variable after the first installation has **no** effect on these.
SMTP, object storage, Turnstile, SSO and the backup destination can be changed from the web as well; see
[Web settings](#web-settings-precedence-secrets-and-operations).

## Minimal examples

**Solo, lean** (the defaults of `.env.example`): `NOCT_DEPLOYMENT_MODE=solo`, `NOCT_SUBDOMAINS_ENABLED=false`, `NOCT_STORAGE_BACKEND=localstorage`, `NOCT_LOCAL_STORAGE_PUBLIC_URL=https://example.com/storage`, no Redis, NATS or moderation variables, `NOCT_MODULES` without `image_moderation`.

**Local development, all in memory** (no external services):

```dotenv
NOCT_POSTGRES_USER=admin
NOCT_POSTGRES_PASSWORD=foo
NOCT_POSTGRES_DB=notturni
NOCT_JWT_SECRET=<openssl rand -base64 48>
NOCT_STORAGE_BACKEND=localstorage
NOCT_SESSION_COOKIE_SECURE=false
```

**Production (K3s)**: in addition to the secrets, set at least `NOCT_INSTANCE_FQDN`, `NOCT_CORS_ORIGINS`/`NOCT_CORS_ORIGIN_REGEX`,
`NOCT_SECRETS_KEY`, `NOCT_NATS_URL`, `NOCT_REDIS_URL`, the `NOCT_S3_*` variables, SMTP, and `NOCT_BACKUP_S3_*` pointing to a
truly external provider.

## Security and GDPR/NIS2

- `NOCT_SECRETS_KEY`: keep a copy outside the cluster and outside the database dumps. It encrypts the TOTP secrets, the Git credentials (tokens and SSH keys) and the secrets saved from the web. Losing it, or changing it, makes those values unreadable. It also keys the hashes of anonymous comment authors used for blocks (changing it stops those blocks from matching). There is no rotation tool: see [Web settings](#web-settings-precedence-secrets-and-operations).
- `NOCT_EXPERIMENTAL_FEATURES`: wiki and docs do not yet have the maturity of the rest of the platform. Enabling them is a deliberate choice of whoever installs the platform.
- `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` and `NOCT_GIT_SYNC_ALLOW_PRIVATE` are development switches: in production they must stay `false`.
- Solo without SMTP: no email verification or reset codes exist; recovery is `noct-ctl user reset-password`, which is audited. Initial passwords of collaborators pass through the admin or the shell: treat them as secrets.
- Solo without moderation: sensitive images are not filtered automatically (see [Image moderation off](#image-moderation-off)). Local storage and the database volume hold personal data: back them up and record the retention in the register of processing activities.
- `NOCT_BACKUP_S3_*`: the backup contains personal data. The external provider must be recorded in the register of processing activities (preferably in the EU). The database dump includes the sealed web secrets and the tenant SMTP rows. Changing the backup destination from the web needs a step-up (password, and the MFA code when MFA is active; see [API.md](API.md#step-up-authentication)). A `super_admin` session without MFA can still enrol a factor, so a stolen session can still redirect the backup.
- Web settings and new processors: a custom SMTP provider (global or tenant), an external S3 storage set from the web, and the Turnstile or SSO accounts are processors. Each needs a data processing agreement, an entry in the register of processing activities, and a privacy notice. Their transfers outside the EU must be assessed. The privacy texts (IT and EN) mention tenant SMTP in the newsletter section only when the fact `tenant_smtp` is true: in `platform` when the newsletter is on and the switch `custom_smtp_allowed` is on or a tenant row is saved; in `solo` only when a blog or user row is saved.
- Personal data in the web settings: the tenant SMTP rows hold the SMTP user name, the `From` address, the host and the port (`newsletter_smtp_user`, `newsletter_smtp_blog`, which also records who configured the row). The GDPR export includes them without the password. Erasing a user deletes their row and the blog rows they configured, even when another editor of the blog relies on them: the blog then falls back to the global SMTP.
- A tenant SMTP server sees the campaign mail and the subscriber addresses of the blog. On `solo`, the confirmation mail goes through it too, so it also sees the confirmation tokens.
- Every change to a web setting is audited (`platform.*_settings_updated`, `_deleted`, `_tested`, `_refused`). The audit payload holds field names and never values.
- The SSRF checks run on save and on test. The runtime mailer resolves the saved host again at each send; a name that resolves to a private address after the check is not blocked for global SMTP. Tenant SMTP pins the address for each job.
- The refresh token travels in a cookie. Over https, keep `NOCT_SESSION_COOKIE_SECURE=true`.
