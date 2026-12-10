# 14. GDPR and compliance

This chapter explains how Notturni supports the obligations of the operator under the General Data Protection Regulation
(GDPR, Regulation (EU) 2016/679) and the NIS2 Directive ((EU) 2022/2555). It covers the rights of data subjects that the
platform implements, the request process in the admin pages, the retention periods in the code, the personal data that
an instance holds, the processors that you must register, and the technical measures that the platform provides.

This chapter is a technical description. It is not legal advice. The operator decides the legal basis, the retention
periods and the contracts with processors. Have your data protection officer (DPO) or a lawyer review the privacy notice
and the register of processing activities.

## Contents

- [14.1 Roles: controller and processor](#141-roles-controller-and-processor)
- [14.2 Personal data in an instance](#142-personal-data-in-an-instance)
- [14.3 Rights of data subjects in the platform](#143-rights-of-data-subjects-in-the-platform)
- [14.4 Access and portability: data export](#144-access-and-portability-data-export)
- [14.5 Erasure: account deletion](#145-erasure-account-deletion)
- [14.6 Requests received outside the platform](#146-requests-received-outside-the-platform)
- [14.7 Admin procedure for a request](#147-admin-procedure-for-a-request)
- [14.8 Retention periods in the code](#148-retention-periods-in-the-code)
- [14.9 Privacy notice and cookie policy](#149-privacy-notice-and-cookie-policy)
- [14.10 Processors and transfers](#1410-processors-and-transfers)
- [14.11 Technical measures](#1411-technical-measures)
- [14.12 Audit trail as evidence](#1412-audit-trail-as-evidence)
- [14.13 NIS2 notes](#1413-nis2-notes)
- [14.14 Compliance checklist](#1414-compliance-checklist)

## 14.1 Roles: controller and processor

In a Notturni instance, the operator who runs the platform is normally the **controller** for the personal data of its
users. The operator decides why and how the data is processed. The space owners who write content are users, not
controllers, unless the operator delegates that role to them by contract.

Set the controller details in **Privacy and cookies** (`/admin/legale`). The fields are in
[6.11.1](06-admin-dashboard.md#6111-controller-details). The privacy notice shows them in every language.

Third parties that handle data for the operator are **processors**. Section [14.10](#1410-processors-and-transfers) lists
them. Each processor needs a data processing agreement.

## 14.2 Personal data in an instance

The table lists the personal data that an instance stores. The column **Where** names the table or the module that holds it.

| Category | Examples | Where |
| --- | --- | --- |
| Account | Username, email address, password hash (Argon2), platform role, active flag, MFA status | `users` (core) |
| Sign-in | Refresh sessions (hash of the token, expiry), last use, failed attempts | `user_sessions` (core), rate-limit counters (Redis or memory) |
| Second factor | TOTP secret (encrypted), email codes (hashed, 10-minute validity) | `auth_mfa` |
| External identity | Provider and provider user ID, linked to the account | `auth_sso` |
| Profile | Display name, pen name, bio, avatar, languages, interests, follows | `profiles`, `interests`, `users` |
| Content | Spaces, posts, drafts, comments, fragments, uploaded media, bibliography, links | `blogs`, `posts`, `comments`, `fragments`, media storage |
| Audit | Actor, IP address, action, target, payload | `audit` (core), audit archive |
| Newsletter | Subscriber email address, confirmation state, campaign delivery | `newsletter` |
| Custom SMTP | SMTP user name, sender address, host, port, sealed password | `newsletter_smtp_user`, `newsletter_smtp_blog` |
| Reports | Reporter, reason, note on a post or comment | `reports` |
| Monitoring | Client IP address in the monitor authentication-failure log | Log output |
| Backups | Everything in the database, and the mirrored objects | The backup destination ([11](11-backup-and-restore.md)) |

A pending reader sign-up stores an email address for 30 minutes. The purge job removes it (see [14.8](#148-retention-periods-in-the-code)).

The module `gdpr` relies on each module that holds personal data. The manifests of these modules declare the data they hold,
so that export and erasure can reach them: `auth_mfa`, `auth_sso`, `comments`, `newsletter`, `fragments`, `discovery`,
`reports`, `git_sync`, `wiki`, `custom_domains` and the core crates for users, blogs, posts, audit and authentication.

## 14.3 Rights of data subjects in the platform

| Right | Article | How the platform supports it |
| --- | --- | --- |
| Access and portability | Art. 15 and 20 | The user downloads a JSON export from the profile, or the administrator runs an export. See [14.4](#144-access-and-portability-data-export). |
| Rectification | Art. 16 | The user edits the profile, the username (once every 5 days, see [user manual](../user/03-profile.md)) and the email address with a verified change. |
| Erasure | Art. 17 | The user deletes the account, or the administrator runs an erasure after a second approval. The account is anonymised. See [14.5](#145-erasure-account-deletion). |
| Restriction and objection | Art. 18 and 21 | The administrator can suspend or deactivate an account. The user can delete content or leave a space. |
| Withdraw consent | Art. 7 | The newsletter subscriber unsubscribes. Cookies and consent are described in the cookie policy ([14.9](#149-privacy-notice-and-cookie-policy)). |

The legal deadline for a request is **30 days** from receipt (Art. 12). The request queue shows the deadline and marks
overdue requests.

## 14.4 Access and portability: data export

### 14.4.1 What the export contains

The export is a JSON snapshot of all the data linked to the account. It covers:

- the profile;
- the spaces the user owns;
- the posts and comments the user wrote, anywhere on the instance, because they remain the user's own text;
- the saved fragments;
- the follows in both directions, as IDs only;
- the follow-list privacy setting (`follow_lists_private`);
- the API tokens: name, prefix and dates. The secret and its hash are never included;
- the audit events where the user is the actor, up to 1000, the most recent first;
- every custom-domain claim, including a claim that is still pending or failed.

The `verification_token` of a custom domain is never included. It is an operational secret, not personal data.

The format is free-form. Each module adds its own section, so the object changes with the active modules.

For the newsletter and the tenant SMTP rows, the export includes the stored data but not the SMTP password.

### 14.4.2 Self-service export

A signed-in user calls `GET /api/v1/users/me/export-data`. The request is recorded in the request queue as completed, with the
note `self-service`.

### 14.4.3 Administrator export

1. Open **GDPR requests** (`/admin/gdpr`). The table needs the `gdpr` module.
2. Record the request if it did not come through the platform ([14.6](#146-requests-received-outside-the-platform)).
3. Open the request and click **Run export**. The export downloads at once, and the request is closed as completed. The
   message **Export downloaded and request closed** appears.

An export does not need a second approval.

## 14.5 Erasure: account deletion

### 14.5.1 What erasure does

Notturni erases the account by **anonymisation**. It does not delete the `users` row. The reason is that a user can own a
public space with collaborators, or can have commented on other people's spaces. Deleting the row would either block the
operation or remove content that belongs to third parties.

When an account is erased:

- **Deleted in full:** the sessions (the user is logged out everywhere), the API tokens, the pending email MFA codes, the SSO
  identities, the social links, the saved fragments, the follows in both directions, and the memberships as collaborator on
  other people's spaces.
- **Replaced:** the username and the email address are replaced with unique anonymous values. The display name becomes
  `Utente eliminato` (Deleted user).
- **Blocked:** `is_active` is set to `false`. The account cannot sign in, and existing tokens and sessions stop working at
  once.
- **Kept, but anonymous:** the owned spaces, posts and comments remain. Each one is shown with the anonymous author name,
  because the display name is resolved from the account at read time.
- **Logged:** the event `user.account_deleted` is written to the audit log **before** the anonymisation, so the actor label
  still holds the original username and email.

Erasure of a Super Admin is refused (`400`).

### 14.5.2 Self-service deletion

A signed-in user calls `DELETE /api/v1/users/me` with the body `{"confirm_username": "<own username>"}`. The server answers
`204`. The username must match the current one exactly, or the answer is `400`. This route has no password check. The
dashboard form is the place where the user confirms the action.

### 14.5.3 Erasure requested by an administrator

The administrator records the request, then a **second administrator** approves it. The administrator who recorded the request
cannot approve it. Then the request is executed. See [14.7](#147-admin-procedure-for-a-request).

### 14.5.4 Storage objects

When an account is erased, its stored objects (for example avatars and media) are deleted from the storage. If a deletion
fails, the job `gdpr.retry_objects` runs every 5 minutes and retries it, up to 3 deliveries. Check the dead letters if an
object remains after several hours ([13.7](13-maintenance-and-upgrades.md#137-dead-letters)).

Restore from backup does not undo an erasure. An older dump brings the account back until the erasure runs again. Check the
requests of the period after a restore ([11.12](11-backup-and-restore.md#1112-retention-and-deletion)).

## 14.6 Requests received outside the platform

A data subject can ask by email, by letter or in person. The platform cannot receive those requests, so the administrator
records them:

1. In **GDPR requests**, click **New request (received out of band)**.
2. Enter the username of the account, the type (export or deletion), and a note. The note is required. Write who asked,
   how, and when, for example `email of 2026-12-03 from the data subject`.
3. Save. The request is recorded with the name of the creating administrator, and the deadline starts from the receipt.

The API route is `POST /api/v1/admin/gdpr`, with the body `{username, type, note}`.

The form takes the username of an existing account. A request from a person without an account cannot be recorded in the
queue. Handle it by hand, and keep the written answer in your register.

## 14.7 Admin procedure for a request

<!-- SCREENSHOT: Privacy requests page `/admin/gdpr` with one request open -->
<!-- ![Privacy requests page `/admin/gdpr` with one request open](../../images/en/14-gdpr-and-compliance-1.png) -->

The GDPR queue is at `/admin/gdpr`. The statuses are **Open**, **Approved**, **Completed** and **Rejected**. The list shows
the open requests first, sorted by deadline.

| Type | Steps |
| --- | --- |
| Export | 1. Open the request. 2. Click **Run export**. 3. Store the download in a secure place and send it to the data subject by a secure channel. |
| Deletion | 1. The recording administrator waits. 2. A second administrator opens the request and clicks **Approve**. 3. An administrator clicks **Run deletion**. 4. The message **Account anonymised** confirms the result. |
| Rejection | 1. Click **Reject**. 2. Enter the reason. A reason is required. 3. Confirm. The request is closed as rejected. |

Rules:

- A deletion needs an approver who is different from the recorder. The API answers `403` otherwise.
- A deletion can run only after the approval.
- The deletion is irreversible.
- Every step writes an audit event: `gdpr.request_created`, `gdpr.request_approved`, `gdpr.request_rejected`,
  `gdpr.export_executed` and `gdpr.deletion_executed`.
- Requests submitted by the users themselves appear as completed, with the note `self-service`.

Keep the request, the note, the answer and the date in your register, for the period the operator defines.

> **Note:** The `gdpr` module must be enabled for the request queue and the export route to work. See [8. Modules](08-modules.md).

## 14.8 Retention periods in the code

These periods are in the code. You can change some of them in the admin settings. The others are fixed.

| Data | Period | Where it is set | What happens at the end |
| --- | --- | --- | --- |
| Audit log | 35 days by default, minimum 7, maximum 3650 | **Platform settings** (`audit_retention_days`) or `NOCT_AUDIT_RETENTION_DAYS` | The daily maintenance job archives completed ISO weeks to the audit bucket and deletes the events older than the window. See [13.9](13-maintenance-and-upgrades.md#139-audit-log-maintenance). |
| Audit archives (weekly files with IP addresses) | 365 days by default, minimum 30, maximum 3650, never fewer than the audit log | **Platform settings** (`audit_archive_retention_days`) or `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS` | The daily maintenance job deletes the archive files whose week ended before the window. A deleted week cannot be restored. |
| Refresh session | 30 days | `NOCT_JWT_REFRESH_TOKEN_TTL_DAYS` | The session expires. The user signs in again. |
| Access token | 15 minutes | `NOCT_JWT_ACCESS_TOKEN_TTL_MINUTES` | The token expires. The frontend renews it. |
| Pending reader sign-up | 30 minutes | Fixed in the code | The purge job `auth.reader_signup.purge` deletes the expired sign-ups every 15 minutes. |
| Email of an anonymous commenter | Not stored in clear: a keyed hash is kept with the comment, for blocks | Fixed in the code | Since 0.3.16 the clear-text column is dropped. An upgrade from a version before 0.3.2 must pass through a release from 0.3.2 to 0.3.15 first: its hourly job converts the stored emails, and the 0.3.16 migration stops while a clear email remains. |
| Password reset code | 10 minutes | Fixed in the code | The code is invalid after expiry. |
| Email MFA code | 10 minutes | Fixed in the code | The code is invalid after expiry. |
| MFA challenge at sign-in | 5 minutes | Fixed in the code | The user signs in again. |
| Step-up token | 5 minutes | Fixed in the code | The protected action needs a new step-up. |
| Newsletter confirmation | 48 hours | Fixed in the code | The pending subscription expires. |
| Deleted space | 30 days in the grace period | Fixed in the code | The job `blogs.purge_deleted` deletes the space and its data after the grace period, once a day. |
| Erasure request deadline | 30 days from receipt | Fixed in the code | The queue marks the request as overdue. |
| Federation cache of remote results | 15 minutes in memory, 60 minutes with Redis | Fixed in the code | The cache expires. |
| Dead letters | 30 days | NATS stream configuration | The stream drops the message. |
| Event stream | 7 days | NATS stream configuration | The stream drops the message. |
| Job stream | 14 days | NATS stream configuration | The stream drops the message. |
| Backup dumps | No limit in the code | Lifecycle rule at the destination | Nothing is deleted by Notturni. Set a lifecycle rule ([11.12](11-backup-and-restore.md#1112-retention-and-deletion)). |
| Monitor logs with IP addresses | No limit in the code | Log system | Set the rule in your log system. A 30-day period is a common choice. |

Record the periods you choose in your register of processing activities. The privacy notice reads the audit period and
the session period from the settings, so keep them in line with the text you publish.

## 14.9 Privacy notice and cookie policy

The **legal** module publishes two pages: the privacy notice at `/p/privacy`, and the cookie policy at `/p/cookie-policy`. The
texts are templates in Italian and English. The page adapts them to the features that the instance uses. For example, the
federation and the newsletter sections appear only when those features are on.

The texts state the retention periods and the processors that apply to your instance. Check them after each change of
module, storage, email or identity provider.

The texts are templates. They are not legal advice. Have a lawyer review them, in particular the list of providers, the
transfers outside the EU and the retention periods. The procedure is in [6.11](06-admin-dashboard.md#611-privacy-and-cookies-adminlegale).

The frontend has no cookie banner. Its consent text is the checkbox of the newsletter sign-up, which links to the privacy
notice. Check the cookie policy against the cookies that your deployment sets. The session cookies of the platform are `noct_refresh_token` and `noct_csrf_token`. Both are needed for
sign-in and for the protection against cross-site requests ([10.3](10-security.md#103-sessions-tokens-and-cookies)).

## 14.10 Processors and transfers

A processor handles personal data on your behalf. Each processor needs a data processing agreement (Art. 28), an entry in
the register, and a line in the privacy notice. A transfer outside the EU needs an assessment under Chapter V of the GDPR.

Check these services when you choose them. The list depends on your configuration.

| Service | Personal data | When it is a processor | Notes |
| --- | --- | --- | --- |
| Hosting provider | All data | Always | Choose a provider in the EU, and record the location. |
| SMTP provider (global) | Email address, message content | When SMTP is configured | Transactional mail: password reset, MFA codes, newsletters. |
| SMTP provider (tenant) | Subscriber addresses, campaign content, and in solo the confirmation tokens | When a space or a user configures its own SMTP | The operator must allow it (`custom_smtp_allowed`, default off). |
| S3 object storage | Media, avatars, posts copy, audit archive | When S3 is used | Choose the provider and the region. Garage on your own host is not a third party. |
| Backup destination | Full database dump and objects | When `NOCT_BACKUP_S3_*` is set | Must be external. Record it, preferably in the EU. |
| Cloudflare Turnstile | Visitor data for the captcha | When Turnstile is configured | The widget loads scripts from `challenges.cloudflare.com`. |
| SSO providers (Google, Microsoft, GitHub, LinkedIn) | Account data from the provider | When the provider is enabled | Each provider is a separate controller for its own service. |
| Moderation service | Uploaded images | When `image_moderation` is on | The compose stack runs it as a service of your own stack. |
| Federation peers | Public posts of shared spaces, search queries | When `federation` is on | Each peer is a separate instance. See [14.13](#1413-nis2-notes) and [15. Federation and directory](15-federation-and-directory.md). |

Web settings add processors. A custom SMTP provider, an external S3 storage set from the web, or a Turnstile or SSO account
is a processor. Record each one when you save its settings. The export includes the tenant SMTP rows, without the password,
so a user can see which provider handles their newsletter.

## 14.11 Technical measures

The platform provides these measures. They support the GDPR principles of security and data protection by design.

- **Encryption in transit.** The API and the frontend run on HTTPS in production. The session cookie has the `Secure` flag
  (`NOCT_SESSION_COOKIE_SECURE=true`). HSTS is set at the ingress ([10.10.3](10-security.md#10103-other-headers)).
- **Encryption at rest of secrets.** The TOTP secrets, Git credentials and the web-saved secrets are encrypted with
  `NOCT_SECRETS_KEY` ([10.11](10-security.md#1011-secrets-what-they-are-and-how-to-protect-them)). Encryption of the disks
  and the database volume is your responsibility. Use the options of your storage class or hosting provider.
- **Password storage.** Passwords are hashed with Argon2. The clear value is never stored or logged.
- **Access control.** Roles restrict the admin pages and the API. Step-up protects the most sensitive actions
  ([10.7](10-security.md#107-step-up-confirmation)).
- **Second factor.** MFA is available to every user, and the Super Admin account can require it ([10.5](10-security.md#105-multi-factor-authentication)).
- **Rate limits.** Sign-in, sign-up and reset are limited per IP and per email ([10.4](10-security.md#104-rate-limits)).
- **Audit trail.** Sensitive actions are logged with the actor, the time and the IP address ([14.12](#1412-audit-trail-as-evidence)).
- **Minimal logs.** Logs do not contain passwords, codes or tokens. The monitor log holds IP addresses, and you set its retention.
- **Data minimisation in the export and the erasure.** The export excludes secrets. The erasure removes personal data that
  does not belong to other people.

## 14.12 Audit trail as evidence

The audit log is the evidence of what the platform and its administrators did. Use it to answer questions such as:

- Who changed a role, when, and from which address?
- Who approved an erasure, and who ran it?
- When did a Super Admin sign in, and did the sign-in fail?
- Which module was switched off, and when?
- Which settings were saved, and which were tested?

Each event holds the actor, the channel (Web, API or System), the target, the space alias, the IP address and a payload. The
step-up events record the reason of a failure, not the password or the code. The settings events record field names, not
values.

Keep the archive. The audit archive is written to the audit bucket before the events leave the database. Set a retention for
the bucket that matches the period in your register. See [6.9](06-admin-dashboard.md#69-audit-register-adminregistro) and
[11.10](11-backup-and-restore.md#1110-restore-the-audit-archive).

## 14.13 NIS2 notes

NIS2 requires the operators of essential and important services to manage cyber risk, to report significant incidents, and
to keep records. The points below are technical facts about the platform. They are not a compliance assessment.

- **Incident detection.** Monitoring, the status report, the authentication-failure counter and the audit log support the
  detection of an incident ([12](12-monitoring.md)).
- **Access and identity.** MFA, step-up and the Super Admin rules reduce the risk of account takeover ([10.5](10-security.md#105-multi-factor-authentication),
  [10.8](10-security.md#108-protections-for-the-super-admin-account)).
- **Business continuity.** Backups, a tested restore and a rollback procedure support recovery ([11](11-backup-and-restore.md),
  [13.13](13-maintenance-and-upgrades.md#1313-rollback)).
- **Supply chain.** Each processor and each federation peer is a dependency. Keep the list in [14.10](#1410-processors-and-transfers)
  current.
- **Reporting.** The platform does not send incident notifications to the authority. Your incident procedure must define who
  reports, to whom, and in which time frame. The logs and the audit events are the input for that report.

Some NIS2 duties are organisational: policies, training, and management responsibility. The platform cannot provide them.

Federation is an operator choice. A peer receives what your instance shares with it. Read [15. Federation and directory](15-federation-and-directory.md)
before you enable it.

## 14.14 Compliance checklist

Use this checklist before you open the instance to users, and once a year.

1. [ ] The controller details are set in **Privacy and cookies** ([14.1](#141-roles-controller-and-processor)).
2. [ ] The privacy notice and the cookie policy are published and reviewed by a lawyer or the DPO ([14.9](#149-privacy-notice-and-cookie-policy)).
3. [ ] Each processor in [14.10](#1410-processors-and-transfers) has a contract, a register entry and a privacy notice line.
4. [ ] The retention periods in [14.8](#148-retention-periods-in-the-code) match the register, and the audit retention is set.
5. [ ] The backup destination is external, records its location, and has a lifecycle rule ([11.2](11-backup-and-restore.md#112-configure-the-external-destination)).
6. [ ] Disks, the database volume and the storage are encrypted, if your hosting allows it.
7. [ ] Every Super Admin and Administrator has MFA ([10.8](10-security.md#108-protections-for-the-super-admin-account)).
8. [ ] The GDPR request queue is checked every week, and no request is overdue.
9. [ ] Two administrators are named for the approval of erasure requests.
10. [ ] The procedure for a personal-data breach is written, and it names who reports to the authority and in which time frame.
11. [ ] A test export and a test erasure ran on a test account, and the result was recorded.
12. [ ] The copy of `NOCT_SECRETS_KEY` is stored outside the database and the cluster ([10.11.2](10-security.md#10112-why-noct_secrets_key-is-the-critical-secret)).

---

Previous: [13. Maintenance and upgrades](13-maintenance-and-upgrades.md) · [Index](../README.md) · [Next: 15. Federation and directory](15-federation-and-directory.md)
