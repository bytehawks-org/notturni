# 9. Storage and email

This chapter covers the external services that an instance writes to or sends through: file storage
(local disk or S3-compatible object storage), outgoing email (SMTP), the Cloudflare Turnstile captcha, the
backup destination, and newsletter delivery.

Storage and SMTP can be set in two places: the environment variables of the deployment, or the admin
settings pages. Section 9.2 explains which one applies.

## Contents

- [9.1 Choose a storage backend](#91-choose-a-storage-backend)
- [9.2 Environment and saved settings](#92-environment-and-saved-settings)
- [9.3 Object storage](#93-object-storage)
- [9.4 Local storage](#94-local-storage)
- [9.5 SMTP configuration](#95-smtp-configuration)
- [9.6 Test and delete the settings](#96-test-and-delete-the-settings)
- [9.7 Turnstile captcha](#97-turnstile-captcha)
- [9.8 Backup destination](#98-backup-destination)
- [9.9 Newsletter sending and double opt-in](#99-newsletter-sending-and-double-opt-in)
- [9.10 Errors and fixes](#910-errors-and-fixes)

## 9.1 Choose a storage backend

Set `NOCT_STORAGE_BACKEND`:

| Value | Behavior |
| --- | --- |
| `localstorage` (default when unset) | Files are written to a directory on the backend host and served by the backend. |
| `s3` | Files are written to S3-compatible buckets (Garage, Cloudflare R2, AWS S3). |

Any other value stops the backend at start with `NOCT_STORAGE_BACKEND non valido: ... (s3 | localstorage)`.

Use `localstorage` for a single-host `solo` install with no object store. Use `s3` for a multi-replica or
Kubernetes deployment: local files are written to one host and are not shared between pods.

## 9.2 Environment and saved settings

The admin pages can save storage and SMTP settings to the database. The rule:

- A saved row (`source: web`) applies when it exists.
- Without a saved row, the environment applies (`source: env`). This also applies right after a saved row is
  deleted, once the process reloads.
- `noct-ctl settings reset storage` is the command-line fallback for the case where the saved storage and the
  storage in use do not match (the save is refused with a conflict and the message names this command). Check
  the environment before you run it.

The admin pages never show a stored secret. They show only a flag that says whether a secret is set. If the
stored secret cannot be decrypted, the settings view reports the problem `secrets_unreadable`.

## 9.3 Object storage

Set these variables when `NOCT_STORAGE_BACKEND=s3`:

| Variable | Use |
| --- | --- |
| `NOCT_S3_ENDPOINT_URL` | Endpoint of the S3 API. Set it for Garage (for example `http://garage:3900` in compose) or R2. If it is unset, the AWS default endpoint applies. |
| `NOCT_S3_REGION` | Region. Optional: when unset the client uses `us-east-1`. Set it when your provider requires another region. |
| `NOCT_S3_ACCESS_KEY_ID` and `NOCT_S3_SECRET_ACCESS_KEY` | Static credentials. They are used only when both are set. |
| `NOCT_S3_PUBLIC_URL` | Public base URL of the buckets. If unset, the endpoint URL is used. |
| `NOCT_S3_BUCKET_AVATARS` | Bucket for avatars. |
| `NOCT_S3_BUCKET_CONTENT` | Bucket for post and space media. |
| `NOCT_S3_BUCKET_AUDIT` | Bucket for audit objects. It must not be publicly readable. |

Credentials: when the access key and the secret are not both set, the AWS default credential chain applies
(for example an IAM role or instance profile).

On save and on test, the probe runs for each bucket in this order:

1. Creates the bucket if it is missing.
2. Writes an object with a random key under the prefix `_noct-probe/`, reads it back and deletes it.
3. Reads the same object anonymously through the public URL. On the public buckets (avatars, content) the read
   must succeed. On the audit bucket the read must fail: if it succeeds, the save is refused with
   `audit_publicly_readable`. A public read that fails on a public bucket is refused with
   `public_read_unavailable`.

Each probe operation has a time limit of 10 seconds.
The error text returned by the client is discarded, because it can quote the credentials. A failed probe names
only the step and the bucket, for example `delete`, and the save is refused. Nothing is saved.

Notes:

- Set the endpoint explicitly. The code does not hard-code a provider host.
- Changing the backend (local to S3 or back), the bucket names, or the public URL is refused while objects exist.
  The refusal reasons are `backend_changed`, `buckets_changed` and `public_url_changed`. The data is not moved
  automatically: moving it is a manual task.
- The probe writes and removes only its own `_noct-probe/` keys.

## 9.4 Local storage

| Variable | Use |
| --- | --- |
| `NOCT_LOCAL_STORAGE_BASE_PATH` | Directory where files are written. The backend user must be able to write to it. |
| `NOCT_LOCAL_STORAGE_PUBLIC_URL` | URL prefix under which the backend serves the files. |

Back up this directory together with the database. Files and database rows are linked by key: a backup of only
one of them cannot be restored consistently.

On Kubernetes, mount the directory on a volume shared by all backend pods, or use S3 instead.

## 9.5 SMTP configuration

Set these variables to enable email. Without `NOCT_SMTP_HOST`, the platform does not send email.

| Variable | Default | Use |
| --- | --- | --- |
| `NOCT_SMTP_HOST` | none | SMTP server. Setting it enables SMTP. |
| `NOCT_SMTP_PORT` | `587` | Port. Must be a number; otherwise the backend stops at start with `NOCT_SMTP_PORT non valida`. |
| `NOCT_SMTP_USER` and `NOCT_SMTP_PASSWORD` | none | Login. Optional for relays that do not require it. |
| `NOCT_SMTP_USE_TLS` | `true` | Controls the TLS mode (see the table below). |
| `NOCT_SMTP_FROM_EMAIL` | `no-reply@notturni.eu` | Sender address. Set it to an address of your domain. |

The TLS mode depends on the port and on `NOCT_SMTP_USE_TLS`:

| Port | `NOCT_SMTP_USE_TLS` | Mode |
| --- | --- | --- |
| `465` | `true` (or unset) | Implicit TLS. |
| any other | `true` (or unset) | STARTTLS. |
| any | `false` | No TLS. |

Local development: the compose stack has a `mailhog` service that captures mail and delivers nothing, and an
`smtp-relay` service. Use `mailhog` on port `1025` with `NOCT_SMTP_USE_TLS=false`, as the test configuration does.
The mailhog web interface is on port `8025`.

The admin page `/admin/impostazioni` shows the SMTP card "Outgoing email (SMTP)". Saving the settings and
deleting the saved settings require step-up. The delete writes the audit entry `platform.smtp_settings_deleted`.

## 9.6 Test and delete the settings

**Test the SMTP settings**

`POST /admin/settings/smtp/test` sends a test email to the address of the signed-in administrator.

- With an empty body, it uses the saved settings, or the environment settings when nothing is saved.
- With settings in the body, it uses those settings and requires step-up.
- The SMTP host is checked before the connection. Private and non-public addresses are refused unless the
  newsletter module flag `allow_private_smtp_hosts` is on (see 9.9).

**Test the storage settings**

`POST /admin/settings/storage/test` runs the probe of 9.3. With an empty body it tests the storage in use and
needs no step-up. With settings in the body, it needs step-up.

**Delete the saved storage settings**

`DELETE /admin/settings/storage` removes the saved row, so the environment storage applies again. It requires
step-up. The guard runs first:

1. If the saved storage is not the one in use, the request fails with a conflict.
2. If no objects are stored, the row is deleted.
3. If objects exist, the guard compares the environment storage with the storage in use. The two must share the
   same backend, bucket names and public URL, and a marker written by one must be readable by the other, in every
   bucket. Otherwise the request is refused with the reason `different_data`, or with one of the reasons of 9.3.
   The refusal is audited as `platform.storage_settings_refused`.

Delete the saved storage only after you check that both storages hold the same objects. The successful delete is
audited as `platform.storage_settings_deleted`.

## 9.7 Turnstile captcha

Turnstile protects anonymous comments (see [7.3](07-moderation.md#73-comment-moderation-adminmoderazione-commenti)).

| Variable | Use |
| --- | --- |
| `NOCT_TURNSTILE_SITE_KEY` | Public site key. The frontend uses it to show the widget. |
| `NOCT_TURNSTILE_SECRET_KEY` | Secret key, used by the backend to verify tokens. An empty value counts as unset. You can also save it from the web at `/admin/settings/turnstile`. |
| `NOCT_TURNSTILE_VERIFY_URL` | Verification endpoint. Empty means the Cloudflare endpoint. |

The browser obtains a token from the Turnstile widget. The backend sends the token to the verification endpoint and
accepts the comment only when the check succeeds. Without a secret key, the check cannot succeed, so anonymous
comments are rejected. Set the verify URL only for a test double.

## 9.8 Backup destination

The `backup` module (enabled by default) writes a Markdown copy of each published post to storage. Once a day it also
writes a Postgres dump and mirrors the buckets to an external S3-compatible destination. The destination uses its own
variables, separate from 9.3 (`modules/backup/module.toml`):

| Variable | Use |
| --- | --- |
| `NOCT_BACKUP_S3_BUCKET` | Destination bucket. |
| `NOCT_BACKUP_S3_ENDPOINT_URL` | Endpoint of the destination. Set it for a non-AWS store. |
| `NOCT_BACKUP_S3_REGION` | Region. |
| `NOCT_BACKUP_S3_ACCESS_KEY_ID` and `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | Credentials. The secret is a secret value and is never shown. |

Use a bucket different from the live content bucket. Otherwise the backup and the data share one failure.

The destination can also be saved from the web at `/admin/settings/backup-s3`. Saving, deleting and testing it
require step-up. The test (`POST /admin/settings/backup-s3/test`) needs step-up only when settings are sent in
the body. The destination bucket must differ from the live buckets: the save is refused otherwise.

## 9.9 Newsletter sending and double opt-in

The `newsletter` module (enabled by default) sends campaigns for spaces and a platform digest. Its jobs run every
minute.

Subscription flow:

1. A reader calls `POST /newsletter/subscribe`. The address is stored as unconfirmed.
2. The system sends a confirmation email with a link to `/newsletter/confirm`.
3. The reader confirms. Campaigns are sent only to subscribers whose status is `confirmed`.
4. Each email has an unsubscribe link (`/newsletter/unsubscribe`). A reader can also erase the address through
   `/newsletter/unsubscribe/delete` without signing in.

Campaigns are written by the space owner (`/blogs/{slug}/newsletter/campaigns`). Staff see the totals at
`GET /admin/newsletter/stats`.

Each space can have its own SMTP settings (`/blogs/{slug}/newsletter/smtp`, with a test route). The module flag
`allow_private_smtp_hosts` (environment variable `NOCT_SMTP_ALLOW_PRIVATE_HOSTS`, default `false`) allows private and
non-public SMTP hosts. It is a development option: enable it only on a network you control.

## 9.10 Errors and fixes

| Symptom | Cause | Fix |
| --- | --- | --- |
| Save refused: `The storage test failed (STEP, bucket NAME): nothing was saved.` | The probe failed at that step for that bucket. | Check the endpoint, the credentials and the bucket policy. Nothing was saved. |
| Save or delete refused: `Cambio rifiutato (<reason>)` | Objects exist and the change would move or break them. | Move the data first (manual task), then retry. |
| `Lo storage in uso non corrisponde a quello salvato` (409) | The running backend has not applied the saved row yet. | Wait a few seconds and retry. If it persists, check the environment and run `noct-ctl settings reset storage`. |
| Test email not received | Wrong host, port, TLS mode or sender. | Run the test again, then check the mail server log. With `mailhog`, read the captured mail on port `8025`. |
| `NOCT_STORAGE_BACKEND non valido` at start | Unknown value. | Use `s3` or `localstorage` (or leave it unset). |
| `NOCT_SMTP_PORT non valida` at start | Port is not a number. | Set a number. |
| Captcha always fails | Secret key or site key missing, or the keys belong to different Turnstile sites. | Check that both keys belong to the same Turnstile site. |
| Anonymous comments never appear | They wait for moderation. | Approve them in [7.3](07-moderation.md#73-comment-moderation-adminmoderazione-commenti). |

---

Previous: [8. Modules](08-modules.md) · [Index](../README.md) · [Next: 10. Security](10-security.md)
