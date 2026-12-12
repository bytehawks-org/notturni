# Parameters: environment variables and Helm values

This page is a map of all the parameters of Notturni, grouped by scope. For each environment variable it shows
where to set it in the Helm chart (`helm/notturni/values.yaml`), whether it is a secret, its default, and whether
the web UI can replace it. The second part lists the Helm values that do not become a variable (images, volumes,
resources, network).

- Full description, examples and caveats of each variable: [CONFIGURATION.md](CONFIGURATION.md).
- Chart behavior and examples: [HELM.md](HELM.md).
- Module of each variable and module dependencies: [MODULES.md](MODULES.md).
- Template for Podman: `.env.example`.

Data as of version **0.3.28**.

## Contents

1. [How to read the tables](#1-how-to-read-the-tables)
2. [Where each source applies](#2-where-each-source-applies)
3. [Environment variables by scope](#3-environment-variables-by-scope)
   - [3.1 Deployment and identity](#31-deployment-and-identity)
   - [3.2 Modules](#32-modules)
   - [3.3 Secrets, sessions and first Super Admin](#33-secrets-sessions-and-first-super-admin)
   - [3.4 Network, URLs and CORS](#34-network-urls-and-cors)
   - [3.5 Database](#35-database)
   - [3.6 Bus, worker and cache](#36-bus-worker-and-cache)
   - [3.7 Object storage](#37-object-storage)
   - [3.8 Backup and audit](#38-backup-and-audit)
   - [3.9 Email](#39-email)
   - [3.10 Image moderation and captcha](#310-image-moderation-and-captcha)
   - [3.11 External identity providers](#311-external-identity-providers)
   - [3.12 Personal domains](#312-personal-domains)
   - [3.13 Federation and directory](#313-federation-and-directory)
   - [3.14 Content modules](#314-content-modules)
   - [3.15 Monitoring and telemetry](#315-monitoring-and-telemetry)
   - [3.16 Infrastructure helpers and tests](#316-infrastructure-helpers-and-tests)
4. [Helm values without a variable](#4-helm-values-without-a-variable)
5. [Minimal sets per profile](#5-minimal-sets-per-profile)
6. [How to update this page](#6-how-to-update-this-page)

## 1. How to read the tables

| Column | Values |
| --- | --- |
| **Helm** | `key.path` = value in `values.yaml` that the chart turns into the variable. **Secret** = key of the chart Secret or of `secrets.existingSecret`. **derived** = the chart computes it from other values (shown in the notes). **extraEnv** = not mapped: set it with `backend.extraEnv` / `frontend.extraEnv`, or with `secrets.extra` (read by backend and worker). **—** = not used on Kubernetes. |
| **S** | 🔒 = secret: never in git, never in logs, never in `values.yaml`. |
| **Web** | ✅ = the Super Admin can replace it from `/admin/impostazioni` (the saved row wins over the environment); 🔒 = fixed by the environment, read-only in the panel. Empty = environment only. |
| **Req.** | ✅ = required; ◐ = required in some cases (see notes); empty = optional. |

## 2. Where each source applies

```mermaid
flowchart LR
  V["values.yaml"] -->|helm template| CM["ConfigMap<br/>notturni-config"]
  V -->|generated / existingSecret| S["Secret"]
  V -->|extraEnv| E["env of the pod"]
  CM --> B["backend"] & W["worker"] & F["frontend"]
  S --> B & W
  S -->|NOCT_REVALIDATE_SECRET only| F
  E --> B & F
  ENV[".env (Podman)"] -->|compose.yaml| B & W & F
  B --> DB[("noct_modules,<br/>instance_settings")]
  UI["web UI /admin"] --> DB
```

Precedence at runtime:

| Parameter type | Order (the last one wins) |
| --- | --- |
| Most variables | default in the code → environment |
| Web-editable groups (SMTP, S3, captcha, SSO, backup S3) | environment → saved web row (the whole group, no merge) |
| Initial platform values (`NOCT_REGISTRATION_MODE`, `NOCT_DEFAULT_LOCALE`, `NOCT_MODULES`) | environment at the first start → web UI afterwards |
| Optional modules fixed by the operator | web UI → `NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED` at every start |
| Audit retention | panel → `NOCT_AUDIT_*_RETENTION_DAYS` when set (read-only in the panel) |

## 3. Environment variables by scope

### 3.1 Deployment and identity

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_DEPLOYMENT_MODE` | `mode` | | `platform` (code); `solo` (chart, `.env.example`) | | | `solo` or `platform`. Read by backend, worker and frontend. |
| `NOCT_INSTANCE_FQDN` | `ingress.host` | | `notturni.eu` | | ✅ (Helm) | Public domain: links in emails, federation identity. |
| `NOCT_SITE_NAME` | `site.name` | | `Notturni` | | | Display name. |
| `NOCT_SITE_SLUG` | `site.slug` | | `notturni` | | | Namespace of the storage paths. |
| `NOCT_SITE_URL` | derived (`ingress.host` + TLS) | | `https://$NOCT_INSTANCE_FQDN` in production | | | Public base URL of the frontend. |
| `NOCT_APP_ENV` | derived (`production`) | | — | | | Frontend label. |
| `NOCT_SUBDOMAINS_ENABLED` | `subdomains.enabled` | | `true` (code); `false` (chart) | | | `true` needs `mode=platform` and a wildcard certificate. |
| `NOCT_EXPERIMENTAL_FEATURES` | `site.experimentalFeatures` | | empty | | | `wiki`, `docs`. |
| `NOCT_REGISTRATION_MODE` | extraEnv | | `open` | ✅ | | Initial value only. `open`, `invite`, `closed`. |
| `NOCT_DEFAULT_LOCALE` | extraEnv | | `it` | ✅ | | Initial value only. |
| `NOCT_DEFAULT_INTERESTS` | extraEnv | | 16 entries | ✅ | | JSON; `interests` module. |

### 3.2 Modules

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_MODULES` | `modules` (list) | | `default_enabled` modules | ✅ | | First install only. The chart adds `image_moderation` only with `moderation.enabled=true`. |
| `NOCT_MODULES_ENABLED` | `modulesEnabled` (list) | | empty | 🔒 | | Always on, locked; dependencies follow. |
| `NOCT_MODULES_DISABLED` | `modulesDisabled` (list) | | empty | 🔒 | | Always off, locked; dependents follow. A conflict stops the start. |

See [MODULES.md](MODULES.md#4-dependencies) for the dependency closure.

### 3.3 Secrets, sessions and first Super Admin

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_JWT_SECRET` | Secret (generated) | 🔒 | — | | ✅ | At least 32 random bytes. |
| `NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES` | extraEnv | | `15` | | | |
| `NOCT_JWT_REFRESH_TOKEN_TTL_DAYS` | extraEnv | | `30` | | | |
| `NOCT_SECRETS_KEY` | Secret (`secrets.extra` / existingSecret) | 🔒 | derived from the JWT secret | | ◐ | Required to save web settings and by `federation`. Keep a copy outside the cluster. |
| `NOCT_SECRETS_SALT` | Secret | 🔒 | — | | | Only with `NOCT_SECRETS_KEY`. |
| `NOCT_REVALIDATE_SECRET` | Secret (generated) | 🔒 | — | | ✅ (Helm) | Shared by backend and frontend (cache revalidation). |
| `NOCT_SESSION_COOKIE_SECURE` | derived (`ingress.tls.enabled`) | | `true` | | | `false` only over http in development. |
| `NOCT_SESSION_COOKIE_SAMESITE` | derived (`lax`) | | `lax` | | | |
| `NOCT_SESSION_COOKIE_DOMAIN` | derived (`.<host>` with `subdomains.enabled`) | | — | | | |
| `NOCT_MFA_DISABLE_REQUIRES_CODE` | extraEnv | | `true` | | | `auth_mfa`. |
| `NOCT_SUPER_ADMIN_USERNAME` | `admin.username` | | — | | | Written only when `admin.email` is set. |
| `NOCT_SUPER_ADMIN_EMAIL` | `admin.email` | | — | | | Empty = no account at start (solo: first-run wizard). |
| `NOCT_SUPER_ADMIN_PASSWORD` | Secret (generated) | 🔒 | — | | | |

### 3.4 Network, URLs and CORS

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_BIND_ADDR` | — | | `0.0.0.0:8000` | | | |
| `NOCT_TRUSTED_PROXIES` | `site.trustedProxies` | | `1` | | | Number of proxies in front of the API. |
| `NOCT_TRUSTED_PROXY_CIDRS` | `site.trustedProxyCidrs` | | private networks | | | Peers allowed to send `X-Forwarded-For`. |
| `NOCT_CORS_ORIGINS` | derived (site URL) | | `http://localhost:3000` | | | |
| `NOCT_CORS_ORIGIN_REGEX` | derived (with `subdomains.enabled`) | | — | | | |
| `NOCT_FRONTEND_REVALIDATE_URL` | derived (frontend Service) | | — | | | |
| `NOCT_BACKEND_INTERNAL_URL` | derived (backend Service) | | `NEXT_PUBLIC_API_URL` | | | Frontend SSR → backend. |
| `NOCT_API_PUBLIC_URL` | — (same host) | | site URL | | | |
| `NEXT_PUBLIC_API_URL`, `NEXT_PUBLIC_SITE_URL` | — (build time) | | empty | | | Frontend build fallbacks. |

### 3.5 Database

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_DATABASE_URL` | — | 🔒 | — | | ◐ | Or the `NOCT_POSTGRES_*` group. |
| `NOCT_POSTGRES_HOST` | derived (bundled Service) or `postgres.external.host` | | `localhost` | | | |
| `NOCT_POSTGRES_PORT` | `postgres.external.port` | | `5432` | | | |
| `NOCT_POSTGRES_USER` | `postgres.user` | | — | | ✅ | |
| `NOCT_POSTGRES_DB` | `postgres.database` | | — | | ✅ | |
| `NOCT_POSTGRES_PASSWORD` | Secret (generated) | 🔒 | empty | | ✅ (Helm) | |
| `NOCT_AUTO_MIGRATE` | derived (`false` on the worker) | | `true` | | | The API migrates at start under an advisory lock. |

### 3.6 Bus, worker and cache

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_NATS_URL` | derived (`nats.enabled`) | | — (in-memory bus) | | | Absent when NATS is off. |
| `NOCT_NATS_PREFIX` | extraEnv | | `noct` | | | |
| `NOCT_WORKER_INLINE` | derived | | `true` without NATS | | | Platform: separate worker Deployment. |
| `NOCT_REDIS_HOST`, `NOCT_REDIS_PORT` | derived (`redis.enabled`) | | — (in-memory cache) | | | |
| `NOCT_REDIS_URL`, `NOCT_REDIS_DB` | extraEnv | | — / `0` | | | Alternative to host and port. |

### 3.7 Object storage

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_STORAGE_BACKEND` | `storage.type` (`local` → `localstorage`) | | `localstorage` | ✅ (S3 only) | | |
| `NOCT_LOCAL_STORAGE_BASE_PATH` | `storage.local.basePath` | | `./data/storage` | | | |
| `NOCT_LOCAL_STORAGE_PUBLIC_URL` | `storage.local.publicUrl` | | `<site>/storage` | | | |
| `NOCT_S3_ENDPOINT_URL` | `storage.s3.endpointUrl` (Garage: derived) | | — | ✅ | ◐ | Required with `s3`. Never hard-coded. |
| `NOCT_S3_PUBLIC_URL` | `storage.s3.publicUrl` | | — | ✅ | ◐ | |
| `NOCT_S3_REGION` | `storage.s3.region` | | — | ✅ | | |
| `NOCT_S3_ACCESS_KEY_ID`, `NOCT_S3_SECRET_ACCESS_KEY` | Secret (generated with Garage) | 🔒 | — (AWS default chain) | ✅ | | Both set = static keys; both absent = IAM role. |
| `NOCT_S3_BUCKET_AVATARS` | `storage.s3.buckets.avatars` | | `avatars` | ✅ | | |
| `NOCT_S3_BUCKET_CONTENT` | `storage.s3.buckets.content` | | `notturni-content` | ✅ | | |
| `NOCT_S3_BUCKET_AUDIT` | `storage.s3.buckets.audit` | | `notturni-audit` | ✅ | | |
| `NOCT_S3_PUBLIC_ACCESS` | — | | `website` | | | Compose only. |
| `NOCT_GARAGE_RPC_SECRET`, `NOCT_GARAGE_ADMIN_TOKEN` | Secret (generated) | 🔒 | — | | ◐ | With `storage.s3.garage.enabled`. |
| `NOCT_GARAGE_ADMIN_URL` | derived | | `http://garage:3903` | | | `noct-ctl garage-bootstrap`. |
| `NOCT_GARAGE_NODE_CAPACITY_BYTES` | — | | `1073741824` | | | |
| `NOCT_GARAGE_WEB_UPSTREAM` | derived | | `garage:3902` | | | `s3-public` proxy. |

### 3.8 Backup and audit

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_BACKUP_S3_BUCKET` | `backup.s3.bucket` | | — (job inactive) | ✅ | | `backup` module. |
| `NOCT_BACKUP_S3_ENDPOINT_URL` | `backup.s3.endpointUrl` | | — | ✅ | | |
| `NOCT_BACKUP_S3_REGION` | `backup.s3.region` | | — | ✅ | | |
| `NOCT_BACKUP_S3_ACCESS_KEY_ID`, `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | Secret | 🔒 | — | ✅ | | |
| `NOCT_AUDIT_ARCHIVE_ENABLED` | extraEnv | | `true` | | | |
| `NOCT_AUDIT_RETENTION_DAYS` | `site.auditRetentionDays` | | panel (35) | 🔒 | | `0` in values = not set. |
| `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS` | `site.auditArchiveRetentionDays` | | panel (365) | 🔒 | | |

### 3.9 Email

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_SMTP_HOST` | `smtp.host` (relay: derived) | | — (no email) | ✅ | | |
| `NOCT_SMTP_PORT` | `smtp.port` | | `587` | ✅ | | |
| `NOCT_SMTP_USE_TLS` | `smtp.useTls` | | `true` | ✅ | | |
| `NOCT_SMTP_FROM_EMAIL` | `smtp.fromEmail` | | `no-reply@notturni.eu` | ✅ | | |
| `NOCT_SMTP_USER`, `NOCT_SMTP_PASSWORD` | Secret | 🔒 | — | ✅ | | |
| `NOCT_SMTP_RELAY_HOST` | `smtp.relay.host` | | — (direct delivery) | | | With `smtp.relay.enabled`. |
| `NOCT_SMTP_RELAY_USERNAME`, `NOCT_SMTP_RELAY_PASSWORD` | Secret | 🔒 | — | | | |
| `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` | `secrets.extra` | | `false` | | | Development only (`newsletter`). |

### 3.10 Image moderation and captcha

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_MODERATION_SERVICE_URL` | derived (`moderation.enabled`) | | — (no classification) | | | `image_moderation`. |
| `NOCT_TURNSTILE_SITE_KEY` | `site.turnstileSiteKey` | | — | ✅ | | Public key. |
| `NOCT_TURNSTILE_SECRET_KEY` | Secret | 🔒 | — | ✅ | | |
| `NOCT_TURNSTILE_VERIFY_URL` | extraEnv | | Cloudflare endpoint | | | Tests only. |

### 3.11 External identity providers

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_OAUTH_REDIRECT_BASE_URL` | derived (site URL) | | `http://localhost:8000` | | | `auth_sso`. |
| `NOCT_FRONTEND_URL` | extraEnv | | `http://localhost:3000` | | | |
| `NOCT_OAUTH_{GOOGLE,MICROSOFT,GITHUB,LINKEDIN}_CLIENT_ID` | Secret | | empty | ✅ | | Empty = provider not offered. |
| `NOCT_OAUTH_{GOOGLE,MICROSOFT,GITHUB,LINKEDIN}_CLIENT_SECRET` | Secret | 🔒 | empty | ✅ | | |
| `NOCT_OAUTH_ENDPOINT_BASE` | — | | empty | | | Tests only. |

### 3.12 Personal domains

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_DNS_SERVER` | `federation.dnsServer` | | system resolver | | | Also used by `federation`. |
| `NOCT_DNS_TIMEOUT_MS` | extraEnv | | `5000` | | | |
| `NOCT_CUSTOM_DOMAINS_K8S_ENABLED` | `customDomains.ingress.enabled` | | `false` | | | Ingress/TLS reconciler (platform). |
| `NOCT_CUSTOM_DOMAINS_K8S_CLUSTER_ISSUER` | `customDomains.ingress.clusterIssuer` | | `letsencrypt-prod` | | | |
| `NOCT_CUSTOM_DOMAINS_K8S_NAMESPACE`, `_INGRESS_CLASS`, `_SERVICE`, `_SERVICE_PORT`, `_API_SERVICE`, `_API_SERVICE_PORT`, `_MIDDLEWARES` | derived | | see CONFIGURATION | | | |
| `NOCT_CUSTOM_DOMAINS_APEX_IPV4`, `NOCT_CUSTOM_DOMAINS_APEX_IPV6` | `customDomains.apexIpv4`, `customDomains.apexIpv6` | | — | | | A/AAAA shown to owners of apex domains. |

### 3.13 Federation and directory

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_FEDERATION_ALLOW_PRIVATE` | extraEnv | | `false` | | | Development only. |
| `NOCT_FEDERATION_MAX_FANOUT` | `federation.maxFanout` | | `25` | | | Platform only. |
| `NOCT_FEDERATION_MAX_LINKS` | `federation.limits.maxLinks` | | `10` | | | Platform only. |
| `NOCT_FEDERATION_MAX_PLATFORM_LINKS` | `federation.limits.maxPlatformLinks` | | `5` | | | Platform only. |
| `NOCT_FEDERATION_MAX_SOLO_LINKS` | `federation.limits.maxSoloLinks` | | `5` | | | Platform only. |
| `NOCT_FEDERATION_MAX_JOINS` | `federation.limits.maxJoins` | | `5` | | | |
| `NOCT_DIRECTORY_URL` | `federation.directory.url` | | `https://directory.notturni.eu` | | | Empty string = no directory. |
| `NOCT_DIRECTORY_REGISTER` | `federation.directory.register` | | `false` | | | Platform only. |
| `NOCT_DIRECTORY_DESCRIPTION` | `federation.directory.description` | | empty | | | |
| `NOCT_DIRECTORY_LANGUAGES` | `federation.directory.languages` | | empty | | | |
| `NOCT_DIRECTORY_AUTHORITY_KEY` | `federation.directory.authorityKey` | | empty | | | Key pin. |
| `NOCT_DIRECTORY_MAX_PER_DOMAIN` | `federation.directory.maxPerDomain` | | `5` | | | `directory` module. |

### 3.14 Content modules

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` | extraEnv | | `false` | | | Development only. |
| `NOCT_GIT_SYNC_ALLOW_PRIVATE` | extraEnv | | `false` | | | Development only. |
| `NOCT_GIT_SYNC_GIT_BIN`, `_SSH_BIN`, `_KEYSCAN_BIN` | extraEnv | | `git`, `ssh`, `ssh-keyscan` | | | |
| `NOCT_IMPORT_ALLOW_PRIVATE` | extraEnv | | `false` | | | Development only. |
| `NOCT_IMPORT_MAX_MEDIA` | extraEnv | | `500` | | | |
| `NOCT_EXPORT_MAX_MEDIA_BYTES` | extraEnv | | `268435456` | | | |
| `NOCT_EXPORT_RETENTION_DAYS` | extraEnv | | `7` | | | |

`extraEnv` reaches only the backend. In platform mode the jobs of `git_sync`, `import` and `export` run in the
worker: put these variables in `secrets.extra`, which backend and worker both read.

### 3.15 Monitoring and telemetry

| Variable | Helm | S | Default | Web | Req. | Notes |
| --- | --- | :-: | --- | :-: | :-: | --- |
| `NOCT_MONITORING_TOKEN` | `monitoring.tokenFrom.{name,key}` | 🔒 | unset (monitoring off) | | | Bearer token of `/api/v1/monitor/*` and worker `/metrics`. |
| `NOCT_MONITORING_ALLOWED_CIDRS` | extraEnv | | unset | | | Allowed client networks. |
| `NOCT_WORKER_METRICS_ADDR` | derived (`0.0.0.0:9464` on the worker) | | unset | | | |
| `NOCT_LOG_FORMAT` | extraEnv / `secrets.extra` | | `text` | | | `json` for log shippers. |
| `NOCT_OTEL_ENDPOINT` | extraEnv / `secrets.extra` | | unset (no traces) | | | OTLP gRPC. |
| `NOCT_OTEL_SERVICE_NAME` | extraEnv | | `noct-api` / `noct-worker` | | | Do not put it in `secrets.extra`: both processes would share the name. |
| `NOCT_OTEL_SAMPLE_RATIO` | extraEnv / `secrets.extra` | | `0.1` | | | |
| `NOCT_GRAFANA_ADMIN_PASSWORD` | — | 🔒 | — | | ◐ | Compose `observability` profile only. |

Setup of the external tools: [MONITORING_STACK.md](MONITORING_STACK.md).

### 3.16 Infrastructure helpers and tests

| Variable | Helm | S | Default | Notes |
| --- | --- | :-: | --- | --- |
| `NOCT_CLOUDFLARE_API_TOKEN` | Secret | 🔒 | — | cert-manager DNS-01 (`ingress.tls.certManager.createIssuer`). Not read by the backend. |
| `NOCT_TEST_DATABASE_URL`, `NOCT_TEST_REDIS_URL`, `NOCT_TEST_NATS_URL`, `NOCT_TEST_S3_ENDPOINT` | — | | — | `cargo test`. |
| `NOCT_HELM_BIN` | — | | `helm` | Chart tests. |

## 4. Helm values without a variable

| Scope | Key | Default | Purpose |
| --- | --- | --- | --- |
| Naming | `nameOverride`, `fullnameOverride` | empty | Resource names. |
| Images | `image.pullPolicy`, `image.imagePullSecrets` | `IfNotPresent`, `[]` | |
| Images | `image.{backend,frontend,moderation}.repository` / `.tag` | `ghcr.io/bytehawks-org/notturni-*`, tag = `appVersion` | Multi-arch tags. |
| Images | `image.{postgres,redis,nats,garage,s3Public,smtpRelay}` | pinned tags | Bundled components. |
| Ingress | `ingress.enabled`, `ingress.className` | `true`, `traefik` | |
| Ingress | `ingress.aliases` | `[]` | 301 to `ingress.host` (Traefik). |
| Ingress | `ingress.annotations` | `{}` | |
| TLS | `ingress.tls.enabled`, `ingress.tls.secretName` | `true`, `<release>-tls` | |
| TLS | `ingress.tls.certManager.enabled`, `.issuerRef.{name,kind}` | `false`, `letsencrypt-prod` / `ClusterIssuer` | |
| TLS | `ingress.tls.certManager.createIssuer.{enabled,email,server}` | `false` | Namespaced Issuer with Cloudflare DNS-01. |
| Ingress | `ingress.traefik.securityHeaders` | `true` | HSTS, nosniff, frame options Middleware. |
| Storage | `storage.s3.garage.enabled`, `.publicHost` | `false`, `s3.<host>` | Bundled Garage and public read proxy. |
| Components | `redis.enabled`, `nats.enabled`, `moderation.enabled`, `smtp.relay.enabled` | `false` | Platform switches. |
| Persistence | `persistence.keepOnUninstall` | `true` | `helm.sh/resource-policy: keep`. |
| Persistence | `persistence.postgres.{size,storageClass,existingClaim,accessMode}` | `5Gi`, cluster default, —, `ReadWriteOnce` | |
| Persistence | `persistence.storage.{size,storageClass,existingClaim,accessMode}` | `10Gi` | Local storage. |
| Persistence | `persistence.nats.{size,storageClass}` | `2Gi` | |
| Persistence | `persistence.garage.{metaSize,dataSize,storageClass}` | `1Gi`, `10Gi` | |
| Secrets | `secrets.existingSecret` | empty (chart Secret) | Recommended with GitOps. |
| Secrets | `secrets.extra` | `{}` | Extra keys of the chart Secret. |
| Workloads | `backend.replicaCount` | `1` | More than 1 needs `storage.type=s3` and `nats.enabled=true`. |
| Workloads | `backend.resources`, `.nodeSelector`, `.tolerations`, `.affinity`, `.extraEnv` | see `values.yaml` | |
| Workloads | `frontend.replicaCount`, `.resources`, `.nodeSelector`, `.tolerations`, `.affinity`, `.extraEnv` | `1` | |
| Workloads | `worker.replicaCount`, `worker.resources` | `1` | Only with `nats.enabled`. |
| Workloads | `postgresPod.resources` | memory limit `1Gi` | No CPU limit. |
| Network | `networkPolicy.enabled`, `.ingressControllerNamespace` | `false`, `kube-system` | |
| Monitoring | `monitoring.publicPath`, `monitoring.allowedCIDRs` | `false`, `[]` | Traefik route with `ipAllowList` for `/api/v1/monitor`. |
| Monitoring | `observability.podMonitor.{enabled,interval,labels}` | `false`, `30s`, `{}` | Prometheus Operator PodMonitor. |

The JSON schema is `helm/notturni/values.schema.json`; the render-time rules are in [HELM.md](HELM.md) and
`helm/notturni/templates/_helpers.tpl` (`notturni.validate`).

## 5. Minimal sets per profile

| Profile | Environment (Podman `.env`) | Helm values |
| --- | --- | --- |
| Solo, local storage | `NOCT_DEPLOYMENT_MODE=solo`, `NOCT_INSTANCE_FQDN`, `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY`, `NOCT_POSTGRES_*`, `NOCT_REVALIDATE_SECRET` | `ingress.host` (everything else has a default) |
| Solo + email | add `NOCT_SMTP_HOST`, `_PORT`, `_USER`, `_PASSWORD`, `_FROM_EMAIL` | `smtp.host`, `smtp.fromEmail`; credentials in the Secret |
| Platform | add `NOCT_NATS_URL`, `NOCT_REDIS_HOST`, `NOCT_STORAGE_BACKEND=s3`, `NOCT_S3_*`, `NOCT_MODERATION_SERVICE_URL`, `NOCT_WORKER_METRICS_ADDR` | `mode: platform`, `nats.enabled`, `redis.enabled`, `storage.type: s3` (+ Garage or external S3), `moderation.enabled` |
| Monitoring | `NOCT_MONITORING_TOKEN` (+ `NOCT_OTEL_ENDPOINT`) | `monitoring.tokenFrom`, `observability.podMonitor.enabled` |

Full examples: [CONFIGURATION.md](CONFIGURATION.md#minimal-examples) and [HELM.md](HELM.md#8-configuration-examples).

## 6. How to update this page

Update it in the same change that adds a variable or a Helm value.

1. Variables read by the code:
   `grep -rhoE '"NOCT_[A-Z0-9_]+"' --include=*.rs crates bins modules | sort -u` and the `env = "..."` keys in the
   `[config]` sections of `module.toml`.
2. Helm mapping: `helm/notturni/templates/configmap.yaml`, `secret.yaml`, and the `env` blocks of `backend.yaml`,
   `worker.yaml`, `frontend.yaml`.
3. Web-editable groups: [CONFIGURATION.md](CONFIGURATION.md#what-can-be-set-from-the-web).
4. Add the full description in [CONFIGURATION.md](CONFIGURATION.md) first; this page holds only the map.
