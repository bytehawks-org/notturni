# 10. Security

This chapter explains how Notturni protects accounts, sessions, administrative actions and secrets, and which
settings you control. It covers password and session rules, the rate limits on sign-in and recovery, multi-factor
authentication (MFA), external sign-in (SSO), step-up confirmation for sensitive actions, API tokens, browser
security headers, secret management and the audit trail.

Most limits in this chapter are fixed in the code. You change them only by changing the code. The settings you
control are environment variables, listed in [Configuration](04-configuration.md) and in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md). The HTTP contract of every security endpoint is in
[docs/API.md](../../../API.md).

## Contents

- [10.1 Roles and what they can do](#101-roles-and-what-they-can-do)
- [10.2 Passwords, usernames and email addresses](#102-passwords-usernames-and-email-addresses)
- [10.3 Sessions, tokens and cookies](#103-sessions-tokens-and-cookies)
- [10.4 Rate limits](#104-rate-limits)
- [10.5 Multi-factor authentication](#105-multi-factor-authentication)
- [10.6 External sign-in (SSO)](#106-external-sign-in-sso)
- [10.7 Step-up confirmation](#107-step-up-confirmation)
- [10.8 Protections for the Super Admin account](#108-protections-for-the-super-admin-account)
- [10.9 API tokens](#109-api-tokens)
- [10.10 Browser security: CORS, CSP and headers](#1010-browser-security-cors-csp-and-headers)
- [10.11 Secrets: what they are and how to protect them](#1011-secrets-what-they-are-and-how-to-protect-them)
- [10.12 Monitoring access](#1012-monitoring-access)
- [10.13 Audit trail](#1013-audit-trail)
- [10.14 Security checklist](#1014-security-checklist)

## 10.1 Roles and what they can do

Notturni has platform roles and per-blog roles. The platform roles decide who can open `/admin` and the
administrative API routes. The per-blog roles decide what a person can do inside one space.

| Platform role | Access |
| --- | --- |
| **Super Admin** (`super_admin`) | Everything. Only a Super Admin can enable or disable modules, grant or remove the Super Admin role, and change the settings that need step-up. |
| **Administrator** (`amministratore`) | Most of `/admin`. Operations that the API marks as Super Admin only, or as step-up protected, are refused. |
| **Moderator** (`moderatore`) | The moderation pages. |
| **User** (`utente`) | Their own account and their own spaces. |

The exact menu entries and the permission of each API route are in [6.2](06-admin-dashboard.md#62-who-sees-what).
The routes that need step-up are listed in [10.7](#107-step-up-confirmation).

The `noct-ctl` command creates accounts with role `utente` only. Roles above `utente` are granted from the admin
pages or the API.

## 10.2 Passwords, usernames and email addresses

### 10.2.1 Password rules

- At least **10 characters**. The limit counts Unicode characters, not bytes.
- At most **1024 bytes**. A longer value is refused.
- The placeholder from `.env.example` is refused for the Super Admin bootstrap (see [5.2](05-first-start.md#52-creating-the-first-super-admin)).

The password is stored as a hash. Notturni never stores the clear password, and never writes it to a log or to an
audit entry.

### 10.2.2 Password change and reset

- **Change while signed in** (`POST /api/v1/users/me/password`): the user enters the current password and the new
  one. The change deletes every session of the account.
- **Forgotten password**: the user requests a reset by email. The reset also deletes every session.
- **Recovery without email** (for example solo without SMTP): a server operator runs
  `noct-ctl user reset-password --email <address>`. The command reads the new password from standard input, revokes
  the sessions and writes an audit entry. The password is never a command argument, so it does not reach the shell
  history.

  ```bash
  podman compose exec backend noct-ctl user reset-password --email admin@example.com
  ```

  On a terminal the command prints `Password:` and does not echo the input. Without a terminal, it reads one line
  from standard input. Use `podman compose exec -i` to pipe a line into it.

### 10.2.3 Usernames and email addresses

- **Username**: 3 to 32 characters. Lowercase letters, digits, `-` and `_` only. A hyphen or an underscore cannot start
  or end the name, and two of them cannot follow each other. Reserved names (for example `admin`, `api`, `root`,
  `support`) are refused. The full list is in [5.2.1](05-first-start.md#521-rules).
- **Email**: maximum 255 characters, no spaces or control characters, and a domain with at least two labels. The
  backend stores the address in lowercase.
- **Sign-in uses the email address, not the username.** `POST /api/v1/auth/login` takes `email` and `password`. The
  username is a public identifier only.

## 10.3 Sessions, tokens and cookies

Notturni uses two tokens for a signed-in user.

| Token | Lifetime | Where it lives |
| --- | --- | --- |
| **Access token** (JWT) | 15 minutes (`NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES`) | Memory of the browser tab. The frontend does not store it in `localStorage`. The client sends it as `Authorization: Bearer`. |
| **Refresh token** | 30 days (`NOCT_JWT_REFRESH_TOKEN_TTL_DAYS`) | An `httpOnly` cookie named `noct_refresh_token`, limited to the path `/api/v1/auth`. |

Rules that follow from this design:

- The refresh token is not in the JSON body. JavaScript cannot read it.
- `/api/v1/auth/refresh` and `/api/v1/auth/logout` also require the header `X-CSRF-Token`. Its value equals the
  cookie `noct_csrf_token`, which JavaScript can read. A foreign site cannot read it, so it cannot send the header.
- Each other state-changing request needs the `Authorization` header. A foreign site cannot set this header on a
  cross-site request, so this is a CSRF protection by itself.
- A password change deletes the sessions. Access tokens issued before the change stop working at once, because the
  backend compares the token issue time with the time of the last credential change.

### 10.3.1 Cookie settings

| Variable | Default | Effect |
| --- | --- | --- |
| `NOCT_SESSION_COOKIE_SECURE` | `true` | `Secure` flag on the refresh cookie. Keep `true` on every HTTPS deployment. Use `false` only for local `http`. |
| `NOCT_SESSION_COOKIE_SAMESITE` | `lax` | `SameSite` attribute. |
| `NOCT_SESSION_COOKIE_DOMAIN` | unset | Set it only when the frontend and the API share a parent domain, for example `.notturni.example.com`. |

With `NOCT_SESSION_COOKIE_SECURE=true`, the browser does not send the refresh cookie over plain `http`. A local stack
on `http://localhost` works only with `NOCT_SESSION_COOKIE_SECURE=false`. The development examples in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md#minimal-examples) set it to `false`.

> **Warning:** A deployment without TLS and with `NOCT_SESSION_COOKIE_SECURE=false` sends the refresh cookie in clear
> text. Turn on TLS before you open the site to users.

## 10.4 Rate limits

Rate limits are fixed-window counters. A counter starts at the first request and resets when the window ends. With
Redis the counters are shared by all replicas. Without Redis (solo mode, in-memory cache) each process counts on its
own.

### 10.4.1 Limits per route

The values below come from the code. They are not environment variables.

| Action | Limit | Window | Key |
| --- | --- | --- | --- |
| Sign-in (`POST /api/v1/auth/login`) | 20 attempts | 5 minutes | per client IP |
| Sign-in | 5 attempts | 5 minutes | per email address |
| Password reset request | 20 | 5 minutes | per client IP |
| Password reset request | 5 | 5 minutes | per email address |
| Sign-up | 10 | 10 minutes | per client IP |
| Sign-up | 3 | 10 minutes | per email address |
| Sign-up verification | 20 | 10 minutes | per client IP |
| Sign-up verification | 5 | 10 minutes | per email address and client IP |
| MFA code check | 8 | 5 minutes | per account |
| Step-up (`POST /api/v1/admin/step-up`) | 10 | 5 minutes | per user |
| Step-up | 20 | 5 minutes | per client IP |
| Test SMTP (`POST .../smtp/test`) | 5 | 1 hour | per user |

When a limit is exceeded, the API answers `429 Too Many Requests` with a `Retry-After` header in seconds.

### 10.4.2 What happens when the cache is down

The limiter has two modes, chosen by the caller:

- **Fail open.** The request passes when the cache does not answer. Sign-in, sign-up and reset use this mode, so a
  Redis outage does not stop people from signing in. The rate limit does not apply during the outage.
- **Fail closed.** The request is refused when the cache does not answer. Step-up and the federation endpoints use
  this mode, because they protect sensitive operations.

The backend logs a warning in both cases.

### 10.4.3 Monitor endpoints

The monitoring endpoints have their own throttle (10 failures per client per 60 seconds, 300 failures globally per
60 seconds). See [10.12](#1012-monitoring-access) and [12. Monitoring](12-monitoring.md).

## 10.5 Multi-factor authentication

MFA is the `auth_mfa` module. It is an optional module that you enable in the module list (see
[8. Modules](08-modules.md)). Users turn it on in their own profile.

### 10.5.1 Methods

| Method | How it works | Notes |
| --- | --- | --- |
| **TOTP** (authenticator app) | A 6-digit code, 30-second steps. The secret is generated by the backend and returned as an `otpauth://` URI and as an SVG QR code. | The QR code is generated on the backend. The secret never goes to a third-party service. |
| **Email code** | A 6-digit code, valid for **10 minutes**, sent through the worker and SMTP. | Requires a working global SMTP (see [9. Storage and email](09-storage-and-email.md)). |

The sign-in challenge lasts **5 minutes**. After a correct password, the login answers with an MFA challenge. The
user then enters the code in the same form.

### 10.5.2 Enrolment

1. The user signs in and starts the MFA setup from the dashboard.
2. For TOTP, the backend returns the secret and the QR code. The user adds it to an authenticator app and enters
   the first code. Confirmation (`POST /api/v1/auth/mfa/totp/confirm`) turns MFA on.
3. For email, the backend sends a code to the account address. Confirmation (`POST /api/v1/auth/mfa/email/confirm`)
   turns MFA on with the email method.

A TOTP code that was already used cannot be used again. This is replay protection.

### 10.5.3 Disabling MFA

- `NOCT_MFA_DISABLE_REQUIRES_CODE=true` (default): the user must enter a valid code to disable MFA. A stolen access
  token is not enough to remove the second factor.
- `NOCT_MFA_DISABLE_REQUIRES_CODE=false`: the old behavior. Disabling needs no code. A `super_admin` still needs
  the code.
- An email-method account that calls the disable route without a code receives a new code by email. The route
  answers `202` and waits for the code.

### 10.5.4 MFA for Super Admin accounts

- The first enrolment of a Super Admin needs only the session.
- When MFA is already active, the setup and confirm routes need a step-up token ([10.7](#107-step-up-confirmation)).
- The Super Admin always needs the code to disable MFA. If the account has a method flag but no stored factor, the
  API answers `403` with `step_up_factor_unavailable`.
- A Super Admin without MFA can still enroll a factor with the session alone. See the limits in
  [10.7.3](#1073-known-limits).

### 10.5.5 Lost factor

Notturni issues no recovery codes. A user who loses the second factor cannot sign in with it. Before you require MFA
for administrators, keep a second Super Admin account with a working factor (see [10.8](#108-protections-for-the-super-admin-account)).

## 10.6 External sign-in (SSO)

Sign-in with an external provider is the `auth_sso` module. Providers are Google, Microsoft, GitHub and LinkedIn.
A provider works only when its client ID and client secret are set.

### 10.6.1 Configure a provider

For each provider, set the variables from [docs/CONFIGURATION.md](../../../CONFIGURATION.md#external-identity-providers-auth_sso):

| Provider | Client ID | Client secret |
| --- | --- | --- |
| Google | `NOCT_OAUTH_GOOGLE_CLIENT_ID` | `NOCT_OAUTH_GOOGLE_CLIENT_SECRET` |
| Microsoft | `NOCT_OAUTH_MICROSOFT_CLIENT_ID` | `NOCT_OAUTH_MICROSOFT_CLIENT_SECRET` |
| GitHub | `NOCT_OAUTH_GITHUB_CLIENT_ID` | `NOCT_OAUTH_GITHUB_CLIENT_SECRET` |
| LinkedIn | `NOCT_OAUTH_LINKEDIN_CLIENT_ID` | `NOCT_OAUTH_LINKEDIN_CLIENT_SECRET` |

Two more variables are shared by all providers and stay in the environment:

- `NOCT_OAUTH_REDIRECT_BASE_URL`: the public origin of the API. The redirect URI registered with each provider is
  built from it, for example `https://api.example.com/api/v1/auth/sso/github/callback`. Register exactly this URI in
  each provider console.
- `NOCT_FRONTEND_URL`: the origin of the frontend. The user returns there after sign-in.

The client ID and the client secret can also be saved from the admin settings page (sections `sso_google`,
`sso_microsoft`, `sso_github`, `sso_linkedin`). The secret is then encrypted with `NOCT_SECRETS_KEY`. The redirect
base URL and the frontend URL stay in the environment only.

A provider without credentials answers `503` on its login route.

### 10.6.2 Sign-in flow and account linking

1. The browser opens `GET /api/v1/auth/sso/{provider}/login`. The backend stores a state value in the cookie
   `noct_sso_state` for **10 minutes**, limited to the path `/api/v1/auth/sso`.
2. The provider returns the user to `GET /api/v1/auth/sso/{provider}/callback`. The backend checks the state,
   exchanges the code and reads the user information. Each provider request has a 10-second timeout.
3. The backend applies these rules:
   - No user has this linked identity and no user has this email: a new account is created. The username comes from
     the part of the email before `@`.
   - The linked identity already exists: the user signs in.
   - A user has the same email and **no** MFA: the identity is linked and the user signs in.
   - A user has the same email and **MFA** active: the identity is not linked yet. The user must enter the MFA code
     first. Only then is the link created.
4. The callback always answers with a redirect, never with JSON:
   - Success: `{frontend}/dashboard`.
   - MFA needed: `{frontend}/login?mfa_challenge=...&mfa_method=...`.
   - Error: `{frontend}/login?sso_error=1`.

> **Note:** The API documentation marks the SSO login and callback endpoints as not tested end to end with real
> provider credentials. Test each provider with its real credentials before you rely on it in production. LinkedIn
> may need changes in the user information request.

## 10.7 Step-up confirmation

<!-- SCREENSHOT: Step-up confirmation dialog asking for the password and the second factor -->
<!-- ![Step-up confirmation dialog asking for the password and the second factor](../../images/en/10-security-1.png) -->

A step-up is a short proof that the Super Admin is the person who is signed in now. It is required for the most
sensitive operations, even when the session is valid.

### 10.7.1 How it works

1. Call `POST /api/v1/admin/step-up` with a JSON body:
   - `password`: always required.
   - `code`: required only when the account has MFA. TOTP or email code.
2. The answers are:
   - `200` with `step_up_token` and `expires_in: 300`.
   - `202` with `code_required: true` and the `method`, when MFA is active and the code is missing. With the email
     method the code is also sent. Repeat the call with the code.
   - `400` with `step_up_failed`: wrong password or code. Both cases give the same answer.
   - `403` with `step_up_no_password`: the account has only SSO sign-in and no password. Set a password with the
     forgotten-password flow.
   - `403` with `step_up_factor_unavailable`: the account has MFA but the `auth_mfa` module is disabled. Enable the
     module again. The factor is never skipped.
   - `429`: too many attempts (limits in [10.4](#104-rate-limits)).
3. Send the token in the header `X-Noct-Step-Up` on the protected request.

The token is valid for **5 minutes**. It can be used more than once in those 5 minutes. It belongs to the user who
requested it. It stops working after a password change, and when MFA is enabled after it was issued.

Without a valid token, a protected route answers `403` with `code: step_up_required`.

### 10.7.2 Protected operations

- Save or delete the global SMTP, storage, backup and SSO settings (`PUT` and `DELETE` of `/admin/settings/smtp`,
  `/storage`, `/backup-s3` and `/sso/{provider}`).
- Run the test of these settings when the request body carries values. A test with an empty body needs no token.
- Grant or remove the Super Admin role, promote a user to Administrator, or activate or deactivate a Super Admin.
- Deactivate the owner of a space when the owner is a Super Admin.
- Change the platform configuration (`PATCH /admin/config`).
- Set up or confirm MFA for a Super Admin whose MFA is already active.
- Disable the `auth_mfa` module.

Module enable and disable, except `auth_mfa`, are **not** protected by step-up. Turnstile settings are not protected
either. The API documentation marks both as deliberate decisions.

### 10.7.3 Known limits

These limits come from the implementation and the API documentation. They are not bugs that are fixed in this
release.

- The step-up token is a bearer token. Anyone who holds it can use it for 5 minutes. Logging out does not revoke it.
- A Super Admin without MFA can enroll a factor using only the session. An attacker with a stolen session can
  therefore lock out the owner. Enable MFA on every Super Admin account to close this gap.
- A refused MFA confirmation still counts against the per-account MFA limit. A stolen session can use up that limit
  for 5 minutes.
- For the email method, a new step-up sends a new code and invalidates the setup code. If the step-up token expires
  between `email/setup` and `email/confirm`, run the setup again.
- Email codes use the global SMTP. If the saved SMTP settings cannot be read, step-up answers `202`, but no email
  leaves the server. Recover with `noct-ctl settings reset smtp` (see [10.11](#1011-secrets-what-they-are-and-how-to-protect-them)).

## 10.8 Protections for the Super Admin account

- The bootstrap creates the first Super Admin from three variables. It never updates an existing account. See
  [5.2](05-first-start.md#52-creating-the-first-super-admin).
- A `super_admin` with MFA active needs step-up for every change of its MFA factor.
- A `super_admin` always needs the code to disable MFA.
- A Super Admin cannot be deactivated without step-up. This is also true when another Super Admin does it.
- Keep at least two Super Admin accounts, each with MFA, so that one lost factor does not lock out the platform.
  Confirm this procedure on a test instance before you need it.

## 10.9 API tokens

API tokens let a program call the API without a browser session. Notturni has two token types.

| Type | Owner | Created by | Typical use |
| --- | --- | --- | --- |
| **core** | The engine or a service, not a person | `noct-ctl token create --name <name>` on the server | Maintenance scripts, scheduled tasks, internal services |
| **user** | One user | The user, in the dashboard at `/dashboard/token` | Scripts that work on the user's own spaces |

### 10.9.1 Format and storage

- A token is an opaque string that starts with `noct_`. It is not a JWT.
- The database stores only the SHA-256 hash of the token.
- The full value is shown **once**, when it is created. Store it in a password manager or a secret store. Notturni
  cannot show it again.

### 10.9.2 Create a core token

```bash
podman compose exec -T backend noct-ctl token create --name "maintenance-script"
```

The command prints the token once. Copy it at once. The name can be up to 255 characters and cannot be empty.

### 10.9.3 Create and revoke a user token

1. Sign in, then open `/dashboard/token`.
2. Create a token. Copy the value when the page shows it.
3. To revoke a token, call `DELETE /api/v1/tokens/{token_id}` with a valid credential. The endpoint is in
   [docs/API.md](../../../API.md#api-tokens-core-engine--direct-user-access).

The API also lists tokens at `GET /api/v1/tokens`. Token creation and revocation are written to the audit log (see
[10.13](#1013-audit-trail)).

### 10.9.4 Token policy

- Tokens have no expiry date by default. Revoke the tokens that you no longer use.
- Treat a token as a password. Do not put it in a repository, a log, or a chat.
- Rotate a core token: create a new one, update the consumer, then revoke the old one.

## 10.10 Browser security: CORS, CSP and headers

### 10.10.1 CORS

The API allows cross-origin browser calls only from the origins in `NOCT_CORS_ORIGINS` (comma-separated, default
`http://localhost:3000`). The API sends credentials, so the browser sends the refresh cookie only to an origin in
this list. Include every origin the frontend is served from.

For per-blog subdomains, use `NOCT_CORS_ORIGIN_REGEX`. The regex must match the whole origin, for example:

```text
https://([a-z0-9-]+\.)?notturni\.example\.com
```

### 10.10.2 Content Security Policy

The frontend sets the Content Security Policy (CSP) for each request. The code is in `frontend/src/proxy.ts`. It
creates a new random nonce for every request, and the policy allows scripts only with that nonce, plus scripts that
a trusted script loads (`strict-dynamic`) and the Cloudflare Turnstile origin. The policy also contains:

- `frame-ancestors 'none'`: the site cannot be embedded in a frame.
- `form-action 'self'`, `base-uri 'self'`.
- `img-src` that includes `data:`, `https:` and the storage origin.

The CSP is not configurable with a variable. A change to a third-party script or to a new image origin needs a change
to the code.

### 10.10.3 Other headers

The Kubernetes deployment sets these headers in a Traefik `Middleware` (`k8s/middleware-security-headers.yaml`):

| Header | Value |
| --- | --- |
| `Strict-Transport-Security` | `max-age=31536000; includeSubDomains; preload`. Sent only on TLS responses. |
| `X-Content-Type-Options` | `nosniff` |
| `X-Frame-Options` | `DENY` |
| `Referrer-Policy` | `strict-origin-when-cross-origin` |

The Helm chart applies the same middleware (see [docs/HELM.md](../../../HELM.md)).

The API itself adds headers to some responses:

- Every response under `/api/v1/admin/` and `/api/v1/auth/` carries `Cache-Control: no-store`, because it can hold
  secrets such as generated passwords and tokens.
- Files served from `/storage/` by the local storage backend carry `X-Content-Type-Options: nosniff`.

> **Warning:** HSTS with `includeSubDomains` and `preload` applies to every subdomain of the host. Check the DNS
> records and the subdomains before you enable it on a domain you use for other services.

## 10.11 Secrets: what they are and how to protect them

### 10.11.1 Secret variables

| Variable | Purpose | Minimum | Generate with |
| --- | --- | --- | --- |
| `NOCT_JWT_SECRET` | Signs JWTs, OTP codes and signed links | 32 bytes, not the placeholder | `openssl rand -base64 48` |
| `NOCT_SECRETS_KEY` | Encrypts TOTP secrets, Git sync credentials and secrets saved from the web | 32 characters | `openssl rand -base64 32` |
| `NOCT_SECRETS_SALT` | Optional salt for the key above. Works only together with `NOCT_SECRETS_KEY` | 16 characters | `openssl rand -base64 24` |
| `NOCT_MONITORING_TOKEN` | Bearer token for the monitor endpoints | 32 characters | `openssl rand -hex 32` |
| `NOCT_REVALIDATE_SECRET` | Shared secret between the API and the frontend cache invalidation. Must be the same on both sides | — | `openssl rand -base64 32` |
| `NOCT_S3_SECRET_ACCESS_KEY`, `NOCT_BACKUP_S3_SECRET_ACCESS_KEY`, SMTP password, OAuth client secrets | Access to external services | — | Issued by the provider |

The backend refuses placeholder values from `.env.example`. A short `NOCT_JWT_SECRET` or
`NOCT_MONITORING_TOKEN` stops the start.

### 10.11.2 Why `NOCT_SECRETS_KEY` is the critical secret

- It encrypts the stored values. A database dump without the key does not reveal the TOTP secrets, the Git
  credentials or the web-saved passwords.
- **Losing or changing the key makes the stored secrets unreadable.** There is no rotation command. The affected
  sections report `secrets_unreadable`. Put back the original key, or delete the section and enter the secret again.
- Keep one copy of the key **outside** the database and the cluster. A dump stored next to the key is not protected.
- Without `NOCT_SECRETS_KEY`, the TOTP and Git values use a key derived from `NOCT_JWT_SECRET`. Changing the JWT
  secret then breaks those values. Set `NOCT_SECRETS_KEY` on every production instance.
- The key also derives the hash of the email of each anonymous comment author, used for blocks. The platform keeps no
  clear email of anonymous commenters. Changing the key stops the blocks of anonymous commenters from matching; the
  blocks of registered users are not affected.

### 10.11.3 Secrets saved from the web

The admin settings page saves these sections: SMTP, storage (S3), Turnstile, the four SSO providers and the backup
destination. Saving needs `NOCT_SECRETS_KEY`. Without it the API answers `409`.

The API returns only `password_set` or `secret_set`. It never returns the value. Audit entries hold field names, not
values. Details of precedence, step-up and the storage change guard are in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md#web-settings-precedence-secrets-and-operations).

Reset a section from the command line. This command does not need the key:

```bash
podman compose exec -T backend noct-ctl settings show
podman compose exec -T backend noct-ctl settings reset smtp
```

`settings show` lists every section with its modification date and whether it holds a secret. It never prints
values. `reset` returns the section to the environment values and writes the audit action `platform.settings_reset`.

### 10.11.4 Rotating a secret

| Secret | Procedure |
| --- | --- |
| `NOCT_JWT_SECRET` | Change the value, then restart the API and the worker. Access tokens signed with the old value stop working, and the frontend obtains new ones with the refresh cookie. Signed links and derived codes in transit stop working. TOTP and Git values sealed with the derived key break unless `NOCT_SECRETS_KEY` is set. |
| `NOCT_SECRETS_KEY` | No rotation command exists. Do not change it on an instance that holds web secrets. Changing it also stops the blocks of anonymous commenters from matching. |
| `NOCT_MONITORING_TOKEN` | Change the value in the environment or the Kubernetes Secret, then restart the API, the worker and every scraper or Collector that holds it. |
| `NOCT_REVALIDATE_SECRET` | Change it on the API and the frontend at the same time, then restart both. |
| Provider keys (S3, SMTP, OAuth) | Create the new key at the provider, update the variable or the web setting, and check the connection with the test function. Then revoke the old key at the provider. |

Keep a record of each rotation in your change log. Notturni does not record environment changes.

## 10.12 Monitoring access

The monitor endpoints (`/api/v1/monitor/status`, `/api/v1/monitor/metrics`) and the worker `/metrics` endpoint need
`NOCT_MONITORING_TOKEN`. Without the token they answer `404`. You can limit the clients by address with
`NOCT_MONITORING_ALLOWED_CIDRS`. A client that is not in the list gets `403`, even with the right token.

The throttle on failed requests is 10 failures per client in 60 seconds, and 300 failures globally in 60 seconds.
When the global limit is reached, every client gets `429`, including legitimate scrapers. Configure an alert on
`noct_monitor_auth_failures_total`. Details are in [12. Monitoring](12-monitoring.md).

`NOCT_TRUSTED_PROXIES` changes how the client address is read. Set it only when a reverse proxy really sits in front
of the API. The code trusts the `X-Forwarded-For` header as soon as this variable is set, so a directly reachable API
port lets a client send a fake address.

## 10.13 Audit trail

Notturni writes an audit event for each sensitive action. The events include sign-ins, failed sign-ins, step-up
results, role changes, module changes, token creation and revocation, settings changes and GDPR requests.

- Each event stores the time, the action, the channel (Web, API or System), the actor, the target, the space
  alias, the client IP and the details. The step-up events do not record passwords, codes or tokens. The settings
  events record field names, never values.
- The Super Admin and the Administrator read the events in **Audit log** (`/admin/registro`). See
  [6.9](06-admin-dashboard.md#69-audit-register-adminregistro).
- Events older than the retention window leave the database. The default retention is **35 days**, the minimum is
  **7 days**. You set it in **Platform settings** (`/admin/impostazioni`) under **Audit log retention (days)**, or with
  `NOCT_AUDIT_RETENTION_DAYS` (the panel then shows it read-only).
- Archiving is on by default (`NOCT_AUDIT_ARCHIVE_ENABLED=true`). The worker archives each completed ISO week to
  storage before it deletes the events. An archived week can be restored with `noct-ctl audit restore <week>`, for
  example `2026w36`. Maintenance commands are in [13. Maintenance and upgrades](13-maintenance-and-upgrades.md).
- The archives hold IP addresses too, so they expire: by default **365 days** after the end of their week
  (**Audit archive retention (days)**, or `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS`; 30 to 3650 days, never fewer than the
  database retention). The daily job deletes the expired files; a deleted week cannot be restored.

Keep the archive. An audit trail that is deleted with the database offers no evidence after an incident. For GDPR and
NIS2 aspects, see [14. GDPR and compliance](14-gdpr-and-compliance.md).

## 10.14 Security checklist

Use this list before you open the instance to users. Each item has a link to the section that explains it.

1. [ ] `NOCT_SESSION_COOKIE_SECURE=true` and TLS on every public host ([10.3.1](#1031-cookie-settings)).
2. [ ] `NOCT_JWT_SECRET`, `NOCT_SECRETS_KEY`, `NOCT_MONITORING_TOKEN` and `NOCT_REVALIDATE_SECRET` are random values,
   not the placeholders ([10.11.1](#10111-secret-variables)).
3. [ ] A copy of `NOCT_SECRETS_KEY` is stored outside the database and the cluster ([10.11.2](#10112-why-noct_secrets_key-is-the-critical-secret)).
4. [ ] `NOCT_CORS_ORIGINS` lists exactly the frontend origins ([10.10.1](#10101-cors)).
5. [ ] The HSTS and the other headers are applied at the ingress or the reverse proxy ([10.10.3](#10103-other-headers)).
6. [ ] `NOCT_MFA_DISABLE_REQUIRES_CODE` is `true` (the default) ([10.5.3](#1053-disabling-mfa)).
7. [ ] Every Super Admin has MFA, and two Super Admin accounts exist ([10.8](#108-protections-for-the-super-admin-account)).
8. [ ] SSO providers have been tested with real credentials, and their redirect URIs match ([10.6](#106-external-sign-in-sso)).
9. [ ] Every API token in use has an owner and a plan for revocation ([10.9](#109-api-tokens)).
10. [ ] `NOCT_TRUSTED_PROXIES` is set only behind a real reverse proxy ([10.12](#1012-monitoring-access)).
11. [ ] The audit retention is set, and the archive is on ([10.13](#1013-audit-trail)).
12. [ ] The development switches `NOCT_LINK_PREVIEW_ALLOW_PRIVATE` and `NOCT_GIT_SYNC_ALLOW_PRIVATE` are `false`
    ([docs/CONFIGURATION.md](../../../CONFIGURATION.md#security-and-gdprnis2)).

---

Previous: [9. Storage and email](09-storage-and-email.md) · [Index](../README.md) · [Next: 11. Backup and restore](11-backup-and-restore.md)
