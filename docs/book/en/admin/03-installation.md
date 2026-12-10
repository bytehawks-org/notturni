# 3. Installation

This chapter explains how to install a Notturni instance. It gives the steps for each supported
method, the checks that show the installation works, and the common first-day tasks. The full
installation guides, with every package and every system file, are in
[docs/INSTALL.md](../../../INSTALL.md). The Helm values are in [docs/HELM.md](../../../HELM.md).

The examples use `example.com` for the domain and `192.168.x.x` for networks. Replace them with your
own values before you run a command.

Read [Architecture](01-architecture.md) and [Deployment modes](02-deployment-modes.md) before you
choose a method. The variables you must set are in [Configuration](04-configuration.md).

## Contents

- [3.1 Choosing a method](#31-choosing-a-method)
- [3.2 Requirements](#32-requirements)
- [3.3 Secrets and the first `.env`](#33-secrets-and-the-first-env)
- [3.4 Method A: compose, solo (lean)](#34-method-a-compose-solo-lean)
- [3.5 Method B: compose, platform](#35-method-b-compose-platform)
- [3.6 Method C: compose on one host, public](#36-method-c-compose-on-one-host-public)
- [3.7 Method D: K3s with the Kustomize manifests](#37-method-d-k3s-with-the-kustomize-manifests)
- [3.8 Method E: Helm chart](#38-method-e-helm-chart)
- [3.9 Method F: virtual machine without containers](#39-method-f-virtual-machine-without-containers)
- [3.10 Verify the installation](#310-verify-the-installation)
- [3.11 First tasks after installation](#311-first-tasks-after-installation)
- [3.12 Removing an installation](#312-removing-an-installation)
- [3.13 Installation problems](#313-installation-problems)

## 3.1 Choosing a method

| Method | Mode | Use it for | Section |
| --- | --- | --- | --- |
| A. Compose, lean | `solo` | Trial, development, a personal site on a laptop or a small server | [3.4](#34-method-a-compose-solo-lean) |
| B. Compose, platform | `platform` | Trial or development of the full platform | [3.5](#35-method-b-compose-platform) |
| C. Compose on one host | either | A small public instance on one server, with your own reverse proxy and TLS | [3.6](#36-method-c-compose-on-one-host-public) |
| D. K3s with Kustomize | `platform` (reference) | Production on one K3s node, expandable to a cluster | [3.7](#37-method-d-k3s-with-the-kustomize-manifests) |
| E. Helm chart | `solo` by default, or `platform` | Kubernetes with values per environment | [3.8](#38-method-e-helm-chart) |
| F. Virtual machine | either | Production without containers, with systemd (Debian, Ubuntu, Rocky, AlmaLinux) | [3.9](#39-method-f-virtual-machine-without-containers) |

The compose files are for development and trials. They publish service ports on the host. Use
methods D, E or F for a production installation, and method C only when you close the extra ports as
described in its section.

## 3.2 Requirements

### 3.2.1 Resources

| Resource | Minimum (trial, solo) | Recommended (platform) |
| --- | --- | --- |
| CPU and RAM | 2 vCPU, 2 GB | 4 vCPU, 4 GB (8 GB when the image is built on the host) |
| Disk | 20 GB | 50 GB, with a dedicated data volume |
| Architecture | x86_64 or ARM64 | x86_64 or ARM64 |
| Inbound network | ports 80 and 443 | ports 80 and 443; SSH only from the management network |

The first build of the Rust backend takes several minutes and needs about 4 GB of RAM. A release
build from source needs about 10 GB of disk.

### 3.2.2 External items

| Item | Needed for | Required? |
| --- | --- | --- |
| Domain with `A` or `AAAA` records to the server | All methods | Yes |
| Wildcard record `*.example.com` | Blogs on subdomains (`subdomains.enabled`, platform) | Only with subdomains |
| SMTP server | MFA codes, password reset by email, reader sign-up codes, newsletters, digest | Recommended. In solo it is optional: recovery then uses `noct-ctl user reset-password` |
| DNS provider with an API | Wildcard certificate with DNS-01 (Cloudflare is the default in the manifests) | Only with wildcard certificates |
| External S3 storage | Daily backup copy (`NOCT_BACKUP_S3_*`) | Recommended for production. Use a provider outside the server. |
| Turnstile keys (Cloudflare) | Comment captcha, reader sign-up | Only for those features |

### 3.2.3 Software

| Method | Software on the host |
| --- | --- |
| A, B, C | Podman with `podman compose` (or `podman-compose`), or Docker with the Compose plugin, Git and OpenSSL |
| D, E | A K3s installation (Traefik and `local-path` included), `kubectl`, and for E also Helm 3 (the chart is tested with Helm 3.19.0) |
| F | Debian 12 or 13, Ubuntu 22.04 or 24.04, Rocky Linux or AlmaLinux 9 or 10. PostgreSQL 16 or later, Redis 7 or later, NATS server, Node.js 22 for the frontend |

> **Note:** Check the operating system before you run an OS-specific command. `/etc/os-release` shows
> the name and version of the host.

## 3.3 Secrets and the first `.env`

The backend refuses to start with the placeholder values of `.env.example`. It also refuses a JWT
secret that is too short. Create a `.env` file with random secrets instead of copying the example.

### 3.3.1 Generate the file

From the repository root:

```bash
git clone https://github.com/bytehawks-org/notturni.git && cd notturni
scripts/gen-env.sh                 # creates .env with random secrets; prints the Super Admin password
scripts/gen-env.sh --platform      # the same, plus the S3 and Garage secrets (platform setups)
```

The script does the following:

- It copies `.env.example` to `.env`. It refuses to overwrite an existing file.
- It writes random values for `NOCT_JWT_SECRET` (48 random bytes), `NOCT_SECRETS_KEY` (32 random
  bytes), `NOCT_POSTGRES_PASSWORD`, `NOCT_REVALIDATE_SECRET` and `NOCT_SUPER_ADMIN_PASSWORD`.
- With `--platform`, it also writes `NOCT_S3_ACCESS_KEY_ID`, `NOCT_S3_SECRET_ACCESS_KEY`,
  `NOCT_GARAGE_RPC_SECRET` and `NOCT_GARAGE_ADMIN_TOKEN`, and uncomments their lines.
- It prints the Super Admin password once, on the terminal. The password is also stored in `.env`.
- The file mode is `600`.

Run the script only where the terminal output is not logged (CI logs and shared screen sessions are
not safe places). Copy the Super Admin password to a password manager.

The script does not change the mode. Set `NOCT_DEPLOYMENT_MODE` by hand (see the next section).

### 3.3.2 Edit the values for the installation

Change the variables that depend on your installation:

| Variable | Typical value | Notes |
| --- | --- | --- |
| `NOCT_INSTANCE_FQDN` | `example.com` | Public domain. Base of the links in email and of the federation identifiers. Do not include a port. |
| `NOCT_DEPLOYMENT_MODE` | `solo` or `platform` | See [Deployment modes](02-deployment-modes.md). |
| `NOCT_SUPER_ADMIN_EMAIL` | the administrator's email | Login is by email. |
| `NOCT_SUPER_ADMIN_USERNAME` | `superadmin` (default in the examples) | The username is not used to log in. |
| `NOCT_CORS_ORIGINS` | `https://example.com` | Every origin the frontend is served from. |
| `NOCT_CORS_ORIGIN_REGEX` | `https://([a-z0-9-]+[.])?example[.]com` | For blogs on subdomains. `[.]` works in a systemd `EnvironmentFile` too. |
| `NOCT_SUBDOMAINS_ENABLED` | `true` on platform, `false` on solo | Must match the wildcard DNS and the wildcard certificate. |
| `NOCT_SESSION_COOKIE_SECURE` | `true` with https | `false` only for a trial over http. |
| `NOCT_TRUSTED_PROXIES` | `1` behind one reverse proxy; `0` when clients reach the API directly | Wrong values let clients bypass the per-IP rate limits. See [Architecture, 1.3.2](01-architecture.md#132-trusted-proxies-and-client-addresses). |
| `NOCT_SMTP_HOST`, `NOCT_SMTP_PORT`, `NOCT_SMTP_USER`, `NOCT_SMTP_PASSWORD`, `NOCT_SMTP_FROM_EMAIL` | your SMTP provider | Empty `NOCT_SMTP_HOST` means no email is sent. |
| `NOCT_BACKUP_S3_*` | an external S3 bucket | Empty means the `pg_dump` backup is disabled. |
| `NOCT_MODERATION_SERVICE_URL` | `http://moderation:8100` on platform | Empty means no automatic image classification. |

Keep `.env` out of Git and in a safe place. Do not change `NOCT_SECRETS_KEY` after you save any web
setting. The key is described in [Configuration](04-configuration.md#44-secrets-and-sessions).

> **Warning:** Save a copy of `NOCT_SECRETS_KEY` (and `NOCT_SECRETS_SALT`, if you set it) outside the
> database and outside the server. A database dump holds the encrypted secrets. The key is needed to
> read them.

## 3.4 Method A: compose, solo (lean)

This method starts PostgreSQL, the backend with its inline worker, and the frontend. It uses local
file storage.

### 3.4.1 Prerequisites

Install Podman with the compose provider. On Fedora:

```bash
sudo dnf install podman podman-compose
podman compose version
```

On Debian or Ubuntu, `sudo apt install podman podman-compose`. With Docker, use the Docker Compose
plugin and replace `podman compose` with `docker compose` in every command. The file is the same.

### 3.4.2 Steps

1. Clone the repository and create `.env`:

   ```bash
   git clone https://github.com/bytehawks-org/notturni.git && cd notturni
   scripts/gen-env.sh
   ```

   Note the Super Admin password that the script prints.

2. Check the mode in `.env`. `.env.example` sets the solo values:

   ```text
   NOCT_DEPLOYMENT_MODE=solo
   NOCT_SUBDOMAINS_ENABLED=false
   NOCT_STORAGE_BACKEND=localstorage
   ```

3. Build and start the stack:

   ```bash
   podman compose up -d --build
   ```

   The first build takes several minutes. The backend waits until PostgreSQL is healthy.

4. Check the running services. Only `postgres`, `backend` and `frontend` should be running:

   ```bash
   podman compose ps
   curl -s http://localhost:8000/api/v1/health/ready
   ```

   The `ready` endpoint returns `"status":"ok"` when the database, the cache, the bus and the storage
   are working.

5. Open the frontend at `http://localhost:3000` and sign in with `NOCT_SUPER_ADMIN_EMAIL` and the
   password from step 1. Change that password after the first sign-in.

Service addresses in this method:

| Service | Address |
| --- | --- |
| Frontend (public site, dashboard, administration) | `http://localhost:3000` |
| API and OpenAPI document | `http://localhost:8000/api/v1/openapi.json` |
| Uploaded files (local storage, served by the API) | `http://localhost:8000/storage/...` |

Email is not sent unless SMTP is set. To read the test emails, start MailHog and point the backend to
it:

```bash
# in .env
NOCT_SMTP_HOST=mailhog
NOCT_SMTP_PORT=1025
NOCT_SMTP_USE_TLS=false
```

```bash
podman compose --profile dev-mail up -d
```

MailHog is then at `http://localhost:8025`. Restart the backend after you change `.env`:
`podman compose up -d --force-recreate backend`.

### 3.4.3 Daily commands

```bash
podman compose logs -f backend                                   # API logs
podman compose exec backend noct-ctl migrate status              # migration state
podman compose exec backend noct-ctl settings show               # sections saved from the web (no values)
podman compose exec backend noct-ctl token create --name core-engine   # machine-to-machine token, shown once
podman compose up -d --build backend                             # rebuild after a git pull
podman compose down                                              # stop; data stays in the volumes
podman compose down -v                                           # stop and DELETE all data
```

> **Warning:** `podman compose down -v` deletes the database volume and the local storage volume.

## 3.5 Method B: compose, platform

This method adds Redis, NATS, a separate worker, Garage (S3-compatible storage), the `s3-public`
read proxy and the image moderation service.

### 3.5.1 Steps

1. Create `.env` with the S3 and Garage secrets:

   ```bash
   scripts/gen-env.sh --platform
   ```

2. Set the mode and the storage in `.env`:

   ```text
   NOCT_DEPLOYMENT_MODE=platform
   NOCT_SUBDOMAINS_ENABLED=true
   NOCT_STORAGE_BACKEND=s3
   ```

   The Garage region must match `s3_region` in `garage/garage.toml`. Both are `garage` in the repository.

3. Start the stack with both compose files. Use the `platform` profile and the override file:

   ```bash
   podman compose -f compose.yaml -f compose.platform.yaml --profile platform up -d --build
   ```

   The override file points the backend at Redis (`redis`), NATS (`nats://nats:4222`), Garage and the
   moderation service. Without the override file, the containers start but the backend keeps its solo
   settings.

4. Check the services:

   ```bash
   podman compose -f compose.yaml -f compose.platform.yaml --profile platform ps
   curl -s http://localhost:8000/api/v1/health/ready
   ```

   `garage-bootstrap` runs once, creates the Garage layout, key and buckets, and exits with code `0`.
   That is the expected state. The status is `Exited (0)`, not `Up`.

5. Check the worker log for startup errors:

   ```bash
   podman compose -f compose.yaml -f compose.platform.yaml --profile platform logs -f worker
   ```

The compose file runs the worker as the `worker` service. The API runs without the inline worker when
NATS is set (`NOCT_WORKER_INLINE` is `false`).

> **Note:** Enable image moderation in the admin API (module `image_moderation`). Its URL alone is not
> enough. See [Modules](08-modules.md).

## 3.6 Method C: compose on one host, public

Use this method for a small public instance on one server. It keeps the compose stack and adds a
reverse proxy with TLS on the host. Close all the ports except the proxy.

### 3.6.1 Steps

1. Install the reverse proxy. The example uses Caddy, which gets certificates from Let's Encrypt on its
   own. The Caddy installation steps for each distribution are in
   [INSTALL.md, section 4.9](../../../INSTALL.md#49-reverse-proxy-and-tls).

2. Use this `Caddyfile` for a single domain:

   ```caddyfile
   example.com {
       encode zstd gzip
       header {
           Strict-Transport-Security "max-age=31536000"
           X-Content-Type-Options nosniff
           Referrer-Policy strict-origin-when-cross-origin
       }
       handle /api/* {
           reverse_proxy 127.0.0.1:8000
       }
       handle /storage/* {
           reverse_proxy 127.0.0.1:8000
       }
       handle {
           reverse_proxy 127.0.0.1:3000
       }
   }
   ```

   Keep `/storage/*` only with `NOCT_STORAGE_BACKEND=localstorage`.

3. Set the public values in `.env`:

   | Variable | Value |
   | --- | --- |
   | `NOCT_SESSION_COOKIE_SECURE` | `true` |
   | `NOCT_CORS_ORIGINS` | `https://example.com` |
   | `NOCT_OAUTH_REDIRECT_BASE_URL` | `https://example.com` (or the API origin, if different) |
   | `NOCT_FRONTEND_URL` | `https://example.com` |
   | `NOCT_S3_PUBLIC_URL` | the public URL of the object proxy (platform only) |
   | `NOCT_LOCAL_STORAGE_PUBLIC_URL` | `https://example.com/storage` (solo only) |
   | `NOCT_TRUSTED_PROXIES` | `1` |

4. Pass the public site URL to the frontend. In `compose.yaml`, under the `frontend` service, add these
   variables. The frontend reads them at runtime, so no rebuild is needed:

   ```text
   NOCT_SITE_URL=https://example.com
   NOCT_SITE_NAME=Example Site
   ```

   Remove the `NEXT_PUBLIC_*` build arguments of the frontend. They are meant for `localhost`.

5. Close the extra ports. Remove each `ports:` entry, or bind it to `127.0.0.1`, for the services that
   are not public: `postgres`, `redis`, `nats`, `garage`, `s3-public`, `mailhog`, `smtp-relay` and
   `moderation`. The `backend` service already publishes port `8000` on `127.0.0.1` only. Bind the
   `frontend` service to the loopback address as well:

   ```text
   frontend:  "127.0.0.1:3000:3000"
   ```

   The API takes the client address from `X-Forwarded-For` when `NOCT_TRUSTED_PROXIES=1`. A client
   that can reach port 8000 directly can send its own header and bypass the per-IP limits. That is why
   the port must be on the loopback address only.

6. Use real SMTP instead of MailHog. Set `NOCT_SMTP_HOST`, `NOCT_SMTP_PORT`, the credentials and
   `NOCT_SMTP_USE_TLS=true`. Port 465 uses implicit TLS. Other ports use STARTTLS. You can also save
   the SMTP settings later in `/admin/impostazioni`.

7. Configure the backup to an external S3 storage (`NOCT_BACKUP_S3_*`). Remove the defaults that point
   to the local Garage. The backup module copies the database and the buckets there.

8. Set the stack to start at boot. With rootless Podman, enable lingering for the user, then generate a
   systemd unit with `podman generate systemd` or a Quadlet file. Run `loginctl enable-linger <user>`
   first.

9. Start the stack, then check the public address:

   ```bash
   curl -s https://example.com/api/v1/health/ready
   ```

For a platform instance on one host, the reverse proxy also needs the subdomain wildcard
(`*.example.com`). A single certificate for the main domain is enough for a solo instance.

> **Warning:** A public instance without a firewall exposes PostgreSQL on port `5432` and Redis on port
> `6379` in the default compose file. Remove those ports before you go live.

## 3.7 Method D: K3s with the Kustomize manifests

The manifests in `k8s/` are the platform reference. They run on a single K3s node first. They use
Traefik (included in K3s), the `local-path` storage class and cert-manager for certificates.

The complete guide is in [INSTALL.md, section 3](../../../INSTALL.md#3-k3s) and the manifest notes are in
[k8s/README.md](../../../../k8s/README.md). The steps below show the order of the work.

### 3.7.1 Prerequisites

- A VM or server with 4 vCPU and 4 GB RAM, root access, ports 80 and 443 open to the internet, and
  port 6443 open only to the management network.
- DNS records `example.com` and `*.example.com` that point to the node.
- A DNS provider with an API for the DNS-01 challenge. The manifests use Cloudflare.
- Container images in a registry (GHCR, through the CI workflow), or built on the node.

### 3.7.2 Steps

1. Install K3s:

   ```bash
   curl -sfL https://get.k3s.io | sh -
   sudo kubectl get nodes                  # the node must be Ready
   mkdir -p ~/.kube && sudo cp /etc/rancher/k3s/k3s.yaml ~/.kube/config && sudo chown $USER ~/.kube/config
   ```

   On Rocky Linux and AlmaLinux with SELinux, the K3s installer offers the `k3s-selinux` package. Open
   the firewall for HTTP, HTTPS and the Kubernetes API, as described in INSTALL.md.

2. Install cert-manager. It is not part of K3s:

   ```bash
   kubectl apply -f https://github.com/cert-manager/cert-manager/releases/download/v1.16.2/cert-manager.yaml
   kubectl -n cert-manager rollout status deploy/cert-manager-webhook
   ```

3. Check the images. `k8s/kustomization.yaml` sets the tag of the backend, frontend and moderation images
   (`0.3.16` in this release). The CI workflow `publish-images` publishes them when a `vX.Y.Z` git tag is
   pushed. The GHCR packages must be readable by the cluster: public, or with an image pull secret.

   To build the images on the node instead, follow INSTALL.md, section 3.4-B.

4. Create the secrets file from the example. It is in `.gitignore`. Do not commit it:

   ```bash
   cd k8s
   cp secret.example.yaml secret.yaml
   ```

   Replace every example value. Generate the values with:

   | Key | Command |
   | --- | --- |
   | `NOCT_JWT_SECRET` | `openssl rand -base64 48` |
   | `NOCT_SECRETS_KEY` | `openssl rand -base64 32` |
   | `NOCT_GARAGE_ADMIN_TOKEN` | `openssl rand -base64 32` |
   | `NOCT_GARAGE_RPC_SECRET` | `openssl rand -hex 32` |
   | `NOCT_S3_SECRET_ACCESS_KEY` | `openssl rand -hex 32` |
   | `NOCT_S3_ACCESS_KEY_ID` | `echo GK$(openssl rand -hex 12)` (copy the same value to `configmap.yaml`) |
   | `NOCT_CLOUDFLARE_API_TOKEN` | A Cloudflare token with the `Zone:DNS:Edit` permission on the zone only |

   The backend does not start with the placeholders.

5. Edit `k8s/configmap.yaml` for your installation: `NOCT_INSTANCE_FQDN`, `NOCT_CORS_ORIGINS`,
   `NOCT_CORS_ORIGIN_REGEX`, `NOCT_OAUTH_REDIRECT_BASE_URL`, `NOCT_S3_PUBLIC_URL`, the `NOCT_SMTP_*`
   values, `NOCT_TURNSTILE_SITE_KEY` (use your own key) and `NOCT_BACKUP_S3_*`.

6. Replace the domain in the manifests. The example domain is `notturni.eu`. Run this to list every place:

   ```bash
   grep -rn notturni.eu k8s/
   ```

   Change it in `ingress.yaml`, `ingressroute.yaml`, `ingressroute-s3.yaml`, `certificate.yaml` and
   `cert-manager-issuer.yaml` (the Let's Encrypt email and the DNS zone).

7. Apply the manifests and wait for the pods:

   ```bash
   kubectl apply -k .
   kubectl -n notturni get pods -w                 # every pod Running; the backend waits for Garage
   kubectl -n notturni get certificate             # READY=True after a few minutes
   curl -s https://example.com/api/v1/health/ready
   ```

   The backend creates the Super Admin at start from `NOCT_SUPER_ADMIN_*` in `secret.yaml`.

The network policy closes all inbound traffic except to the frontend, the backend and `s3-public`, and
only from Traefik in the `kube-system` namespace. Deployments run as non-root.

### 3.7.3 Operations on K3s

| Task | Command |
| --- | --- |
| Logs | `kubectl -n notturni logs deploy/backend -f` and `deploy/worker` |
| Migration state | `kubectl -n notturni exec deploy/backend -- noct-ctl migrate status` |
| Machine-to-machine token | `kubectl -n notturni exec deploy/backend -- noct-ctl token create --name core-engine` |
| Update | Change the tag in `k8s/kustomization.yaml`, then `kubectl apply -k .`. Migrations run at start. |
| More replicas | `kubectl -n notturni scale deploy/backend --replicas=3` (same for `deploy/worker`) |
| Remove the stack | `kubectl delete -k .`. The volume claims stay until you delete them. |

Replacing the storage class: the manifests use `local-path`. Longhorn is the target for a multi-node
cluster. Change `storageClassName` in `postgres.yaml` and `garage.yaml` when you move to it.

## 3.8 Method E: Helm chart

The Helm chart in `helm/notturni/` installs the same stack with values. Its default is the solo profile.
The chart is tested with `helm lint` and `helm template`, and its tests are in
`bins/noct-api/tests/helm_chart.rs`. The solo profile was installed and verified on a real cluster;
the platform profile was not yet (see [HELM.md](../../../HELM.md)).

### 3.8.1 Solo quick start

1. Create the namespace and a Secret that you manage:

   ```bash
   kubectl create namespace notturni
   kubectl -n notturni create secret generic notturni-secrets \
     --from-literal=NOCT_POSTGRES_PASSWORD="$(openssl rand -hex 16)" \
     --from-literal=NOCT_JWT_SECRET="$(openssl rand -base64 48)" \
     --from-literal=NOCT_REVALIDATE_SECRET="$(openssl rand -hex 24)"
   ```

   The chart can generate these values instead. Leave `secrets.existingSecret` empty in that case. The
   chart does not generate `NOCT_SECRETS_KEY`. Add it to your Secret before you save any web setting.

2. Write a values file, `my-solo.yaml`:

   ```yaml
   mode: solo
   ingress:
     host: example.com
   secrets:
     existingSecret: notturni-secrets
   ```

   `ingress.host` is the only required value. Add the SMTP values when you have an SMTP server:

   ```yaml
   smtp:
     host: smtp.example.com
   ```

3. Render, install and check:

   ```bash
   helm lint helm/notturni -f my-solo.yaml
   helm install notturni helm/notturni -n notturni --create-namespace -f my-solo.yaml
   kubectl -n notturni get pods,pvc,ingress
   kubectl -n notturni rollout status deploy/notturni-backend
   ```

4. Create the first Super Admin. Either leave `admin.email` empty and register at
   `https://example.com/` (the first user becomes Super Admin), or set `admin.email` and `admin.username`
   in the values. In the second case, read the generated password from the Secret:

   ```bash
   kubectl -n notturni get secret notturni-secrets \
     -o jsonpath='{.data.NOCT_SUPER_ADMIN_PASSWORD}' | base64 -d; echo
   ```

   With `secrets.existingSecret`, you provide `NOCT_SUPER_ADMIN_PASSWORD` in your own Secret.

### 3.8.2 Platform values

For the platform setup, copy `helm/notturni/ci/platform-values.yaml`, then edit the domain and the email
of the certificate issuer. That file turns on the full stack: Redis, NATS with a worker, Garage with
`s3-public`, moderation, the SMTP relay, wildcard subdomains, cert-manager and network policies. The
values are described in [HELM.md, section 2](../../../HELM.md#2-profiles-solo-and-platform).

Check the file before you install. It contains example values.

### 3.8.3 Chart rules

- The chart refuses more than one backend replica with local storage, and more than one replica without
  NATS. It stops at render time with an error.
- Subdomains need `mode: platform`.
- With local storage, `helm uninstall` keeps the volume claims (`persistence.keepOnUninstall: true`).

### 3.8.4 Installing from the OCI registry

The chart is published to `oci://ghcr.io/bytehawks-org/charts/notturni` (Helm 3.8 or later). A release
installs with `helm install notturni oci://ghcr.io/bytehawks-org/charts/notturni --version <chart version> -n notturni -f my-solo.yaml`.
The chart version of this release is `0.3.16`. The `develop` tags are mutable: pin a version for a reproducible install.

## 3.9 Method F: virtual machine without containers

Use this method when containers are not allowed or not wanted. The services run under systemd. The
complete steps are in INSTALL.md. This section lists the order of the work.

| Step | Debian and Ubuntu | Rocky Linux and AlmaLinux |
| --- | --- | --- |
| Packages | [INSTALL.md 4.1](../../../INSTALL.md#41-base-packages) | [INSTALL.md 5.1](../../../INSTALL.md#51-packages) |
| PostgreSQL 16+, role and database | [4.2](../../../INSTALL.md#42-postgresql) (`CREATE ROLE`, `CREATE DATABASE`) | [5.1](../../../INSTALL.md#51-packages) (`postgresql-setup --initdb`), then 4.2 |
| Redis 7+ on loopback | [4.3](../../../INSTALL.md#43-redis) | [5.1](../../../INSTALL.md#51-packages) |
| NATS JetStream | [4.4](../../../INSTALL.md#44-nats-jetstream) | [5.2](../../../INSTALL.md#52-nats) (with `restorecon`) |
| Service user and directories | [4.5](../../../INSTALL.md#45-service-user-and-directories) | the same |
| Backend binaries | [4.6](../../../INSTALL.md#46-backend-binaries) (build or extract from the image) | [5.3](../../../INSTALL.md#53-binaries-frontend-services) (build from source) |
| Environment file | [4.7](../../../INSTALL.md#47-configuration-and-frontend) | the same |
| Frontend (Node.js 22) | [4.7](../../../INSTALL.md#47-configuration-and-frontend) | [5.3](../../../INSTALL.md#53-binaries-frontend-services) |
| systemd units | [4.8](../../../INSTALL.md#48-systemd-services) | the same |
| Reverse proxy and TLS | [4.9](../../../INSTALL.md#49-reverse-proxy-and-tls) (Caddy) | [5.5](../../../INSTALL.md#55-reverse-proxy) |
| SELinux | not applicable | [5.4](../../../INSTALL.md#54-selinux): keep it enforcing |
| Firewall | [4.11](../../../INSTALL.md#411-firewall-and-hardening) (`ufw`) | [5.6](../../../INSTALL.md#56-firewall) (`firewalld`) |

The order of the work is:

1. Install PostgreSQL, Redis and NATS. Bind Redis and NATS to `127.0.0.1`. PostgreSQL listens on
   `localhost` by default. Do not open port `5432` in the firewall.
2. Create the `notturni` system user, the state directory `/var/lib/notturni` and the configuration
   directory `/etc/notturni`.
3. Build the binaries (`noct-api`, `noct-worker`, `noct-ctl`), or extract them from the image on a host
   with a compatible glibc. Install them in `/usr/local/bin`.
4. Create `/etc/notturni/notturni.env` from `gen-env.sh` output. Set `NOCT_POSTGRES_HOST=127.0.0.1`,
   `NOCT_REDIS_HOST=127.0.0.1`, `NOCT_NATS_URL=nats://127.0.0.1:4222`, `NOCT_BIND_ADDR=127.0.0.1:8000`
   and the public URLs. Make the file readable by `root` and the `notturni` group only (mode `640`).
5. Build the frontend with `npm ci` and `npm run build`. Copy the standalone output to
   `/opt/notturni/frontend`.
6. Create the three systemd units: `noct-api`, `noct-worker` and `notturni-frontend`. Enable and start
   them. The worker must use the same `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY` and database as the API.
7. Put the reverse proxy in front of the services, with `/api/*` and `/storage/*` to port 8000 and the
   rest to port 3000.

Check the first start with the journal:

```bash
journalctl -u noct-api -n 30 --no-pager      # look for the line that says the API listens on 127.0.0.1:8000
curl -s http://127.0.0.1:8000/api/v1/health/ready
```

Migrations and the Super Admin creation run on the first API start. For an update, rebuild or extract
the binaries, copy them, and restart the services. See [Maintenance and upgrades](13-maintenance-and-upgrades.md).

## 3.10 Verify the installation

Run these checks after any method. Replace the domain with your own.

1. **Readiness.** The API reports the four services:

   ```bash
   curl -s https://example.com/api/v1/health/ready
   # {"services":{"bus":{...},"cache":{...},"database":{...},"storage":{...}},"status":"ok"}
   ```

2. **Login.** Login uses the email address. The request body has `email`, not `username`:

   ```bash
   curl -s -c cookies.txt -H 'content-type: application/json' \
     -d '{"email":"admin@example.com","password":"<Super Admin password>"}' \
     https://example.com/api/v1/auth/login
   ```

   The command saves the refresh cookie in `cookies.txt`. Delete the file after the test.

3. **Public configuration.** This endpoint shows the mode and the features that are on:

   ```bash
   curl -s https://example.com/api/v1/config
   ```

4. **Dashboard infrastructure.** Sign in on the site, open `/admin`, and then the overview. The
   services `postgres`, `cache`, `bus` and `storage` must show as `ok`.

   <!-- SCREENSHOT: Administration overview at /admin with the services postgres, cache, bus and storage shown as ok -->
   <!-- ![Administration overview with service status](../../images/en/03-installation-1.png) --> The infrastructure panel in
   `/admin/impostazioni` shows the mode, the subdomains, the bus (`memory` or `nats`), the cache
   (`memory` or `redis`) and the storage.

5. **Full path.** Create a blog, publish a post, and open its public page. Then request a password reset
   and check that the email arrives. If it does not arrive, read the worker log:
   `journalctl -u noct-worker` on a VM, or `podman compose logs worker` on compose.

6. **Monitoring (optional).** Set `NOCT_MONITORING_TOKEN` (at least 32 characters) and restart the API.
   Without the token, the monitor endpoints answer `404`:

   ```bash
   curl -s -H "Authorization: Bearer $NOCT_MONITORING_TOKEN" http://127.0.0.1:8000/api/v1/monitor/status
   ```

   The full set of endpoints and the Zabbix templates are in [Monitoring](12-monitoring.md).

## 3.11 First tasks after installation

Do these tasks in the first session, before you open the instance to users:

1. Change the Super Admin password in the interface. The installer prints a generated password.
2. Enable MFA for the Super Admin account. This needs the `auth_mfa` module to be active.
3. Check the SMTP settings with a test email. The test goes to your own address and is limited to 5
   requests per hour per user.
4. Confirm `NOCT_SECRETS_KEY` is saved outside the server, and that the backup destination is external.
5. Configure the platform settings: registration mode, default language, reserved blog names and the
   audit retention. See [First start](05-first-start.md) and [Admin dashboard](06-admin-dashboard.md).
6. In solo mode, create collaborator accounts with `/admin/utenti/nuovo` if you need them. See
   [Deployment modes, 2.6](02-deployment-modes.md#26-solo-collaborators-and-readers).
7. Check the modules. Enable only what you need. See [Modules](08-modules.md).

## 3.12 Removing an installation

| Method | What to do | What stays |
| --- | --- | --- |
| A, B, C (compose) | `podman compose down` stops the stack. `podman compose down -v` also deletes the volumes. | The volumes stay after `down` without `-v`. |
| D (Kustomize) | `kubectl delete -k k8s/` | The PersistentVolumeClaims and their data stay. Delete them by hand when you no longer need the data. |
| E (Helm) | `helm uninstall notturni -n notturni` | The volume claims stay when `persistence.keepOnUninstall` is `true` (the default). |
| F (VM) | Stop and disable the services, remove the units, the binaries and `/etc/notturni`, and drop the database | Back up the database and the storage first. |

> **Warning:** Removing an installation deletes personal data that the platform holds. Take a final
> backup before you remove a volume or drop a database. See [Backup and restore](11-backup-and-restore.md).

## 3.13 Installation problems

The most common problems are listed here. The full troubleshooting guide is in
[Troubleshooting](16-troubleshooting.md).

| Symptom | Cause | Fix |
| --- | --- | --- |
| The backend exits at start with a message about the example JWT secret | `.env` was copied from `.env.example` | Run `scripts/gen-env.sh`, or set `NOCT_JWT_SECRET` to `openssl rand -base64 48`. |
| The Super Admin is not created | Password missing or too short, or one of the three `NOCT_SUPER_ADMIN_*` variables is empty | Set all three variables and restart the API. |
| Login fails with "username" errors | Login uses the email | Send `email` in the login request. |
| The worker does not start on platform | The override file is missing from the command | Use `-f compose.yaml -f compose.platform.yaml --profile platform`. |
| `garage-bootstrap` shows `Exited (0)` | Normal: it runs once | No action. |
| Pods stay in `ImagePullBackOff` on K3s | The image tag is not published, the GHCR package is private, or the image was not imported | Check the tag and the package visibility, or import the locally built image. |
| The browser does not stay signed in | `NOCT_SESSION_COOKIE_SECURE=true` over http, or the origin is missing from `NOCT_CORS_ORIGINS` | Use https, or set the cookie flag to `false` for a trial over http. |
| Images or avatars do not show | Wrong `NOCT_S3_PUBLIC_URL` or `NOCT_LOCAL_STORAGE_PUBLIC_URL`, or `/storage` is not routed to the API | Fix the public URL and the proxy rule. |

---

Previous: [2. Deployment modes](02-deployment-modes.md) · [Index](../README.md) · [Next: 4. Configuration](04-configuration.md)
