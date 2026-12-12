# 11. Backup and restore

This chapter explains what the `backup` module saves, where it saves it, how often, and how to restore an instance
from a backup. It also covers the parts that the module does not save, and a restore test that you should run before
you need it.

A Notturni instance has three kinds of data, and each needs a backup:

| Data | Where it lives | Saved by the `backup` module | Notes |
| --- | --- | --- | --- |
| Database (accounts, spaces, posts, settings, audit log, queues) | PostgreSQL | Yes, as a daily `pg_dump` to the external S3 bucket | Requires `NOCT_BACKUP_S3_BUCKET`. |
| Files (images, avatars, audit archives, media) | Object storage (S3 or local disk) | Yes, mirrored to the external S3 bucket | Requires `NOCT_BACKUP_S3_BUCKET`. Local disk is not mirrored; see [11.5](#115-local-storage-and-what-is-not-covered). |
| Markdown copy of each published post | Content bucket of the storage | Yes, written on publication | Always on while the module is enabled. Private: not served publicly. |

Two things are needed to restore a working instance and are not in the backup itself: the value of
`NOCT_SECRETS_KEY` and the value of `NOCT_JWT_SECRET` used when the backup was taken. See [11.6](#116-secrets-needed-for-a-restore).

## Contents

- [11.1 The backup module](#111-the-backup-module)
- [11.2 Configure the external destination](#112-configure-the-external-destination)
- [11.3 What a backup run writes](#113-what-a-backup-run-writes)
- [11.4 Check the backups](#114-check-the-backups)
- [11.5 Local storage and what is not covered](#115-local-storage-and-what-is-not-covered)
- [11.6 Secrets needed for a restore](#116-secrets-needed-for-a-restore)
- [11.7 Manual database dump](#117-manual-database-dump)
- [11.8 Restore procedure](#118-restore-procedure)
- [11.9 Restore the files](#119-restore-the-files)
- [11.10 Restore the audit archive](#1110-restore-the-audit-archive)
- [11.11 Test restore](#1111-test-restore)
- [11.12 Retention and deletion](#1112-retention-and-deletion)
- [11.13 Failures and their causes](#1113-failures-and-their-causes)

## 11.1 The backup module

The `backup` module is optional and enabled by default. Its manifest is `modules/backup/module.toml`. It needs the
modules `users`, `blogs`, `posts` and `events`.

It has two parts:

1. **Markdown copy of posts.** The module subscribes to the event `posts.post.published`. When it handles the
   event, it reads the post from the database and writes its Markdown to the content bucket, under this key:

   ```text
   {site}/userdata/{author-id}/{blog-id}/posts/{post-id}.md
   ```

   The `{site}` part is the site slug of the instance. The object has the content type `text/markdown; charset=utf-8`.
   This copy is not served publicly. If the post was deleted before the event was handled, nothing is written.

2. **Infrastructure backup.** A scheduled job, `backup.run`, runs once per day. It runs in the worker process.
   The job writes a PostgreSQL dump and mirrors the three application buckets to the external destination
   ([11.3](#113-what-a-backup-run-writes)).

The job is a periodic job of the scheduler. The scheduler records the last run in the database. When the scheduler
starts a new interval, it queues the job at once, then again every 24 hours.

### 11.1.1 Job retries

| Setting | Value |
| --- | --- |
| Schedule | every `1d` |
| Maximum deliveries | 2 |
| Backoff before the retry | 30 minutes |

A run that fails is retried once after 30 minutes. If the retry also fails, the message goes to the dead-letter queue
(see [13. Maintenance and upgrades](13-maintenance-and-upgrades.md#137-dead-letters)).

### 11.1.2 Solo mode and platform mode

The module works in both modes. The Markdown copy needs a working storage. The infrastructure backup needs an
external destination. The `backup.run` job runs in whichever process executes the scheduled jobs (the worker, or the
API process when the worker runs inline; the admin page shows this as "worker inline").

## 11.2 Configure the external destination

<!-- SCREENSHOT: Backup destination settings in `/admin/impostazioni` with the test button -->
<!-- ![Backup destination settings in `/admin/impostazioni` with the test button](../../images/en/11-backup-and-restore-1.png) -->

The destination is an S3-compatible bucket outside the instance. You can set it in two ways:

- **Environment variables** (at the start of the process):

  | Variable | Required | Example |
  | --- | --- | --- |
  | `NOCT_BACKUP_S3_BUCKET` | Yes, or the backup stays off | `notturni-backup` |
  | `NOCT_BACKUP_S3_ENDPOINT_URL` | Yes for non-AWS providers | `https://s3.example.com` |
  | `NOCT_BACKUP_S3_REGION` | Depends on the provider | `eu-central-1` |
  | `NOCT_BACKUP_S3_ACCESS_KEY_ID` | Yes, with the secret | `<key id>` |
  | `NOCT_BACKUP_S3_SECRET_ACCESS_KEY` | Yes, with the key ID | `<secret>` |

- **Admin settings** (`backup_s3` section, in **Platform settings**). A saved section replaces all the
  `NOCT_BACKUP_S3_*` variables as a group. The saved secret is encrypted with `NOCT_SECRETS_KEY`. Saving and
  deleting the section require a step-up (see [11.2.2](#1122-step-up-for-the-destination)). Details are in
  [docs/CONFIGURATION.md](../../../CONFIGURATION.md#web-settings-precedence-secrets-and-operations).

Rules that apply to both:

- With no bucket, the module does not write the infrastructure backup. The log line
  `NOCT_BACKUP_S3_BUCKET non configurato: backup infrastrutturale disattivato` (backup disabled) is written at each
  run. The Markdown copy continues.
- The saved destination requires an access key ID and a secret. The ambient AWS role is not used for a saved
  destination.
- The bucket must be different from the application buckets. The API refuses a backup bucket with the same name as
  a content, avatar or audit bucket.
- The destination must be **external**: a different provider or, at least, a different account from the content
  storage. A backup in the same storage as the data does not protect against loss of that storage.
- The backup contains all the personal data of the instance. Record the destination in your register of processing
  activities. For the GDPR implications, see [14. GDPR and compliance](14-gdpr-and-compliance.md).

### 11.2.1 Test the destination

Call `POST /api/v1/admin/settings/backup-s3/test` with an empty body to test the saved destination (or the environment
destination when nothing is saved). A body with `bucket`, `access_key_id` and the secret tests that destination
instead, and saves nothing. The test writes and then deletes one random object. It does not create the bucket.
The test is limited to 10 runs per hour per user. A test with an empty body needs no step-up. A test whose body
carries any value needs a step-up token (see [11.2.2](#1122-step-up-for-the-destination)).

### 11.2.2 Step-up for the destination

These operations need a step-up token, sent in the header `X-Noct-Step-Up`:

| Operation | Endpoint | Step-up |
| --- | --- | --- |
| Save the destination | `PUT /api/v1/admin/settings/backup-s3` | Always |
| Delete the saved destination | `DELETE /api/v1/admin/settings/backup-s3` | Always |
| Test with values in the body | `POST /api/v1/admin/settings/backup-s3/test` | Only when the body is not empty |
| Test with an empty body | `POST /api/v1/admin/settings/backup-s3/test` | No |

To get the token, follow the procedure in [10.7](10-security.md#107-step-up-confirmation):

1. Call `POST /api/v1/admin/step-up` with the Super Admin password (and the `code` when MFA is active).
2. Read `step_up_token` from the `200` response.
3. Send the save or test request with the header `X-Noct-Step-Up: <step_up_token>`. The token is valid for 5 minutes.

Example, with `$TOKEN` holding the access token of a Super Admin and `$STEP` the step-up token:

```bash
curl -s -X POST https://notturni.example.com/api/v1/admin/settings/backup-s3/test \
  -H "Authorization: Bearer $TOKEN" -H "X-Noct-Step-Up: $STEP" \
  -H "Content-Type: application/json" \
  -d '{"bucket":"notturni-backup","endpoint_url":"https://s3.example.com","access_key_id":"<key id>","secret_access_key":"<secret>"}'
```

Without a valid token the API answers `403` with `code: step_up_required`.

The response holds `ok`. When `ok` is `false`, the field `error` is one of:

| `error` | Meaning |
| --- | --- |
| `dns` | The endpoint host does not resolve. |
| `write` | The object could not be written. Check the credentials and the bucket permissions. |
| `delete` | The object was written but could not be deleted. The write permission is present; check the delete permission. |
| `timeout` | The endpoint did not answer in time. |

The storage server text is never returned, so read the server log if the error is not enough.

## 11.3 What a backup run writes

One run does the following, in this order.

1. **Ensure the bucket.** The module calls `ensure_bucket` on the destination. A failure is logged as a warning, and
   the run continues. Some providers do not grant bucket creation to a restricted key, so the bucket must already exist.
2. **Dump the database.** The module starts `pg_dump` with `--format custom` (the PostgreSQL custom archive format)
   on the database named in `NOCT_DATABASE_URL`. The password is passed in the `PGPASSWORD` environment variable,
   not on the command line. The dump is kept in memory and then uploaded.
3. **Upload the dump.** The object key is:

   ```text
   postgres/{database}-{YYYYMMDDTHHMMSSZ}.dump
   ```

   For example `postgres/notturni-20261205T020000Z.dump`. The time is UTC.
4. **Mirror the buckets.** The module copies every object of three buckets, in this order: the content bucket
   (`NOCT_S3_BUCKET_CONTENT`, default `notturni-content`), the avatar bucket (default `avatars`) and the audit bucket
   (default `notturni-audit`). Each object is written with the key:

   ```text
   s3/{source-bucket}/{object-key}
   ```

   The content type of each object is kept. Existing objects with the same key are overwritten.

The run succeeds when the upload and all the copies succeed. A failure at any step stops the run and the job is retried.
An interrupted run can leave a partial set of mirrored objects. The next run rewrites them.

The worker logs `backup completato` (backup completed) with the dump key and the number of mirrored objects.

> **Note:** A mirror copies each object through the worker process, one at a time, and loads the object in memory.
> Plan the worker memory for the size of your largest object.
>
> **Note:** The mirror uses fixed keys, so a later run overwrites the earlier copy of an object. Only the database
> dump has a timestamp in its name. Enable object versioning at the destination if you need older copies of files.

## 11.4 Check the backups

Check the destination after the first run, and then once per month.

1. Open the destination with an S3 client of your choice (for example `aws s3`, `rclone` or the provider console).
2. Confirm that a file exists under `postgres/`, with a time stamp from the last 24 hours.
3. Confirm that objects exist under `s3/notturni-content/`, `s3/avatars/` and `s3/notturni-audit/`.
4. Check the worker log for the line `backup completato`:

   ```bash
   podman compose logs worker | grep -i "backup"
   ```

   On Kubernetes use `kubectl logs deploy/worker`.

5. Check the failure count in the monitoring endpoint, if you use it. The `backup.run` job result appears in
   `noct_worker_jobs_total`. See [12. Monitoring](12-monitoring.md).

Run the restore test in [11.11](#1111-test-restore) on a schedule too. A backup that has never been restored is not
proven.

## 11.5 Local storage and what is not covered

With `NOCT_STORAGE_BACKEND=localstorage`, the files are on the server disk. The `backup` module mirrors only object
storage. It does not copy local files. The content is then not in the destination unless you copy it yourself.

- **Compose:** the files are in the volume `storage_data`, mounted at `/data/storage` in the backend container.
- **Kubernetes:** the files are on the volume of the backend, at `/data/storage`.
- **VM without containers:** the files are in `/var/lib/notturni/storage`.

Back up the directory with a file-level tool, for example `restic` or `rsync`. The same tool should copy the directory
to a location that is outside the host. See [docs/INSTALL.md](../../../INSTALL.md) for the VM procedure.

The following data is not in the backup module at all:

- The `.env` file, the Kubernetes Secret, and the Helm values. Keep a copy in your secret store.
- The Garage data, if you use Garage. Garage needs its own backup procedure.
- The NATS JetStream data. The event stream keeps messages for 7 days, the job stream for 14 days and the dead-letter
  stream for 30 days. A restore does not bring them back. Messages that were pending at the time of the failure are
  lost, so check for the business effect of any notifications that were queued.
- The Redis data. Redis holds the cache and the rate-limit counters. A restore does not need them.
- The container images and the source code. Rebuild them from the tagged release.

## 11.6 Secrets needed for a restore

A dump holds the data, but some values are needed to read it. Keep these values outside the database and outside
the cluster.

| Value | Why it is needed |
| --- | --- |
| `NOCT_SECRETS_KEY` (and `NOCT_SECRETS_SALT`, if set) | It decrypts the TOTP secrets, the Git sync credentials, the web-saved secrets and the tenant SMTP passwords stored in the dump. Without it these values are unreadable. |
| `NOCT_JWT_SECRET` | It signs the access tokens, the signed links and the derived codes. Access tokens are short-lived, so a new value only forces sign-in again. The TOTP and Git values sealed with the derived key need it while `NOCT_SECRETS_KEY` is not set. |
| Object storage keys | They are needed to read the content bucket and to write to the destination. |
| `NOCT_BACKUP_S3_*` | They are needed to read the backup itself. Keep a copy of the destination credentials in the secret store. |

A database dump holds the sealed secrets, not the key. Store the key separately.

## 11.7 Manual database dump

Use a manual dump before an upgrade, before a migration, and before a change that you cannot undo. The chart
documentation also recommends a dump before every `helm upgrade` to a new app version.

Compose:

```bash
podman compose exec postgres sh -c 'pg_dump -U "$POSTGRES_USER" -Fc "$POSTGRES_DB"' > notturni-$(date +%F).dump
```

Kubernetes:

```bash
kubectl -n notturni exec deploy/notturni-postgres -- \
  sh -c 'pg_dump -U "$POSTGRES_USER" -Fc "$POSTGRES_DB"' > notturni-$(date +%F).dump
```

On a VM with PostgreSQL installed on the host:

```bash
sudo -u postgres pg_dump -Fc notturni > notturni-$(date +%F).dump
```

`-Fc` writes the custom format. Only this format works with `pg_restore`. The file contains personal data: store it
encrypted, and delete it when the retention period you define is over.

Check that the dump is readable:

```bash
pg_restore --list notturni-2026-12-05.dump | head -20
```

The command lists the table of contents without restoring anything.

## 11.8 Restore procedure

Use this procedure to rebuild an instance on the same version of Notturni. Use a new, empty database. Do not restore
on top of a database that is in use.

> **Warning:** Restoring into a database that holds data replaces it. Make a new dump of the current state first, if
> you need to keep it. Restoring an old dump brings back personal data that users may have asked you to delete. See
> [11.12](#1112-retention-and-deletion).

### 11.8.1 Prepare the instance

1. Install the same release of Notturni as the one that made the backup. Use the same `NOCT_SECRETS_KEY`,
   `NOCT_SECRETS_SALT` and `NOCT_JWT_SECRET` as before the failure.
2. Stop the services that write to the database. On Compose:

   ```bash
   podman compose stop backend worker frontend
   ```

   On Kubernetes:

   ```bash
   kubectl -n notturni scale deploy/backend deploy/worker deploy/frontend --replicas=0
   ```

3. Start only PostgreSQL and make sure the database is empty. A new Compose stack creates an empty database:

   ```bash
   podman compose up -d postgres
   ```

### 11.8.2 Restore the dump

1. Download the dump from the destination to a secure location on the host.
2. Restore it with the same database name and user. The `-i` flag forwards standard input into the container, and
   `sh -c` makes the container read `POSTGRES_USER` and `POSTGRES_DB`:

   ```bash
   podman compose exec -i postgres sh -c 'pg_restore -U "$POSTGRES_USER" -d "$POSTGRES_DB" --clean --if-exists --no-owner' < notturni-2026-12-05.dump
   ```

   `--clean --if-exists` drops the objects that the dump holds before it creates them again. `--no-owner` skips the
   ownership statements, which refer to the original database user.

   On Kubernetes, use `kubectl -n notturni exec -i deploy/notturni-postgres -- sh -c '...' < notturni-2026-12-05.dump`
   with the same `sh -c` command.

3. Read the output for errors. `pg_restore` returns an error for an object it cannot create. Investigate each error
   before you start the services.

### 11.8.3 Start and check

1. Start the services:

   ```bash
   podman compose up -d backend worker frontend
   ```

   On Kubernetes, scale the deployments back to one replica or to the previous count.

2. Check the migrations. The output must show every migration as applied:

   ```bash
   podman compose exec backend noct-ctl migrate status
   podman compose exec backend noct-ctl migrate verify
   ```

   `migrate status` shows the state of each migration. `migrate verify` compares the manifests with the database.

3. Check the health endpoints:

   ```bash
   curl -s http://localhost:8000/api/v1/health
   ```

4. Sign in with an administrator account. Check that the settings page shows the saved sections, and that
   `noct-ctl settings show` lists them. A section with a `secrets_unreadable` problem means that the key is different
   from the one used at backup time ([11.6](#116-secrets-needed-for-a-restore)).

5. Restore the files ([11.9](#119-restore-the-files)) before you let users sign in. Otherwise the images and
   the media of the posts are missing.

## 11.9 Restore the files

The backup module does not provide a restore command. The mirror stores objects under `s3/{bucket}/`. Copy them back
to the buckets with an S3 client:

1. List the mirrored objects under `s3/notturni-content/`, `s3/avatars/` and `s3/notturni-audit/` in the destination.
2. Copy each prefix back to the bucket of the same name, without the leading `s3/{bucket}/` part of the key. Use
   the endpoint and the credentials of the **target** storage, not of the backup destination.
3. Check the result: open one post with an image, and one avatar.

The bucket names come from `NOCT_S3_BUCKET_CONTENT`, `NOCT_S3_BUCKET_AVATARS` and `NOCT_S3_BUCKET_AUDIT` (defaults
`notturni-content`, `avatars` and `notturni-audit`). If the target instance uses other names, copy each prefix to
the new name, and set the variables to the new names before you start the services.

With local storage, copy the directory that you backed up with your file-level tool back to
`/data/storage` (Compose or Kubernetes) or to `/var/lib/notturni/storage` (VM).

## 11.10 Restore the audit archive

When archiving is enabled (`NOCT_AUDIT_ARCHIVE_ENABLED=true`, the default), the audit maintenance job runs once per day.
It archives each completed ISO week to the private audit bucket, and then deletes the events older than the retention
window. It never deletes events newer than the last archived week. The restore command puts the events of one archived
week back into the database:

```bash
podman compose exec backend noct-ctl audit restore 2026w36
```

The argument is the ISO week, in the format `YYYYwWW`.

To run the maintenance now, without waiting for the daily job, use:

```bash
podman compose exec backend noct-ctl audit maintain
```

Retention is set in **Platform settings** (default 35 days, minimum 7; archives 365 days by default). Events older than the window are not shown in
the audit log page. See [6.9](06-admin-dashboard.md#69-audit-register-adminregistro).

## 11.11 Test restore

A restore test proves that the dump, the keys and the procedure work. Run it at least every quarter, and after every
change of the database version or the backup destination.

Rules for the test:

- Use a separate host, or a separate Compose project with its own volumes. Never restore the test over the production
  database.
- Use the same release of Notturni and the same secrets as production. Use a copy of the key, not the production
  key file.
- Do not send email from the test instance. Remove or disable the SMTP settings and the backup destination on the
  test instance, so that it cannot write to the production destination.
- Use synthetic data for any test you record in documents. The dump contains personal data, so do not share it.

Procedure:

1. Download the most recent `postgres/*.dump` object.
2. Run `pg_restore --list` on it.
3. Restore it into an empty database on the test instance ([11.8.2](#1182-restore-the-dump)).
4. Run `migrate status` and `migrate verify`.
5. Start the services and sign in with an administrator account.
6. Check one published post, one image, one saved settings section and the audit log.
7. Write the date, the dump name, the result and the time that the restore took in your operations log.

## 11.12 Retention and deletion

- **The module never deletes a dump.** Each run adds a new `postgres/*.dump` object, and nothing removes the old ones.
  Set a lifecycle rule at the destination, for example to delete objects with the prefix `postgres/` after 30 days.
  Choose the retention to match your register of processing activities.
- **Mirrored objects are overwritten, not versioned.** Enable object versioning at the destination if you need to
  restore an older copy of a file.
- **Deleted personal data comes back with an old dump.** When a user asks for erasure, the erasure applies to the live
  instance. A restore from an older dump brings the user back until the erasure runs again. After a restore, check the
  GDPR requests of the last retention period, and repeat any erasure that is due. See
  [14. GDPR and compliance](14-gdpr-and-compliance.md).
- **The audit archive has its own retention.** The archive is written to the audit bucket. Set its retention to match the
  audit retention period in your register.

## 11.13 Failures and their causes

| Symptom | Likely cause | Action |
| --- | --- | --- |
| Log: `NOCT_BACKUP_S3_BUCKET non configurato` at each run | No destination is set. | Set the variables or the `backup_s3` section. |
| Log: `pg_dump non eseguibile` | The `pg_dump` binary is missing from the worker image. The image installs `postgresql-client`. | Rebuild the worker image. Check the Kubernetes image tag. |
| Log: `pg_dump fallito:` followed by the server message | `pg_dump` returned an error. The text after the colon is the cause. | Read the message. Rebuild the worker image if the client is older than the server. |
| Log: `URL del database non valido` | `NOCT_DATABASE_URL` cannot be parsed. | Check the URL. Percent-encode special characters in the password. |
| Log: `bucket di backup non verificato: proseguo` (backup bucket unchecked, continuing) | The bucket could not be created or checked. The run continues. | Create the bucket once with the provider console. |
| The job reaches the dead-letter queue | Both attempts failed. | Read the reason with `noct-ctl dead-letters`, fix the cause, and wait for the next daily run. |
| Upload fails with a credentials error | Wrong key, secret or endpoint. | Run the destination test ([11.2.1](#1121-test-the-destination)). |
| A saved `backup_s3` section shows `secrets_unreadable` | `NOCT_SECRETS_KEY` changed since the section was saved. | Restore the original key, or delete the section and enter the destination again. |
| The Markdown copy is missing for a post | The copy is written when the `posts.post.published` event is handled. A deleted post produces no copy. A storage error makes the event retry. | Check the worker log and the dead-letter queue for the event. |

---

Previous: [10. Security](10-security.md) · [Index](../README.md) · [Next: 12. Monitoring](12-monitoring.md)
