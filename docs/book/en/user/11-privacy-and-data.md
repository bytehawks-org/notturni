# 11. Privacy and data

This chapter explains which personal data Notturni keeps about you, what other people can see, how you
download a copy of your data, how you delete your account, and how the platform handles a request that
you make outside the application. It also describes the legal pages of the installation.

The chapter describes the user side. The administrator side of the GDPR queue, the retention settings and the
legal documents are in the Administrator Manual. Your sign-in, your sessions and your API tokens are in
[chapter 2](02-account.md). Your profile fields are in [chapter 3](03-profile.md). Comments and reports are in
[chapter 8](08-comments-and-moderation.md). Newsletter subscriptions are in [chapter 9](09-newsletter.md).

> **Note:** The GDPR features are an optional module (`gdpr`), enabled by default. The module requires the
> `users` and `audit` modules. The export and the account deletion described here are the self-service
> features of this module.

## Contents

- [11.1 Which data Notturni keeps about you](#111-which-data-notturni-keeps-about-you)
- [11.2 What other people can see](#112-what-other-people-can-see)
- [11.3 Privacy settings in your profile](#113-privacy-settings-in-your-profile)
- [11.4 Download a copy of your data](#114-download-a-copy-of-your-data)
- [11.5 What the export contains](#115-what-the-export-contains)
- [11.6 Delete your account](#116-delete-your-account)
- [11.7 What account deletion removes and what it keeps](#117-what-account-deletion-removes-and-what-it-keeps)
- [11.8 Blogs you own before you delete the account](#118-blogs-you-own-before-you-delete-the-account)
- [11.9 Requests made outside the application](#119-requests-made-outside-the-application)
- [11.10 Data about your activity: reads and the audit log](#1110-data-about-your-activity-reads-and-the-audit-log)
- [11.11 Fragments and newsletter data](#1111-fragments-and-newsletter-data)
- [11.12 Legal pages: privacy notice and cookie policy](#1112-legal-pages-privacy-notice-and-cookie-policy)
- [11.13 Cookies and local data](#1113-cookies-and-local-data)
- [11.14 Limits and deadlines](#1114-limits-and-deadlines)
- [11.15 Problems with privacy and data](#1115-problems-with-privacy-and-data)

<!-- SCREENSHOT: Profile page at /dashboard/profile, section Privacy & data, showing the Download my data button and the Delete my account button -->
<!-- ![Privacy and data section of the profile](../../images/en/11-privacy-and-data-1.png) -->

## 11.1 Which data Notturni keeps about you

Notturni keeps the data that the features need. The table lists the kinds of data by area.

| Area | Data kept | Where you see it |
| --- | --- | --- |
| Account | Username, email address, display name, first and last name, platform role, whether two-factor authentication is on, date of registration | Profile and account pages |
| Profile | Bio, avatar, social links, native language, other languages, country, interests, verified domain, directory listing setting | Profile (`/dashboard/profile`) |
| Security | Sessions, API token metadata, two-factor (MFA) settings, single sign-on (SSO) links, password reset codes | Account and security pages (see [chapter 2](02-account.md)) |
| Spaces | Spaces you own, memberships, invitations | Dashboard (see [chapter 4](04-blogs.md)) |
| Posts | Posts and revisions you wrote, with the author name you chose | Posts and dashboard (see [chapter 5](05-writing-posts.md)) |
| Comments | Comments you wrote, and the block list of the spaces where you are blocked. For an anonymous commenter, only a keyed hash of the email is kept (for blocks), not the email | Comments (see [chapter 8](08-comments-and-moderation.md)) |
| Social | Follows of spaces and users | Following tab (see [chapter 10](10-reading-and-discovery.md)) |
| Fragments | Passages you saved from posts | My fragments (see [chapter 10](10-reading-and-discovery.md)) |
| Newsletter | Your subscriptions to a space or the platform newsletter, and your own SMTP settings if you set them | Newsletter (see [chapter 9](09-newsletter.md)) |
| Audit | A record of the actions you take, with the IP address and the user agent of the request | Downloadable in your export |

The platform keeps only the data of the features that are enabled. A disabled module does not collect its data.

## 11.2 What other people can see

Some data is public by design. Other data is visible only to you or to the people who manage a space.

| Data | Visible to | Notes |
| --- | --- | --- |
| Username, display name, bio, avatar, verification tier, verified domain, interests, follower count | Everyone, on your public profile `/u/[username]` | The public profile shows only these fields. |
| Your profile in the users directory | Everyone, when **Listed in the user directory** is on | See [11.3](#113-privacy-settings-in-your-profile). |
| Your email address | Only you, and the administrators | The email address is not part of the public profile. |
| Your published posts and public spaces | Everyone | A post signed with an alias shows the alias, not the username. |
| Comments you wrote | Everyone, on the post | Comments follow the policy of the post. |
| Usernames of the people who follow a space or a user, and the users that a user follows | Everyone, through the public API | The public API returns these lists by username, without readers, accounts out of the directory and accounts with private lists. A user with **Keep my followers and following lists private** on has no public list. The follower counts appear on cards and profiles. |
| The total of your followers across your spaces and your profile | Only you | The combined count is shown only in your profile. Each space and your public profile show only their own count. |
| Fragments you saved | Only you | Fragments are always private. No page shows them to other people (see [10.15](10-reading-and-discovery.md#1015-fragments-save-a-passage-of-a-post)). |
| Sessions, API tokens, MFA settings, SSO links | Only you | The data export includes the metadata of your API tokens, not their value. |
| Your audit log entries | Only you, and the administrators | You receive them in the data export. |

> **Warning:** The follower and following lists are public through the API, unless you set them private (see [11.3](#113-privacy-settings-in-your-profile)).
> If you do not want other people to see who you follow, set the lists private, or unfollow the space or the user.

## 11.3 Privacy settings in your profile

Open **Profile** (`/dashboard/profile`). The section **Privacy & data** contains the controls for your data.

| Setting | What it does |
| --- | --- |
| **Listed in the user directory** | When on, your profile appears in `/users`. When off, your profile is reachable only with its direct link `/u/[username]`, and it is not in the public listing. |
| **Keep my followers and following lists private** | When on, other people cannot see who follows you or whom you follow. Other visitors see *This user keeps these lists private.* Your follower count stays visible, and you are hidden from the follower lists of your spaces. Off by default. |
| **Public alias** (display name) | The name that appears on your posts and profile. Use an alias to keep your legal name private. |
| Interests | Visible on your public profile. Choose only the interests you want to show. See [chapter 10](10-reading-and-discovery.md). |
| Social links | Visible on your public profile. Remove the links you do not want to publish. |
| Avatar | Visible on your public profile. Remove it with the avatar controls. |

The Super Admin account is never shown in the public directory. This setting cannot be changed.

## 11.4 Download a copy of your data

Notturni gives you a copy of your personal data in JSON format. This is the right of access and portability
(GDPR art. 15 and art. 20).

1. Sign in and open **Profile** (`/dashboard/profile`).
2. Go to the section **Privacy & data**.
3. Click **Download my data**. The description reads: *Profile, owned blogs, posts and comments written, saved
   fragments, follows and API tokens.*
4. The browser downloads a file named `notturni-dati-<username>.json`.
5. If the request fails, the page shows the error under the button.

The export is immediate. It does not wait for an administrator. The platform records the export in the audit log
with the event `user.data_exported`, and it records a completed GDPR export request in the administrator queue.

The file is a single JSON document. The fields are described in [11.5](#115-what-the-export-contains).

## 11.5 What the export contains

The export is one JSON object with one section for each area. The sections include:

| Section | Content |
| --- | --- |
| `account` | Your ID, username, email address, display name, first and last name, platform role, whether two-factor authentication is on, and the date of registration. The profile fields of the profile module are added to this section. |
| `api_tokens` | The name, the token prefix, the creation date, the last use and the revocation date of each API token. The token value and its hash are not included. |
| `audit_log` | Up to **1000** of the most recent audit entries in which you are the actor: the date, the action, the IP address and the user agent. |
| `blogs_owned` | The spaces you own: slug, title, subtitle, description, visibility and creation date. |
| `memberships` | The spaces where you are a member, with your role. |
| `posts_authored` | The posts you wrote, with the locale, the content and the creation date. |

The other modules add their own sections. Examples are the saved fragments, the follows, the newsletter
subscriptions, the social login links, the custom domains and the Git sync settings. Each section is included
only when its module is enabled.

> **Note:** The export does not include the password or the value of an API token.

## 11.6 Delete your account

Deleting the account removes your access and anonymises your account data. The action is permanent and cannot be
undone (GDPR art. 17).

Before you start, read [11.7](#117-what-account-deletion-removes-and-what-it-keeps) and
[11.8](#118-blogs-you-own-before-you-delete-the-account).

1. Download a copy of your data first (see [11.4](#114-download-a-copy-of-your-data)).
2. Sign in and open **Profile** (`/dashboard/profile`).
3. Go to the section **Privacy & data**.
4. Click **Delete my account**. The description reads: *Sessions, API tokens, social links, fragments and SSO
   removed for good. Blogs, posts and comments already written remain, shown as written by a deleted account. Not reversible.*
5. The form asks you to type your username to confirm. The label reads: *To confirm, type your username* followed
   by your username in bold.
6. Type your username exactly. The username is case sensitive.
7. Click **Confirm deletion**. The button shows **Deleting…** while the request runs.
8. The platform signs you out and opens the sign-in page.

> **Note:** After deletion, the name that the platform shows for the account is **Utente eliminato**. The
> platform uses this Italian name in both interface languages. Posts and comments of the deleted account show
> this name, unless their space sets a default author name, which the platform keeps.

If the typed username does not match, the request fails with the message *The confirmation username is not correct.*
The account is not deleted.

The **Super Admin** account cannot delete itself from this page. The request fails with the message *A Super Admin
cannot delete their own account from here.*
The platform needs at least one Super Admin.

> **Warning:** Account deletion cannot be undone. The platform does not restore a deleted account, its sessions, its
> API tokens or its social links.

## 11.7 What account deletion removes and what it keeps

Deletion runs in a single transaction. It records the audit entry and the deletion request, and then it anonymises the
account. Each module removes its own data.

**Removed:**

| Data | Removed by |
| --- | --- |
| Sessions, API tokens and password reset codes | Authentication module (`auth`) |
| Two-factor (MFA) settings and e-mail codes | Two-factor module (`auth_mfa`) |
| Single sign-on links | SSO module (`auth_sso`) |
| Social links and pending email changes | Profile module |
| Pending reader sign-ups with your email address | Authentication module |
| Your memberships and your invitations in spaces | Spaces module (`noct-blogs`) |
| Your saved fragments | Fragments module (`fragments`) |
| Your follows of spaces and users | Discovery module (`discovery`) |
| Your newsletter subscriptions, and your newsletter SMTP settings | Newsletter module (`newsletter`) |
| Your Git sync settings | Git sync module (`git_sync`) |
| Your custom domains | Custom domains module (`custom_domains`) |
| Your avatar and the stored files of your profile | Profile module, after the commit |
| Your bio, first and last name, country, native language, other languages, interests, verified domain, username change date, interface language and directory listing | Profile module |

**Kept:**

| Data | Why it stays | What you see |
| --- | --- | --- |
| Spaces you own | The spaces belong to the platform and to their readers (see [11.8](#118-blogs-you-own-before-you-delete-the-account)) | The space stays online |
| Posts you wrote | Posts stay on their spaces | Content stays. The author name shows **Utente eliminato**, unless the space sets a default author name |
| Comments you wrote | Comments stay on their posts | Comments stay. The author name shows **Utente eliminato** |
| Block entries that you created in spaces | The block protects the space | The label of the blocked author is replaced with the anonymous name, and the note is removed |
| Audit log entries | Audit logs keep the record of actions. The retention is set by the administrator | Not shown to you. Administrators can see them. |

After deletion, the account row remains with an anonymous username and an anonymous email address on the `.invalid`
domain. The display name is set to the anonymous name, and the password is removed. The account is set to inactive, so
you cannot sign in with it again.

Stored files, such as your avatar, are removed after the commit. If a file cannot be removed at once, the platform
retries the removal later.

> **Note:** The author name stored on each post (the name you chose when you published it) does not change when the
> account is deleted. The deletion removes the links between your account and your posts, and the account row no longer
> shows your details.

## 11.8 Blogs you own before you delete the account

Deleting your account does not transfer the ownership of your spaces. The spaces keep the owner ID of the anonymised account.
After deletion, your account is inactive, so you cannot manage a space that it owns.

Before you delete the account:

1. Open each space you own and decide what to do with it.
2. Ask the platform administrator what to do with the space, before you delete the account.
3. When the space is no longer needed, delete it from its settings (see [chapter 4](04-blogs.md)).
4. Then delete the account.

> **Warning:** Do not delete your account while you still own a space that other people use. The platform does not
> move the space to another owner during the deletion.

## 11.9 Requests made outside the application

Some requests cannot be made in the application. For example, a person who cannot sign in asks for their data or for
the deletion of their data.

1. Use the contact channel that the administrator of the installation names. Give the email address of your account,
   so the administrator can match the request to your account.
2. The administrator records the request in the **GDPR requests** page of the administration area, with the date that
   it was received.
3. The legal deadline to answer a request is **30 days** from the date of receipt (GDPR art. 12).
4. An export request runs right away when the administrator runs it. A deletion request needs the approval of a second
   administrator before it runs.
5. The administrator closes the request with the status **completed** or **rejected**.

Requests that you make in the application are completed at once. They show as completed in the administrator queue.

## 11.10 Data about your activity: reads and the audit log

**Reads.** When a reader opens a post, the post page sends a read record to the server. The record uses the browser beacon
mechanism. It does not set a cookie, and it does not store an identifier of the reader. The platform counts at most one
read for the same IP address and post in a 6-hour window. The owner and the writers of a space see the daily totals in the
**Overview** tab (see [chapter 4](04-blogs.md)).

**Audit log.** The platform records the actions of the accounts in the audit log. Each entry contains the action, the date,
and, for requests, the IP address and the user agent. The administrator sets how many days the audit log is kept. The allowed
range is **7 to 3650 days**. Your data export includes your most recent audit entries (up to 1000).

## 11.11 Fragments and newsletter data

**Fragments.** Fragments are always private. You can remove any fragment at any time from the post or from
**My fragments** (see [10.16](10-reading-and-discovery.md#1016-my-fragments)). The export includes them, and the account
deletion removes them.

**Newsletter.** Each newsletter email has an unsubscribe link at the end. The unsubscribe page has two actions:

- **Unsubscribe me** stops the emails and keeps the record of the subscription.
- **Delete my data too** removes the subscriber row. This action is final.

The full steps are in [chapter 9](09-newsletter.md#96-unsubscribe).

## 11.12 Legal pages: privacy notice and cookie policy

The installation publishes two legal pages as normal pages of the site:

| Page | Address | Content |
| --- | --- | --- |
| Privacy notice | `/p/privacy` | The privacy notice of the installation. |
| Cookie policy | `/p/cookie-policy` | The cookie policy of the installation. |

The administrator writes these documents in the administration area, under **Legal documents**. The text is generated for the
features that the installation uses, so a feature that is off does not appear in the text. The administrator fills in the data
of the controller and publishes the pages in each language.

The newsletter signup links to the privacy notice. The reader registration form links to the cookie policy.

## 11.13 Cookies and local data

The application stores a cookie for the interface language. When there is no cookie, the interface uses the language of your
browser. The reads of posts do not use cookies (see [11.10](#1110-data-about-your-activity-reads-and-the-audit-log)).

Signing in creates a session. You can review and revoke your sessions in the account pages (see [chapter 2](02-account.md)).

For the full list of cookies, their purpose and their duration, read the cookie policy of the installation at `/p/cookie-policy`.

## 11.14 Limits and deadlines

| Item | Rule |
| --- | --- |
| Legal answer deadline for a request | 30 days from receipt (GDPR art. 12) |
| Export size | The `audit_log` section has up to 1000 entries |
| Export delivery | Immediate, as a JSON file |
| Deletion confirmation | Type your username exactly |
| Super Admin deletion | Not allowed from the profile page |
| Audit log retention | 7 to 3650 days, set by the administrator |
| Read counting | One read per IP address and post in 6 hours |
| Fragment visibility | Always private (no setting) |
| Newsletter deletion | Final, from the unsubscribe page |

## 11.15 Problems with privacy and data

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| *The confirmation username is not correct.* | The typed username does not match | Type the username exactly, with the same capital letters. |
| *A Super Admin cannot delete their own account from here.* | You are the Super Admin | Ask another administrator to change your role, or keep the account. |
| The download does not start | Network error, or the session expired | Sign in again and retry. |
| My name still appears on a post after I deleted my account | The author name stored on the post does not change at deletion | Ask the platform administrator if the post must be removed or changed. |
| My public profile is missing from the users directory | **Listed in the user directory** is off | Turn the option on in **Privacy & data**. |
| I cannot sign in after the deletion | The account is anonymised and inactive | This is the intended result. You cannot recover the account. |
| A space I own is still online after I deleted my account | Deletion does not move space ownership | Ask the administrator to transfer or delete the space. |
| I want my data removed but I cannot sign in | Use the request channel of the installation | See [11.9](#119-requests-made-outside-the-application). |

---

[Previous: 10. Reading and discovery](10-reading-and-discovery.md) · [Index](../README.md) · [Next: 12. Solo personal site](12-solo-personal-site.md)
