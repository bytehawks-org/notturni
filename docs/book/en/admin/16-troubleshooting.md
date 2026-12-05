# 16. Troubleshooting

This chapter lists the problems that an administrator meets most often, with their symptoms, their causes in the code and
the steps to fix them. Each problem starts with the symptom you see: an HTTP status, an error code, a message in the
admin pages or a log line.

Start with three checks for almost every problem:

1. Read the status of the services: `podman compose ps` (development) or `kubectl -n notturni get pods` (Kubernetes).
2. Read the logs of the service that fails. For the backend: `podman compose logs --tail=200 backend`.
3. Check the health and monitor endpoints (see [12. Monitoring](12-monitoring.md)). The health route is `GET /api/v1/health`.

The sections below are grouped by area. The table in [16.1](#161-quick-reference) is the index.

## Contents

- [16.1 Quick reference](#161-quick-reference)
- [16.2 Sign-in and accounts](#162-sign-in-and-accounts)
- [16.3 Rate limits and 429 responses](#163-rate-limits-and-429-responses)
- [16.4 Step-up confirmation](#164-step-up-confirmation)
- [16.5 Startup and first start](#165-startup-and-first-start)
- [16.6 Modules](#166-modules)
- [16.7 Secrets and web settings](#167-secrets-and-web-settings)
- [16.8 Storage and S3](#168-storage-and-s3)
- [16.9 Email and newsletter](#169-email-and-newsletter)
- [16.10 Media and sensitive images](#1610-media-and-sensitive-images)
- [16.11 Worker, jobs and dead letters](#1611-worker-jobs-and-dead-letters)
- [16.12 Monitoring access](#1612-monitoring-access)
- [16.13 Backup and restore](#1613-backup-and-restore)
- [16.14 Database migrations](#1614-database-migrations)
- [16.15 Federation and directory](#1615-federation-and-directory)
- [16.16 API behavior that looks like a bug](#1616-api-behavior-that-looks-like-a-bug)
- [16.17 Collecting information for support](#1617-collecting-information-for-support)

## 16.1 Quick reference

<!-- SCREENSHOT: Admin settings page showing a setting in the `secrets_unreadable` state -->
<!-- ![Admin settings page showing a setting in the `secrets_unreadable` state](../../images/en/16-troubleshooting-1.png) -->

| Symptom | Likely cause | Section |
| --- | --- | --- |
| `401` on login with a user name | Login uses the **email address**, not the user name | [16.2](#162-sign-in-and-accounts) |
| `429` with a `Retry-After` header | Rate limit reached | [16.3](#163-rate-limits-and-429-responses) |
| `403` with `step_up_required` | Sensitive action needs a fresh confirmation | [16.4](#164-step-up-confirmation) |
| Module change has no effect after `NOCT_MODULES` change | The database holds the module state after the first start | [16.6](#166-modules) |
| `409` on web settings or on federation keys | `NOCT_SECRETS_KEY` missing | [16.7](#167-secrets-and-web-settings) |
| Settings card shows `secrets_unreadable` | Sealed value does not open with the current key | [16.7](#167-secrets-and-web-settings) |
| A block of an anonymous commenter no longer blocks | `NOCT_SECRETS_KEY` (or `NOCT_JWT_SECRET` when it is unset) changed; the stored hash no longer matches | [16.7.3](#1673-block-of-an-anonymous-commenter-no-longer-works) |
| Startup fails on the S3 endpoint | `NOCT_S3_ENDPOINT_URL` missing or wrong | [16.8](#168-storage-and-s3) |
| Images or files do not load | Public URL or bucket policy wrong | [16.8](#168-storage-and-s3) |
| Email not delivered | SMTP settings or relay | [16.9](#169-email-and-newsletter) |
| Background work does not run | Worker not running, or the job is disabled | [16.11](#1611-worker-jobs-and-dead-letters) |
| Entries in the dead-letter stream | A job failed all its attempts | [16.11](#1611-worker-jobs-and-dead-letters) |
| `403` on `/api/v1/monitor/*` | Client outside `NOCT_MONITORING_ALLOWED_CIDRS` or wrong token | [16.12](#1612-monitoring-access) |
| Migration refused | Migration file changed after it was applied | [16.14](#1614-database-migrations) |
| Peers do not verify your federation signatures | DNS TXT record missing or wrong | [16.15](#1615-federation-and-directory) |

## 16.2 Sign-in and accounts

### 16.2.1 Login fails with a correct user name

**Symptom:** `POST /api/v1/auth/login` answers `401`, or the sign-in form rejects the account.

**Cause:** the login field takes the **email address**. The user name does not work as the login identifier.

**Fix:** use the email address of the account. If the email address is unknown, read it in the user list of the
admin dashboard (see [6. Admin dashboard](06-admin-dashboard.md)).

### 16.2.2 Locked out after several attempts

**Symptom:** `429` on login, or the account signs in again only after several minutes.

**Cause:** the login is rate limited per IP address (20 attempts per 5 minutes) and per email address (5 attempts per 5
minutes). The limit is in [10.4](10-security.md#104-rate-limits). The counter expires on its own.

**Fix:** wait for the `Retry-After` time. If you must sign in at once, a Super Admin can reset the password from the
command line (see [10.2](10-security.md#102-passwords-usernames-and-email-addresses)).

### 16.2.3 Password reset does not arrive

**Symptom:** the user does not receive the reset email.

**Cause and fix:**

- The reset email uses the SMTP settings of the instance. Test them in the admin settings (see [16.9](#169-email-and-newsletter)).
- The reset request is rate limited (20 per IP address and 5 per email address per 5 minutes). A user who asks many times
  gets `429` and no new email.
- A completed reset revokes all active sessions of the user. A reset request alone does not revoke them.

### 16.2.4 Two-factor code is rejected

**Symptom:** the TOTP or email code is refused. The message says the challenge expired.

**Cause:** the MFA challenge is valid for 5 minutes. The email code is valid for 10 minutes. MFA attempts are limited to 8
per account per 5 minutes.

**Fix:** start the sign-in again to get a new challenge. Check that the device clock is correct, because TOTP depends on
the time. A user who lost the second factor needs a Super Admin to reset MFA according to your procedure.

### 16.2.5 Session ends too early

**Symptom:** the user is signed out after a short time.

**Cause:** the access token lasts 15 minutes and the browser renews it with the refresh cookie (`noct_refresh_token`).
The refresh call fails when:

- the browser does not send the refresh cookie (wrong domain, or a proxy that changes the path);
- the `X-CSRF-Token` header does not match the `noct_csrf_token` cookie (`403`);
- the refresh token was already used (reuse gives `401`).

Check that the public URL and the cookie domain are the same host. See [10.3](10-security.md#103-sessions-tokens-and-cookies).

### 16.2.6 SSO sign-in fails

**Symptom:** the provider returns to the site with an error, or the callback fails.

**Cause and fix:**

- The SSO state cookie (`noct_sso_state`) lasts 600 seconds. A slow login flow expires it. Start again.
- The callback URL in the provider settings must match the public URL of the instance.
- A provider that rotated its keys needs a new configuration (see [10.6](10-security.md#106-external-sign-in-sso)).

## 16.3 Rate limits and 429 responses

**Symptom:** `429 Too Many Requests` with a `Retry-After` header in seconds.

The rate limiter is a fixed window. Each limit in [10.4](10-security.md#104-rate-limits) has its own window and its own key
(IP address, email address or user). The `Retry-After` value is the time left in the window.

**Cause checks:**

- Many users behind one proxy look like one IP address. Check `NOCT_TRUSTED_PROXIES` (default `1`). A wrong value gives
  the proxy address to every client, or lets clients set their own address.
- A script or a monitor that polls an endpoint can use up a limit for everyone on the same address.

**Behavior of the limiter when Redis is down:** the limiter depends on the call. `check` fails open (the request goes
through). `check_closed` fails closed (the request is refused). Check the backend logs for the Redis error. Fix the
connection first (see [16.5](#165-startup-and-first-start)).

## 16.4 Step-up confirmation

**Symptom:** a sensitive action returns `403` with the code `step_up_required`.

**Cause:** the action needs a step-up token. The token is sent in the `X-Noct-Step-Up` header and is valid for 300 seconds.
The admin dialog asks for the password, and for the second factor when MFA is on.

**Fix:**

- In the dashboard, repeat the action. The dialog opens and asks for the password.
- Through the API, obtain a token with the step-up route (see [docs/API.md](../../../API.md)). Send it in the header.
- A token stops working when the password changes. It also stops working when MFA is enabled after the token was issued.
- A step-up token is a bearer token. Anyone who holds it can use it for 5 minutes. Logout does not revoke it.

If the step-up call returns `429`, the step-up limit has been reached (10 per user and 20 per IP address per 5 minutes).

## 16.5 Startup and first start

### 16.5.1 Backend stops at startup

**Symptom:** the `backend` container exits, or the process prints a configuration error.

**Cause:** the configuration check fails before the server starts. Typical causes:

- `NOCT_MONITORING_TOKEN` is set and shorter than 32 characters, or is the placeholder value. Startup stops (see
  [12.2](12-monitoring.md#123-enable-the-monitor-endpoints)).
- A required variable for the chosen storage backend is missing (see [16.8](#168-storage-and-s3)).
- `NOCT_FEDERATION_MAX_LINKS` has an invalid value. Startup stops.
- The database or NATS is not reachable. The backend waits for the service that the compose file declares as a dependency.

**Fix:** read the first error line in the log. It names the variable or the service. Correct the value in the environment
file and recreate the service with `podman compose up -d --force-recreate backend`.

### 16.5.2 Bootstrap failure on first start

**Symptom:** the first start does not create the first Super Admin, or the bootstrap step stops with an error.

**Cause and fix:**

- The first-start procedure runs once. If it failed half way, read [5. First start](05-first-start.md) and check the
  database state before you run it again.
- On a database that holds data, restore a backup instead of resetting it (see [11](11-backup-and-restore.md)).

### 16.5.3 Frontend cannot reach the API

**Symptom:** the site loads, but every call fails with a network error or a CORS error in the browser console.

**Cause:** the public URL of the API and the frontend origin do not match the values in the configuration. `NOCT_CORS_ORIGINS`
must contain the frontend origin. `NOCT_API_PUBLIC_URL` must be the URL that the browser uses.

**Fix:** correct the variables in [docs/CONFIGURATION.md](../../../CONFIGURATION.md), then recreate the backend and frontend
containers.

## 16.6 Modules

**Symptom:** you change `NOCT_MODULES`, but the module state does not change. Or a module stays active after you removed it
from the variable.

**Cause:** `NOCT_MODULES` applies only at the first installation. After that, the module table in the database decides.
The variable is not read again.

**Fix:** switch the module with the API. The admin dashboard has no module toggle.

```text
POST /api/v1/admin/modules/{name}/enable
POST /api/v1/admin/modules/{name}/disable
```

Only a Super Admin can call these routes. A module that another module depends on cannot be disabled before the dependent
module. Read the dependency table in [8. Modules](08-modules.md). Its data stays in the database.

## 16.7 Secrets and web settings

### 16.7.1 Web settings or federation keys answer 409

**Symptom:** saving a secret setting in the admin settings, or opening the federation keys, returns `409`.

**Cause:** `NOCT_SECRETS_KEY` is not set. The sealing key is required to store secrets that come from the web settings.
The federation instance key is sealed with the same key.

**Fix:** set `NOCT_SECRETS_KEY` in the environment, store the value in your secret store (see [10.11](10-security.md#1011-secrets-what-they-are-and-how-to-protect-them)),
and restart the backend.

### 16.7.2 Setting shows `secrets_unreadable`

**Symptom:** a setting in the admin settings shows the problem state `secrets_unreadable`. The module that uses it does not
work.

**Cause:** the stored value does not open with the current `NOCT_SECRETS_KEY`. Typical causes: the key was changed, or the
database was restored with a different key.

**Fix:**

1. Restore the previous value of `NOCT_SECRETS_KEY`, if you have it.
2. If the old key is lost, re-enter the value in the admin settings after you set the new key.
3. To clear a section that you cannot recover, run:

```text
podman compose exec backend noct-ctl settings reset <section>
```

Use `settings reset` only when the values must be entered again. Check the section name with `noct-ctl --help`.

> **Warning:** The federation instance key uses the same sealing key. A changed `NOCT_SECRETS_KEY` makes the instance key
> unusable. The federation keys then show `usable: false` (see [15.5](15-federation-and-directory.md#155-instance-keys-states-and-rotation)).

### 16.7.3 Block of an anonymous commenter no longer works

**Symptom:** an anonymous commenter who was blocked can comment again.

**Cause:** the block stores a keyed hash of the email. The key derives from `NOCT_SECRETS_KEY`, or from `NOCT_JWT_SECRET`
when the dedicated key is not set. A changed key makes the stored hash stop matching. Blocks of registered users are
not affected.

**Fix:** restore the previous key, if you have it. Otherwise block the commenter again, from one of their comments in the moderation queue.

## 16.8 Storage and S3

### 16.8.1 Startup fails on S3

**Symptom:** the backend stops at startup, with an error about the storage backend or the endpoint.

**Cause:** the S3 endpoint is not configured. The code does not use a built-in endpoint or `localhost`. `NOCT_S3_ENDPOINT_URL`
must be set for every S3-compatible service, including Garage.

**Fix:** set `NOCT_S3_ENDPOINT_URL` to the address that the backend can reach. Set the access key and secret key with
`NOCT_S3_ACCESS_KEY_ID` and `NOCT_S3_SECRET_ACCESS_KEY`. If both are empty, the AWS default credential chain is used. Set
`NOCT_S3_REGION` when the service needs it. Full list: [docs/CONFIGURATION.md](../../../CONFIGURATION.md).

### 16.8.2 Images or files do not load in the browser

**Symptom:** the media is missing, or the browser shows a broken image.

**Cause and fix:**

- The public URL in the configuration does not match the URL that the browser uses.
- With `NOCT_STORAGE_BACKEND=localstorage`, the files are served by the backend. Check `NOCT_LOCAL_STORAGE_PUBLIC_URL`.
- With S3, check that the bucket or the public endpoint allows reads for the public URL. Check the bucket names
  `NOCT_S3_BUCKET_CONTENT`, `NOCT_S3_BUCKET_AVATARS` and `NOCT_S3_BUCKET_AUDIT`.

### 16.8.3 Storage changed after a restore

**Symptom:** the database lists files that do not exist in the bucket.

**Cause:** the database and the objects were backed up at different times, or the object copy failed. The backup module
copies objects to the backup destination, but the restore of object files is a manual step (see [11.9](11-backup-and-restore.md#119-restore-the-files)).

**Fix:** restore the object files from the same backup point. Compare the object keys with the database rows before you
open the instance to users.

## 16.9 Email and newsletter

**Symptom:** emails are not delivered, or the SMTP test fails.

**Checks:**

1. Use the SMTP test in the admin settings. The test route is limited to 5 calls per hour.
2. Read the backend log for the SMTP error. Check the host, port, and the TLS mode of the relay.
3. For development, the compose stack includes `mailhog` and `smtp-relay`. Mail sent there does not leave the stack.
4. For a newsletter, check the custom SMTP settings of the space, if the space uses them (see [09. Storage and email](09-storage-and-email.md)).


## 16.10 Media and sensitive images

### 16.10.1 Sensitive image is blurred for everyone

**Symptom:** an image appears blurred, and there is no button to show it.

**Cause:** the blur comes from the CSS rule `.sensitive-image-wrapper img` in `frontend/src/app/globals.css`. The rule blurs
every image in the wrapper. The reveal control (checkbox and overlay) exists only when the component `SensitiveImage.tsx`
renders the wrapper. A wrapper without the reveal control leaves the image blurred with no way to show it.

**Fix:** report this as a defect. The wrapper must be used only for images that are marked as sensitive.

### 16.10.2 Sensitive flag has no effect on the cover

**Symptom:** you send `cover_image_is_sensitive` in a PATCH on a post, and nothing changes.

**Cause:** the flag takes effect only when the same PATCH also sends a new `cover_image_url`. This is by design. Send both values
in the same request.

### 16.10.3 Partial updates clear a field

**Symptom:** a PATCH sets a boolean to `false` or clears it, when you did not send it.

**Cause and fix:** the PATCH endpoints of posts read the raw JSON map. They tell apart a missing key, an explicit `null` and a
value (see `tristate_bool` in `crates/noct-posts/src/handlers_impl.rs`). Send a key only when you want to change it. Send
`null` only when you want to clear the field. An omitted key keeps the current value.

### 16.10.4 Moderation does not run

**Symptom:** uploaded images are not checked.

**Cause:** the image moderation service is off, or the URL is wrong. The module `image_moderation` needs
`NOCT_MODERATION_SERVICE_URL` (see [7. Moderation](07-moderation.md)).

## 16.11 Worker, jobs and dead letters

### 16.11.1 Background work does not run

**Symptom:** scheduled work does not start. For example, the daily backup or the audit archive does not run.

**Checks:**

1. Check that the `worker` service runs: `podman compose ps worker`.
2. Check that the job's module is active. A disabled module runs no job.
3. Check the worker log for errors when it starts. Check that the worker reaches NATS and the database.

### 16.11.2 Dead letters

**Symptom:** the dead-letter stream holds messages, or the admin shows failed jobs.

**Cause:** a job failed all its attempts. The `max_deliver` value of the job in its `module.toml` limits the attempts. The
backoff sets the time between attempts.

**Fix:**

1. Read the message and the failing job in the admin view. Find the cause in the worker log.
2. Fix the cause (for example, an unreachable S3 endpoint or a missing secret).
3. The code has no redrive command for dead letters. Re-run the work from the feature that started it, when that is possible.

See [13.7](13-maintenance-and-upgrades.md#137-dead-letters) for the retention of the dead-letter stream and the monitoring of
the stream.

## 16.12 Monitoring access

**Symptom:** `/api/v1/monitor/status` or `/metrics` answers `401` or `403`.

**Cause:**

- `401`: the bearer token is missing or wrong. The token is `NOCT_MONITORING_TOKEN`. The comparison trims the value.
- `403`: the token is correct, but the client address is not in `NOCT_MONITORING_ALLOWED_CIDRS`. The check runs after the token.
- `NOCT_TRUSTED_PROXIES` changes the client address. A wrong value makes the CIDR check use the proxy address.

**Fix:** send the token as `Authorization: Bearer <token>`. Add the address of your monitoring system to the CIDR list. Set
`NOCT_TRUSTED_PROXIES` to the number of proxies in front of the API. See [12. Monitoring](12-monitoring.md).

## 16.13 Backup and restore

**Symptom:** the backup job fails, or the backup object is missing.

**Checks:**

1. Read the worker log for the `backup.run` job. The job has `max_deliver` 2 and retries after 30 minutes.
2. Check the destination settings: bucket, endpoint and credentials of the backup destination (see [11](11-backup-and-restore.md)).
3. Check that the backup module is active.
4. The code does not delete old backups. Check the retention in your storage policy.

**Restore:** the restore is a manual procedure. Run `pg_restore` on the database with the dump file (see
[11.5](11-backup-and-restore.md#118-restore-procedure)). Test the restore on a separate database before you use it on
production.

## 16.14 Database migrations

**Symptom:** `noct-ctl migrate verify` or `apply` reports a problem with the migrations.

**Cause:** a migration file that was already applied has changed. Check the output for the file name.

**Fix:**

- Restore the original migration file from version control. Write a new migration for the new change.
- Run the migration commands only on the local or ephemeral database. Never run them on staging or production without the
  approval procedure in the project documentation.

For the commands and their roles, see [13.3](13-maintenance-and-upgrades.md#133-schema-migrations).

## 16.15 Federation and directory

**Symptom:** peers report `federation_unauthorized` (`401`), or your instance cannot verify a peer.

**Checks:**

1. Check the TXT record `_notturni-federation.<host>` with the value from `GET /api/v1/admin/federation/keys`. The `kid` must
   match the instance document.
2. Check that `NOCT_INSTANCE_FQDN` is the public host name. Check that the reverse proxy forwards the `Host` header unchanged.
3. Check the clock. A request is refused when `created` is more than 300 seconds away from the receiver's clock.
4. Check `usable` in the keys view. A key that does not open with `NOCT_SECRETS_KEY` cannot sign.

**Symptom:** search returns no results from a peer, or the result has `partial` entries.

**Checks:**

- A new link can take about 5 minutes to become active.
- Check that the peer has shared the space. Sharing is off by default for each space.
- A `federation_rate_limited` (`429`) response means the per-peer or per-IP limit is reached. A `federation_unavailable`
  (`503`) response means the peer or a dependency, such as Redis, is down.
- With Redis down, an unverified peer cannot be verified. The request fails closed.

**Symptom:** the directory copy is stale, or the admin page warns about it.

**Checks:** the copy is refreshed every 6 hours, or 1 hour after a failure. A refused update keeps the stored copy. Check
`NOCT_DIRECTORY_URL`, `key_pin_mismatch` (the pinned key does not match) and `authority_unverified` (the authority TXT record is
missing). See [15.14](15-federation-and-directory.md#1514-directory-of-instances).

For the key rotation and the compromise procedure, see [15.5](15-federation-and-directory.md#155-instance-keys-states-and-rotation)
and [15.6](15-federation-and-directory.md#156-compromised-key-response-procedure).

## 16.16 API behavior that looks like a bug

Some behaviors are intended. Check these before you report a defect.

- **Search for a solo instance with no links** returns `200` with an empty result. It does not return `404`.
- **A `solo` instance is not listed in the directory.** This is by design.
- **`cover_image_is_sensitive` alone does nothing.** Send it with a new `cover_image_url`.
- **A removed link can still show in the peer's result cache** until the cache expires (at most 60 minutes with Redis).

## 16.17 Collecting information for support

When you ask for help, send the following information. Remove all secrets first. Do not send passwords, tokens, keys, or the
content of the environment file.

- The version of the instance (shown in the admin dashboard and in `GET /api/v1/health`).
- The deployment mode (`platform` or `solo`) and the list of active modules.
- The exact error code and the HTTP status.
- The time of the event, in UTC, and the log lines around it.
- The output of `podman compose ps` or `kubectl -n notturni get pods`.
- The result of the checks in the section that matches the symptom.

Do not send personal data of users in a support request. Replace names and email addresses with placeholders. See
[14. GDPR and compliance](14-gdpr-and-compliance.md).

---

Previous: [15. Federation and directory](15-federation-and-directory.md) · [Index](../README.md) · Next: none
