# 13. Maintenance and upgrades

This chapter covers the routine work of running an instance: the `noct-ctl` command-line tool, schema migrations,
module changes, dead letters and the outbox, account recovery, and the procedure for an upgrade. It also explains the
versioning of releases and what a rollback can and cannot undo.

Most commands in this chapter run inside the backend container. The examples use Podman Compose. On Kubernetes, run the
same command with `kubectl -n notturni exec deploy/backend -- noct-ctl ...`. On a virtual machine without containers, run
the installed binary through `systemd-run` as shown in [docs/INSTALL.md](../../../INSTALL.md#412-backup-update-diagnostics).

## Contents

- [13.1 Routine tasks](#131-routine-tasks)
- [13.2 The noct-ctl command](#132-the-noct-ctl-command)
- [13.3 Schema migrations](#133-schema-migrations)
- [13.4 Module changes](#134-module-changes)
- [13.5 Accounts and passwords from the command line](#135-accounts-and-passwords-from-the-command-line)
- [13.6 Object storage bootstrap](#136-object-storage-bootstrap)
- [13.7 Dead letters](#137-dead-letters)
- [13.8 Outbox](#138-outbox)
- [13.9 Audit log maintenance](#139-audit-log-maintenance)
- [13.10 Web settings from the command line](#1310-web-settings-from-the-command-line)
- [13.11 Versions and release tags](#1311-versions-and-release-tags)
- [13.12 Upgrade procedure](#1312-upgrade-procedure)
- [13.13 Rollback](#1313-rollback)
- [13.14 Maintenance checklist](#1314-maintenance-checklist)

## 13.1 Routine tasks

| Task | How often | Where to read more |
| --- | --- | --- |
| Check the health endpoints and the status report | Daily, or by alert | [12. Monitoring](12-monitoring.md) |
| Check the backup destination and run a restore test | Daily check, quarterly test | [11. Backup and restore](11-backup-and-restore.md) |
| Check the dead letters and the outbox | Daily, or by alert | [13.7](#137-dead-letters), [13.8](#138-outbox) |
| Review the open moderation queues and reports | As your policy requires | [7. Moderation](07-moderation.md) |
| Review the audit log and the GDPR requests | Weekly | [6.9](06-admin-dashboard.md#69-audit-register-adminregistro), [6.13](06-admin-dashboard.md#613-gdpr-requests-admingdpr) |
| Review the list of Super Admin and Administrator accounts | Monthly | [6.3](06-admin-dashboard.md#63-users-adminutenti) |
| Review the API tokens in use | Quarterly | [10.9](10-security.md#109-api-tokens) |
| Apply the upgrades of the release | With each release | [13.12](#1312-upgrade-procedure) |
| Rotate the secrets that your policy requires | Yearly, or after an incident | [10.11.4](10-security.md#10114-rotating-a-secret) |

## 13.2 The noct-ctl command

`noct-ctl` is the administration tool. It ships in the backend image, and in the `noct-ctl` binary of the release. It reads
the same environment variables as the API. When the database is reachable, it also reads the settings saved from the
web, the same way the API does.

| Command | What it does | Changes data |
| --- | --- | --- |
| `validate` | Checks all manifests and the relations between the modules, including drift. Intended for CI. | No |
| `modules` | Lists the compiled modules and their state. | No |
| `openapi` | Prints the OpenAPI document of the active modules. | No |
| `migrate plan` | Shows what `generate` would write, without writing it. | No |
| `migrate generate` | Writes the next SQL migration and updates `schema.lock.json`. Developer command. | Writes files |
| `migrate lock` | Updates only `schema.lock.json`, after you wrote a migration by hand. Developer command. | Writes files |
| `migrate apply` | Applies the migrations of the binary that are missing from the database. | Yes |
| `migrate status` | Shows the state of each migration: applied, to apply, or modified. | No |
| `migrate verify` | Compares the manifests with the real database. | No |
| `migrate dev` | Developer command. Generates the migrations of all modules and applies the files from disk. | Yes |
| `outbox` | Shows the outbox: messages waiting and published, per kind and subject, and the last stuck error. | No |
| `dead-letters` | Lists the messages in the dead-letter stream, with reason and payload. | No |
| `token create --name <name>` | Creates a core API token and prints it once. | Yes |
| `audit maintain` | Runs the audit maintenance now. | Yes |
| `audit restore <week>` | Restores the events of an archived ISO week (for example `2026w36`). | Yes |
| `user create --email <e> --username <u>` | Creates an active account with role `utente`. The password is read from standard input. | Yes |
| `user reset-password --email <e>` | Sets a new password, revokes the sessions and writes an audit entry. The password is read from standard input. | Yes |
| `garage-bootstrap` | Brings Garage to the expected state: node layout, application key and buckets. Idempotent. | Yes |
| `settings show` | Lists the settings saved from the web, with their modification date and whether a secret is present. No values. | No |
| `settings reset <section>` | Deletes a saved section, so that the values return to the environment. Does not need `NOCT_SECRETS_KEY`. | Yes |

The global option `--modules` (or `NOCT_MODULES`) selects the module set that the command uses.

Examples:

```bash
podman compose exec backend noct-ctl validate
podman compose exec backend noct-ctl migrate status
podman compose exec backend noct-ctl modules
```

> **Note:** The commands that write to a file (`migrate generate`, `migrate lock`, `migrate dev`) are for developers working on
> the source code. They do not belong on a running instance.

## 13.3 Schema migrations

### 13.3.1 Automatic migrations

By default, the API applies the migrations at start (`NOCT_AUTO_MIGRATE=true`). It does this in two steps:

1. It migrates the core, which holds the module state table.
2. It reads the set of active modules, and migrates each one.

An advisory lock in PostgreSQL makes this safe when several API replicas start together. Each applied migration is logged
as `migrazione applicata` (migration applied), with the module, the version and the name.

The worker never migrates: `NOCT_AUTO_MIGRATE` is `false` for the worker in the manifests and in the Helm chart. The worker
relies on the API to do it. On a new install, start the API first.

### 13.3.2 Manual migrations

Set `NOCT_AUTO_MIGRATE=false` when you want to apply the migrations at a time that you choose. The API then starts
against a database that can lack the pending migrations, so run `migrate apply` before you send traffic.

```bash
podman compose exec backend noct-ctl migrate status
podman compose exec backend noct-ctl migrate apply
podman compose exec backend noct-ctl migrate verify
```

Read the output of each command:

- `migrate status`: every row must show `applied`. A row marked `modified` means that the SQL file that the binary contains
  differs from the file that was applied. Do not continue. Find the release that matches the database, and stop the upgrade.
- `migrate verify`: the manifests must match the database. A difference means that the schema drifted, and the drift
  must be explained before you continue.

### 13.3.3 Rules for migrations

- A migration can drop data or change a column. Take a database dump before every upgrade ([11.7](11-backup-and-restore.md#117-manual-database-dump)).
- Migrations are checksummed. Do not edit an applied migration file. A changed file makes the migration show as `modified`
  in `migrate status`.
- Do not run `migrate apply` on a database that serves users unless the release notes ask for it. Test the migration on a copy first.
- The migrations of a disabled module stay in the database. Disabling a module does not drop its tables.

## 13.4 Module changes

Optional modules are switched on and off at run time. A change does not need a restart. The API writes the desired state to
the database, and every replica applies it within a few seconds. The full list of modules, their dependencies and the
effects of switching one off are in [8. Modules](08-modules.md).

Only a Super Admin can change modules. There is no toggle in the dashboard. Use the API:

| Method | Route | Effect |
| --- | --- | --- |
| `GET` | `/api/v1/admin/modules` | Lists all modules: `enabled` (desired), `active` (running in the replica that answers), `pending`, `error`, `requires` and `required_by`. |
| `POST` | `/api/v1/admin/modules/{name}/enable` | Turns the module on. Idempotent. |
| `POST` | `/api/v1/admin/modules/{name}/disable` | Turns the module off. Idempotent. Disabling keeps the data and the tables. |

Each change writes an audit entry: `module.enabled` or `module.disabled`.

The response rules are:

- `404` for an unknown module.
- `400` for a core module. Core modules are always active.
- `400` when you enable a module whose dependency is off. The error names the missing modules.
- `400` when you disable a module that an active module requires.
- Disabling `auth_mfa` needs a step-up token in the header `X-Noct-Step-Up` ([10.7](10-security.md#107-step-up-confirmation)).

Example, from a shell that holds a Super Admin token:

```bash
curl -s -H "Authorization: Bearer $TOKEN" http://localhost:8000/api/v1/admin/modules
curl -s -X POST -H "Authorization: Bearer $TOKEN" http://localhost:8000/api/v1/admin/modules/newsletter/enable
```

Check the state after a change. A module with `pending: true` has a desired state that the running replica has not applied
yet. A module with an `error` field has failed to apply, for example after a failed migration. The system retries it every
30 seconds. Read the error, fix the cause, and check the module again.

Use `noct-ctl modules` on the server to see the same state without a token.

> **Note:** `NOCT_MODULES` seeds the module table only when the database is empty. Changing it on an installed instance has no
> effect. See [4.1](04-configuration.md#411-sources-and-precedence) and [8.2](08-modules.md).

## 13.5 Accounts and passwords from the command line

Use these commands when the normal recovery paths do not work, for example when no email can be sent.

### 13.5.1 Create an account

```bash
printf '%s\n' 'new-password-of-at-least-10-characters' | \
  podman compose exec -i backend noct-ctl user create --email editor@example.com --username editor
```

The account is active and has the role `utente`. The command prints the ID of the new account and nothing else. The
password is read from standard input and is never an argument. Do not keep the password in a file or in the shell
history. To give the account a higher role, use the admin pages or the API.

### 13.5.2 Reset a password

```bash
podman compose exec backend noct-ctl user reset-password --email admin@example.com
```

On a terminal the command prompts for the password without echo. The command then revokes every session of the account and
writes an audit entry. The account holder must sign in again. This is the recovery path for solo mode without SMTP
([10.2.2](10-security.md#1022-password-change-and-reset)).

### 13.5.3 Super Admin password

To change the password of an existing Super Admin, use the web interface while you are signed in, or the
`user reset-password` command above. Changing `NOCT_SUPER_ADMIN_PASSWORD` in the environment does not change an existing
account ([5.2.4](05-first-start.md#524-changing-the-super-admin-later)).

## 13.6 Object storage bootstrap

`noct-ctl garage-bootstrap` brings a Garage deployment to the state that Notturni expects: the node layout, the application
key and the buckets. The command is idempotent, so you can run it again after a change.

```bash
podman compose exec backend noct-ctl garage-bootstrap
```

The Compose stack runs this step in the `garage-bootstrap` service. Run it by hand only when that service failed, or when you
changed the Garage configuration.

For S3 and local storage, the settings are in [9. Storage and email](09-storage-and-email.md). Changing the storage
backend or its buckets is guarded: the API refuses the change while the database refers to stored files. See
[docs/CONFIGURATION.md](../../../CONFIGURATION.md#storage-change-guard).

## 13.7 Dead letters

<!-- SCREENSHOT: Dead-letter and failed-job section of the admin pages, with one failed job open -->
<!-- ![Dead-letter and failed-job section of the admin pages, with one failed job open](../../images/en/13-maintenance-and-upgrades-1.png) -->

When a background job fails for good, or when its retries are used up, the message goes to the dead-letter stream. The
stream keeps messages for 30 days.

Read the dead letters:

```bash
podman compose exec backend noct-ctl dead-letters
```

For each message, the command prints:

- the kind of message (event or job), and the subject, for example `backup.run`;
- the ID of the message, and the consumer that failed;
- the number of deliveries;
- the reason, and the payload.

The message is not re-sent by any command in this release. The dead letter stays in the stream until the retention expires.
Use the procedure below:

1. Read the reason and the payload. The reason is the error that the last delivery returned.
2. Fix the cause. For example, correct the SMTP settings or the backup credentials.
3. Decide whether the action still matters. An email that was due a week ago may no longer apply.
4. If the action still matters, repeat it by hand from the admin pages, or create the record again. For a scheduled job, wait
   for the next scheduled run.

The status report shows the number of dead letters in `backlog.dlq_messages`, and the alert in
[12.13](12-monitoring.md#1213-alerts) fires on a value above zero.

## 13.8 Outbox

The transactional outbox holds the events and the jobs that a change has produced, until the relay publishes them to NATS.
The change and its outbox row are written in the same database transaction, so an event is never lost in the gap between the
change and the publish.

Check the outbox:

```bash
podman compose exec backend noct-ctl outbox
```

The output has one row for each kind and subject, with the count of messages waiting (`in attesa`) and the count
published (`pubblicati`). If a message is stuck, the last line names the subject and the last error.

Indicators:

- `noct_outbox_pending` and `noct_outbox_oldest_age_seconds` in the monitoring endpoint ([12.5](12-monitoring.md#125-metrics)).
  The Zabbix template uses 500 pending messages and 300 seconds as thresholds.
- `noct_outbox_relay_failed_total`: failed relay attempts. A rising value means that the relay cannot reach NATS.

If the backlog grows, check NATS first. Then check the worker, which runs the consumers.

## 13.9 Audit log maintenance

The audit maintenance job runs once per day. It archives the completed ISO weeks to the private audit bucket, and it deletes
the events older than the retention window. You can also run it now:

```bash
podman compose exec backend noct-ctl audit maintain
```

Restore one archived week with `audit restore <week>`. The full procedure is in [11.10](11-backup-and-restore.md#1110-restore-the-audit-archive).

The retention is set in **Platform settings** (default 35 days, minimum 7 days; the archives expire after 365 days by default). A retention below 7 days makes the job skip
the deletion, and it logs a warning.

## 13.10 Web settings from the command line

Some infrastructure settings are saved from the web: SMTP, storage, Turnstile, the four SSO providers, and the backup destination.
Each saved section replaces the environment values of its group. Use the commands below to see the state, and to return a
section to the environment:

```bash
podman compose exec backend noct-ctl settings show
podman compose exec backend noct-ctl settings reset smtp
```

`settings show` never prints a value. `settings reset <section>` accepts `smtp`, `storage`, `turnstile`, `sso_google`,
`sso_microsoft`, `sso_github`, `sso_linkedin` and `backup_s3`. The reset does not check the storage change guard, so use it
with care on an instance that has files. The command writes the audit action `platform.settings_reset`.

Use `settings reset` when a section cannot be read, for example after the key `NOCT_SECRETS_KEY` changed. The full rules are in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md#web-settings-precedence-secrets-and-operations) and in
[10.11](10-security.md#1011-secrets-what-they-are-and-how-to-protect-them).

## 13.11 Versions and release tags

Notturni uses one version number for the whole project: the backend, the modules, the frontend, the Helm chart and the
container images carry the same number. The version appears in `GET /api/v1/monitor/status` (`version`), in the
`noct_build_info` metric.

Each release is recorded in the [CHANGELOG](../../../../CHANGELOG.md). The entry lists what was added, changed, fixed and
left as a known limit. Read the entry before you upgrade across more than one version.

Container images use the version as their tag. Pin a tag in production. The Helm chart also has `develop` builds, whose
tag changes over time. Do not use them in production (see [docs/HELM.md](../../../HELM.md)).

## 13.12 Upgrade procedure

Follow the same steps for every method. The method-specific commands are listed after the steps.

1. **Read the release notes.** Check the CHANGELOG entry for the new version, the known limits, and any step marked
   as manual.
2. **Take a database dump.** Use the manual dump in [11.7](11-backup-and-restore.md#117-manual-database-dump). Keep a copy
   of the file outside the host.
3. **Check the current state.** Run `migrate status` and `migrate verify` on the running instance. Note any `modified` row
   or any drift.
4. **Deploy the new version.** Use the method in the table below.
5. **Check the migrations.** Run `migrate status`. Every row must show `applied`.
6. **Check the health.** Call `GET /api/v1/health/ready`, and the status report. The `status` must be `ok`, or `degraded`
   for a known reason.
7. **Check the modules.** Compare `GET /api/v1/admin/modules` with the list you recorded before the upgrade. Check the
   `enabled`, `pending` and `error` fields of each module.
8. **Test the main flows.** Sign in, open a space, publish a test post, and check the backup job in the next run.

| Method | Command |
| --- | --- |
| Compose (single host) | `cd ~/notturni && git pull`, then `podman compose up -d --build backend worker frontend` (drop `worker` in solo mode). |
| Kubernetes with the manifests | Set the new `newTag` in `k8s/kustomization.yaml`, then `kubectl apply -k .`. Migrations run at API start. |
| Helm | `helm upgrade notturni helm/notturni -n notturni -f <your values file>`. Use the same `-f` file as the previous release. |
| VM without containers | Build the new binaries, install them, restart the services. See [docs/INSTALL.md](../../../INSTALL.md#412-backup-update-diagnostics). |

> **Warning:** A Helm upgrade with local storage restarts the pod, so the instance has a short outage. Plan a window.

## 13.13 Rollback

A rollback has two parts: the software and the data. Restoring the software is easy. Restoring the data is not.

- **Software.** Redeploy the previous image tag, or the previous binaries. On Helm, `helm rollback notturni <revision> -n notturni`
  restores the chart objects.
- **Data.** A migration that ran stays applied after a rollback. Helm rollback does not reverse it. If the previous release
  cannot run on the migrated database, restore the database from the dump you took in step 2 of the upgrade procedure
  ([11.8](11-backup-and-restore.md#118-restore-procedure)). Restoring the dump also restores the data written after the dump
  was taken, so decide with the owner what to do with those changes.

Check the status after a rollback with `migrate status`, and check the health endpoint.

## 13.14 Maintenance checklist

Use this checklist after each upgrade and once a quarter.

1. [ ] The status report is `ok`, and the readiness endpoint answers.
2. [ ] `migrate status` shows every migration as `applied`, and `migrate verify` shows no drift.
3. [ ] The backup job ran in the last 24 hours, and the dump is in the destination ([11.4](11-backup-and-restore.md#114-check-the-backups)).
4. [ ] The restore test succeeded in the last quarter ([11.11](11-backup-and-restore.md#1111-test-restore)).
5. [ ] The dead letters and the outbox are empty, or each item has an owner ([13.7](#137-dead-letters), [13.8](#138-outbox)).
6. [ ] The modules match the list you documented ([13.4](#134-module-changes)).
7. [ ] The Super Admin and Administrator accounts are the ones you expect, and each has MFA ([10.8](10-security.md#108-protections-for-the-super-admin-account)).
8. [ ] The API tokens in use still have an owner ([10.9](10-security.md#109-api-tokens)).
9. [ ] The audit archive is written each week ([13.9](#139-audit-log-maintenance)).
10. [ ] The secrets are where your policy says, and the copy of `NOCT_SECRETS_KEY` is still readable ([10.11.2](10-security.md#10112-why-noct_secrets_key-is-the-critical-secret)).

---

Previous: [12. Monitoring](12-monitoring.md) · [Index](../README.md) · [Next: 14. GDPR and compliance](14-gdpr-and-compliance.md)
