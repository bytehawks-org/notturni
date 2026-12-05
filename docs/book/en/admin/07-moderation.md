# 7. Moderation

This chapter explains how content is checked on a Notturni instance. It covers the post moderation page, the
comment moderation page, the reports that readers send about a space or a post, and the automatic image check.
It also lists the roles that can act on each of them. The other admin pages are described in
[6. Admin dashboard](06-admin-dashboard.md). The module switches are in [8. Modules](08-modules.md).

Three parts of the moderation depend on optional modules:

- The comment queue and the comment actions need the `comments` module.
- The reports need the `reports` module. Without it, the report columns show 0 and no report is listed.
- The automatic image check needs the `image_moderation` module.

## Contents

- [7.1 Roles and who can act](#71-roles-and-who-can-act)
- [7.2 Post moderation (`/admin/moderazione`)](#72-post-moderation-adminmoderazione)
- [7.3 Comment moderation (`/admin/moderazione-commenti`)](#73-comment-moderation-adminmoderazione-commenti)
- [7.4 Reports about a space or a post](#74-reports-about-a-space-or-a-post)
- [7.5 Automatic image moderation](#75-automatic-image-moderation)
- [7.6 Common tasks](#76-common-tasks)
- [7.7 Edge cases and limits](#77-edge-cases-and-limits)

## 7.1 Roles and who can act

Platform roles are stored as `super_admin`, `amministratore`, `moderatore` and `utente`. The admin interface shows
them as **Super admin**, **Administrator**, **Moderator** and **User**.

| Action | Super admin | Administrator | Moderator | User |
| --- | --- | --- | --- | --- |
| Open `/admin/moderazione` (posts) | yes | yes | no | no |
| Open `/admin/moderazione-commenti` (comments) | yes | yes | yes | no |
| Act on the reports of a space (panel in `/admin/blog`) | yes | yes | no | no |
| Read the audit register (`/admin/registro`) | yes | yes | no | no |

The access rules come from the API declarations:

- `GET /admin/posts` and `PATCH /admin/posts/{post_id}` (`crates/noct-admin/api.toml`): `super_admin`, `amministratore`.
- `GET /admin/comments` (`modules/comments/api.toml`): `super_admin`, `amministratore`, `moderatore`.
- `GET /admin/blogs/{blog_id}/reports` and `POST /admin/blogs/{blog_id}/action` (`modules/reports/api.toml`):
  `super_admin`, `amministratore`.

A user with the role `utente` cannot open any moderation page. The comment and report routes return 404 when their
module is off (see [8. Modules](08-modules.md)).

Every moderation action writes an entry to the audit register. The entry has the actor, the target and, when the
action takes a note, the note. Read the entries in `/admin/registro` ([6.9](06-admin-dashboard.md#69-audit-register-adminregistro)).

> **Note:** The `amministratore` role cannot deactivate another administrator or a Super Admin. The rules for
> deactivating an owner are in 7.4.

## 7.2 Post moderation (`/admin/moderazione`)

The page lists all posts of all spaces, newest first. Use it to hide a post that breaks the rules of the instance,
and to show it again.

Columns: **Post**, **Space**, **Status**, **Reports** (the number of open reports on the post) and **Moderation**
(the button). The page title is **Post moderation**.

1. Open `/admin/moderazione`.
2. To filter the list, type in the search field (placeholder **Title, slug, space or author…**). The filter matches
   the post title, the post slug, the space slug and the username of the author. The search is a case-insensitive
   text match.
3. Click **Hide** on a visible post. A dialog titled **Hide “{title}”?** asks for a note. The note is required.
4. To show a hidden post, click **Show**. The dialog is titled **Show “{title}” again?** and also asks for a note.

The page calls `PATCH /api/v1/admin/posts/{post_id}` with `is_hidden` and `note`. The rules of the API:

- The note is required when the visibility changes. It must have at least 3 characters. The API keeps up to 1000
  characters. A request that does not change the visibility needs no note.
- The change writes the audit entry `post.hidden` or `post.unhidden`. The note is stored in the entry.
- A hidden post is not visible to readers. The post stays in the database, and its author and space are not changed.

> **Note:** The page has no filter by status. The **Status** column only shows the state of each post.

## 7.3 Comment moderation (`/admin/moderazione-commenti`)

The page has four filters. The default is **Reported**.

| Filter | Meaning | API query |
| --- | --- | --- |
| **Reported** | Comments that a reader sent to the platform moderators | `GET /admin/comments?reported=true` |
| **Pending** | Comments waiting for a decision | `GET /admin/comments?status=pending` |
| **Approved** | Comments visible to readers | `GET /admin/comments?status=approved` |
| **Hidden** | Comments not visible to readers | `GET /admin/comments?status=rejected` |

Each row shows the comment text, the author, the post and the date. A comment shows its status (**pending**,
**approved** or **hidden**). A comment that was reported also shows the pill **reported**. When the reporter wrote a
note, the row shows it under **Space's note**.

Actions:

- **Approve** (shown when the comment is not approved): calls `POST /api/v1/comments/{comment_id}/approve`. The
  comment becomes visible. The entry `comment.approved` is written.
- **Hide** (shown when the comment is not hidden): calls `POST /api/v1/comments/{comment_id}/reject`. The comment
  becomes hidden. The entry `comment.rejected` is written.
- **Dismiss report** (shown on a reported comment): calls `POST /api/v1/admin/comments/{comment_id}/dismiss-report`.
  It clears the report flag, the note and the report date, and the comment leaves the **Reported** filter. The
  status of the comment does not change. The entry `comment.report_dismissed` is written. A second call on a
  comment that is no longer reported changes nothing and writes no entry. The API answers `404` for an unknown
  comment.

The page has no note field. A moderator uses the same page and the same actions as an administrator.

**How a comment gets its status.** The rule is in `modules/comments/src/handlers_impl.rs`:

- A registered account that is not a reader account publishes its comment at once.
- A reader account (`is_reader`) is held as `pending` until it has 3 approved comments. A reader account can post
  5 comments in the rate-limit window, on top of the per-IP limit of the route.
- A comment from an anonymous visitor goes to moderation. It needs the captcha (`NOCT_TURNSTILE_SECRET_KEY`, see
  the `comments` module in [8. Modules](08-modules.md)).

**Reports on comments.** Any signed-in user can report an approved comment that is visible to them, once per
comment. The owner and the mediators of a space can report any comment of that space. A report sets the flag
`reported_to_platform` and writes `comment.reported`. The first report sets the note that the moderators see. Later
reports do not change the note. A second report by the same user changes nothing and writes no entry.

**Blocked authors.** The owner and the mediators of a space can block an author in that space. The block rejects the
comment and writes `comment.author_blocked`. The blocked authors of a space are listed at `GET /blogs/{slug}/blocked`.
A block is removed with `DELETE /blogs/{slug}/blocked/{block_id}`. The space owner manages blocks; the admin page
does not list them.

The platform does not store the email of an anonymous commenter in clear. A block of an anonymous commenter
uses a keyed hash of the email, derived from `NOCT_SECRETS_KEY` (or from `NOCT_JWT_SECRET` when the dedicated key
is not set). Changing that secret stops these blocks from matching. See [10.11.2](10-security.md#10112-why-noct_secrets_key-is-the-critical-secret).

## 7.4 Reports about a space or a post

A registered reader can report a space (`POST /blogs/{slug}/report`) or a published post (`POST /posts/{post_id}/report`).

Rules for a report:

- The reason is one of **Spam or advertising** (`spam`), **Abuse or harassment** (`abuse`), **Illegal content**
  (`illegal`) and **Other** (`other`).
- The note is optional. It is stored with up to 500 characters.
- A user can report the same target once. A user cannot report a space that the user owns, or a post that the user
  wrote or that the user's own space holds. The report of a post requires that the post is visible to the user.
- A new report has the status `open`. Staff close it with an action: the status becomes `actioned`, or `dismissed`
  for the action **Dismiss reports**.
- The report does not send an email to the owner.

### Where staff act on reports

The reports panel is on the page `/admin/blog`, next to the list of spaces (see [6.4.3](06-admin-dashboard.md#643-moderate-a-space)).
The panel shows the open reports of the selected space. The API response of `GET /admin/blogs/{blog_id}/reports`
holds, for each open report, the target type, the post slug and title (for a post report), the reason, the note, the
reporter username and the date. It also holds the owner's MFA state and the domain of the owner's email address. The
response does not include the full address.

The **Action** list offers these choices. The list depends on the state of the space:

| Action (value) | Button label | Effect |
| --- | --- | --- |
| `suspend` | **Suspend space** | Suspends the space. It is unreachable and read-only for everyone, owner included. |
| `restore` | **Restore space** | Lifts the suspension. Shown only for a suspended space. |
| `hide_reported_posts` | **Hide reported posts only** | Hides every post of the space that has an open post report. |
| `deactivate_owner` | **Deactivate owner account** | Deactivates the owner's account, ends its sessions and suspends the space. |
| `dismiss` | **Dismiss reports** | Takes no action on the space and closes the open reports as dismissed. |

Rules for the actions:

- **Note.** Every action needs a note of at least 3 characters. The API keeps up to 1000 characters. The note is stored
  in the audit entry.
- **Closing.** Every action except `dismiss` closes the open reports of the space with the status `actioned`. The
  action `dismiss` closes them with the status `dismissed`. The closing records the time and the staff member.
- **Audit entries.** `suspend` writes `blog.suspended`. `restore` writes `blog.unsuspended`. `hide_reported_posts`
  writes `blog.reported_posts_hidden` and lists the hidden posts. `deactivate_owner` writes `user.deactivated`.
  `dismiss` writes `blog.reports_dismissed`.
- **Owner accounts.** `deactivate_owner` refuses to deactivate your own account. It refuses to deactivate an
  administrator or a Super Admin unless the caller is a Super Admin. Deactivating a Super Admin also needs a
  step-up (see [6.16](06-admin-dashboard.md#616-step-up-confirming-sensitive-actions)).
- **Unknown values.** A value other than the five above returns an error that lists the allowed values.

> **Warning:** `suspend`, `deactivate_owner` and `hide_reported_posts` stay in effect after the reports are closed.
> Check the space, its posts and its owner before you use them. Undo each one with its own step: **Restore space** for
> a suspended space, **Show** on the post page (7.2) for a hidden post, and the reactivation of the account in
> [6.3.4](06-admin-dashboard.md#634-deactivate-and-reactivate-an-account) for the owner.

## 7.5 Automatic image moderation

The optional module `image_moderation` checks each image that a user uploads. The check runs once, at upload.

How an upload is checked:

1. The media module receives the upload. If `image_moderation` is off, no check runs and the image is stored as not
   sensitive.
2. If the module is on, the backend reads the threshold from the platform settings (`moderation_threshold`). The
   default is `0.8`. The admin page **Image moderation threshold** offers values from `0.50` to `0.99` (see
   [6.8.2](06-admin-dashboard.md#682-spaces-and-moderation)). The API accepts any value above 0 and up to 1.
3. An image larger than 4 MiB is not sent as uploaded when the backend has created a WebP variant of it. The backend
   sends the largest variant instead.
4. The backend sends the image to the moderation service at `NOCT_MODERATION_SERVICE_URL`, with the threshold. The
   service runs in its own container (`moderation/README.md`). The image does not leave the infrastructure.
5. The service classifies the image as `normal` or `nsfw` and returns the label with the highest score, and its
   score. The image is sensitive only when that label is `nsfw` **and** its score is at or above the threshold. An
   image that scores 0.75 as `nsfw` with the threshold 0.8 is not sensitive.
6. The media record stores the result in `is_sensitive`. The API returns the same value in the upload response.

Failure behavior:

- **Fail open.** If the service is unreachable, returns an error or returns an answer that cannot be read, the upload is
  accepted and stored as not sensitive. The backend logs a warning and blocks nothing. The admin overview does not yet show
  the health of the moderation service, so check it yourself: `GET /health` on the service, from the stack network.
- **Service default.** The service uses its own threshold of 0.7 only when the backend sends no valid threshold. The
  backend always sends one.

Other rules that affect the flag:

- **Edited images.** An edited copy of an image keeps the sensitive flag of its source. The edited copy is sensitive if
  the source is sensitive.
- **Content warnings set by authors.** An author can mark a post's cover image as sensitive (the field
  `cover_image_is_sensitive`). A post image or a cover can also carry one or more content-warning categories:
  `suggestive`, `nudity`, `explicit` or `other`. Any other value is refused. When a cover is set from the media library
  and the image has at least one category, the cover is flagged as sensitive.
- **Display.** A sensitive image is blurred for readers. The reader selects **Show sensitive image** to reveal it. No
  setting shows a sensitive image without this control.

The model is `Falconsai/nsfw_image_detection` (Apache-2.0). Its threshold is a starting value. It was not tuned on
a sample of your content, so review the results before you rely on the check. The service has no public route.

## 7.6 Common tasks

**Hide a post that breaks the rules**

1. Open `/admin/moderazione` as Super admin or Administrator.
2. Find the post with the search field and click **Hide**.
3. Write the reason in the note (at least 3 characters) and confirm.
4. Check the audit register for `post.hidden`.

**Approve a pending comment**

1. Open `/admin/moderazione-commenti` and select the filter **Pending**.
2. Read the comment, then click **Approve** or **Hide**.

**Handle the reports of a space**

1. Open `/admin/blog` and select the space. The reports panel shows its open reports.
2. Choose the action that fits. Use **Hide reported posts only** for a bad post. Use **Suspend space** for a space that
   must stop publishing. Use **Dismiss reports** when the reports are not valid.
3. Write the note (at least 3 characters) and confirm. Check the audit register.

**Review the comment reports**

1. Open `/admin/moderazione-commenti`. The default filter is **Reported**.
2. Read the **Space's note** of each comment. Then approve the comment, hide it, or click **Dismiss report**
   if the report is not valid. **Dismiss report** keeps the comment in its current status.

## 7.7 Edge cases and limits

- A Moderator cannot open the post page or act on reports. Assign post actions to an Administrator.
- Disabling `comments` removes the comment routes, so the comment queue stops working. Stored comments stay in the database.
- Disabling `reports` removes the report routes. The **Reports** column of the post page shows 0, and no report appears in the
  panel. Stored reports stay in the database. See 8.5.
- Disabling `image_moderation` stops new checks. Images that are already marked stay marked.
- A report never reaches the owner by email.
- The post page does not list posts by status, and the comment page does not list posts by space. Use the search field of
  each page, or the space pages in `/admin/blog`, to narrow the results.

---

Previous: [6. Admin dashboard](06-admin-dashboard.md) · [Index](../README.md) · [Next: 8. Modules](08-modules.md)
