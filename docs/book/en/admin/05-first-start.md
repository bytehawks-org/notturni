# 5. First start

This chapter covers the first hours of a new instance. It explains how the first Super Admin is
created, what the setup wizard does and does not do, which platform settings to review before you
open the site to users, and which checks show that the instance works. Install the software first
([Installation](03-installation.md)) and set the variables you need ([Configuration](04-configuration.md)).

The examples use `localhost` for a local compose stack. On a public instance, replace it with your
own domain, for example `https://example.com`.

## Contents

- [5.1 Before the first start](#51-before-the-first-start)
- [5.2 Creating the first Super Admin](#52-creating-the-first-super-admin)
- [5.3 Signing in for the first time](#53-signing-in-for-the-first-time)
- [5.4 The setup wizard](#54-the-setup-wizard)
- [5.5 Platform settings to review first](#55-platform-settings-to-review-first)
- [5.6 Reserved names](#56-reserved-names)
- [5.7 Multi-factor authentication for administrators](#57-multi-factor-authentication-for-administrators)
- [5.8 First checks](#58-first-checks)
- [5.9 First-start problems](#59-first-start-problems)
- [5.10 Checklist](#510-checklist)

## 5.1 Before the first start

Decide these values before the first start. Most of them are read only once, when the database is
empty. Changing the variable later does not change the instance.

| Decision | Variable | Read at | Notes |
| --- | --- | --- | --- |
| Deployment mode | `NOCT_DEPLOYMENT_MODE` | Every start | `platform` or `solo`. See [Deployment modes](02-deployment-modes.md). |
| Public host | `NOCT_INSTANCE_FQDN` | Every start | Used for links and cookies. |
| Default interface language | `NOCT_DEFAULT_LOCALE` | First installation only | Default `it`. Later changes are made in **Platform settings**. |
| Registration mode | `NOCT_REGISTRATION_MODE` | First installation only | Default `open`. Later changes are made in **Platform settings**. |
| Module list | `NOCT_MODULES` | First installation only | Default: the `default_enabled` modules of the manifests. See [Modules](08-modules.md). |
| First Super Admin | `NOCT_SUPER_ADMIN_USERNAME`, `NOCT_SUPER_ADMIN_EMAIL`, `NOCT_SUPER_ADMIN_PASSWORD` | Every start, until the account exists | See [5.2](#52-creating-the-first-super-admin). |

The source of each value and its precedence are in [4.1](04-configuration.md#411-sources-and-precedence).
`NOCT_MODULES` seeds the module table only when the table is empty. After that, the table decides the state of each module. The resolution rules are in `crates/noct-core/src/registry.rs`.

Generate the secrets before you start the stack. The `scripts/gen-env.sh` script writes a `.env`
file with mode 600 and prints the Super Admin password once. See [3.3](03-installation.md#33-secrets-and-the-first-env).
Keep the printed password in a password manager.

> **Warning:** `NOCT_SUPER_ADMIN_PASSWORD` must not be the value from `.env.example`. The backend
> refuses it, and the Super Admin is not created.

## 5.2 Creating the first Super Admin

The backend creates the first Super Admin at start, from the three `NOCT_SUPER_ADMIN_*` variables.
No one has to sign in to the database and no one has to run a command.

### 5.2.1 Rules

- **All three variables are required.** If `NOCT_SUPER_ADMIN_USERNAME` or `NOCT_SUPER_ADMIN_EMAIL` is
  missing, nothing is created and no warning is logged. If only the email is set and the password is
  missing, the backend logs the warning `NOCT_SUPER_ADMIN_EMAIL è impostata ma manca NOCT_SUPER_ADMIN_PASSWORD`
  (the password is missing) and does not create the account.
- **The username must follow the username rules.** It has 3 to 32 characters. It can contain lowercase
  letters, digits, `-` and `_`. A hyphen or underscore cannot start or end the name, and two of them
  cannot follow each other. The names `me`, `admin`, `api`, `www`, `root`, `system`, `notturni`,
  `support`, `help`, `moderator`, `moderatore`, `null`, `undefined`, `search` and `users` are refused.
- **The email is normalized.** The backend trims the address and converts it to lowercase before it
  saves it and before it checks for duplicates.
- **The password must be at least 10 characters long.** The limit counts characters, not bytes. The
  maximum is 1024 bytes. The placeholder from `.env.example` is refused.
- **The creation is idempotent.** On each start, the backend checks whether the username or the email
  already belongs to an account. If one does, it does nothing and does not return an error. A restart
  never changes an existing account, even if the password in `.env` is different.
- **Failures do not stop the start.** If a rule fails, the backend logs the error
  `creazione del Super Admin non riuscita` (Super Admin creation failed) and continues. The API then
  starts without a Super Admin. Read the API log to find the reason, correct the variable, and restart the API.

When the account is created, the backend writes the audit event `auth.super_admin_bootstrap` with
the username and the actor `System`. The event appears in the audit register
([6.9](06-admin-dashboard.md#69-audit-register-adminregistro)).

### 5.2.2 Procedure for a Podman compose stack

1. Open `.env` in the repository root. Check that the three variables are set:

   ```bash
   grep -E '^NOCT_SUPER_ADMIN_(USERNAME|EMAIL|PASSWORD)=' .env | sed 's/PASSWORD=.*/PASSWORD=<hidden>/'
   ```

2. Start the stack:

   ```bash
   podman compose up -d --build
   ```

3. Read the API log and look for the line `Super Admin creato da NOCT_SUPER_ADMIN_*` (the
   Super Admin is created from `NOCT_SUPER_ADMIN_*`):

   ```bash
   podman compose logs backend | grep -i "super admin"
   ```

4. If the line does not appear, look for `creazione del Super Admin non riuscita` in the same output.
   Read the error text that follows it, fix the variable in `.env`, and restart the backend:

   ```bash
   podman compose up -d --force-recreate backend
   ```

### 5.2.3 Procedure for Kubernetes and Helm

- **Kustomize manifests.** Set `NOCT_SUPER_ADMIN_USERNAME`, `NOCT_SUPER_ADMIN_EMAIL` and
  `NOCT_SUPER_ADMIN_PASSWORD` in the Secret (`k8s/secret.example.yaml` is the template). The backend
  reads them through `envFrom`. Then check the backend logs with `kubectl logs deploy/backend`.
- **Helm chart.** Set `admin.email` and, if you want a different name, `admin.username` (default
  `superadmin`). The chart adds `NOCT_SUPER_ADMIN_PASSWORD` to the generated Secret `<fullname>-secrets`,
  where `<fullname>` is the release name as rendered by the chart. Read the password with:

  ```bash
  kubectl get secret <fullname>-secrets -o jsonpath='{.data.NOCT_SUPER_ADMIN_PASSWORD}' | base64 -d; echo
  ```

  [docs/HELM.md](../../../HELM.md) describes the naming and the Secret keys.
- **Existing Secret.** With `secrets.existingSecret`, you must provide the key `NOCT_SUPER_ADMIN_PASSWORD`
  yourself. If `admin.email` is set and the key is missing, the backend starts normally, creates no
  Super Admin, and logs a warning. Add the key and restart the backend, or register the first user (see
  [5.3.2](#532-solo-mode-first-registered-account)).

### 5.2.4 Changing the Super Admin later

The bootstrap does not update an account. To change the password of the Super Admin after the first
start, use the web interface when you are signed in, or use the recovery command in
[13. Maintenance and upgrades](13-maintenance-and-upgrades.md) for an account without email access.
Changing `NOCT_SUPER_ADMIN_PASSWORD` in `.env` has no effect on an existing account.

## 5.3 Signing in for the first time

### 5.3.1 Sign-in uses the email address

The login form asks for the **email** and the password. The sign-in page states that the username is never used to
sign in. Use the value of `NOCT_SUPER_ADMIN_EMAIL`. The backend stores addresses in lowercase.

> **Note:** the API endpoint is `POST /api/v1/auth/login`, and it also takes `email`. See
> [docs/API.md](../../../API.md) for the request body.

Open the site at the public URL (`NOCT_SITE_URL` or, in compose, `http://localhost:3000`). Open the sign-in
page, enter the email and the password, and select **Sign in**. After the first sign-in, the dashboard menu shows the
administration entries. The entries that appear depend on your role. The role labels are in
[6.2](06-admin-dashboard.md#62-who-sees-what).

<!-- SCREENSHOT: Login page with the email and password fields, empty, on a fresh instance -->
<!-- ![Login page on a fresh instance](../../images/en/first-start-1.png) -->

### 5.3.2 Solo mode: first registered account

> **Solo mode only.**

In `solo` mode, the first account created on an empty database becomes the Super Admin. The code is in
`crates/noct-auth/src/handlers_impl.rs`. The same transaction creates the primary blog for that account.
After that account exists, registration returns a conflict error (HTTP 409). Other users cannot sign up.

Consequence: if `NOCT_SUPER_ADMIN_*` is set, the Super Admin exists before anyone opens the sign-up page.
The sign-up form then returns the conflict error. Use the bootstrap variables, or leave all three empty
and register the first account yourself. Do not do both.

> **Note:** the `GETTING_STARTED.md` guide describes a sign-up step that works only when the three
> variables are empty. Follow the variables you set in `.env`.

### 5.3.3 Platform mode: no automatic promotion

> **Platform mode only.**

In `platform` mode, a registered account always starts with the role `utente`. Only the bootstrap
variables, a manual change in the database, or an existing Super Admin can give a higher role. Without
`NOCT_SUPER_ADMIN_*`, the first Super Admin must be created by hand. Do not do this on a production
database. Prefer the bootstrap variables, which the backend checks and audits.

## 5.4 The setup wizard

The setup wizard is a form that writes configuration text. It does not change the running instance.

- **Address:** `/admin/setup`.
- **Who can open it:** only a Super Admin. Other users see the error text `Only a Super Admin can open the setup wizard.`
- **Menu entry:** **Setup wizard** appears in the **System** section, in **solo** mode only.
- **Banner:** in solo mode, a Super Admin sees a banner on the administration pages, with the text
  `First run? The setup wizard generates the .env and Helm values for your install.`. The banner has two
  buttons, **Open the wizard** and **Dismiss**. Dismissing stores a flag in the browser local storage
  (key `noct.setupWizardDismissed`). The flag belongs to one browser. Other browsers still show the banner.
- **Platform mode:** the wizard is not in the menu. It is reachable at the same address, and the
  platform settings page links to it under **Infrastructure**.

The wizard never calls the API. Its output is two text blocks, **.env** and **Helm values.yaml**. Each
block has a **Copy** button. The secrets are never requested: every secret is a `<generate>` placeholder
that you replace with your own value, or you keep it in an existing Secret.

<!-- SCREENSHOT: Setup wizard with the Questions card filled in for a platform install, and the generated .env block visible -->
<!-- ![Setup wizard output for a platform install](../../images/en/first-start-2.png) -->

### 5.4.1 Questions

| Question | Options | Default in solo | Default in platform | Effect in the generated output |
| --- | --- | --- | --- | --- |
| **Deployment mode** | `solo`, `platform` | `solo` | `platform` | Sets `NOCT_DEPLOYMENT_MODE`. |
| **Public host (ingress.host)** | Text. Empty uses `example.com` | empty | empty | Sets `NOCT_INSTANCE_FQDN` and the Helm ingress host. |
| **Domain aliases (optional)** | Text, separated by comma, space or newline | empty | empty | Helm only. Each alias redirects permanently to the public host. Works with Traefik. |
| **Storage** | **Local filesystem**, `S3`, `Garage` | Local filesystem | `S3` | Sets `NOCT_STORAGE_BACKEND` and the matching variables. |
| **Cache** | **None (in-memory)**, `Redis` | None | `Redis` | Sets the cache variables. |
| **Email (SMTP)** | **None**, **SMTP host**, **Relay service** | None | SMTP host | Sets the SMTP variables. With **Relay service** the wizard also asks for an upstream host. |
| **Blogs on subdomains** | On or off | Off | On | Sets `NOCT_SUBDOMAINS_ENABLED`. |
| **Image moderation service** | On or off | Off | On | Adds `image_moderation` to `NOCT_MODULES`. |
| **NATS message bus** | On or off | Off | On | With NATS on, sets `NOCT_NATS_URL=nats://nats:4222`. With NATS off, sets an empty `NOCT_NATS_URL` and `NOCT_WORKER_INLINE=true`, so the API runs the worker in the same process. |
| **List this platform in the public directory** | On or off (platform only) | not shown | Off | Sets `NOCT_DIRECTORY_REGISTER`. |
| **Directory description** | Up to 300 characters (platform only, with the opt-in on) | empty | empty | Sets `NOCT_DIRECTORY_DESCRIPTION`. |
| **Directory languages** | Comma separated, up to 10 tags (platform only, with the opt-in on) | empty | empty | Sets `NOCT_DIRECTORY_LANGUAGES`. |

The **Directory** questions appear only in platform mode. The opt-in is off by default, and the
directory receives nothing until you turn it on. The `directory` module and the federation settings are
described in [8. Modules](08-modules.md) and in [15. Federation and directory](15-federation-and-directory.md).

### 5.4.2 Generated `.env`

The **.env** block always contains:

- `NOCT_DEPLOYMENT_MODE`, `NOCT_INSTANCE_FQDN`, `NOCT_SUBDOMAINS_ENABLED`.
- `NOCT_MODULES`, a list of the modules that the wizard enables. The base list, in `frontend/src/lib/setup-wizard.ts`,
  has 21 names: `link_preview`, `gdpr`, `auth_mfa`, `auth_sso`, `pages`, `backup`, `comments`, `discovery`,
  `fragments`, `git_sync`, `graph`, `interests`, `legal`, `newsletter`, `notes`, `publications`, `reports`,
  `taxonomy`, `wiki`, `branding`, `custom_domains`. It adds `image_moderation` when moderation is on.
  The list does not include `federation`, `directory` or `sandbox`.
- The storage variables for the chosen backend. With **Local filesystem**, the output sets
  `NOCT_STORAGE_BACKEND=localstorage` and `NOCT_LOCAL_STORAGE_PUBLIC_URL=https://<host>/storage`.
  With **Garage**, it sets `NOCT_STORAGE_BACKEND=s3` and `NOCT_S3_ENDPOINT_URL=http://garage:3900`.
- The secret placeholders. Replace every `<generate>` before you start the stack.

The **Helm values.yaml** block mirrors the same choices for [docs/HELM.md](../../../HELM.md). The `modules`
key is never written, so the chart uses its own default list.

> **Warning:** the wizard output is a starting point. Read every line before you copy it into `.env`
> or `values.yaml`. A wrong public host breaks sign-in links and cookies.

### 5.4.3 Procedure

1. Sign in as the Super Admin and open `/admin/setup`.
2. Answer each question. For a public instance, enter the public host first, because the other fields
   use it.
3. Click **Copy** on the **.env** block. Paste it into a new `.env` file, or merge it with the existing one.
4. Replace every `<generate>` value. Use a long random value for each secret, for example
   `openssl rand -base64 32`.
5. Copy the **Helm values.yaml** block into your values file if you use the chart.
6. Start the stack or upgrade the chart. The new values apply at the next restart of the process.

The wizard does not validate the generated file against the running instance. Use the checks in
[5.8](#58-first-checks) after each change.

## 5.5 Platform settings to review first

The **Platform settings** page is at `/admin/impostazioni` (in the menu, **Platform settings**, in the
**System** section). Only a Super Admin can open it. Every save is written to the audit register.

Read the page from top to bottom before you open the instance. The table lists the controls that
affect a new instance. The full description of the page, and of the other settings cards, is in
[6.8](06-admin-dashboard.md#68-platform-settings-adminimpostazioni).

| Control | Default | Range or values | What to check on a new instance |
| --- | --- | --- | --- |
| **Deployment mode** | Value of `NOCT_DEPLOYMENT_MODE` | Read only | The page says that `solo` hides user management. Change the mode in the environment, not here. |
| **Default interface language** | `it` | **Italiano**, **English** | Used for visitors and for new accounts. Each user can change it in the profile. |
| **Registration** | `open` (from `NOCT_REGISTRATION_MODE` at first install) | **Open**, **Invite**, **Closed** | **Invite** and **Closed** block new sign-ups with different messages. Invitations are not managed by the platform yet. |
| **SSO providers** | All configured providers | Only providers with a client ID and secret in the environment can be selected | With no selection, all configured providers are active. |
| **Require MFA for admins** | Off | On or off | Turn it on before you invite administrators. See [5.7](#57-multi-factor-authentication-for-administrators). |
| **Reserved space names** | Built-in list only | Free list, shown in chips | Platform mode only. See [5.6](#56-reserved-names). |
| **Image moderation threshold** | `0.80` | Slider from `0.50` to `0.99`, step `0.01` | Shown only when the `image_moderation` module is active. Above the threshold the image is blurred and queued. If the moderation service is down, the upload is accepted (fail open). |
| **Max spaces per user** | `5` | `1` to `100` | Limit on the number of spaces that one user can own. In solo, the primary blog does not count. |
| **Max storage per space (MB)** | No limit (`0`) | `0` or up to `1048576` | `0` means no limit. The value counts the media and the Markdown backups of a space. |
| **Audit log retention (days)** | `35` | `7` to `3650` | Older events are deleted from the database after they are archived, if archiving is enabled. See [6.9](06-admin-dashboard.md#69-audit-register-adminregistro). |
| **Audit archive retention (days)** | `365` | `30` to `3650` | Weekly archive files on storage are deleted past this limit. |
| **Anonymous comments (platform-wide allow)** | Off | On or off | Turns on the option for anonymous comments on every space. Each space still chooses its own policy. |
| **Reader sign-up** | Off | On or off | **Solo mode only.** Needs an SMTP server and a Turnstile captcha. See [9.5](09-storage-and-email.md#95-smtp-configuration). |
| **Footer** | Empty | Four Markdown fields, 5000 characters each | Column 1 and column 2 can be overridden by a space. Column 3 and the bottom bar are set by the platform only. |
| **Verification** | Empty | Email, username and domain lists | **Platform mode only.** Badge rules are in [6.8](06-admin-dashboard.md#68-platform-settings-adminimpostazioni). |
| **User interests** | Default list from `NOCT_DEFAULT_INTERESTS` | Keys and translations | **Platform mode only.** Each user can choose up to 5. |

Two sections are read-only on this page: **Infrastructure** and the deployment mode. Infrastructure is
set through `NOCT_*` variables or Helm values. The only exceptions are the SMTP, storage, Turnstile, SSO
and backup cards, which are saved from the web. Their secrets need `NOCT_SECRETS_KEY`. See
[9. Storage and email](09-storage-and-email.md).

### 5.5.1 Procedure: save the base settings

1. Open `/admin/impostazioni`.
2. Change the controls you need. The **Save** button stays disabled until the form changes.
3. Click **Save**. The toast **Settings saved** appears when the change is stored.
4. If the save fails, read the message above the form. A validation error keeps the other fields unchanged.

## 5.6 Reserved names

Reserved names protect the platform routes and the infrastructure hosts from being used as space
names. Two lists apply, and the rules differ by mode.

### 5.6.1 Built-in names

The built-in list is in `crates/noct-blogs/src/rules.rs`:

- **Infrastructure names** (`INFRASTRUCTURE_SLUGS`): `www`, `mail`, `api`, `admin`, `s3`, `monitor`, `stats`, `status`.
  No one can create a space with these names, in any mode.
- **Platform names** (`RESERVED_BLOG_SLUGS`, used for self-service): `blog`, `www`, `mail`, `journal`,
  `api`, `admin`, `monitor`, `stats`, `status`, `search`, `users`, `s3`.
- **Route names** (`SOLO_ROUTE_COLLISIONS`, in `solo` mode): `admin`, `api`, `archivio`, `bibliografia`, `blogs`,
  `cronologia`, `dashboard`, `forgot-password`, `link`, `login`, `mappa`, `media`, `newsletter`, `p`, `pagina`, `post`,
  `pub`, `register`, `search`, `sitemaps`, `tag`, `u`, `users`, `versioni`, `wiki`, `_next`, `storage`. A solo space cannot use
  one of these names, because the name would hide a site route.

### 5.6.2 Rules for a self-service space

A user who creates a space sees these checks:

- The name has at least 4 characters.
- The name uses only lowercase letters, digits and single hyphens between them. It cannot start or end with a hyphen.
- The name is not in the platform names list, and it is not in the custom list.

### 5.6.3 Rules for a space created by an administrator

An administrator (Super Admin or Administrator) who creates a space for another user from `/admin/blog`, with **Create a space for a user**, can use short and reserved names. The checks are:

- The name uses only lowercase letters, digits and hyphens, in the same form as above.
- The name is at most 63 characters long (the DNS label limit).
- The name is not a route name and not an infrastructure name.

The administrator path does not check the custom reserved list. The code comment warns that this function
must never be used on a self-service path.

### 5.6.4 Custom reserved names

In **Platform settings**, section **Spaces & moderation**, the **Reserved space names** field shows the built-in
names as grey chips. You can add your own names. Type a name, then click **Add**. Click the `×` on a chip to remove it.

- Names are converted to lowercase before they are saved.
- The field accepts any name. The hint says `+ any name ≤ 3 chars`: every name of 3 characters or fewer is reserved,
  even if it is not in the list.
- In **solo** mode, this field is hidden. The backend rejects the list in solo mode.

## 5.7 Multi-factor authentication for administrators

Set **Require MFA for admins** to on to make the administration area depend on a second factor. The database
comment says that an administrator without MFA cannot use the administration area until the factor is active.
The factor is a TOTP app or an email code, from the `auth_mfa` module. The Super Admin always needs the code to disable
MFA. Disabling MFA on the module can also require a valid code, controlled by `NOCT_MFA_DISABLE_REQUIRES_CODE`
(default `true`).

Before you turn the setting on:

1. Sign in with the Super Admin account and enable MFA in your profile.
2. Make sure the `auth_mfa` module is active. See [8. Modules](08-modules.md).
3. Ask each administrator to enable MFA before the next sign-in.

> **Warning:** the `auth_mfa` module is a login gate. Turning it off removes the second factor from every
> sign-in. The API asks for a step-up confirmation before it turns the module off. See
> [6.2](06-admin-dashboard.md#62-who-sees-what) for step-up.

## 5.8 First checks

Run these checks after the first start and after every change to the environment. Each check has a
command, the expected result, and what to do when it fails.

### 5.8.1 Containers and probes

The backend exposes two probes. `GET /api/v1/health` runs `SELECT 1` on PostgreSQL and returns
`{"status": "ok"}`. `GET /api/v1/health/ready` checks every service that the traffic depends on, and returns
503 if one of them is down. The error details go to the log, not to the response. Compose uses the readiness probe.

```bash
curl -fsS http://localhost:8000/api/v1/health
curl -fsS http://localhost:8000/api/v1/health/ready
```

The frontend has a shallow probe that never calls the backend:

```bash
curl -fsS http://localhost:3000/api/health
```

The worker listens on port 9464 in `platform` mode. Its `GET /health` returns 200 while the worker heartbeat
is recent, and 503 otherwise:

```bash
curl -fsS http://localhost:9464/health
```

Check the state of each container:

```bash
podman compose ps
```

A container marked `unhealthy` has a failing probe. Read its log with `podman compose logs <service>`.

### 5.8.2 Public configuration

`GET /api/v1/config` is public (`crates/noct-platform/api.toml`) and reports the flags the frontend uses.

```bash
curl -fsS http://localhost:8000/api/v1/config
```

Check these fields: `deployment_mode`, `registration_mode` and the module flags. If `deployment_mode` is not
the value you set, the API is not reading the variable you edited. Restart the API.

### 5.8.3 Signed-in checks

Sign in as the Super Admin and open these pages in order:

1. **Overview** (`/admin`). The **Services** card shows `ok`, `down` or `not configured` for each service
   that the platform can probe. The **Monitoring** card says `Monitoring endpoints are off` when
   `NOCT_MONITORING_TOKEN` is empty. See [6.1](06-admin-dashboard.md#61-overview-admin).
2. **Platform settings** (`/admin/impostazioni`). The **Infrastructure** card shows the active mode, the
   modules, the storage backend, the message bus and the cache. Check each value against your plan.
3. **Platform settings**, **Outgoing email (SMTP)** card. Send a test message to an address you control. The message must
   arrive. Check the sender domain with SPF, DKIM and DMARC. See [9.5](09-storage-and-email.md#95-smtp-configuration).
4. **Platform settings**, **File storage (S3)** card. Upload one image from a space and open its public URL.
   See [9.3](09-storage-and-email.md#93-object-storage).
5. **Audit register** (`/admin/registro`). The event `auth.super_admin_bootstrap` is listed when the Super
   Admin was created from the variables.

### 5.8.4 Command-line checks

The `noct-ctl` tool checks the manifests and the migrations. The commands are the same in the CI pipeline.
Run them from the repository root on the same version as the running API:

```bash
cargo run --locked -q -p noct-ctl -- validate
cargo run --locked -q -p noct-ctl -- migrate status
cargo run --locked -q -p noct-ctl -- modules
```

- `validate` checks every manifest and the relations between modules, including drift between them.
- `migrate status` lists each migration as applied, to apply, or modified.
- `modules` lists the compiled modules with their state.

Do not run `migrate apply` on a production database during the first start without a backup. See
[13. Maintenance and upgrades](13-maintenance-and-upgrades.md).

## 5.9 First-start problems

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| No Super Admin after the start; log line `creazione del Super Admin non riuscita` | One of the rules in [5.2.1](#521-rules) failed | Read the error after the line. Fix `.env` and restart the backend. |
| Log line `NOCT_SUPER_ADMIN_EMAIL è impostata ma manca NOCT_SUPER_ADMIN_PASSWORD` | Password variable is empty or absent | Set `NOCT_SUPER_ADMIN_PASSWORD` and restart. |
| Sign-in with the username fails | The login field takes the email | Use the email address. |
| Sign-up returns a conflict error (HTTP 409) in solo | The owner already exists | Sign in with the owner account. |
| The admin menu does not show **Platform settings** | The account is not `super_admin` | Check the role in the database or with an existing Super Admin. |
| `/admin/setup` is empty in platform mode | The menu entry is solo only | Type the address directly, or use the link on the platform settings page. |
| Probe `/api/v1/health/ready` returns 503 | A dependency is down | Read the probe body and check PostgreSQL, Redis and NATS. See [12. Monitoring](12-monitoring.md). |
| Mail test fails | SMTP not set, or the host refuses the connection | See [9.5](09-storage-and-email.md#95-smtp-configuration). |
| An uploaded image fails or has no public URL | Storage variables or the public URL are wrong | See [9.3](09-storage-and-email.md#93-object-storage). |

## 5.10 Checklist

Confirm each item before you open the instance to users.

1. `NOCT_DEPLOYMENT_MODE` matches the mode you planned. See [2](02-deployment-modes.md).
2. `NOCT_INSTANCE_FQDN` is the public host. The browser reaches it over HTTPS.
3. The Super Admin signs in with the email address and the password you saved.
4. The Super Admin has MFA enabled, and **Require MFA for admins** is on if you have other administrators.
5. **Default interface language** and **Registration** are set as you planned.
6. **Reserved space names** include the names you do not want to offer.
7. A test email arrives at an external address.
8. An uploaded image opens from its public URL.
9. The health probes return OK, and the Overview shows the services you expect.
10. The modules you need are active, and the modules you do not need are off. See [8. Modules](08-modules.md).
11. Backups are configured. See [11. Backup and restore](11-backup-and-restore.md).
12. The configuration checklist in [4.20](04-configuration.md#420-checklist-before-go-live) is complete.

---

Previous: [4. Configuration](04-configuration.md) · [Index](../README.md) · [Next: 6. Admin dashboard](06-admin-dashboard.md)
