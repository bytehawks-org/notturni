# 6. Admin dashboard

This chapter describes every page under `/admin` for platform staff. It covers who can open each page,
what each control does, the rules and limits that apply, and the steps for the common tasks. The
moderation queues are in [7. Moderation](07-moderation.md). The module pages and their settings are in
[8. Modules](08-modules.md), and the storage and email settings are in [9. Storage and email](09-storage-and-email.md).

The administration area is the set of pages under `/admin`. The layout is `frontend/src/app/admin/layout.tsx`.
Only the roles listed in [6.2](#62-who-sees-what) can open it. Other users are sent to `/dashboard`.

## Contents

- [6.1 Overview (`/admin`)](#61-overview-admin)
- [6.2 Who sees what](#62-who-sees-what)
- [6.3 Users (`/admin/utenti`)](#63-users-adminutenti)
- [6.4 Spaces (`/admin/blog`)](#64-spaces-adminblog)
- [6.5 Moderation (`/admin/moderazione`, `/admin/moderazione-commenti`)](#65-moderation-adminmoderazione-adminmoderazione-commenti)
- [6.6 Static pages (`/admin/pagine`)](#66-static-pages-adminpagine)
- [6.7 Site texts (`/admin/testi`)](#67-site-texts-admintesti)
- [6.8 Platform settings (`/admin/impostazioni`)](#68-platform-settings-adminimpostazioni)
- [6.9 Audit register (`/admin/registro`)](#69-audit-register-adminregistro)
- [6.10 Identity and SEO (`/admin/seo`)](#610-identity-and-seo-adminseo)
- [6.11 Privacy and cookies (`/admin/legale`)](#611-privacy-and-cookies-adminlegale)
- [6.12 Newsletter (`/admin/newsletter`)](#612-newsletter-adminnewsletter)
- [6.13 GDPR requests (`/admin/gdpr`)](#613-gdpr-requests-admingdpr)
- [6.14 Known Git hosts (`/admin/git-sync`)](#614-known-git-hosts-admingit-sync)
- [6.15 Federation (`/admin/federazione`)](#615-federation-adminfederazione)
- [6.16 Step-up: confirming sensitive actions](#616-step-up-confirming-sensitive-actions)
- [6.17 Common tasks](#617-common-tasks)

## 6.1 Overview (`/admin`)

The overview is the first page of the administration area. It has five parts.

<!-- SCREENSHOT: Administration overview with the KPI row, the open queues card, the services card and the monitoring card -->
<!-- ![Administration overview](../../images/en/admin-dashboard-1.png) -->

### 6.1.1 Header

- **Signed in as** `@<username> · <role>`. The role is the stored platform role, for example `super_admin`.
- A status dot with the text **all systems operational** when no service reports `down`. A service with the
  status `not configured` does not change the text. When one service reports `down`, the text changes to
  **a service is not responding**.
- **\<mode\> mode**, the deployment mode, for example `platform mode`.

### 6.1.2 Key figures

Four tiles show the totals from `GET /api/v1/admin/overview`:

| Tile | Value | Sub-line |
| --- | --- | --- |
| **accounts** | All accounts | `<n> new in the last 7 days` |
| **spaces** | All spaces | `<n> suspended` |
| **published posts** | Posts with state published | None |
| **audit entries today** | Audit events recorded since the start of the day | None |

### 6.1.3 Open queues

Five rows, each with a count and an **Open →** link:

| Row | Count | Link |
| --- | --- | --- |
| Open reports | Open reports on spaces and posts | `/admin/blog?state=reported` |
| Pending comments | Comments waiting for approval | `/admin/moderazione-commenti` |
| Posts in review | Posts with the review state | `/admin/moderazione` |
| Hidden posts | Posts hidden by a moderator | `/admin/moderazione` |
| Suspended spaces | Spaces with the suspension flag | `/admin/blog` |

A count of zero is shown in grey. The rows come from the `queue_*` fields and `blogs_suspended` of the
overview response.

### 6.1.4 Services

The **Services** card lists each service that the API probes, with one of three labels:

| Label | Meaning |
| --- | --- |
| **ok** | The service answered the probe |
| **down** | The service did not answer. The header dot turns to **degraded**. |
| **not configured** | The service is not set up in this instance |

The list always starts with `postgres`, which the API always reports as **ok**. The next entries come from the backends that the API probes on the instance (for example Redis,
NATS and the object storage, depending on the deployment). The `moderation` entry is always last. It shows
**not configured** when no moderation service URL is set.

### 6.1.5 Monitoring

The **Monitoring** card shows three numbers:

- **Outbox pending**: events and jobs in the transactional outbox that have not been published yet.
- **Oldest pending (s)**: the age, in seconds, of the oldest pending outbox entry. A value that keeps growing
  means that the worker does not drain the outbox.
- **Dead-letter messages**: messages that ended in the dead letter on the bus.

The card reads the three numbers directly from the database and the bus, even when the monitor endpoints are
off. A value that cannot be read within 2 seconds shows `—`. If `NOCT_MONITORING_TOKEN` is not set, the card
also shows the text **Monitoring endpoints are off: set NOCT_MONITORING_TOKEN to enable them.** The monitor
endpoints and their token are described in [12. Monitoring](12-monitoring.md).

### 6.1.6 Section shortcuts

Below the cards, the overview shows one tile for each section that the role can use. Each tile has a
title and a short description. The tiles are **Users**, **All spaces**, **Moderation**, **Comment
moderation**, **Static pages** and **Audit register**. A moderator sees only **Comment moderation**.

In `solo` mode, a Super Admin also sees the setup banner. See [5.4](05-first-start.md#54-the-setup-wizard).

## 6.2 Who sees what

The platform has four roles. The stored values are shown in code font. The labels in the interface are
in English, from `frontend/src/messages/en.json`, key `AdminUsers.role`.

| Stored value | Label | Description |
| --- | --- | --- |
| `super_admin` | Super admin | Full control. Only this role changes the settings, the infrastructure, the modules, the storage, the email and the SSO credentials. |
| `amministratore` | Administrator | Manages users, spaces, posts, the audit register, the pages, the texts and the SEO. Cannot assign or remove the Administrator or Super admin role, deactivate an administrator, or reset an administrator's password. |
| `moderatore` | Moderator | Moderates comments. |
| `utente` | User | An ordinary account. |

> **Note:** the stored values `amministratore` and `moderatore` are Italian. Use these values when you write
> a query against the database or the API. The interface shows **Administrator** and **Moderator**.

### 6.2.1 Menu entries by role

The menu is built in `frontend/src/app/admin/layout.tsx`. The table lists each entry and the roles that see it.

| Menu entry | Section | Route | Super Admin | Administrator | Moderator | Mode |
| --- | --- | --- | --- | --- | --- | --- |
| Static pages | Content | `/admin/pagine` | Yes | Yes | No | Both |
| All spaces | Content | `/admin/blog` | Yes | Yes | No | Both |
| Moderation | Moderation | `/admin/moderazione` | Yes | Yes | No | Both |
| Comments | Moderation | `/admin/moderazione-commenti` | Yes | Yes | Yes | Both |
| Users | Users | `/admin/utenti` | Yes | Yes | No | Platform only |
| Collaborators | Users | `/admin/utenti/nuovo` | Yes | No | No | Solo only |
| Identity and SEO | Site | `/admin/seo` | Yes | Yes | No | Both |
| Site texts | Site | `/admin/testi` | Yes | Yes | No | Platform only |
| Privacy and cookies | Site | `/admin/legale` | Yes | Yes | No | Both |
| Newsletter | Site | `/admin/newsletter` | Yes | Yes | No | Both |
| Platform settings | System | `/admin/impostazioni` | Yes | No | No | Both |
| Known Git hosts | System | `/admin/git-sync` | Yes | No | No | Both |
| Federation | System | `/admin/federazione` | Yes | No | No | Both, when `federation` is active |
| Audit register | System | `/admin/registro` | Yes | Yes | No | Both |
| GDPR requests | System | `/admin/gdpr` | Yes | Yes | No | Both |
| Setup wizard | System | `/admin/setup` | Yes | No | No | Solo only |

Two rules apply to the menu:

- The layout redirects a user who has neither an administrator nor a moderator role to `/dashboard`.
- The **Federation** entry is shown only to a Super Admin, and only when the `federation` module is active.
  The layout reads the active module list from `GET /api/v1/admin/config`.

Some entries call the API routes of an optional module: **Identity and SEO** (`branding`), **Privacy and
cookies** (`legal`), **Newsletter** (`newsletter`), **Known Git hosts** (`git_sync`), **GDPR requests** (`gdpr`) and
**Federation** (`federation`). The API registers the routes of a module only while the module is active. Check the
module list in [8. Modules](08-modules.md) before you send a user to one of these pages.

### 6.2.2 Permissions by API route

The API enforces the same rules. The table lists the routes of the core administration module
(`crates/noct-admin/api.toml`). The route name is the API path.

| API route | Super Admin | Administrator | Moderator |
| --- | --- | --- | --- |
| `GET /admin/overview` | Yes | Yes | Yes |
| `GET /admin/users`, `PATCH /admin/users/{user_id}`, `POST /admin/users/{user_id}/reset-password` | Yes | Yes | No |
| `POST /admin/users` (create an account) | Yes | No | No |
| `GET /admin/blogs`, `PATCH /admin/blogs/{blog_id}`, `POST /admin/blogs` | Yes | Yes | No |
| `GET /admin/posts`, `PATCH /admin/posts/{post_id}` | Yes | Yes | No |
| `GET /admin/audit-log` | Yes | Yes | No |
| `PUT /admin/site-texts/{locale}` | Yes | Yes | No |
| `GET` and `PATCH /admin/config` | Yes | No | No |
| `GET /admin/modules`, `POST /admin/modules/{name}/enable`, `POST /admin/modules/{name}/disable` | Yes | No | No |
| `GET`, `PUT`, `DELETE` of `/admin/settings/smtp`, `/storage`, `/turnstile`, `/sso/{provider}`, `/backup-s3`, and the `test` routes | Yes | No | No |
| `POST /admin/step-up` | Yes | No | No |

Moderator access to comments uses the comments routes of the `comments` module, described in
[7. Moderation](07-moderation.md).

## 6.3 Users (`/admin/utenti`)

**Users** is the account list. It is available to a Super Admin and to an Administrator. It is not
available in `solo` mode, where the menu hides it.

<!-- SCREENSHOT: Users table with the search field, the role dropdowns, the MFA pills and the status buttons -->
<!-- ![Users table](../../images/en/admin-dashboard-2.png) -->

### 6.3.1 The table

The table has one row for each account. The rows are sorted by creation date, oldest first.

| Column | Content |
| --- | --- |
| **User** | `@username` and the email address |
| **Platform role** | A dropdown with the four roles (see [6.3.3](#633-change-a-role)) |
| **Spaces** | Number of spaces owned by the account |
| **MFA** | **On** or **Off** |
| **Member since** | Creation date |
| **Last seen** | Date of the last access, or **Never** |
| **Status** | **Active** or **Deactivated**, and the button that changes it |
| **Actions** | **Reset password**, and the confirmation controls |

### 6.3.2 Search and export

- **Search** matches the text against the username and the email address. The match is a case-insensitive
  substring, so `%` and `_` are plain characters. The list reloads when the search text changes.
- **Export CSV** downloads `notturni-utenti.csv` from the list on screen. The file has the columns
  `username`, `email`, `platform_role`, `is_active`, `mfa_enabled`, `blogs_count`, `created_at`, `last_seen_at`.
  The file contains personal data. Store it according to your GDPR procedure.
- The button is disabled when the list is empty.

### 6.3.3 Change a role

1. Find the account. Open the role dropdown in its row.
2. Select the new role. A note dialog opens with the title **Change for @\<username\>**.
3. Write the reason in the note. The note is required and must have at least 3 characters. It is written to
   the audit register.
4. Click **Confirm**. The row updates. If the server refuses the change, the error text appears under the dropdown.

Rules for the change:

- **Only a Super Admin** can grant or remove the **Administrator** or **Super admin** role, and only a Super Admin
  can change an account that already has one of these roles. An Administrator sees these options disabled.
- A Super Admin who grants or removes **Super admin**, or promotes a user to **Administrator**, must confirm
  with step-up ([6.16](#616-step-up-confirming-sensitive-actions)).
- **The last Super Admin cannot be demoted.** The API returns the error `The last Super Admin cannot be demoted.`
  In the Italian interface the same error reads `Non si può retrocedere l'ultimo Super Admin.`
- The role dropdown is disabled for an account that has an Administrator or Super admin role, when the actor is
  an Administrator.

### 6.3.4 Deactivate and reactivate an account

1. In the row, click **Deactivate** (or **Reactivate** for an inactive account).
2. Write the note in the dialog. The dialog is marked as dangerous when you deactivate. The note is required.
3. Click **Confirm**.

Rules and effects:

- You cannot deactivate your own account. The button does not appear in your own row, and the API refuses the request.
- An Administrator cannot deactivate an Administrator or a Super Admin. Only a Super Admin can deactivate an Administrator.
- Deactivating a Super Admin needs step-up.
- Deactivating an account **revokes every open session** and invalidates the tokens already issued. The account
  cannot sign in until it is reactivated.
- Reactivating an account does not restore its sessions. The user signs in again.
- The audit register records `user.activated` or `user.deactivated`, with the note.

### 6.3.5 Reset a password

1. Click **Reset password** in the row.
2. Click **Confirm** in the prompt **Send reset code?**, or **Cancel**.
3. The server starts the same email flow as **Forgot password**. The user receives an email with the reset code.
   The row then shows **Email sent**.

The admin never sees the new password, and the platform does not show it. The request is rate limited to 20
requests per 5 minutes for each user. The API refuses the request in these cases:

- The account is deactivated (`400`, `The user is not active.`). Reactivate the account first.
- The target is an Administrator or a Super Admin, and the actor is an Administrator who is not the target.
  Only a Super Admin can reset the password of another administrator.

Each request writes the audit event `user.password_reset_triggered`. Use this action only when the user has access
to the email address on the account. For an account without email access, use the recovery command in
[13. Maintenance and upgrades](13-maintenance-and-upgrades.md).

## 6.4 Spaces (`/admin/blog`)

**All spaces** lists every space on the instance, with the owner, visibility, post count, open reports and state.
It also handles reports and moderation actions on a space. It is available to a Super Admin and to an
Administrator.

<!-- SCREENSHOT: All spaces table with a space selected and the reports side panel open, showing the action radio buttons and the note field -->
<!-- ![All spaces with the reports panel](../../images/en/admin-dashboard-3.png) -->

### 6.4.1 The list

- **Search** matches the slug, the title or the owner's username.
- **State filters** are chips: **All**, **Reported**, **Active**, **Suspended**, **Paused**, **Pending deletion**.
  The filter **Reported** shows spaces with open reports. The page reads the query parameter `state`, so the link
  from the overview opens the filtered list.
- The summary line counts the spaces and the spaces with open reports.
- The table columns are **Space** (title and slug), **Owner**, **Visibility**, **Posts**, **Reports** and **State**.
  Click a row to open the side panel.

The state of a space is one of: **Active**, **Suspended**, **Paused** (the owner paused it), **Pending deletion**
(the owner deleted it and the 30-day grace period runs). A space that is pending deletion can be restored by its owner
during the grace period.

### 6.4.2 Create a space for a user

> **Platform mode only.** The form does not appear in `solo` mode.

The form **Create a space for a user** is at the top of the page. It creates a space and assigns it to an
active account. It does not send an email.

| Field | Rule |
| --- | --- |
| **Address (slug)** | Lowercase letters, digits and single hyphens. At most 63 characters. Short names (3 characters or fewer) and reserved names are allowed. Site routes and infrastructure names are refused. |
| **Space title** | Required |
| **Owner (email or username)** | An active account |
| **Visibility** | **Public**, **Members**, **Private** |
| **Type** | **Blog**. The field also lists **Wiki** and **Documentation** when the instance enables them. The field is hidden when only **Blog** is available. |

The naming rules are in [5.6.3](05-first-start.md#563-rules-for-a-space-created-by-an-administrator). Click
**Create space** to submit. The action is written to the audit register. The success message reads `Space “<slug>” assigned to @<owner>.`

### 6.4.3 Moderate a space

Click a row to open the side panel. The panel shows:

- The title, the owner, the creation date, the number of posts, the owner's MFA state and the owner's email domain.
- The open reports, with the reason (**Spam**, **Abuse**, **Illegal**, **Other**), the reporter, the date, the post
  and the reporter's note.
- The actions you can take, as radio buttons.
- A required note for the audit register, with at least 3 characters.

The actions depend on the current state of the space:

| Action | Shown when | Effect |
| --- | --- | --- |
| **Suspend space** | The space is not suspended | The space becomes unreachable and read only, the owner included. The open reports are closed as actioned. |
| **Hide reported posts only** | The space is not suspended | Each post with an open report becomes hidden. The space stays up. The reports are closed as actioned. |
| **Deactivate owner account** | Always | The owner's account is deactivated, its sessions are revoked, and the space is suspended. The reports are closed as actioned. |
| **Dismiss reports** | Always | No change to the space. The open reports are closed as dismissed. |
| **Restore space** | The space is suspended | Lifts the suspension. |

Rules:

- The action button is disabled until the note has at least 3 characters.
- An Administrator cannot deactivate the owner when the owner is an Administrator or a Super Admin.
- Nobody can deactivate their own account through this action.
- Deactivating the owner when the owner is a Super Admin needs step-up.
- Every action writes an audit event: `blog.suspended`, `blog.unsuspended`, `blog.reported_posts_hidden`,
  `user.deactivated` or `blog.reports_dismissed`.
> **Requires the `reports` module.** The panel calls the reports routes (`/admin/blogs/{blog_id}/reports` and
> `/admin/blogs/{blog_id}/action`). Every action closes the open reports of the space: **Dismiss reports** closes
> them as dismissed, the other actions as actioned.

The **Open space ↗** link opens the public space.

## 6.5 Moderation (`/admin/moderazione`, `/admin/moderazione-commenti`)

Post moderation and comment moderation are described in [7. Moderation](07-moderation.md). The overview
links to both pages.

## 6.6 Static pages (`/admin/pagine`)

**Static pages** edits the pages of the platform site, such as **About** or **Contacts**. These pages are
served under `/p/<slug>`. Only an Administrator or a Super Admin can open the page.

> **Requires the `pages` module** (optional, enabled by default). The site pages are managed by this module.

<!-- SCREENSHOT: Static pages list filtered by language, with the New page button and one draft page -->
<!-- ![Static pages list](../../images/en/admin-dashboard-4.png) -->

### 6.6.1 List and language

- **Search by title or slug** filters the list on the page.
- The **Language** field filters the list by a two-letter language code. A language with no page shows the text
  `No page found for language "<locale>".`
- Each row shows the title, the path `/<slug>`, the language code and the state, **published** or **draft**.
- **Edit** opens the page editor. **Close** returns to the list.

### 6.6.2 Create a page

1. Click **New page**.
2. Enter the **Slug** and the **Language** (a two-letter code, such as `it` or `en`), then the **Title**.
3. Select **Publish now** to publish the page at once. Leave it cleared to save a draft.
4. Click **Create**. The page list shows the new page. **Cancel** closes the form without saving.

The slug is the path segment after `/p/`. Choose a slug that does not collide with an existing page.

## 6.7 Site texts (`/admin/testi`)

**Site texts** rewrites the texts of the home page and of the newsletter box, one language at a time. The public
reads come from `GET /site-texts`. The page is available only in `platform` mode. In `solo` mode, the menu does not show it.

<!-- SCREENSHOT: Site texts editor with the Home group selected, one customized field marked, and the Save button showing the count of changes -->
<!-- ![Site texts editor](../../images/en/admin-dashboard-5.png) -->

### 6.7.1 How it works

- The page has two groups: **Home** and **Newsletter**.
- The default text stays under each field, so you can see what visitors see when the field is empty.
- **Emptying a field restores the default text.**
- A field marked **unsaved** has a change that is not stored yet. A field marked **customized** has a stored text.
- **Restore** puts the default text back into the field.
- **Open the home page** opens the public home page in a new tab.
- The **Save** button shows the number of changes: **No changes**, **Save 1 change**, or **Save \<n\> changes**.
  The save is atomic: either every change is stored, or none is.
- Changes reach visitors within one minute.

### 6.7.2 Rules

- The text is plain text, on one line, without control characters.
- The text cannot contain the characters `{`, `}`, `<` or `>`, and no apostrophe can come directly before `<` or `>`.
- The text cannot exceed 2000 characters.
- A request can change at most 200 fields. An empty value or `null` restores the default text.
- Texts with placeholders, such as a number or a name, cannot be edited on this page.
- In the newsletter consent text, the tag `<privacy>…</privacy>` is the link to the privacy policy. Keep the tag as it is.
  The tag must be opened and closed exactly once, and no other tag is allowed.
- Only keys of the allowed groups are accepted. The API checks each key.

The API route is `PUT /admin/site-texts/{locale}`. It writes one audit event for the whole change.

## 6.8 Platform settings (`/admin/impostazioni`)

**Platform settings** holds the instance-wide settings. Only a Super Admin can open it. Each saved change is
written to the audit register with the previous and the new value. The page has a **Save** button in the header.
It is disabled until the form changes.

> **Note:** saving the settings needs step-up. The API asks for it on every save. See [6.16](#616-step-up-confirming-sensitive-actions).

<!-- SCREENSHOT: Platform settings page top half: Access card with the registration segmented control, and the Spaces and moderation card -->
<!-- ![Platform settings: access and spaces](../../images/en/admin-dashboard-6.png) -->

The page has these cards, from top to bottom:

1. **Access**
2. **Spaces & moderation**
3. **User interests** (platform mode only)
4. **Footer**
5. **Verification** (platform mode only)
6. **Outgoing email (SMTP)**
7. **File storage (S3)**
8. **Turnstile**
9. **SSO providers**
10. **Backup** (S3 destination of the backups)
11. **Infrastructure** (read only)

Cards 6 to 10 are saved from their own forms, with their own buttons. They are described in [9. Storage and email](09-storage-and-email.md)
and in [8. Modules](08-modules.md) for the `backup` and `auth_sso` modules.

### 6.8.1 Access

| Control | Values | Rule |
| --- | --- | --- |
| **Deployment mode** | Read only | Set by `NOCT_DEPLOYMENT_MODE`. The note says that `solo` hides user management. |
| **Default interface language** | **Italiano** (`it`), **English** (`en`) | Used for visitors and for new accounts. Each user can change it in the profile. |
| **Registration** | **Open** (`open`), **Invite** (`invite`), **Closed** (`closed`) | **Invite** and **Closed** refuse new sign-ups, each with its own message. The platform does not manage invitations yet. |
| **SSO providers** | Google, Microsoft, GitHub, LinkedIn | Only providers that have credentials (from the environment or from the web settings) can be selected. With no selection, every configured provider is active. |
| **Require MFA for admins** | On or off | Administrators need a second factor to use the administration area. See [5.7](05-first-start.md#57-multi-factor-authentication-for-administrators). |

The field **Default interface language** and **Registration** come from the `platform_config` table. The
environment variables `NOCT_DEFAULT_LOCALE` and `NOCT_REGISTRATION_MODE` only set the first value, at the first
installation.

### 6.8.2 Spaces and moderation

| Control | Range or values | Rule |
| --- | --- | --- |
| **Reserved space names** | Free list | Platform mode only. The built-in names are grey chips. Your names are removed with `×`. Names of 3 characters or fewer are always reserved. See [5.6](05-first-start.md#56-reserved-names). |
| **Image moderation threshold** | `0.50` to `0.99`, step `0.01`. Default `0.80`. | Shown when the `image_moderation` module is active. Above the threshold, the image is blurred and queued for review. If the moderation service is down, the upload is accepted. |
| **Max spaces per user** | `1` to `100`. Default `5`. | The maximum number of spaces one account can own. In `solo`, the primary blog does not count. |
| **Max storage per space (MB)** | `0` or more, up to `1048576`. Default `0`. | `0` means no limit. The limit covers the media files and the Markdown backups of a space. |
| **Audit log retention (days)** | `7` to `3650`. Default `35`. | Older events are archived to storage when archiving is enabled, and then removed from the database. Minimum 7 days. |
| **Audit archive retention (days)** | `30` to `3650`, never fewer than the audit log retention. Default `365`. | Weekly archive files on storage are deleted past this limit. A field set by `NOCT_AUDIT_*_RETENTION_DAYS` is read-only. |
| **Anonymous comments (platform-wide allow)** | On or off | Allows anonymous comments on the instance. Each space still chooses its own comment policy. When it is off, the server refuses anonymous comments on every space, also on spaces set to **Registered + anonymous**. |
| **Reader sign-up** | On or off | Solo mode only. The toggle stays disabled until both an SMTP server and a Turnstile captcha are configured. An option that is already on stays editable. Signed-up readers can see members-only content and can comment. Their comments stay in moderation until three of them are approved. |

### 6.8.3 User interests

> **Platform mode only.**

The interests are the choices that users can select in their profile, up to 5 for each user. They also filter the user
directory.

- Each interest has a **key** (for example `music`). The key cannot be changed after creation.
- Each interest has one label for each language. Add a language with its two-letter code and the label, then click **Add**.
- Remove an interest with `×`. Remove a translation with `×`, as long as one translation remains.
- To add an interest, enter the key, add at least one translation, and click **Add interest**.
- On the first installation only, the list is seeded from `NOCT_DEFAULT_INTERESTS`. An invalid value makes the
  instance use the built-in list, and a warning is logged.

### 6.8.4 Footer

The footer has four Markdown fields. Each field holds up to 5000 characters. Images and links are supported.

| Field | Who can change it | Notes |
| --- | --- | --- |
| **Column 1** | Platform and space | A space can override it |
| **Column 2** | Platform and space | A space can override it |
| **Column 3** | Platform only | No space can override it |
| **Bottom bar** | Platform only | No space can override it |

The footer appears at the bottom of every public page, on the platform and on every space.

### 6.8.5 Verification

> **Platform mode only.**

The verification badges are assigned by hand, in addition to the automatic bronze badge that a verified custom domain
gets. Each list accepts entries that you add with **Add**, and removes with `×`.

| Badge | List | Accepts |
| --- | --- | --- |
| Gold (manually verified) | Emails, usernames or domains | News outlets, agencies, organisations, well-known people |
| Silver (sponsors) | Emails or usernames | People who made a donation to support the project |
| Blue (trusted domains) | Domains | Domains of trusted sites. The platform's own domain is already included. |

The values are stored in lowercase.

### 6.8.6 Infrastructure (read only)

The **Infrastructure** card shows the values in use. You cannot change them here. Each row has a label and a value.

| Row label | Key | Meaning |
| --- | --- | --- |
| Deployment mode | `deployment_mode` | `solo` or `platform` |
| Instance FQDN | `instance_fqdn` | The public host |
| Storage backend | `storage_backend` | `localstorage` or `s3` |
| S3 endpoint | `s3_endpoint_url` | The S3 endpoint, when the backend is S3 |
| Moderation service | `moderation_service` | ✓ when a moderation service URL is set |
| SMTP | `smtp` | ✓ when an SMTP server is in use |
| Captcha | `captcha` | ✓ when a Turnstile secret key is set |
| NATS | `nats` | ✓ when a NATS URL is set |
| Redis | `redis` | ✓ when a Redis URL is set |
| Subdomains | `subdomains_enabled` | Whether blogs use subdomains |
| Inline worker | `worker_inline` | Whether the worker runs inside the API process |
| Local storage public URL | `local_storage_public_url` | With local storage only |
| Active modules | `modules` | The module names, shown with their display names |
| Message bus | `bus` | `memory` or `nats` |
| Cache | `cache` | `memory` or `redis` |

A value that is `—` means that the setting is empty. A value that is ✗ means that the feature is off.

The card ends with the link **Open the setup wizard**. See [5.4](05-first-start.md#54-the-setup-wizard).

> **Note:** the module list in this card is read only. The page does not turn modules on or off. Module state is changed
> through the API (`POST /api/v1/admin/modules/{name}/enable` and `.../disable`) or with `NOCT_MODULES` at the first
> installation. See [8. Modules](08-modules.md).

## 6.9 Audit register (`/admin/registro`)

The page heading is **Audit log**. The menu entry is **Audit register**. It lists the sensitive actions on the instance. It is available to a Super Admin and to an
Administrator. The page shows the events from the most recent to the oldest, 50 at a time.

<!-- SCREENSHOT: Audit log table with the channel and action filters open and one row expanded to show its details -->
<!-- ![Audit log](../../images/en/admin-dashboard-7.png) -->

### 6.9.1 Columns

| Column | Content |
| --- | --- |
| **When** | Date and time of the event |
| **Action** | Human label of the event type |
| **Channel** | **Web** (dashboard or site session), **API** (direct token), or **System** (internal process: bootstrap, scheduled jobs) |
| **Actor** | The user, the core token, the user token, the system, or anonymous |
| **Target** | The affected object |
| **Space alias** | The slug of the space, when the event belongs to a space |
| **IP** | The client address recorded with the event |
| **Details** | The payload of the event, including the note when there is one |

### 6.9.2 Filters

- **Filter by channel**: **All channels**, **Web**, **API**, **System**.
- **Filter by action**: **All actions**, or one action type.
- **Load more** fetches the next 50 events.

The API accepts these filters: `action`, `actor_id`, `target_id`, `blog_id`, `channel`, `since`, `until`, `limit` (at most
500) and `offset`. See [docs/API.md](../../../API.md) for the response format.

### 6.9.3 Events you will see

The labels come from `AdminAuditLog.action` in `en.json`. The most common events are:

| Group | Events |
| --- | --- |
| Sign-in | Login, Failed login |
| Users | Role change, User reactivated, User deactivated, Account deleted (GDPR) |
| Spaces | Space suspended, Space reinstated, invitation events, Collaborator role changed, Collaborator removed |
| Posts | Post hidden, Post shown |
| Comments | Comment approved, Comment rejected |
| API tokens | API token created, API token revoked |
| Pages | Page created, Page updated, Page deleted |

Other events, such as `auth.super_admin_bootstrap`, `module.enabled`, `module.disabled` and the settings changes,
appear with their technical name when the frontend has no label for them.

### 6.9.4 Retention

Events older than the retention window leave the database. Before they leave, they are archived to storage when
archiving is enabled. The window is set in **Platform settings**, field **Audit log retention (days)**, with a default
of 35 days and a minimum of 7. The page says that archived events do not appear here. The maintenance commands for
the audit log are in [13. Maintenance and upgrades](13-maintenance-and-upgrades.md).

## 6.10 Identity and SEO (`/admin/seo`)

**Identity and SEO** sets how the site presents itself: the name, the icon, the sharing image, the title and the
description in each language, the search engine verification, and the indexing. The page needs the `branding`
module. The page description says that sitemaps are generated automatically.

<!-- SCREENSHOT: Identity and SEO page with the icon preview, the sharing image preview, and the title and description fields for the Italian locale -->
<!-- ![Identity and SEO](../../images/en/admin-dashboard-8.png) -->

### 6.10.1 Identity

| Field | Rule |
| --- | --- |
| **Site name** | At most 100 characters. The default is `Notturni`. |
| **Theme colour** | A hexadecimal colour, for example `#3d6b5c`. It sets the colour of the mobile browser bar. |

### 6.10.2 Icon and favicon

- Upload **one** square image. Accepted formats: PNG, JPEG, WEBP.
- The image must be at least 128 pixels on each side. 512 pixels is the recommended size.
- The platform derives six sizes: 16, 32, 48, 180 (iOS), 192 and 512 pixels, for the browser tab, the shortcuts and the manifest.
- **Upload** adds the icon. **Replace** replaces it. **Remove** removes it and restores the default.
- The icon is saved at once. The success messages are **Icon updated** and **Icon removed**.

### 6.10.3 Sharing image

- Accepted formats: PNG, JPEG, WEBP. At least 600 pixels wide. 1200 × 630 pixels is recommended.
- The image appears in social and messaging previews.
- **Upload**, **Replace** and **Remove** work as for the icon. The success messages are **Image updated** and **Image removed**.

### 6.10.4 Title and description per language

- Each language has a **Home title** (at most 120 characters), a **Description** (at most 400 characters) and
  **Keywords** (at most 300 characters, comma separated, optional).
- Add a language with its two-letter code, then click **Add**. Up to 20 languages. Only filled languages are saved.
- The title and the description appear in search results and in shares, in the visitor's language. A visitor's language
  without an entry falls back to the default language.
- An empty description means that search engines take a description from the content.
- The **Search result preview** shows how the entry looks in a result.

### 6.10.5 Verification and social account

- **Google**, **Bing** and **Yandex** fields take only the verification code, not the full meta tag. The code can contain
  letters, digits, `-` and `_`.
- **X/Twitter account** takes the account in the form `@username`, up to 15 characters. It is used for sharing cards.

### 6.10.6 Other meta tags

- Each extra meta tag has a **Name** and a **Content**. Use them for services that ask for a verification tag.
- The limit is 10 tags.
- The name can contain letters, digits, `:`, `.`, `_` and `-`. Duplicate names are refused.
- The names `robots`, `viewport`, `description` and the other names the platform manages are refused.
- The content is plain text of at most 300 characters. It cannot contain `<`, `>` or double quotes.

### 6.10.7 Indexing

- **Block indexing of the whole site** adds `noindex` to every page, closes `robots.txt` and empties the sitemap.
  The hint says that the block does not remove what search engines have already indexed.
- When the block is on, the page shows an alert: "The site is closed to indexing: search engines will not index it
  and the sitemap is empty. Turn the block off when you are ready to be found."
- The **Save** button stores the block with the other settings of the page.
- **Allow AI/LLM crawlers** is set on each space, not here.

### 6.10.8 Sitemaps

The sitemaps are generated automatically. They include only public and indexable content, with the translations as
alternate languages. Drafts, private content and excluded spaces never appear.

| Sitemap | Address |
| --- | --- |
| Whole site | `<site>/sitemap.xml` |
| Single space | `<site>/<slug>/sitemap.xml` |
| Single space on a subdomain | `https://<slug>.<host>/sitemap.xml` |

The page also shows the address of `robots.txt`. Submit the sitemaps to Google Search Console and Bing Webmaster.

### 6.10.9 Save

The **Save** button stores the texts, the verification codes, the social account, the other meta tags and the indexing
block. Images are saved at once, when you upload them. The success message is **Settings saved**.

## 6.11 Privacy and cookies (`/admin/legale`)

**Privacy and cookies** holds the privacy policy and the cookie policy. The texts are templates written for the
features of the platform. The page adapts them to the features that the instance uses. The page needs the `legal`
module. Publishing creates the pages `/p/privacy` and `/p/cookie-policy`.

> **Warning:** the texts are a template, not legal advice. The page says so in its own disclaimer. Have a lawyer review
> the texts, especially the providers, the non-EU transfers and the retention periods.

<!-- SCREENSHOT: Privacy and cookies page with the controller details form and the status pills for the privacy and cookie documents -->
<!-- ![Privacy and cookies](../../images/en/admin-dashboard-9.png) -->

### 6.11.1 Controller details

Fill in these fields. They appear in every language. The text uses them in the published pages.

| Field | Label in the form | Placeholder example | Help |
| --- | --- | --- | --- |
| `controller_name` | Controller: name or organisation | Example Association | Who is responsible for the processing |
| `controller_address` | Address (registered office or residence) | Street, city, country | Required in the policy (Art. 13 GDPR) |
| `controller_email` | Privacy email | `privacy@example.com` | Where users write to exercise their rights |
| `controller_registry` | Registration details | Company or registry number | Optional: VAT, tax code, registration number |
| `dpo_contact` | Data Protection Officer (DPO) | Name and contact | Optional. When empty, the text says that no DPO was appointed. |
| `hosting_description` | Hosting and main providers | For example the provider of the servers | Text describing where the data is hosted |
| `processors` | Other providers | Email and backup providers | Other providers that process data |
| `backup_retention` | Backup retention | Retention of the backups | Retention period |
| `audit_archive_retention` | Audit archive retention | Retention of archived events | Needed only when the audit archive is on. The platform does not delete archives by itself: the stated period must be enforced. |
| `minimum_age` | Minimum age | Minimum age of users | Optional, from 10 to 18. When empty, the text uses 14 (Italy). |

The form marks some fields as **required** and others as **optional**. When a detail that the texts need is empty,
the page shows **Some controller details are missing: publishing is blocked until you enter them**. Click **Save** to
store the details. The message **Details saved** confirms the change.

If you change a detail after publishing, the published pages are updated.

### 6.11.2 Detected features

The page lists the features that are active on the instance. The texts describe only these features:

| Feature key | Label | Detected when |
| --- | --- | --- |
| `newsletter` | Newsletter | The `newsletter` module is enabled |
| `comments` | Comments | The `comments` module is enabled |
| `turnstile` | Anonymous comments with Cloudflare Turnstile | Comments or reader sign-up are on, and the Turnstile keys are set |
| `sso` | Sign-in with external accounts | At least one SSO provider is configured in the `auth_sso` module |
| `sso_google`, `sso_microsoft`, `sso_github`, `sso_linkedin` | Google, Microsoft, GitHub, LinkedIn | That provider has a client ID and a client secret |
| `mfa` | Two-factor authentication | The `auth_mfa` module is enabled |
| `custom_domains` | Personal domains | The `custom_domains` module is enabled |
| `git_sync` | Git sync | The `git_sync` module is enabled |
| `link_preview` | Link previews | The `link_preview` module is enabled |
| `image_moderation` | Automatic image analysis | The `image_moderation` module is enabled and a moderation service URL is set |
| `smtp` | Email sending | An SMTP server is configured |
| `backup` | Backup to external storage | The `backup` module is enabled and its S3 bucket is set |
| `audit_archive` | Audit log archive | The audit archive is enabled |
| `reports` | Reports | The `reports` module is enabled |
| `gdpr_tools` | Self-service export and deletion | The `gdpr` module is enabled |
| `discovery` | Feed, follows and read statistics | The `discovery` module is enabled |
| `transfers` | Transfers outside the EEA | `sso` or `turnstile` is active |
| `tenant_smtp` | Own SMTP of a space or user | Shown when a space or user uses its own SMTP for newsletters |
| `federation_hub` | Federated search, querying side | The instance queries other instances, as listed in the federation links |
| `reader_accounts` | Reader accounts | Solo mode only, with reader sign-up on |
| `solo` | Single-user installation | `deployment_mode` is `solo` |

The page also shows the values **Domain**, **Session length (days)** and **Audit log retention (days)**.

If you turn a feature on or off, publish the documents again. The page shows **Needs republishing** when a feature changes.

### 6.11.3 Edit and publish a document

1. Open the document: **Privacy policy** (`/p/privacy`) or **Cookie policy** (`/p/cookie-policy`).
2. Select a language. The page has the Italian and the English templates. Add other languages with **Add language**,
   using a two-letter code such as `de`. A new language starts with a copy of the Italian or English text.
3. Edit the **Title** and the **Text (Markdown)**. The text can use placeholders, written as `{tag}`, and conditional blocks
   that the page resolves when you publish.
4. Click **Save text**. The **Preview** shows the text with the controller details and the active features, and updates on every save.
5. Click **Publish**. The status changes to **Published**. Publishing needs a saved text: the page asks you to save first if the text has unsaved changes.

Statuses:

| Status | Meaning |
| --- | --- |
| **Draft** | The text is saved but not published |
| **Published** | The page is live |
| **Needs republishing** | The published version differs from the current text, details or features |
| **Missing details** | A required detail is empty. Publishing is blocked. |
| **Errors in the text** | The text has an error in its placeholders. Publishing is blocked. |

Other actions:

- **Republish** appears when the document needs republishing. It publishes the current text again.
- **Restore the template** replaces the text with the built-in template. Your edits are lost.
- **Copy from…** copies the text of another language into the current one, after a confirmation.
- **Withdraw** removes the published page. The draft stays.
- **Delete** removes a language. If that language is published, its page disappears.

Each controller field is a single line. The maximum length depends on the field: 255 characters for the name, the
email and the registration details, and 500 for the address. The fields cannot contain `{{` or `}}`.

## 6.12 Newsletter (`/admin/newsletter`)

The newsletter page for the platform has the platform digest and the campaigns. The page needs the `newsletter`
module. The full description of the subscriber flow, the double opt-in, the sending rules and the SMTP settings is in
[9. Storage and email](09-storage-and-email.md), and in [8. Modules](08-modules.md) for the module.

<!-- SCREENSHOT: Platform newsletter page with the subscriber counters and the campaigns table -->
<!-- ![Platform newsletter](../../images/en/admin-dashboard-10.png) -->

- The counters show the subscribers in three states: **Awaiting confirmation**, **Confirmed** and **Unsubscribed**.
- **Campaigns** lists the campaigns, from the most recent. Each row shows the recipients (`<count> recipients`) and the
  state: **sent on \<date\>** or **scheduled for \<date\>**.
- **New campaign** opens the campaign form. A campaign can be sent at once or scheduled.
- **Cancel** stops a campaign that is scheduled. The confirmation says **Cancel this scheduled campaign? It won't be sent.**
  Only a scheduled campaign can be cancelled.
- The settings of the newsletter are in the same page, in the **Newsletter** card.

Roles: a Super Admin and an Administrator can open the page and change the settings.

## 6.13 GDPR requests (`/admin/gdpr`)

**GDPR requests** lists the requests for the rights of data subjects. The page needs the `gdpr` module. The legal deadline is
30 days from the request. The page states: exports run right away, and deletions need a second administrator.

<!-- SCREENSHOT: GDPR requests table with an open deletion request awaiting approval and its approve, reject and run buttons -->
<!-- ![GDPR requests](../../images/en/admin-dashboard-11.png) -->

### 6.13.1 The table

| Column | Content |
| --- | --- |
| **Request** | The user, `@username` |
| **Type** | **Export** or **Deletion** |
| **Received** | The date the request was recorded |
| **Deadline** | The date by which the request must be closed. The label **overdue** appears when the deadline has passed. |
| **Status** | **Open**, **Approved**, **Completed** or **Rejected** |

The filter chips are **All**, **Open**, **Approved**, **Completed** and **Rejected**.

Users can make their own export and deletion requests from their profile. Those requests appear here as completed.

### 6.13.2 Record a request received outside the platform

1. Click **New request (received out of band)**.
2. Enter the **User** and the **Note**. The note records who asked and how, for example the date of the email.
3. Save. The request is recorded with the creating administrator's name.

### 6.13.3 Process a request

- **Export.** Click **Run export**. The export downloads at once, and the request is closed as completed. The message
  **Export downloaded and request closed** appears.
- **Deletion.** The administrator who recorded the request cannot approve it. A second administrator clicks **Approve**.
  The approval message is **Request approved**. Then click **Run deletion**. The account is anonymised, and
  the message **Account anonymised** appears.
- **Reject.** Click **Reject**, enter the reason, and confirm. The request is closed as rejected.

The deletion is irreversible. The API refuses the approval when the same person recorded the request.

The full rules for the export and the erasure are in [14. GDPR and compliance](14-gdpr-and-compliance.md).

## 6.14 Known Git hosts (`/admin/git-sync`)

**Known Git hosts** stores the expected SSH key fingerprints of the Git providers. The page needs the `git_sync`
module. Only a Super Admin can open it.

When a user connects a repository on a known host, the platform accepts only the keys that have one of the stored
fingerprints. A host with different keys is refused. If no host is configured, every SSH repository relies on trust
on first use, or on the fingerprint that the user provides.

<!-- SCREENSHOT: Known Git hosts page with one host entry and its fingerprints -->
<!-- ![Known Git hosts](../../images/en/admin-dashboard-12.png) -->

### 6.14.1 Add or update a host

1. Click **Add or update a host**, or **Edit** on a row.
2. Enter the **Host** and the **Port**.
3. Enter the **Fingerprints**, one per line. Each line has the form `SHA256:…`, as the provider publishes it.
4. Enter a **Note** that says where you took the fingerprint, for example the provider's documentation page.
5. Click **Save**. The message **Host saved** appears.

### 6.14.2 Remove a host

1. Click the remove control on the row.
2. Type the host name to confirm.

Removing a host restores trust on first use for that host, and the user's optional fingerprint applies again.

### 6.14.3 Rotated keys

When a provider rotates its keys, update the fingerprints from the provider's official documentation. Existing synchronizations
use the key they pinned. They fail until the owner saves the configuration again. The save checks the key against the updated list.

## 6.15 Federation (`/admin/federazione`)

**Federation** manages the links between Notturni installations, the instance key, the directory registration and the
federation settings. Only a Super Admin can open it, and the menu shows it only when the `federation` module is active.
If the module is off, the page shows the message **The federation module is not enabled on this installation.**

The page has these areas:

- **Instance keys**: the keys that identify this installation to its peers. The TXT record of a key can be copied.
  **Start rotation** creates a pending key. **Check DNS and activate** makes the pending key active once its TXT record
  is visible. **Compromise** erases the private key at once and cannot be undone. The page then asks you to replace the
  TXT record of the compromised key and to start a rotation.
- **Links**: the pending incoming and outgoing requests, the active links and the closed ones. A link can be accepted
  (in one-way or two-way mode), rejected, revoked, cancelled or deleted.
- **Settings**: whether solo installations may join, and the limits on links and joins.
- **Blocks**: peers that are blocked, with **Unblock**.
- **Notices**: proposals from peers, with the decision buttons.
- **Directory**: the directory registration of this instance.

The module, its jobs and its settings are described in [8. Modules](08-modules.md). The operational procedures are in
[15. Federation and directory](15-federation-and-directory.md).

## 6.16 Step-up: confirming sensitive actions

Some actions need a fresh confirmation of the account. The interface asks for it in a dialog (the **StepUp** component). The API
uses the token that the dialog returns.

### 6.16.1 How it works

1. The API refuses the sensitive action with HTTP 403 and the code `step_up_required`.
2. The dialog asks for the **password** of the account. If the account has MFA, it also asks for the **code**, from the
   authenticator app or from the email code.
3. The API returns a step-up token. The token is valid for **300 seconds** (5 minutes).
4. The browser repeats the action with the token in the `X-Noct-Step-Up` header.

A token stops working when the password changes. A token also stops working when MFA is enabled after the token was issued
without a second factor.

### 6.16.2 Actions that need step-up

| Action | Route |
| --- | --- |
| Save **Platform settings** | `PATCH /admin/config` |
| Save, or delete, the SMTP, storage, SSO, and backup destination settings | `PUT` and `DELETE` of `/admin/settings/smtp`, `/storage`, `/sso/{provider}`, `/backup-s3` |
| Test the SMTP, storage or backup destination with settings in the body | `POST .../test` |
| Grant or remove **Super admin**, promote to **Administrator**, or activate or deactivate a Super Admin | `PATCH /admin/users/{user_id}` |
| Deactivate the owner of a space when the owner is a Super Admin | `POST /admin/blogs/{blog_id}/action` with `deactivate_owner` |
| Turn the `auth_mfa` module off | `POST /admin/modules/auth_mfa/disable` |
| Enable a new second factor for a Super Admin whose MFA is already active | `POST /auth/mfa/totp/setup`, `/totp/confirm`, `/email/setup`, `/email/confirm` |

The Turnstile settings do not require step-up.

## 6.17 Common tasks

### 6.17.1 Add an administrator

1. Sign in as a Super Admin.
2. Open **Users**, find the account, and open its role dropdown.
3. Select **Administrator**. Write the note. Confirm, and complete step-up.
4. Ask the administrator to sign in again and to enable MFA.

### 6.17.2 Create an account for a collaborator (solo)

> **Solo mode only.**

1. Open **Collaborators** (`/admin/utenti/nuovo`).
2. Enter the **Username**, the **Email** and, if you wish, the **Password**. Leave the password empty to generate one.
3. Click **Create account**. The account is active, with the role `utente`. No email is sent.
4. Copy the password now. The page shows it once, and it cannot be retrieved later.
5. Give the password to the user through a secure channel. To give the account access to a space, open the space, go to
   **Collaborators**, and invite the account by username.

### 6.17.3 Create an account (platform)

In platform mode, the **Users** page has a **New account** button that opens the same form at `/admin/utenti/nuovo`.
Only a Super Admin can create accounts. The account is created the same way: it is active, it has the role `utente`,
and no email is sent.

### 6.17.4 Handle an open report

1. Open **All spaces** from the overview, with the **Reported** filter.
2. Open the space, read the reports and the posts.
3. Choose an action and write the note.
4. Click the action button.

For a post-level review, use **Moderation** ([7. Moderation](07-moderation.md)).

### 6.17.5 Change a platform setting

1. Open **Platform settings**.
2. Change the control. Click **Save** in the header.
3. Complete the step-up dialog.
4. Read the **Settings saved** toast.

### 6.17.6 Publish a privacy policy

1. Open **Privacy and cookies**.
2. Fill in the controller details, and click **Save**.
3. Open the document, check the text in the **Preview**, and click **Publish**.
4. Open `/p/privacy` in a private window to check the public page.

---

Previous: [5. First start](05-first-start.md) · [Index](../README.md) · [Next: 7. Moderation](07-moderation.md)
