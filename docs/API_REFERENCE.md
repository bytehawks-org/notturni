# API reference — endpoints by module

List of all endpoints exposed by the backend, derived from the `api.toml` manifests of each module and from the core crates (367 routes in total: 361 from the `api.toml` manifests of 34 core crates and modules, plus 6 server routes; the test module `sandbox` is excluded).
This page complements [API.md](API.md), which describes payloads, domain rules and examples of the main flows. Here the goal is to
know **which routes exist, with which verb, who can access them, and why they exist**. The complete machine-readable schema
(request/response types) is served by `GET /api/v1/openapi.json` of the running backend.

## Conventions

- **Prefix**: all paths are relative to `/api/v1` (e.g. `POST /auth/login` → `POST /api/v1/auth/login`), except `/storage` in the "Platform" section.
- **Alias**: `/spaces/…` is equivalent to `/blogs/…` (a "blog" in the contract is a *Space*: `blog`, `wiki` or `docs`).
- **Format**: JSON; errors have a `{"detail": "…"}` body with the appropriate HTTP status.
- **Authentication**: header `Authorization: Bearer <access token>` (login) or `Bearer noct_…` (API token, only where indicated).
  The refresh token is an `HttpOnly` cookie.
- **Verbs**: `GET` reads (idempotent, no side effects); `POST` creates or starts an action/job; `PUT` replaces a resource or a whole collection;
  `PATCH` partially modifies (absent fields = unchanged, `null`/`""` clear the value where documented); `DELETE` removes.
- **Status**: if not indicated, `200` for `GET`/`PUT`/`PATCH`, `201` for creations, `204` with no body; `202` = queued (the outcome arrives asynchronously).

### "Access" column

| Value | Meaning |
|---|---|
| public | No authentication. Space resources still respect the Space visibility (`public` · `members` · `private`). |
| user | Any authenticated user. |
| user or API token | Authenticated user, or API token with the appropriate scope. |
| write on the Space | User with write permission on the Space named in the path (owner, co-author, etc.); the route declares `scope = blog`. |
| role: … | Required platform role (super admin, administrator, moderator). |

The **Notes** column reports the status when it differs from the default, the **rate limit** (`maximum / window`, per `ip` or per `user`),
and any flags: *raw* = handler that manages the response directly (cookie, download, stream); *upload* = multipart.

**Reader accounts** (`solo` only, see [API.md](API.md#reader-accounts-solo-only)): a reader gets `403` on every authenticated route
not listed here, whatever its role, and `401` with an API token. Routes open to readers: `GET /auth/me`, `POST /users/me/password`,
`GET|PATCH /users/me`, avatar (`POST|DELETE /users/me/avatar`), social links (`POST|DELETE /users/me/social-links…`), email change
(`/users/me/email/…`), MFA setup, confirm and disable (`/auth/mfa/…` except `verify`), `GET /users/me/export-data`,
`DELETE /users/me`, reports (`POST /blogs/{slug}/report`, `POST /posts/{post_id}/report`, `POST /comments/{comment_id}/report`),
and follow (`POST|DELETE /blogs/{slug}/follow`, `GET /blogs/{slug}/follow`, `POST|DELETE /users/{username}/follow`, `GET /users/me/follow-stats`, `PATCH /users/me/follow-lists`).

## Platform (server routes, not a module)

| Verb | Path | Access | Description |
|---|---|---|---|
| GET | `/health` | public | Liveness: the process responds. Used by probes. |
| GET | `/health/ready` | public | Readiness: checks the database and infrastructure services before receiving traffic. |
| GET | `/openapi.json` | public | OpenAPI document generated from the manifests of the active modules. |
| GET | `/storage/{bucket}/…` (outside `/api/v1`) | public | Only with `NOCT_STORAGE_BACKEND=localstorage`: serves public buckets from the filesystem. |
| GET | `/monitor/status` | Bearer `NOCT_MONITORING_TOKEN` (404 when unset) | Component, backlog and HTTP state as JSON. Outside the OpenAPI document. See [API.md](API.md#monitoring-endpoints). |
| GET | `/monitor/metrics` | Bearer `NOCT_MONITORING_TOKEN` (404 when unset) | Prometheus text. Catalogue in [MONITORING.md](MONITORING.md#4-metric-catalogue). |


## admin  (core)

Platform administration: overview, users, blogs, posts, audit log and settings. Optional modules add counters and settings to it with `AdminSection`.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/admin/overview` | role: super admin, administrator, moderator | KPIs, open queues, today's audit and service health |  |
| GET | `/admin/users` | role: super admin, administrator | Users with blog count and last login (`q` on username/email) |  |
| POST | `/admin/users` | role: super admin | Creates an active account (role `utente`) without registration or email; the password is chosen by the admin or generated and shown once | 201; rate limit 20/5 min per user |
| PATCH | `/admin/users/{user_id}` | role: super admin, administrator | Role and activation (note required; administration roles only by the Super Admin) |  |
| POST | `/admin/users/{user_id}/reset-password` | role: super admin, administrator | Starts for the user the same email cycle as forgotten password | 202; rate limit 20/5 min per user |
| GET | `/admin/blogs` | role: super admin, administrator | All blogs with counters; filters `q`, `visibility`, `state` (active\|suspended\|paused\|deleted\|reported) |  |
| POST | `/admin/blogs` | role: super admin, administrator | Creates a Space and assigns it to an active user (`owner` = email or username). Short or reserved names allowed, site routes and infrastructure names refused. Platform mode only (400 in solo); counts toward `max_blogs_per_user` | 201 |
| PATCH | `/admin/blogs/{blog_id}` | role: super admin, administrator | Suspends or reactivates a blog (note required if it changes) |  |
| GET | `/admin/posts` | role: super admin, administrator | All posts with open reports (`q`) |  |
| PATCH | `/admin/posts/{post_id}` | role: super admin, administrator | Hides or shows a post (note required if it changes) |  |
| GET | `/admin/audit-log` | role: super admin, administrator | Audit log, newest first; filters action, actor_id, target_id, blog_id, channel, since, until, limit (max 500), offset |  |
| GET | `/admin/config` | role: super admin | Platform settings, including those of the active modules; `reader_signup_enabled` in solo |  |
| PATCH | `/admin/config` | role: super admin | Updates `reader_signup_enabled` too (solo only; `true` needs SMTP and the captcha secret, else 400). Updates the settings; every change goes to the audit log with the previous values. In solo, a non-empty `reserved_blog_names` is rejected (400) | |
| GET | `/admin/modules` | role: super admin | Modules compiled into the binary, with desired and running state |  |
| POST | `/admin/modules/{name}/enable` | role: super admin | Enables an optional module (hot: migrates the schema, mounts the routes, starts the consumers) |  |
| POST | `/admin/modules/{name}/disable` | role: super admin | Disables an optional module (routes unmounted, data and tables intact; rejected if another active module requires it) |  |
| PUT | `/admin/site-texts/{locale}` | role: super admin, administrator | Bulk-edits the UI texts of one language (atomic, audited); only keys of the allowed groups, plain text without braces or tags. In solo, always 403 | |
| GET | `/admin/settings/smtp` | role: super admin | Global SMTP in use and its source (web, environment, none); the password is never returned |  |
| PUT | `/admin/settings/smtp` | role: super admin | Saves the global SMTP from the web, replacing the environment one entirely (audited) | rate limit 30/5 min per user |
| DELETE | `/admin/settings/smtp` | role: super admin | Deletes the SMTP saved from the web and reverts to the environment one (audited) | 204 |
| POST | `/admin/settings/smtp/test` | role: super admin | Sends a test email to the caller, with the settings in use or the submitted ones | rate limit 5/1 h per user |
| GET | `/admin/settings/storage` | role: super admin | Storage in use and its source (web or environment); the secret is never returned |  |
| PUT | `/admin/settings/storage` | role: super admin | Probes and saves the S3 storage from the web; with existing objects only if it reaches the same data (audited) | rate limit 20/5 min per user |
| DELETE | `/admin/settings/storage` | role: super admin | Reverts to the environment storage, with the same guard on existing objects (audited) | 204, rate limit 20/5 min per user |
| POST | `/admin/settings/storage/test` | role: super admin | Creates missing buckets and writes, reads and deletes a probe object in each | rate limit 20/1 h per user |
| GET | `/admin/settings/turnstile` | role: super admin | Turnstile keys in use and their source (web, environment, none); the secret key is never returned |  |
| PUT | `/admin/settings/turnstile` | role: super admin | Saves the Turnstile keys from the web, replacing the environment ones (audited) | rate limit 20/5 m per user |
| DELETE | `/admin/settings/turnstile` | role: super admin | Reverts to the environment Turnstile keys (audited) | 204, rate limit 20/5 m per user |
| GET | `/admin/settings/sso` | role: super admin | Credentials of the SSO providers and their source; secrets are never returned |  |
| PUT | `/admin/settings/sso/{provider}` | role: super admin | Saves the credentials of one SSO provider from the web (audited) | rate limit 20/5 m per user |
| DELETE | `/admin/settings/sso/{provider}` | role: super admin | Reverts one SSO provider to the environment credentials (audited) | 204, rate limit 20/5 m per user |
| GET | `/admin/settings/backup-s3` | role: super admin | S3 destination of the backups and its source; the secret is never returned |  |
| PUT | `/admin/settings/backup-s3` | role: super admin | Saves from the web the backup destination, which receives all personal data (audited) | rate limit 20/5 m per user |
| DELETE | `/admin/settings/backup-s3` | role: super admin | Reverts to the environment backup destination (audited) | 204, rate limit 20/5 m per user |
| POST | `/admin/settings/backup-s3/test` | role: super admin | Writes and deletes a probe object in the backup destination (audited) | rate limit 10/1 h per user |
| POST | `/admin/step-up` | role: super admin | Confirms the identity again (password, plus the MFA code when MFA is active) and returns a short-lived step-up token for sensitive operations | 200 or 202 `code_required`; see [API.md](API.md#step-up-authentication) |

## auth  (core)

Registration, session login (access JWT + refresh with rotation), forgotten password, password change, API tokens.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/auth/register` | public | Registers a user | 201; rate limit 30/10 min per ip |
| GET | `/auth/username-available` | public | Checks whether a username is available (?username=) | rate limit 30/1 min per ip |
| POST | `/auth/login` | public | Login with email and password; the refresh token travels in an httpOnly cookie | raw |
| POST | `/auth/refresh` | public | Renews the session from the refresh cookie (rotation); requires X-CSRF-Token | raw |
| POST | `/auth/logout` | public | Revokes the current session; requires X-CSRF-Token | 204; raw |
| POST | `/auth/domain-handoff` | user | One-time code (60 s) to carry the session to an active Space domain | rate limit 30/10 min per user |
| POST | `/auth/domain-handoff/redeem` | public | On the Space domain (same origin): exchanges the code for a session with host-only cookies | raw; rate limit 30/10 min per IP |
| GET | `/auth/me` | user | The user of the current session, with `is_reader` | reader allowed |
| POST | `/auth/password/forgot` | public | Sends a reset code (always responds 202, so the email cannot be enumerated) | 202 |
| POST | `/auth/password/reset` | public | Sets a new password with the received code | 204 |
| POST | `/auth/reader/signup` | public | `solo` only. Reader sign-up, step 1: email and captcha; mails a 6-digit code (valid 30 min). Same answer for registered addresses | 202; 403 while off, 404 in platform; 10/10 min per ip and 3/10 min per email |
| POST | `/auth/reader/verify` | public | `solo` only. Reader sign-up, step 2: email, code, username and password; creates the reader account (no session) | 201; 400 generic failure; 409 username taken; 20/10 min per ip and 5/10 min per email+ip |
| POST | `/users/me/password` | user | Changes the password by providing the current one; revokes all sessions | rate limit 10/5 min per user |
| POST | `/tokens` | user or API token | Issues an API token (shown only once) | 201 |
| GET | `/tokens` | user or API token | The tokens of the same owner |  |
| DELETE | `/tokens/{token_id}` | user or API token | Revokes a token of one's own owner | 204 |

## blogs  (core)

Blogs, collaborators and invitations, lifecycle (pause, deletion with grace period, transfer), presentation configuration.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/blogs` | user | Creates a Space (`kind` = blog\|wiki\|docs; slug of at least 4 characters, not reserved; per-user limit across all Spaces). In solo: no minimum length and no reserved list, only format and collisions with site routes | 201 |
| GET | `/blogs/mine` | user | Blogs owned by the user |  |
| GET | `/blogs/member-of` | user | Blogs of other owners on which the user has a membership |  |
| GET | `/blogs/received-invitations` | user | Collaboration invitations awaiting a response |  |
| POST | `/blogs/received-invitations/{invitation_id}/accept` | user | Accepts an invitation (creates the membership) |  |
| POST | `/blogs/received-invitations/{invitation_id}/decline` | user | Declines an invitation |  |
| GET | `/blogs/{slug}` | public | Blog details (404 if the visibility does not allow access) |  |
| PATCH | `/blogs/{slug}` | user | Edits the blog (owner only), including `default_locale`, `public_map_enabled` and the switches `public_bibliography_enabled`, `public_media_enabled`, `public_links_enabled` |  |
| DELETE | `/blogs/{slug}` | user | Deletion with grace period (requires retyping the slug); `409` for the primary blog in `solo` |  |
| POST | `/blogs/{slug}/restore` | user | Cancels the deletion within the grace period |  |
| POST | `/blogs/{slug}/transfer` | user | Transfers ownership to a co-author |  |
| GET | `/blogs/{slug}/members` | user | Blog collaborators (owner only) |  |
| PATCH | `/blogs/{slug}/members/{user_id}` | user | Changes the role of a collaborator (co_autore or mediatore) |  |
| DELETE | `/blogs/{slug}/members/{user_id}` | user | Removes a collaborator (idempotent) | 204 |
| PATCH | `/blogs/{slug}/my-membership` | user | The collaborator chooses the alias they sign posts with on this blog |  |
| GET | `/blogs/{slug}/invitations` | user | Invitations issued by the blog (owner only) |  |
| POST | `/blogs/{slug}/invitations` | user | Invites a user as co_autore or mediatore | 201 |
| DELETE | `/blogs/{slug}/invitations/{invitation_id}` | user | Revokes a pending invitation | 204 |
| GET | `/blogs/{slug}/config` | public | Presentation configuration (follows the blog visibility) |  |
| PUT | `/blogs/{slug}/config` | user | Replaces the whole configuration (owner only) |  |

## media  (core)

Blog images: upload for the editor with media library, blog cover and favicon, storage limit per blog, automatic moderation (fail open).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/media/private/{site}/privdata/{owner}/{blog}/media/{file}` | public | Image (or WebP variant) of a `members` or `private` Space: Bearer or cookie `noct_media_token`, same visibility as the Space | raw; 401/404 |
| POST | `/blogs/{slug}/media` | write on the Space | Image to embed in the Markdown (PNG, JPEG, WEBP, GIF; max 25 MiB; metadata removed and resized to 2500 px on the long side unless `keep_original=true`) | 201; upload |
| GET | `/blogs/{slug}/media` | user | Blog media library (owner and collaborators) |  |
| POST | `/blogs/{slug}/media/sync` | write on the Space | Imports into the library the images cited in posts that do not yet have a row |  |
| PATCH | `/blogs/{slug}/media/{media_id}` | write on the Space | Title, alt text, caption, tags and content warning |  |
| POST | `/blogs/{slug}/media/{media_id}/edit` | write on the Space | Modified copy of an image (rotation, flip, crop); the original is unchanged. `use_as_cover` is owner only | 201 |
| DELETE | `/blogs/{slug}/media/{media_id}` | write on the Space | Deletes an image that no reference uses (any Space, post, page, revision, comment, newsletter, legal or profile text; 409 otherwise) | 204 |
| POST | `/blogs/{slug}/media/delete` | write on the Space | Bulk delete of unused images (`{ids}`, 1 to 100); returns `deleted` and `blocked` (`in_use` or `not_found`) |  |
| POST | `/blogs/{slug}/cover-image` | user | Blog cover (owner only) | 201; upload |
| PATCH | `/blogs/{slug}/cover-image` | user | Content warning, alt text, format and vertical focus of the already uploaded cover |  |
| DELETE | `/blogs/{slug}/cover-image` | user | Removes the cover (the object in storage remains) |  |
| POST | `/blogs/{slug}/favicon` | user | Blog favicon (PNG, JPEG, WEBP; max 512 KiB; no moderation; metadata removed unless `keep_metadata=true`) | 201; upload |
| DELETE | `/blogs/{slug}/favicon` | user | Removes the favicon and deletes the object from storage |  |
| GET | `/users/me/media` | user | Media libraries of all my blogs (owner or collaborator), with the blog each belongs to |  |

## platform  (core)

Platform settings (single row): limits, reserved names, moderation threshold, footer. They are edited with `PATCH /admin/config` (core module `admin`).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/config` | public | Public instance configuration: language, registrations, captcha, access providers, deployment mode, `primary_blog_slug` (solo), `reader_signup_enabled` (effective) | |
| GET | `/footer` | public | Platform footer in raw Markdown (columns 1-2 can be overridden per blog) |  |
| GET | `/site-texts` | public | UI texts overridden by administrators for the language `?locale=` (empty if none); the frontend merges them with the defaults |  |

## posts  (core)

Posts: drafts, review, publishing and scheduling, translations, tags, cited media and links, permalinks.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/blogs/{slug}/posts` | write on the Space | Creates a post (draft) | 201 |
| GET | `/blogs/{slug}/posts` | public | Blog posts: published ones for everyone, drafts and scheduled ones for users who can write (`?locale=`) |  |
| GET | `/blogs/{slug}/search` | public | Searches the blog's published posts (`?q=` max 200 characters → 422, `limit`, `offset`) | rate limit 120/1 min per ip |
| GET | `/blogs/{slug}/posts/{post_slug}` | public | Resolves the public permalink /{blog}/{post} |  |
| GET | `/blogs/{slug}/media-bibliography` | public | Images cited in published posts, grouped by URL | `404` when `public_media_enabled` is off |
| GET | `/blogs/{slug}/links-bibliography` | public | Links cited in published posts, grouped by URL | `404` when `public_links_enabled` is off |
| GET | `/blogs/{slug}/media-bibliography/page` | public | One page of the media bibliography, searched and filtered on the server (`q`, `year`, `month`, `page`, `page_size` max 100, default 24) | `404` when `public_media_enabled` is off |
| GET | `/blogs/{slug}/links-bibliography/page` | public | One page of the cited links, searched on the server and grouped by host (`q`, `year`, `month`, `page`, `page_size` max 100, default 20) | `404` when `public_links_enabled` is off |
| GET | `/posts/{post_id}` | public | Post details by id (404 if not visible); a password-protected post is `locked` without the `x-noct-post-unlock` token |  |
| POST | `/posts/{post_id}/unlock` | public | Checks the reading password of a post: token valid 12 hours for the `x-noct-post-unlock` header (403 `password_wrong`) | rate limit 10/1 min per ip |
| POST | `/posts/{post_id}/preview` | user | Preview link of a post not published yet (who can write in the Space, else 404): token valid 2 hours | rate limit 120/10 min per user |
| GET | `/post-previews/{token}` | public | The post of a preview token as a reader would see it, whatever its status (404 for an invalid or expired token) | rate limit 120/1 min per ip |
| PATCH | `/posts/{post_id}` | user | Edits a post |  |
| POST | `/posts/{post_id}/translations` | user | Adds a translation of a post | 201 |
| GET | `/posts/{post_id}/translations` | public | Published translations of a post (for the language selector) |  |
| POST | `/posts/{post_id}/submit-for-review` | user | Sends a draft for review |  |
| POST | `/posts/{post_id}/return-to-draft` | user | The reviewer or the owner returns a post under review to draft |  |
| POST | `/posts/{post_id}/publish` | user | Publishes (immediately or scheduled) |  |
| POST | `/posts/{post_id}/unpublish` | user | Takes a published (or scheduled) post out of publication: it returns to draft |  |
| DELETE | `/posts/{post_id}` | user | Permanently deletes a post (with its comments, notes, fragments and translations of that post only) | 204 |
| GET | `/users/me/posts` | user | All my posts (any status) across all my blogs, newest first |  |
| GET | `/users/me/links` | user | Links cited in posts (any status) across all my blogs, grouped by URL |  |
| GET | `/seo/crawl-directives` | public | Paths to exclude in robots.txt (opt-out per blog and per post; search engines and AI crawlers set separately) |  |
| GET | `/seo/sitemap-entries` | public | Blogs and posts that can be indexed, for sitemap.xml |  |
| GET | `/seo/sitemap` | public | Page (`offset`, `limit` max 5000) of the portal's indexable URLs: home, site pages, Spaces and posts, with translations as hreflang alternatives |  |
| GET | `/blogs/{slug}/sitemap` | public | Indexable URLs of a public Space: home, posts (translations as hreflang alternatives), static pages and publications; 404 if the Space is not public or has excluded search engines |  |
| GET | `/blogs/{slug}/export` | user | ZIP with all the blog content in open formats (owner only); image binaries stay in storage | raw |

## profiles  (core)

User profile: public and private personal details, avatar, social links, three-step email change, user directory, a user's public blogs and posts.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/users` | public | Public user directory (`q`, `locale`, `interest`, `sort` = new\|followers, `limit` max 100, `offset`) |  |
| GET | `/users/me` | user | Private profile of the owner (with the email and `follow_lists_private`) |  |
| PATCH | `/users/me` | user | Updates the profile; absent fields stay unchanged, "" clears text fields. In solo, a non-empty `interests` list is rejected (400) | |
| GET | `/users/{username}` | public | Public profile, by username or by verified personal domain |  |
| POST | `/users/me/avatar` | user | Avatar (PNG, JPEG, WEBP; max 2 MiB; metadata removed unless `keep_metadata=true`) | rate limit 20/10 min per user; upload |
| DELETE | `/users/me/avatar` | user | Removes the avatar | 204 |
| POST | `/users/me/social-links` | user | Adds a social link (max 5) | 201 |
| DELETE | `/users/me/social-links/{link_id}` | user | Removes a social link | 204 |
| POST | `/users/me/email/request` | user | Step 1/3 of the email change: code sent to the current mailbox | 202; rate limit 5/10 min per user |
| POST | `/users/me/email/verify-current` | user | Step 2/3: verifies the code from the current mailbox and sends one to the new mailbox | 202; rate limit 10/10 min per user |
| DELETE | `/users/me/email/request` | user | Cancels the ongoing email change, at any step | 204 |
| POST | `/users/me/email/verify-new` | user | Step 3/3: verifies the code from the new mailbox and applies the change | rate limit 10/10 min per user |
| GET | `/users/{username}/blogs` | public | The user's public blogs; blogs with an alias different from the username are not listed |  |
| GET | `/users/{username}/posts` | public | The user's published posts, only those signed with the username (`limit` max 50, `offset`) |  |

## auth_mfa  (optional)

Two-factor authentication: TOTP app or email code, challenge at login.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/auth/mfa/verify` | public | Completes the login with the MFA code; the refresh token travels in an httpOnly cookie | rate limit 20/5 min per ip; raw |
| POST | `/auth/mfa/totp/setup` | user | Generates a new TOTP secret (active only after confirmation) |  |
| POST | `/auth/mfa/totp/confirm` | user | Confirms the secret with a code and enables app-based MFA | 204; rate limit 20/5 min per ip |
| POST | `/auth/mfa/email/setup` | user | Sends a code to your email to confirm email-based MFA | 202; rate limit 5/5 min per user |
| POST | `/auth/mfa/email/confirm` | user | Confirms the received code and enables email-based MFA | 204; rate limit 20/5 min per ip |
| POST | `/auth/mfa/disable` | user | Disables MFA: without `code` 202 (with the email method it sends the code); with a valid `code` 204 | rate limit 20/5 min per ip; raw |

## auth_sso  (optional)

Sign-in with external providers (Google, Microsoft, GitHub, LinkedIn) and account linking by email.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/auth/sso/{provider}/login` | public | Starts sign-in with a provider: redirect to the authorization (state and PKCE in an httpOnly cookie) | rate limit 30/5 min per ip; raw |
| GET | `/auth/sso/{provider}/callback` | public | Completes sign-in: session and redirect to the frontend, or the MFA challenge to link an existing account | rate limit 30/5 min per ip; raw |

## branding  (optional)

Portal identity and SEO: icon and favicon (from a single image), share image, title and description per language, search engine verification, additional meta tags and indexing block.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/seo/site` | public | Portal identity and meta tags in the requested language (`?locale=`) or in the best available one: icons, share image, title, description, verifications, indexing block |  |
| GET | `/admin/seo` | role: super admin, administrator | Portal identity and SEO settings, with the uploaded images |  |
| PUT | `/admin/seo` | role: super admin, administrator | Sets the site name, texts per language, search engine verifications, additional meta tags and indexing block (replaces the whole set; absent fields are cleared) |  |
| POST | `/admin/branding/icon` | role: super admin, administrator | Portal icon and favicon from a single square image (PNG, JPEG, WEBP; max 2 MiB; at least 128 px): 16, 32, 48, 180, 192 and 512 px versions are derived, as far as the source size allows | 201; upload |
| DELETE | `/admin/branding/icon` | role: super admin, administrator | Removes the portal icon (defaults are restored) and deletes the files from storage |  |
| POST | `/admin/branding/social` | role: super admin, administrator | Image for share previews (PNG, JPEG, WEBP; max 2 MiB; at least 600 px wide; recommended 1200×630; metadata removed unless `keep_metadata=true`) | 201; upload |
| DELETE | `/admin/branding/social` | role: super admin, administrator | Removes the share image and deletes the file from storage |  |

## comments  (optional)

Post comments: registered users without moderation, anonymous users (captcha) with moderation, replies, reports, blocked authors; mode set per blog and per post.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/posts/{post_id}/comments` | public | Comments on a post (registered users: published immediately; anonymous: captcha and moderation; `403` when the platform has turned anonymous comments off) | 201; rate limit 30/1 min per ip |
| GET | `/users/{username}/comments` | public | The user's approved comments on public posts, only those signed with the username (`limit` max 50, `offset`) |  |
| GET | `/posts/{post_id}/comments` | public | Approved comments on a post |  |
| GET | `/posts/{post_id}/comments/pending` | user | Comments of a post awaiting moderation (owner, moderator, platform moderators) |  |
| GET | `/blogs/{slug}/comments` | user | Comments on all the blog's posts (`?status=` default pending, `?reported=true`) |  |
| POST | `/comments/{comment_id}/approve` | user | Approves a comment |  |
| POST | `/comments/{comment_id}/reject` | user | Rejects a comment |  |
| POST | `/comments/{comment_id}/report` | user | Reports the comment to the platform moderators, with a note. Any signed-in user (readers included) can report an approved comment they can see, once; owners and mediators any comment of their blog | reader allowed; 10/1 h per user |
| POST | `/comments/{comment_id}/block-author` | user | Blocks the comment's author in the blog and rejects the comment |  |
| GET | `/blogs/{slug}/blocked` | user | Authors blocked by the blog |  |
| DELETE | `/blogs/{slug}/blocked/{block_id}` | user | Unblocks an author | 204 |
| GET | `/admin/comments` | role: super admin, administrator, moderator | Comments on all blogs (`status`, default pending; `reported=true` for reported ones; `q`) |  |
| POST | `/admin/comments/{comment_id}/dismiss-report` | role: super admin, administrator, moderator | Clears the platform report of a comment (flag, note, date); the status does not change | Idempotent; audit `comment.report_dismissed` |

## custom_domains  (optional)

Personal domains verified with a TXT record in DNS: the user's (grants the "bronze" verification badge and makes the profile reachable from the domain too) and one per Space (the Space is served on the domain, which becomes its canonical address).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/users/me/domain` | user | Registers (or replaces) the domain, pending verification, and returns the TXT record to publish | rate limit 20/1 h per user |
| POST | `/users/me/domain/verify` | user | Queries DNS: if the TXT record matches, verifies the domain and grants the bronze badge | rate limit 5/10 min per user |
| DELETE | `/users/me/domain` | user | Removes the domain (also if verified) | 204 |
| GET | `/blogs/{slug}/domain` | user | Personal domain of the Space with status, DNS records and `active` (`404` if not set) | owner only; `400` in solo |
| PUT | `/blogs/{slug}/domain` | user | Registers (or replaces) the Space domain, pending verification; the same domain again keeps its token | owner only; rate limit 20/1 h per user; `409` if verified by another Space |
| POST | `/blogs/{slug}/domain/verify` | user | Queries DNS: if the TXT record matches, the domain serves the Space (when public) | owner only; rate limit 5/10 min per user |
| DELETE | `/blogs/{slug}/domain` | user | Removes the Space domain (also if verified) | owner only; 204 |
| GET | `/domains` | public | Active Space domains `[{domain, slug}]` (verified, public Space), read by the frontend proxy; `[]` in solo |  |
| GET | `/admin/blog-domains` | role: super admin, administrator | Domains of every Space with state, Space and owner (`?q=` filters by domain, slug or title) | at most 500 |
| DELETE | `/admin/blog-domains/{id}` | role: super admin, administrator | Removes the domain of a Space | 204; audit `blog.domain_removed_by_admin` |

## custom_fields  (optional)

Custom fields per Space: the owner defines typed fields, the writers fill them in each post (`custom_fields` in post create/update/translation; the post response lists the public fields with a value).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/custom-fields` | user | Field definitions of the Space, in display order (owner and members) |  |
| POST | `/blogs/{slug}/custom-fields` | user | Adds a field: `key`, `label`, `field_type` (text\|textarea\|number\|date\|url\|boolean\|select), `options` (select), `help`, `public`, `position` (owner only; max 30 per Space; `409` if the key exists) | 201 |
| PATCH | `/blogs/{slug}/custom-fields/{field_id}` | user | Changes label, choices, help, visibility or position; key and type are fixed (owner only) |  |
| DELETE | `/blogs/{slug}/custom-fields/{field_id}` | user | Deletes a field and its values in every post (owner only) | 204 |
| GET | `/posts/{post_id}/custom-fields` | user | All the fields and typed values of a post, also the private ones (owner and members of the Space) |  |

## discovery  (optional)

Discovery: portal feed, trends, global search, Space directory, following blogs and users, blog overview, reads, mentions.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/feed/posts` | public | Portal feed, newest first; by default only articles from `blog` Spaces (`kind` = blog\|wiki\|docs, `locale`, `tag`, `category`, `following=true`, `limit` max 50, `offset`) |  |
| GET | `/feed/locales` | public | The top 5 languages by number of posts in the feed |  |
| GET | `/feed/trending` | public | Most used tags in the last `days` days (max 90) |  |
| GET | `/search/posts` | public | Global search in title and content (`q` max 200 characters → 422, `limit` max 50, `offset`) | rate limit 120/1 min per ip |
| GET | `/blogs` | public | Public Space directory (`kind` = blog\|wiki\|docs, `q`, `locale`, `sort` = active\|new\|followers, `limit` max 100, `offset`) |  |
| POST | `/blogs/{slug}/follow` | user | Follows a blog (idempotent) | 204 |
| DELETE | `/blogs/{slug}/follow` | user | Stops following a blog, even if it is no longer visible | 204 |
| GET | `/blogs/{slug}/followers` | public | Usernames of the blog's followers, without readers, users out of the directory and users with private lists; the owner sees all |  |
| GET | `/blogs/{slug}/follow` | user | Whether the caller follows the blog: `{"following": bool}` (reads the caller's own row, not the public list) |  |
| POST | `/users/{username}/follow` | user | Follows a user (idempotent) | 204 |
| DELETE | `/users/{username}/follow` | user | Stops following a user | 204 |
| GET | `/users/{username}/followers` | public | Who follows the user, without readers, users out of the directory and users with private lists; `403` `follow_lists_private` if the user keeps the lists private (the user sees all) |  |
| GET | `/users/{username}/following` | public | Who the user follows, with the same filter and `403` as `followers` |  |
| GET | `/users/me/follow-stats` | user | How many people follow me in total: users and followers of my blogs |  |
| PATCH | `/users/me/follow-lists` | user | Body `{"follow_lists_private": bool}`: hides my follower and following lists from other people (`403` `follow_lists_private` for them). Default `false` | 200 |
| GET | `/blogs/{slug}/overview` | user | Overview (counts, reads over the last 30 days, storage): owner and members |  |
| GET | `/blogs/{slug}/mentionable-users` | write on the Space | Suggestions for @mentions: owner, collaborators and followers (`q`, `limit` max 25) |  |
| POST | `/posts/{post_id}/read` | public | Counts a read (aggregated per day, no reader data) | 204 |

## export  (optional)

Export of the posts and images of a Space as a ZIP archive, in the formats of WordPress (WXR), Ghost (JSON), Drupal and Joomla (JSON), or as generic CSV, JSON and XML files. The archive is prepared in the worker and kept in the private bucket until it expires.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/blogs/{slug}/exports` | user | Starts an export in the worker (one active export per Space, `409` `export_running`; owner only) | 202 |
| GET | `/blogs/{slug}/exports` | user | Last 20 exports of the Space (owner only) |  |
| GET | `/blogs/{slug}/exports/{export_id}` | user | One export: status, counters, `downloadable`, expiry (poll while `queued`/`running`) |  |
| GET | `/blogs/{slug}/exports/{export_id}/download` | user | The ZIP archive of a finished export that has not expired (owner only; `409` `export_not_ready` otherwise) | raw `application/zip` |

## federation  (optional)

Federation between instances (see [API.md](API.md#federation-between-instances-federation-module)). Routes marked *signed* are
called by other instances and must carry the HTTP Signature of the caller (`Signature-Input`, `Signature`, and `Content-Digest`
when there is a body) and the `notturni-federation-version` header. They are listed as `public` because no user session applies.
All `/admin/federation` routes need the `super_admin` role. Routes marked *step-up* need the `X-Noct-Step-Up` header.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/federation/search` | public | Public posts of linked instances (`q` 1-200, `cursor`); not stored, `no-store`. On solo, empty without active links | 200; 20/1 min per ip |
| GET | `/federation/search/posts` | public, signed | Signed: search the public posts of shared spaces (`q` 1-200, `limit` max 20, `offset` max 1000; 403 link_inactive) | 120/1 min per ip |
| GET | `/federation/spaces` | public, signed | Signed: spaces shared with linked instances (`limit` max 50, `offset`; 403 link_inactive) | 60/1 min per ip |
| GET | `/blogs/{slug}/federation` | user | Federation sharing of a space (owner only) | Alias `/spaces/{slug}/federation` |
| PUT | `/blogs/{slug}/federation` | user | Share a space with federated instances or stop (owner only; 409 space_not_shareable) | 30/1 min per user |
| GET | `/federation/instance` | public | Public instance document: identity, protocol versions and public keys (409 without NOCT_SECRETS_KEY) | 60/1 min per ip |
| GET | `/admin/federation/keys` | role: super admin | Instance keys with their state and the DNS TXT record to publish; no private material | 409 without the secrets key |
| POST | `/admin/federation/keys/rotate` | role: super admin | Create a pending instance key and return its TXT record (step-up; 409 rotation_pending) | 201; step-up |
| POST | `/admin/federation/keys/activate` | role: super admin | Activate the pending key now if its TXT record is visible (step-up; 409 txt_not_visible) | 10/1 min per user; step-up |
| POST | `/admin/federation/keys/compromise` | role: super admin | Revoke a key at once and erase its private part; an active key gets a replacement (step-up, irreversible) | step-up |
| POST | `/federation/links` | public, signed | Signed: a remote instance requests a link | 202; 10/1 min per ip |
| GET | `/federation/links/{id}` | public, signed | Signed: state of a link with the calling instance (403 link_inactive for unknown ids) | 120/1 min per ip |
| POST | `/federation/links/{id}/revoke` | public, signed | Signed: the calling instance revokes or cancels a link | 30/1 min per ip |
| POST | `/federation/notices/block` | public, signed | Signed: a linked instance reports a block; stored as a proposal | 202; 30/1 min per ip |
| GET | `/admin/federation/settings` | role: super admin | Federation settings and link limits | |
| PATCH | `/admin/federation/settings` | role: super admin | Change the federation settings (step-up) | step-up |
| GET | `/admin/federation/links` | role: super admin | Federation links | |
| POST | `/admin/federation/links` | role: super admin | Request a link with another instance (step-up) | 201; step-up |
| POST | `/admin/federation/links/{id}/accept` | role: super admin | Accept a received request with the given mode (step-up) | step-up |
| POST | `/admin/federation/links/{id}/reject` | role: super admin | Reject a received request | |
| POST | `/admin/federation/links/{id}/revoke` | role: super admin | Revoke an active link or cancel an own request | |
| DELETE | `/admin/federation/links/{id}` | role: super admin | Revoke and delete a link (step-up, irreversible) | 204; step-up |
| GET | `/admin/federation/blocks` | role: super admin | Blocked instances | |
| POST | `/admin/federation/blocks` | role: super admin | Block an instance and tell the linked peers (step-up) | 201; step-up |
| DELETE | `/admin/federation/blocks/{fqdn}` | role: super admin | Remove a block (step-up) | 204; step-up |
| GET | `/admin/federation/notices` | role: super admin | Block notices received from linked instances | |
| POST | `/admin/federation/notices/{id}/confirm` | role: super admin | Apply a block notice (step-up) | step-up |
| POST | `/admin/federation/notices/{id}/dismiss` | role: super admin | Dismiss a block notice | |
| GET | `/federation/directory/snapshot` | public | Platform only: stored copy of the directory snapshot (`authority`, `stale`) | 60/1 min per ip; 404 on solo |
| GET | `/admin/federation/directory` | role: super admin | Platform only: directory configuration, registration state, copy status and entries | 404 on solo |
| POST | `/federation/authority/registrations` | public, signed | Directory authority (module `directory`): a platform registers or updates its entry | 10/1 min per ip |
| DELETE | `/federation/authority/registrations/self` | public, signed | Directory authority: the calling platform removes its entry | 204; 10/1 min per ip |
| GET | `/federation/authority/snapshot` | public | Directory authority: latest signed snapshot | 60/1 min per ip; 503 before the first |
| POST | `/admin/federation/directory/takeover` | role: super admin | Directory module: become the authority from the stored copy | 200; step-up; 5/1 min per user |

## fragments  (optional)

Fragments: portions of text highlighted and saved by readers on a published post, as a personal collection. Not available in `solo`: every route below answers `404`.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/posts/{post_id}/fragments` | user | Saves a fragment | 201 |
| GET | `/posts/{post_id}/fragments` | user | Fragments the user has already saved on this post |  |
| GET | `/users/me/fragments` | user | The user's fragment collection, newest first |  |
| DELETE | `/fragments/{fragment_id}` | user | Deletes a fragment | 204 |

## gdpr  (optional)

GDPR rights: export of your own data (art. 20), account deletion by anonymization (art. 17), and a queue of requests with legal deadlines.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/users/me/export-data` | user | Copy of your data in a single JSON file (GDPR art. 20) | rate limit 5/1 h per user |
| DELETE | `/users/me` | user | Deletes the account (GDPR art. 17): personal data deleted, shared content anonymized | 204; rate limit 5/10 min per user |
| GET | `/admin/gdpr` | role: super admin, administrator | Request register (`status`): open and approved requests first, by deadline |  |
| POST | `/admin/gdpr` | role: super admin, administrator | Enters a request received outside the platform on behalf of a user | 201 |
| POST | `/admin/gdpr/{request_id}/approve` | role: super admin, administrator | Approves; a deletion must be approved by an administrator other than the one who entered it |  |
| POST | `/admin/gdpr/{request_id}/reject` | role: super admin, administrator | Reasoned rejection |  |
| POST | `/admin/gdpr/{request_id}/execute` | role: super admin, administrator | Executes: an export returns the data JSON; an approved deletion anonymizes the account |  |

## git_sync  (optional)

Sync of a Space's texts to a branch of a remote Git repository (GitHub, GitLab, Forgejo...): export only, via HTTPS with a personal token or via SSH with a deploy key.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/git-sync` | user | Configuration and last outcome of the Git sync (owner only; the token is never returned) |  |
| PUT | `/blogs/{slug}/git-sync` | user | Sets repository, branch and access: personal token via HTTPS, or SSH deploy key generated by the platform with a pinned host key (branch other than the repository's default branch) |  |
| DELETE | `/blogs/{slug}/git-sync` | user | Removes the sync and deletes the saved token (the remote repository is not touched) | 204 |
| POST | `/blogs/{slug}/git-sync/run` | user | Queues a sync now; the outcome appears in `last_status` (poll with GET) | 202 |
| GET | `/admin/git-sync/known-hosts` | role: super admin | SSH hosts whose expected fingerprints the platform knows (GitHub, GitLab...): detected keys are pinned only if they match |  |
| PUT | `/admin/git-sync/known-hosts` | role: super admin | Adds or updates the expected fingerprints of a host (e.g. when the provider rotates its keys); configurations already pinned do not change until the user saves them again |  |
| DELETE | `/admin/git-sync/known-hosts/{host}/{port}` | role: super admin | Removes a host from the list: trust on first use applies again, and so does the user's optional fingerprint | 204 |

## graph  (optional)

Link map: graph of posts, Spaces, tags, categories and links between posts, computed by Postgres for the user's own Spaces (or for the whole platform, for administrators). One Space can also be published as a public map, if its owner enabled it.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/graph` | public | Map of one Space, only if the owner enabled it (`public_map_enabled`); `404` otherwise. Published posts only; `limit` (max 800); rate limit 120/min per ip | |
| GET | `/graph` | user | Graph of non-hidden published posts in owned or member Spaces (`scope=mine`, excluding suspended and deleted Spaces). `drafts=true` adds unpublished posts in Spaces where the user can write. Administrators can request public content with `scope=platform`. Filters `blog`, `kind`, `limit` (max 800) |  |

## import  (optional)

Import of contents and media into an existing Space from the export file of another site (WordPress WXR, Ghost JSON, Drupal and Joomla presets, generic CSV, JSON and XML with a field mapping). The file is read at once; the import runs in the worker.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/blogs/{slug}/imports/preview` | user | Reads a file without saving anything: items found, fields and the first items converted (owner only; a generic file without a mapping returns only its fields) | multipart |
| POST | `/blogs/{slug}/imports` | user | Starts an import in the worker (one active import per Space, `409` `import_running`; owner only) | 202, multipart |
| GET | `/blogs/{slug}/imports` | user | Last 20 imports of the Space with counters and item errors (owner only) |  |
| GET | `/blogs/{slug}/imports/{import_id}` | user | One import: status, counters, item errors (poll while `queued`/`running`) |  |

## interests  (optional)

Public list of platform interests, chosen by users in their profile and used to filter the user directory.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/interests` | public | Platform interests selectable in the profile. Returns `[]` in solo | |

## layouts  (optional)

Visual builder: block layouts of the pages of a Space (owner: `home`, `category`, `newsletter`) and of the platform (administrators: `home`, `blogs`, `users`, `tag`, `category`, `newsletter`); other values: 404. Pages other than `home` hold one `content` block; the `newsletter` layout is the frame of the emails, rendered by the backend. `layout` is `{main: [block], aside: [block]}` or `null` (the default page); `snippets` holds the expansion of the `[[noct:...]]` tags of the `text` blocks when the `snippets` module is on. Block types and limits: [API.md](API.md#layouts-layouts-module).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/layouts/{page}` | public | Layout of a Space page (`null` = default); a Space that is not visible answers 404 |  |
| PUT | `/blogs/{slug}/layouts/{page}` | user | Saves the layout `{layout}` (owner only); validated and normalized (`400` with the path of the wrong block) | audited `layout.updated` |
| DELETE | `/blogs/{slug}/layouts/{page}` | user | Back to the default page (owner only) | 204; audited `layout.reset` |
| GET | `/layouts/{page}` | public | Layout of a platform page (`null` = default) |  |
| PUT | `/admin/layouts/{page}` | role: super admin, administrator | Saves the layout of a platform page | audited `layout.updated` |
| DELETE | `/admin/layouts/{page}` | role: super admin, administrator | Back to the default platform page | 204; audited `layout.reset` |
| POST | `/blogs/{slug}/layouts/{page}/preview` | user | Stores a draft `{layout}` for the live preview (owner only): `{token, expires_in, html?, text?}`; `html`/`text` only for `newsletter` | rate limit 120/10m per user |
| POST | `/admin/layouts/{page}/preview` | role: super admin, administrator | Stores a draft of a platform page for the live preview | rate limit 120/10m per user |
| GET | `/layouts/previews/{token}` | public | The draft of a preview token `{page, blog, layout, snippets}` (404 once expired, after 10 minutes) |  |

## legal  (optional)

Privacy notice and cookie policy: multilingual templates that adapt to the active features of the instance, controller details, editing and publication as site pages (/p/privacy, /p/cookie-policy).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/admin/legal` | role: super admin, administrator | Legal documents: controller details, detected active features, and the status of each document per language (completeness, publication, to be republished) |  |
| PUT | `/admin/legal/settings` | role: super admin, administrator | Sets the controller details; documents already published are rewritten with the new values (rejected if it would leave empty a field they use) |  |
| GET | `/admin/legal/{doc}/{locale}` | role: super admin, administrator | One document (`privacy` or `cookie`) in one language: source, template, resolved text, and what is missing to publish it |  |
| PUT | `/admin/legal/{doc}/{locale}` | role: super admin, administrator | Saves the title and text of a document (creates the language if missing); does not publish |  |
| POST | `/admin/legal/{doc}/{locale}/reset` | role: super admin, administrator | Restores the supplied template (it/en) or copies the text of another language to start a translation |  |
| POST | `/admin/legal/{doc}/{locale}/publish` | role: super admin, administrator | Publishes the resolved text as a site page (/p/privacy, /p/cookie-policy); rejected if data is missing or the template has errors |  |
| POST | `/admin/legal/{doc}/{locale}/unpublish` | role: super admin, administrator | Withdraws the published page (the source text remains) |  |
| DELETE | `/admin/legal/{doc}/{locale}` | role: super admin, administrator | Deletes a language added by the administrator (the template languages, it and en, are restored but not deleted) | 204 |
| GET | `/legal/public` | public | Published legal documents, in the requested language (`?locale=`) or in the best available one: used by the links in the site footer |  |

## link_preview  (optional)

Open Graph preview of links pasted into the editor and of cards in posts (server-side fetch, protected against SSRF).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/link-preview` | public | Open Graph preview of a URL (`?url=`) | rate limit 30/1 min per ip |

## newsletter  (optional)

Newsletters per blog and platform digest: double opt-in subscription, unsubscription and deletion without login, automatic notification of new posts, and manual campaigns.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/newsletter/subscribe` | public | Subscription with double opt-in; the response is always the same (no email enumeration) | 202; rate limit 5/1 h per ip |
| GET | `/newsletter/confirm` | public | Confirms the subscription (`?token=`); idempotent | rate limit 30/5 min per ip |
| POST | `/newsletter/unsubscribe` | public | Unsubscribes with the signed link received by email, without login | rate limit 30/5 min per ip |
| POST | `/newsletter/unsubscribe/delete` | public | Deletes your data from the list (GDPR art. 17), without login | rate limit 30/5 min per ip |
| GET | `/blogs/{slug}/newsletter/stats` | write on the Space | Subscribers by status |  |
| GET | `/blogs/{slug}/newsletter/campaigns` | write on the Space | The blog's campaigns, newest first |  |
| POST | `/blogs/{slug}/newsletter/campaigns` | write on the Space | Creates a manual campaign (immediate or scheduled) | 201; rate limit 20/1 h per user |
| PATCH | `/blogs/{slug}/newsletter/campaigns/{campaign_id}` | write on the Space | Edits a campaign that is still scheduled |  |
| DELETE | `/blogs/{slug}/newsletter/campaigns/{campaign_id}` | write on the Space | Cancels a campaign that is still scheduled |  |
| GET | `/blogs/{slug}/newsletter/settings` | write on the Space | Automatic sending, sender name and email banner |  |
| PATCH | `/blogs/{slug}/newsletter/settings` | write on the Space | Updates the settings (absent field = unchanged, `null` = cleared) |  |
| GET | `/blogs/{slug}/newsletter/smtp` | owner of the Space | Own SMTP of the blog; the password is never returned |  |
| PUT | `/blogs/{slug}/newsletter/smtp` | owner of the Space | Saves the own SMTP of the blog (audited) | rate limit 30/5 min per user |
| DELETE | `/blogs/{slug}/newsletter/smtp` | owner of the Space | Deletes the own SMTP of the blog (audited) | 204 |
| POST | `/blogs/{slug}/newsletter/smtp/test` | owner of the Space | Sends a test email to the caller with the saved or submitted settings | 3/1 h per user, shared |
| GET | `/me/newsletter/smtp` | user | Own SMTP of the user; the password is never returned |  |
| PUT | `/me/newsletter/smtp` | user | Saves the own SMTP of the user (audited) | rate limit 30/5 min per user |
| DELETE | `/me/newsletter/smtp` | user | Deletes the own SMTP of the user (audited) | 204 |
| POST | `/me/newsletter/smtp/test` | user | Sends a test email to the caller with the saved or submitted settings | 3/1 h per user, shared |
| GET | `/admin/newsletter/stats` | role: super admin, administrator | Digest subscribers by status |  |
| GET | `/admin/newsletter/settings` | role: super admin, administrator | Digest sender name and banner |  |
| PATCH | `/admin/newsletter/settings` | role: super admin, administrator | Updates the digest settings; `custom_smtp_allowed` and `custom_smtp_plaintext_allowed` are super admin only | |
| GET | `/admin/newsletter/campaigns` | role: super admin, administrator | Digest campaigns |  |
| POST | `/admin/newsletter/campaigns` | role: super admin, administrator | Creates a digest campaign | 201 |
| PATCH | `/admin/newsletter/campaigns/{campaign_id}` | role: super admin, administrator | Edits a digest campaign that is still scheduled |  |
| DELETE | `/admin/newsletter/campaigns/{campaign_id}` | role: super admin, administrator | Cancels a digest campaign that is still scheduled |  |

## notes  (optional)

Footnotes of posts, the blog's notes library (duplicates, merge, BibTeX) and bibliographies (notes field of posts).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/notes` | user | The blog's notes library with "cited in" and duplicates (`?q=` filters on the text); owner and collaborators |  |
| POST | `/blogs/{slug}/notes` | write on the Space | Creates a library note | 201 |
| GET | `/blogs/{slug}/notes/export.bib` | user | Exports the library to BibTeX | raw |
| POST | `/blogs/{slug}/notes/import` | write on the Space | Imports BibTeX (entries already present are skipped) | 201 |
| PATCH | `/blogs/{slug}/notes/{note_id}` | write on the Space | Edits a note; the text is also updated in the posts that cite it |  |
| DELETE | `/blogs/{slug}/notes/{note_id}` | write on the Space | Deletes a note not cited by any post (409 otherwise) | 204 |
| POST | `/blogs/{slug}/notes/{note_id}/merge` | write on the Space | Merges the note into another: citations move to the target |  |
| GET | `/blogs/{slug}/bibliography` | public | Bibliography of published posts, grouped by identical text | `404` when `public_bibliography_enabled` is off |
| GET | `/blogs/{slug}/bibliography/page` | public | One page of the bibliography, searched and filtered on the server (`q`, `kind`, `year`, `month`, `sort=cited`, `page`, `page_size` max 100, default 20) | `404` when `public_bibliography_enabled` is off |
| GET | `/users/me/bibliography` | user | Notes of all posts (any status) across all my blogs |  |

## pages  (optional)

Static pages: site pages (administrators only) and the pages of blogs that enable them (`static_pages_enabled` field of the blog).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/pages` | public | Blog pages in one language |  |
| GET | `/blogs/{slug}/pages/by-id/{page_id}` | write on the Space | Page by id (editor, drafts included) |  |
| GET | `/blogs/{slug}/pages/{key}` | public | Page by slug and language |  |
| POST | `/blogs/{slug}/pages` | write on the Space | Creates a page | 201 |
| POST | `/blogs/{slug}/pages/{key}/translations` | write on the Space | Adds a translation | 201 |
| GET | `/blogs/{slug}/pages/{key}/translations` | public | Published translations of a page |  |
| PATCH | `/blogs/{slug}/pages/{key}` | write on the Space | Edits a page |  |
| DELETE | `/blogs/{slug}/pages/{key}` | write on the Space | Deletes a page | 204 |
| GET | `/pages` | public | Site pages in one language (`?locale=`; `?q=` searches title and slug) |  |
| GET | `/pages/{key}` | public | Site page by slug and language |  |
| POST | `/pages` | role: super admin, administrator | Creates a site page | 201 |
| POST | `/pages/{key}/translations` | role: super admin, administrator | Adds a translation | 201 |
| GET | `/pages/{key}/translations` | public | Published translations of a site page |  |
| PATCH | `/pages/{key}` | role: super admin, administrator | Edits a site page |  |

## publications  (optional)

Publications: collections of posts as chapters, public index and explicit order (`publication_id`/`publication`/`chapter_order` fields of posts).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/publications` | public | Blog publications with chapter counts |  |
| POST | `/blogs/{slug}/publications` | write on the Space | Creates a publication | 201 |
| GET | `/blogs/{slug}/publications/{ref}` | public | Chapter index of a publication |  |
| PATCH | `/blogs/{slug}/publications/{ref}` | write on the Space | Edits name, title or description |  |
| PUT | `/blogs/{slug}/publications/{ref}/order` | write on the Space | Sets the chapter order |  |
| DELETE | `/blogs/{slug}/publications/{ref}` | write on the Space | Deletes the publication (posts remain, without a publication) | 204 |
| GET | `/users/me/publications` | user | Publications of all my blogs (owner or collaborator), with chapter counts |  |

## reports  (optional)

Reports of blogs and posts by registered readers, one per target, to be closed from the administration routes.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| POST | `/blogs/{slug}/report` | user | Reports a blog (once only; not your own) | 201; rate limit 10/1 h per user |
| POST | `/posts/{post_id}/report` | user | Reports a published post (once only; not your own content) | 201; rate limit 10/1 h per user |
| GET | `/admin/blogs/{blog_id}/reports` | role: super admin, administrator | Open reports on a blog and its posts, with reason, note and reporter |  |
| POST | `/admin/blogs/{blog_id}/action` | role: super admin, administrator | Action from the reports panel (note required): closes the blog's open reports |  |

## snippets  (optional)

Snippets and short-tags: `[[noct:name]]`, `[[noct:name:value]]` or `[[noct:name:key=value,...]]` in posts, Space pages, platform pages and newsletters, expanded by the backend into sanitized HTML and plain text (`snippets` field of the post and page responses). Base snippets are compiled in (reserved names); Space snippets (owner) and platform snippets (administrators) use a sandboxed minijinja template.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/snippets` | user | Catalog usable in the Space: `base`, `platform`, `space` (owner and members) |  |
| POST | `/blogs/{slug}/snippets` | user | Creates a Space snippet: `name`, `description`, `params`, `template_html`, `template_text` (owner only; max 50 per Space; `409` if the name exists or is a base name) | 201 |
| PATCH | `/blogs/{slug}/snippets/{snippet_id}` | user | Changes description, parameters or templates; the name is fixed (owner only) |  |
| DELETE | `/blogs/{slug}/snippets/{snippet_id}` | user | Deletes a Space snippet; its tags stay as text (owner only) | 204 |
| POST | `/blogs/{slug}/snippets/preview` | user | Expands the tags of `content` with the data of the Space, with an optional unsaved `draft` (owner and members) | rate limit 60/1 min per user |
| GET | `/admin/snippets` | role: super admin, administrator | Base and platform snippets |  |
| POST | `/admin/snippets` | role: super admin, administrator | Creates a platform snippet, usable in every Space (max 100) | 201 |
| PATCH | `/admin/snippets/{snippet_id}` | role: super admin, administrator | Changes a platform snippet |  |
| DELETE | `/admin/snippets/{snippet_id}` | role: super admin, administrator | Deletes a platform snippet | 204 |
| POST | `/admin/snippets/preview` | role: super admin, administrator | Like the Space preview, with platform snippets; data from the Space `space` (slug) if given | rate limit 60/1 min per user |

## taxonomy  (optional)

Per-blog post categories (`category_id`/`category` fields in post create, update and response).

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/categories` | public | Blog categories |  |
| POST | `/blogs/{slug}/categories` | write on the Space | Creates a category |  |
| PATCH | `/blogs/{slug}/categories/{category_id}` | write on the Space | Edits the name or slug of a category |  |
| DELETE | `/blogs/{slug}/categories/{category_id}` | write on the Space | Deletes a category |  |

## wiki  (optional)

Wiki and documentation Spaces: page tree, internal links [[page]] with backlinks, revision history with diffs.

| Verb | Path | Access | Description | Notes |
|---|---|---|---|---|
| GET | `/blogs/{slug}/outline` | public | Space outline (`?locale=`), one node per translation group: readers see published posts, writers see all of them |  |
| PUT | `/blogs/{slug}/outline` | write on the Space | Reorders and moves pages, one item per translation group (the place applies to all the translations); 409 if the list does not match the Space's groups |  |
| GET | `/posts/{post_id}/revisions` | public | Revision history, newest first: owner, authors, co-authors and reviewers; also the readers of the published page when the Space has `public_history_enabled` |  |
| GET | `/posts/{post_id}/revisions/{revision}` | public | One revision with its full content (same access as the history) |  |
| GET | `/posts/{post_id}/revisions/{revision}/diff` | public | Line-by-line differences between the revision and `?against=` (default: the previous one; same access as the history) |  |
| GET | `/posts/{post_id}/backlinks` | public | Pages of the same Space that link to this one with [[link]] (only those visible to the caller) |  |
| GET | `/blogs/{slug}/versions` | public | Versions of the documentation, newest first |  |
| POST | `/blogs/{slug}/versions` | write on the Space | Creates a version: snapshot of the published pages (wiki/docs Spaces only, max 20); 409 if the slug exists | 201 |
| PATCH | `/blogs/{slug}/versions/{version}` | write on the Space | Renames the label of a version |  |
| DELETE | `/blogs/{slug}/versions/{version}` | write on the Space | Deletes a version with all its pages | 204 |
| GET | `/blogs/{slug}/versions/{version}/outline` | public | Index of a version (`?locale=`), same shape as the current index |  |
| GET | `/blogs/{slug}/versions/{version}/pages/{page}` | public | A page of a version by slug (`?locale=`) |  |
| PATCH | `/blogs/{slug}/versions/{version}/pages/{page}` | write on the Space | Fixes the title or the content of a page of a version (`page` = id of the page of the version) |  |

## How this file is maintained

No script generates this file: the tables are written by hand. Module routes come from the `[[route]]` entries of each
`modules/*/api.toml`; core routes come from the `noct-*` crates. When you add or change a route, write a `summary` in `api.toml`
that explains **why the route exists**, and update the matching row here. To check the list against the code, compare it with
`cargo run --locked -q -p noct-ctl -- --modules <list> openapi`: the default run leaves out modules that are off by default
(for example `federation`).

The test module `sandbox` (used in tests) is not included.
