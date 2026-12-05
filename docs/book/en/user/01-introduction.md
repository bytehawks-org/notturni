# 1. Introduction

Notturni is an open source platform for writing. You publish posts on your own space, send
newsletters to your readers, and read the work of other authors. The platform is multi-user,
multilingual, and built for GDPR compliance. It does not use artificial intelligence: the
editor, the feed and the search work on the text you write.

This chapter explains the basic concepts of the platform. The other chapters use these
terms, so read it first.

<!-- SCREENSHOT: Public home page of a Notturni instance, logged out, showing the header with the links Latest, Blogs, Publications, About, Sign in and Create account -->
<!-- ![Public home page of a Notturni instance](../../images/en/01-introduction-1.png) -->

## Contents

- [1.1 What you can do with Notturni](#11-what-you-can-do-with-notturni)
- [1.2 Deployment modes: platform and solo](#12-deployment-modes-platform-and-solo)
- [1.3 Accounts and platform roles](#13-accounts-and-platform-roles)
- [1.4 Roles on a space](#14-roles-on-a-space)
- [1.5 The public site and the dashboard](#15-the-public-site-and-the-dashboard)
- [1.6 Languages](#16-languages)
- [1.7 Glossary](#17-glossary)
- [1.8 Limits at a glance](#18-limits-at-a-glance)
- [1.9 Where to go next](#19-where-to-go-next)

## 1.1 What you can do with Notturni

With a Notturni account you can:

- Create one or more **spaces** (called *blogs* in some labels and in the addresses of the
  product). A space is a public or private collection of posts. The limit per account is set
  by the platform: see [chapter 4](04-blogs.md).
- Write **posts** in a rich-text editor. The editor saves Markdown. See
  [chapter 5](05-writing-posts.md).
- Upload and manage images, bibliographic references and links. See
  [chapter 6](06-media-and-references.md).
- Group posts into **publications**, write **static pages**, and maintain a **wiki** or a
  documentation space when these features are enabled. See [chapter 7](07-pages-publications-wiki.md).
- Accept or moderate **comments**, and report content to the moderators. See
  [chapter 8](08-comments-and-moderation.md).
- Run a **newsletter** for your subscribers. See [chapter 9](09-newsletter.md).
- Read the feed, search, follow people and spaces, and save passages of posts as
  **fragments**. See [chapter 10](10-reading-and-discovery.md).
- Export your data and delete your account. See [chapter 11](11-privacy-and-data.md).

A reader does not need a space. A reader can read public content, follow authors, and comment
when the space allows it. Some of these actions require a signed-in account.

## 1.2 Deployment modes: platform and solo

A Notturni instance runs in one of two modes. The administrator chooses the mode with the
environment variable `NOCT_DEPLOYMENT_MODE`. You cannot change it from the interface. Read the
Administrator Manual for the details.

| Mode | Who uses it | What changes for you |
| --- | --- | --- |
| **Platform** (default, `platform`) | Many users on one instance. Each user has an account and can own up to the platform limit of spaces. | The directory of people (`/users`) and the discovery features are available. Each space has its own address. Interests, the verification seal and the role labels are shown. |
| **Solo** (`solo`) | One owner who runs a personal site. | The first account to register becomes the Super Admin. Public registration then closes. The site has a **primary blog** that is the home page `/`. Interests, fragments and the verification seal are not available. Other spaces are reached by path, not by subdomain. |

> **Note:** In solo mode, the user dashboard hides some items. The Fragments item and the
> interest selector are not shown. A page that is not available in the current mode returns
> `404`.

Solo mode can also allow **reader accounts**: visitors who confirm an email address to comment
or follow the site. The administrator enables them. See [chapter 2](02-account.md#29-reader-accounts-solo-mode-only).

The solo site is described in [chapter 12](12-solo-personal-site.md).

**Platform mode only** and **Solo mode only** mark the features that work in one mode only.

## 1.3 Accounts and platform roles

Every person who signs in has one **platform role**. The role gives access to parts of the
instance. It is separate from the roles on a space (see [1.4](#14-roles-on-a-space)).

| Platform role | Label in the interface | What the role can do |
| --- | --- | --- |
| `super_admin` | Super admin | Everything an administrator can do. The Super Admin account is always excluded from the user directory, and this cannot be changed in the interface. When two-factor authentication is on, changing it asks for a step-up confirmation. The first Super Admin is created at deployment. |
| `amministratore` | Administrator | Opens the administration area (`/admin`) and manages users, spaces, settings and moderation. |
| `moderatore` | Moderator | Opens the moderation pages of the administration area (for example reports and comments). It does not manage users or settings. |
| `utente` | User | The default role for a new account. Can create spaces and write, within the limits of the platform. |

Reader accounts (solo mode, optional) have their own status. A reader can use only a small set
of pages: the profile, the comments, the reports, the follows, the data export and the account
deletion. Every other authenticated route returns `403`.

> **Warning:** Platform roles and space roles are independent. An administrator does not write
> on another person's space unless the space owner invites them. Being an administrator does not
> give you a role on a space.

## 1.4 Roles on a space

A space has one **owner**. The owner can add **collaborators**. Each collaborator has one of
the following roles. The owner is shown as **owner** in the interface.

| Role | Label | Can do |
| --- | --- | --- |
| Owner | Owner | Everything on the space: settings, appearance, Git export, collaborators, invitations, transfer, pause and deletion. |
| Author (`autore`) | Author | Writes posts and pages, uses publications, notes, media and newsletter tools. Publishes its own posts. |
| Co-author (`co_autore`) | Co-author | The same capabilities as an author. The owner invites co-authors. |
| Reviewer (`revisore`) | Reviewer | Reads the posts and the outline, sends a draft back to draft, and approves posts that are in review. A reviewer cannot write new posts. |
| Mediator (`mediatore`) | Mediator | Moderates the comments of the space. |

The owner can invite only co-authors and mediators from the dashboard. The **author** and
**reviewer** roles are not offered in the dashboard, so this book does not describe how to assign them.
See [chapter 4](04-blogs.md#47-collaborators-and-invitations).

> **Note:** A private space is a personal diary. Only the owner can write on it, even if a
> collaborator has a role.
>
> **Note:** In solo mode the role labels are hidden. The permissions still apply.

## 1.5 The public site and the dashboard

Notturni has two parts that you use from the same browser.

- **The public site** is what readers see. It has a header with the links **Latest**, **Blogs**,
  **Publications**, **About** and **People** (the directory of people, platform mode). When you
  are not signed in, the header shows **Sign in** and **Create account**. When you are signed
  in, it shows **Dashboard**.
- **The dashboard** is your private area, at `/dashboard`. The left menu groups the items into
  sections. The items depend on your role.

The dashboard menu for a standard user has these items, in this order:

| Section | Item | Route |
| --- | --- | --- |
| Content | **My spaces** | `/dashboard` |
| Content | **Posts** | `/dashboard/post` |
| Content | **Publications** | `/dashboard/pubblicazioni` |
| Content | **Media** | `/dashboard/media` |
| Archive | **Bibliography** | `/dashboard/bibliografia` |
| Archive | **Links** | `/dashboard/link` |
| Archive | **Map** | `/dashboard/mappa` (not shown on small screens) |
| Archive | **Fragments** | `/dashboard/frammenti` (platform mode only) |
| Account | **Profile** | `/dashboard/profile` |
| Account | **API tokens** | `/dashboard/token` |

If you are an administrator or a moderator, the menu adds the item **Administration**, which
opens `/admin`, after the account items.

A reader sees only one item, **My profile**, which opens `/dashboard/profile`.

<!-- SCREENSHOT: Dashboard sidebar with the sections Content, Archive and Account, for a standard user in platform mode -->
<!-- ![Dashboard sidebar for a standard user](../../images/en/01-introduction-2.png) -->

On a small screen the menu is a bottom bar. Items that are not shown there are still available
from the **More** button.

Some dashboard pages need a space. If you have no space yet, the **My spaces** page shows
**No spaces yet** and a form to create one. See [chapter 4](04-blogs.md).

## 1.6 Languages

Notturni separates three kinds of language. Keep them apart when you configure your account.

| Setting | Where | What it changes |
| --- | --- | --- |
| **Interface language** | Profile, section **Languages** | The labels, menus and messages of the interface. It never changes your posts. It is saved on your account, so it applies on every device. |
| **Native language** | Profile, section **Languages** | The language you write in. Used by the directory filter and as a default for your content. |
| **Fallback languages** | Profile, section **Languages** | Up to 5 languages. Used to translate your content and as languages readers can fall back to. |

The interface language can be **Italian** or **English**. The content language is free: you can
write in any of the ISO 639-1 codes that the platform accepts (for example `it`, `en`, `de`).
Each space has a default language and can add more languages (see [chapter 4](04-blogs.md#44-languages)).
Each post can have translations (see [chapter 5](05-writing-posts.md)).

## 1.7 Glossary

The terms below are used in the interface and in this book. The first column shows the term
that you see in the product. Where the code uses another name, the code name is shown in
parentheses.

| Term | Meaning |
| --- | --- |
| **Space** (`blog`) | A collection of posts with its own address, settings, appearance and members. In the product, every collection is a space. Its type is **Blog**, **Wiki** or **Documentation**. Most labels say *space*. Some routes and some labels still say *blog*. |
| **Blog** | A space of type Blog: articles in chronological order. This is the default type. |
| **Wiki** and **Documentation** | Space types with a page tree and internal links. They are **experimental**: they are available only when the administrator enables the experimental features. |
| **Owner** | The account that created a space. Only the owner can delete, transfer, pause or export the space. |
| **Slug** | The short name of a space, used in its address. For example, `mio-diario`. Once the space is created, the slug cannot be changed. |
| **Primary blog** | Solo mode only. The space that is the home page `/` of the site. |
| **Post** | A piece of writing in a space. It has a title, a body, a status and, optionally, a cover image, tags, a category and translations. |
| **Draft** | A post that is not published yet. |
| **In review** | A post that an author sent to review. A reviewer or the owner publishes it. |
| **Scheduled** | A post with a publication date in the future. It becomes visible on that date. |
| **Published** | A post that readers can see. |
| **Hidden** | A post that is published but hidden from public pages. |
| **Publication** | A set of posts grouped as chapters, with an index. See [chapter 7](07-pages-publications-wiki.md). |
| **Static page** | A page of a space, such as *About* or *Contacts*. Static pages must be enabled for the space. |
| **Fragment** | A passage of a post that a reader selects and saves. Platform mode only. A fragment can be at most 15% of the post. |
| **Note** | A footnote of a post, or an entry in the notes library of the space. |
| **Bibliography** | A list of references of a space or of a post. |
| **Newsletter** | An email that the owner sends to subscribers of a space. |
| **Username** | Your unique identifier in Notturni. It is written with `@`, for example `@mario`, in mentions and links. It is used in your profile address. |
| **Alias** (pen name) | A public name that replaces your username on a post or a space. The alias can be different from your real name. |
| **Display name** | An optional public alias on your profile. |
| **Follow** | A subscription to a person or a space. Followers see the new content of the followed account in the feed. |
| **Interest** | A tag from the platform list that you choose in your profile to find people with the same interests. Platform mode only. |
| **Verification seal** | A tier shown next to a profile: *bronze* (verified custom domain), *silver*, *gold* or *blue*. Platform mode only. |
| **Reader account** | Solo mode only. An account for a visitor who confirms an email address to comment and follow. |
| **Super Admin** | The platform role that has all the rights of an administrator. |
| **Step-up** | A second confirmation that some sensitive actions require, with the current password or a code. See [chapter 2](02-account.md#210-confirming-a-sensitive-action-step-up). |

## 1.8 Limits at a glance

The platform applies the limits below. The administrator can change the per-account space limit
(`max_blogs_per_user`, default `5`). The other values are fixed in the code. The chapter that
explains each feature gives the full rules.

| Item | Limit | Notes |
| --- | --- | --- |
| Spaces per account | 5 by default | Platform setting. Counts every space you own. In solo mode the primary blog does not count. |
| Space slug | 4 to 63 characters | Lowercase letters, digits and single hyphens. Reserved names are refused. See [chapter 4](04-blogs.md#42-name-and-address-rules). |
| Space title | 255 characters | Cannot be empty. |
| Space subtitle | 64 characters | Optional. |
| Space description | 256 characters | Optional. |
| Username | 3 to 32 characters | Lowercase letters and digits, with single `-` or `_` between parts. One change every 5 days. See [chapter 3](03-profile.md#32-username). |
| Password | At least 10 characters, at most 1024 bytes | Applies to registration, password change and password reset. |
| Social links on a profile | 5 | HTTP or HTTPS URLs only. |
| Fallback languages on a profile | 5 | Duplicates are removed. |
| Interests on a profile | 5 | Platform mode only. |
| Profile picture (avatar) | 2 MiB | PNG, JPEG or WebP. |
| Image upload | 25 MiB per image | Shown in the space cover form. |
| Palette of a space | 5 colours | Saturation below 90%. |
| Fonts of a space | 3 different fonts | One serif, one sans-serif and one monospace font are chosen from the platform list. |
| Space footer | 5000 characters per column | Markdown. Optional override of columns 1 and 2. |
| Fragment of a post | 15% of the post | Platform mode only. |
| Export link | Valid 7 days | Space export. See [chapter 4](04-blogs.md#411-danger-zone). |
| Space deletion grace period | 30 days | After the grace period the space is erased. |

## 1.9 Where to go next

- To create an account and sign in, read [chapter 2, Account](02-account.md).
- To set up your public identity, read [chapter 3, Profile](03-profile.md).
- To create your first space, read [chapter 4, Blogs](04-blogs.md).
- To write your first post, read [chapter 5, Writing posts](05-writing-posts.md).

If something does not work, read [chapter 13, FAQ](13-faq.md).

---

Previous: none · [Index](../README.md) · [Next: 2. Account](02-account.md)
