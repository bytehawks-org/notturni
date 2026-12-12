# 12. Solo personal site

In **solo** mode (`NOCT_DEPLOYMENT_MODE=solo`), one person runs the instance as a personal site. The owner is the only
Super Admin. The site has a **primary space**, which is the home page of the site at `/`. Other spaces are reached
by path. Readers can have accounts when the administrator turns them on.

This chapter describes solo mode from the point of view of the owner. It explains how the site is organised, how the
addresses work, which features are different, and what readers can do. The platform mode is described in the other
chapters of this manual. The differences are listed in [12.9](#129-differences-between-solo-and-platform-mode).

> **Solo mode only.** This chapter applies only to an instance that runs in solo mode. Ask the administrator which
> mode the instance uses if you are not sure. An instance in platform mode shows the platform home page, the **Following**
> tab and the spaces directory, as described in [chapter 10](10-reading-and-discovery.md).

## Contents

- [12.1 The owner and the first account](#121-the-owner-and-the-first-account)
- [12.2 The primary space](#122-the-primary-space)
- [12.3 Addresses of the site](#123-addresses-of-the-site)
- [12.4 Other spaces on a solo site](#124-other-spaces-on-a-solo-site)
- [12.5 Slugs and reserved names on a solo site](#125-slugs-and-reserved-names-on-a-solo-site)
- [12.6 Reader accounts](#126-reader-accounts)
- [12.7 Community features on the site](#127-community-features-on-the-site)
- [12.8 Newsletter on a solo site](#128-newsletter-on-a-solo-site)
- [12.9 Differences between solo and platform mode](#129-differences-between-solo-and-platform-mode)
- [12.10 Owner checklist](#1210-owner-checklist)
- [12.11 Limits and rules](#1211-limits-and-rules)
- [12.12 Problems on a solo site](#1212-problems-on-a-solo-site)

<!-- SCREENSHOT: Public home page of a solo site showing the primary space as the home page, with the site title, the posts list and the sidebar with the newsletter signup -->
<!-- ![Home page of a solo site showing the primary space](../../images/en/12-solo-personal-site-1.png) -->

## 12.1 The owner and the first account

The first account that registers on a solo instance becomes the **Super Admin**. The platform then closes public
registration: any later attempt to create an account returns the message **Registration is not available: this instance is configured for a single owner.**

The owner is the oldest active Super Admin of the instance. The platform creates the primary space for the owner at the
first registration. If the administrator creates the Super Admin from the configuration, the platform creates the primary space
at start-up.

The owner account is a Super Admin account. The administration area is described in the Administrator Manual.

> **Note:** The Super Admin cannot delete the account from the profile page. The page returns the message *Un Super Admin non
> può cancellare il proprio account da qui.* (A Super Admin cannot delete the account from here.) See
> [chapter 11](11-privacy-and-data.md).

## 12.2 The primary space

The primary space is the main space of the site. It has these properties:

- Its address is the address of the site: `/`. It does not have a slug in the address.
- It is created for the owner. When the instance starts and the primary space is missing, the platform creates it for the
  oldest Super Admin.
- Its name comes from the site name that the administrator sets (`NOCT_SITE_NAME`). Without this setting, the name is the
  username of the owner.
- It does not count in the limit of spaces per account (5 by default).
- It cannot be transferred to another user. The message *The primary blog cannot be transferred.* appears when you try.
- You can change its settings, appearance, members and content like any other space. See [chapter 4](04-blogs.md).

The home page `/` of the site shows the primary space. It shows the posts of the space and the newsletter signup box (see
[chapter 9](09-newsletter.md)).

## 12.3 Addresses of the site

On a solo site, the addresses are built from the primary space and from the other spaces.

| What | Address | Notes |
| --- | --- | --- |
| Home page of the site | `/` | Shows the primary space. |
| A post of the primary space | `/post/<post-slug>` | The `post` segment is fixed. |
| A post of another space | `/<space-slug>/<post-slug>` | The space slug comes first. |
| Home page of another space | `/<space-slug>` | The space is reached by path. |
| Public profile of a user | `/u/<username>` | The same in both modes. |
| Site pages managed by the administrator | `/p/<page-slug>` | The site pages include the legal pages. |
| Login and registration | `/login`, `/register` | Registration is closed for new accounts, except reader accounts when they are enabled. |

Subdomains are not used on a solo site. Other spaces are reached by path, as in the table.

## 12.4 Other spaces on a solo site

You can create more spaces, in addition to the primary space.

1. Open the dashboard and click **New space**, or open `/dashboard`.
2. Enter the **Slug**, the **Title** and, optionally, the **Subtitle**.
3. Choose the **Visibility**.
4. Click **Create**.

The new space is at `/<slug>`. It has its own home page, posts, pages and settings. It counts in the limit of spaces per account
(5 by default). The primary space does not count.

The rules for the slug are in [12.5](#125-slugs-and-reserved-names-on-a-solo-site). The creation form and the settings are the
same as in [chapter 4](04-blogs.md).

## 12.5 Slugs and reserved names on a solo site

On a solo site, the slug rules are shorter than on a platform:

- A slug can contain lowercase letters, digits and single hyphens. It cannot start or end with a hyphen.
- A slug can be at most **63 characters** long. There is no minimum length.
- A slug cannot be the name of a site page, for example `dashboard`, `login`, `media` or `users`. The message is *'\<slug\>' collides
  with a site page.*

Choose a name that is not the name of a site page: a personal name is a good choice.

> **Note:** The names that the platform reserves in a platform instance (for example `blog`, `www` or `mail`) are not reserved
> on a solo site. Check the table of slug rules in [chapter 4](04-blogs.md#42-name-and-address-rules).

## 12.6 Reader accounts

Reader accounts let visitors comment on the site and follow the owner and the spaces. A reader does not write posts and has no
space. The full description of the reader account is in [chapter 2](02-account.md#29-reader-accounts-solo-mode-only).

The administrator turns on the reader accounts in the administration area. The option is available only when:

- the instance has a working SMTP server (the confirmation codes are sent by email), and
- the instance has a Turnstile captcha secret (the anti-abuse check of the sign-up form).

If one of these requirements is missing, the administrator cannot turn the option on, and the page **Reader sign-up is not enabled on
this site.** remains.

After you enable the reader accounts:

1. Visitors open `/register`. They see the reader form.
2. A reader confirms the email address with a 6-digit code, and then chooses a username and a password.
3. A reader can comment, report content and follow the owner and the spaces.
4. A reader cannot open the dashboard, except **My profile**.

The comments of a reader wait for moderation until three of them are approved (see
[chapter 8](08-comments-and-moderation.md) and [chapter 2](02-account.md#29-reader-accounts-solo-mode-only)).

## 12.7 Community features on the site

These features work on a solo site, with the same rules as on a platform:

| Feature | Where in this manual | Notes on a solo site |
| --- | --- | --- |
| Comments on posts | [Chapter 8](08-comments-and-moderation.md) | Anonymous comments and reader comments follow the comment policy of the post. |
| Reports of content | [Chapter 8](08-comments-and-moderation.md) | Readers and users can report content. |
| Newsletter for readers | [Chapter 9](09-newsletter.md) | The owner sends campaigns to the confirmed subscribers of the space. |
| Following a space or a user | [Chapter 10](10-reading-and-discovery.md) | Readers can follow the owner and the spaces. |
| Search | [Chapter 10](10-reading-and-discovery.md) | The search box finds the posts of the site. |
| Connection map | [Chapter 10](10-reading-and-discovery.md) | Available in the dashboard, with the same options. |
| Data export and account deletion | [Chapter 11](11-privacy-and-data.md) | Readers can export and delete their accounts. |

## 12.8 Newsletter on a solo site

The newsletter works on the primary space and on the other spaces in the same way as on a platform (see
[chapter 9](09-newsletter.md)). Two rules differ:

- On a solo site, a space can always use its own SMTP server for the newsletter. The platform does not need to allow it.
- The newsletter of a space uses the SMTP server saved for that space first. Chapter 9 describes the other levels.

The subscription confirmation email and the account emails always use the site SMTP.

## 12.9 Differences between solo and platform mode

| Topic | Platform mode | Solo mode |
| --- | --- | --- |
| Home page `/` | The feed of posts from all public spaces, the trending tags and the spaces directory | The primary space |
| Registration | As set by the administrator | Closed after the first account. Reader accounts are possible when enabled. |
| Spaces per account | 5 by default. Counted for every space. | 5 by default. The primary space does not count. |
| Slug rules | 4 to 63 characters, reserved names refused | Up to 63 characters, site page names refused |
| Address of a space | `<slug>.<site host>` with subdomains, or path | Path only |
| Interests | Available in the profile and in the users directory | Not shown |
| Fragments | Available | Not available. The dashboard does not show the item, and the save action is not shown. |
| Following tab | Available on the home page | Not applicable: the home page is the primary space |
| Spaces directory on the home page | Shown | Not shown on the home page |
| Account deletion of the Super Admin | Not applicable | Not allowed from the profile page |
| Newsletter SMTP per space | Only if the administrator allows it | Always allowed |

## 12.10 Owner checklist

Use this list after you set up the site.

1. Sign in with the owner account and open **Profile** (`/dashboard/profile`). Set the display name, the bio and the avatar.
2. Open the primary space from the dashboard. Set the title, the subtitle and the description in the **Settings** tab (see
   [chapter 4](04-blogs.md)).
3. Choose the appearance of the space in the **Appearance** → **Theme** tab.
4. Write your first post in the **Content** → **Posts** tab (see [chapter 5](05-writing-posts.md)).
5. Decide whether readers can create accounts. Ask the administrator to turn on the reader accounts if you want them.
6. Decide whether you want a newsletter. Turn on **Notify subscribers on every new post** in the **Newsletter** tab, if you do
   (see [chapter 9](09-newsletter.md)).
7. Download a copy of your data from **Privacy & data** in the profile, and keep it in a safe place (see
   [chapter 11](11-privacy-and-data.md)).

## 12.11 Limits and rules

| Item | Rule |
| --- | --- |
| Accounts on the instance | One owner (Super Admin). Reader accounts when enabled. |
| Spaces per account | 5 by default, the primary space not counted. |
| Slug | Lowercase letters, digits and single hyphens. Up to 63 characters. |
| Primary space | Created with the owner. Cannot be transferred. |
| Reader comments | Wait for moderation until three are approved. |
| Reader comment rate | At most 5 comments every 10 minutes. |
| Reader code | Valid for 30 minutes. |
| Fragments | Not available. |
| Interests | Not available. |

## 12.12 Problems on a solo site

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| *Registration is not available: this instance is configured for a single owner.* | The site already has an owner, and registration is closed | Sign in with the owner account. Readers can register only when the reader accounts are enabled. |
| The **Reader sign-up is not enabled on this site.** message | The reader accounts are off, or the SMTP or the captcha is missing | Ask the administrator to enable the reader accounts after the SMTP and the captcha are configured. |
| The home page shows the primary space, not the feed | Solo mode | This is the expected behaviour. The feed is not part of solo mode. |
| *'\<slug\>' collides with a site page.* | The slug is the name of a site page | Choose another slug, for example a personal name. |
| *The primary blog cannot be transferred.* | You tried to transfer the primary space | The primary space stays with the owner. |
| *A Super Admin cannot delete their own account from here.* | The owner tried to delete the account | The owner account cannot be deleted from the profile page. Ask the administrator for the next step. |
| The **Fragments** item is missing from the dashboard | Solo mode | Fragments are not available in solo mode. |
| Readers cannot comment | The reader accounts are off, or the comment policy is **Comments off** | Check the reader accounts setting, and the policy of the post. |

---

[Previous: 11. Privacy and data](11-privacy-and-data.md) · [Index](../README.md) · [Next: 13. FAQ and troubleshooting](13-faq.md)
