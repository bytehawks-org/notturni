# 3. Profile

Your profile has two faces. The **private** side is the settings page in your dashboard, where
you edit your identity, languages, links, email, verification and security. The **public** side
is the page that readers open at `/u/<username>`, and the entry in the user directory at `/users`.

This chapter describes each setting, its limits and what readers see. Account security (sign-in,
two-factor authentication, sessions and API tokens) is in [chapter 2](02-account.md). Data export
and account deletion are in [chapter 11](11-privacy-and-data.md).

<!-- SCREENSHOT: Profile page /dashboard/profile at the top, showing the section navigation (Identity, Languages, Social links, Email, Verification, Security · MFA, Privacy & data) and the avatar, username and public alias fields -->
<!-- ![Profile page, identity section](../../images/en/03-profile-1.png) -->

## Contents

- [3.1 Open your profile settings](#31-open-your-profile-settings)
- [3.2 Username](#32-username)
- [3.3 Profile picture (avatar)](#33-profile-picture-avatar)
- [3.4 Identity fields](#34-identity-fields)
- [3.5 Sign your posts as](#35-sign-your-posts-as)
- [3.6 Languages](#36-languages)
- [3.7 Interface language](#37-interface-language)
- [3.8 Interests (platform mode only)](#38-interests-platform-mode-only)
- [3.9 Social links](#39-social-links)
- [3.10 Email address](#310-email-address)
- [3.11 Verification: seal and custom domain](#311-verification-seal-and-custom-domain)
- [3.12 Followers summary](#312-followers-summary)
- [3.13 Security and privacy settings](#313-security-and-privacy-settings)
- [3.14 Your public profile](#314-your-public-profile)
- [3.15 The user directory](#315-the-user-directory)
- [3.16 Following people](#316-following-people)
- [3.17 Problems with the profile](#317-problems-with-the-profile)

## 3.1 Open your profile settings

1. Sign in.
2. Open `/dashboard/profile`, or click **Profile** in the dashboard menu. Readers see the item
   **My profile**, which opens the same page.
3. The left column lists the sections. Click a name to jump to the section:

| Section name | Anchor | What it contains |
| --- | --- | --- |
| **Identity** | `#identita` | Avatar, username, public alias, first and last name, country, bio, sign-as choice, interests. |
| **Languages** | `#lingue` | Native language, fallback languages and interface language. |
| **Social links** | `#social` | Up to 5 links to other profiles or sites. |
| **Email** | `#email` | The current email, the email change flow and the personal SMTP card for newsletters. |
| **Verification** | `#verifica` | The verification seal and the custom domain. |
| **Security · MFA** | `#sicurezza` | Two-factor authentication and password change. |
| **Privacy & data** | `#privacy` | The directory toggle, the data export and the account deletion. |

The **Identity** and **Languages** sections share one **Save** button at the bottom of the
**Languages** section. One click saves every field of both sections. The other sections save with their
own buttons.

> **Note:** The interface language is saved as soon as you change it. It does not wait for the
> **Save** button.

## 3.2 Username

Your username is your unique identifier. Readers and other users write it as `@username` in
mentions, and it forms the address of your public profile: `/u/<username>`.

### 3.2.1 Rules

- 3 to 32 characters.
- Lowercase letters (`a` to `z`) and digits (`0` to `9`). The form converts uppercase letters to
  lowercase as you type.
- A single `-` or `_` can separate two parts, for example `ada-lovelace` or `ada_2`. Two separators in
  a row, or a separator at the start or the end, are refused.
- Reserved names are refused: `me`, `admin`, `api`, `www`, `root`, `system`, `notturni`, `support`,
  `help`, `moderator`, `moderatore`, `null`, `undefined`, `search` and `users`.
- The username must be unique on the instance.

### 3.2.2 Change rule

You can change your username at most **once every 5 days**. The field **Username** is disabled
during the wait, and the help text under the field shows the date of the next allowed change, for
example *Next change allowed from 12/12/2026.*

- The first change is never blocked. The 5-day wait starts after each change.
- If you try to save a change inside the wait, the platform refuses it with the message *Puoi
  cambiare username al massimo una volta ogni 5 giorni. Prossimo cambio consentito dal ...*
  (English: you can change your username at most once every 5 days. Next change allowed from ...).

What changes when you rename:

- Your posts, comments, follows and memberships keep working. The platform refers to your account
  by its internal identifier, not by the username.
- The old profile address `/u/<old-username>` stops working.
- **Exception:** a mention such as `@old-name` that you already wrote in the text of a post or a
  page stays as written. It points to the old name and no longer links to a profile.

> **Tip:** Choose a username that you can keep. It is the name readers use to find you.

## 3.3 Profile picture (avatar)

1. In the **Identity** section, click **Change** under the round picture.
2. Choose a file in PNG, JPEG or WebP format. The maximum size is **2 MiB**.
3. Optional: tick **Keep metadata** before you choose the file. See the note below.
4. The picture is uploaded at once. While it uploads, the link shows **Uploading…**.

To remove the picture, click **Remove**. Without a picture, the platform shows the first letter of
your username on a coloured circle.

> **Note:** The **Keep metadata** option is off by default. Without it, the image metadata is
> removed, including the GPS position. Turn it on only if you need the original metadata.

If the upload fails, the message appears under the picture.

## 3.4 Identity fields

| Field | Label | Rule | Shown to readers |
| --- | --- | --- | --- |
| Username | **Username** | See [3.2](#32-username). | Yes, as `@username` and in the address. |
| Public alias | **Public alias** | Up to 255 characters. The placeholder is *Leave empty to use the username*. | Only when **Sign my posts as** is set to **Alias** (see [3.5](#35-sign-your-posts-as)). Otherwise the alias is not used in the heading. |
| First name | **First name** | Free text. Empty clears it. | Only when **Sign my posts as** is set to **Full name**, in the profile heading. Otherwise not shown, also in the public API (see [API.md](../../../API.md#user-profile-and-follow)). |
| Last name | **Last name** | Free text. Empty clears it. | Only when **Sign my posts as** is set to **Full name**, in the profile heading. Otherwise not shown, also in the public API (see [API.md](../../../API.md#user-profile-and-follow)). |
| Country | **Country** | Two letters, ISO 3166-1 alpha-2, for example `IT`, `FR` or `DE`. The field converts the letters to uppercase. Empty clears it. | Yes, as the country name on your public profile. |
| Bio | **Bio** | Free text. The placeholder is *Tell something about yourself…*. Empty clears it. | Yes, on your public profile. |

> **Note:** The first and last name, and the country, are personal data. Only give the details that
> you want to store. See [chapter 11](11-privacy-and-data.md).

The help text under **Username** and the mention note show how readers will write your name: *Mentionable
as @username in posts. Renaming applies everywhere at once.*

## 3.5 Sign your posts as

Under the fields, the section **Sign my posts as** lets you choose the name that appears on the posts
you write. The four choices are shown with a preview.

| Choice | Name shown |
| --- | --- |
| **Username** | Your username. |
| **Full name** | Your first and last name. |
| **Alias** (`display_name`) | Your public alias. |
| **Verified username** (`verified_domain`) | Your verified domain. Available only when a custom domain is verified. Otherwise the option is disabled and the tooltip reads *Only available with an active domain-verified username.* |

The name in the heading of your public profile follows this choice. Your `@username` is always shown
under the heading.

The note under the choices says: *An alias set by a blog (or by your role on that blog) always wins
over this choice.* A space can set a default name for its authors, and a collaborator can set an alias
on that space. In both cases, the space setting is used. See [chapter 4](04-blogs.md#45-default-author-name-and-your-alias-on-a-space).

## 3.6 Languages

The **Languages** section has three settings. The **Save** button at the bottom of the section saves
the language settings and the identity fields together.

| Setting | Control | Rule |
| --- | --- | --- |
| **Native language** | Drop-down, with the first option **Not set** | The language you write in. Stored as a two-letter code. Used by the directory filter and shown on your profile as *writes in ...*. |
| **Fallback languages** | Chips with an add control | Up to **5** languages. Duplicates are removed. They are also the languages you can translate your content into. |
| **Interface language** | Drop-down | **Italian** or **English**. Changes the labels and menus only. See [3.7](#37-interface-language). |

To remove a fallback language, click its chip. To add one, choose it in the list. When five languages
are set, the add control is disabled.

The languages that you list also appear on your public profile in the line *writes in ...*, after your
native language.

> **Note:** The native language and fallback languages do not change the language of the interface.
> They describe your content.

## 3.7 Interface language

The **Interface language** control changes the language of labels, menus and messages in the
interface. It never changes the text of your posts.

- The choice is saved at once. It does not wait for the **Save** button.
- When you are signed in, the choice is also saved on your account, so it applies on the other devices
  where you sign in.
- The field shows the note *Labels and menus only, never your posts.*

## 3.8 Interests (platform mode only)

> **Platform mode only.** In solo mode the interest selector is not shown.

Interests are tags from a fixed list chosen by the platform. They help readers find people with the
same interests in the directory. You cannot type a new interest.

- The section shows the counter **N interests of 5**.
- Click an interest to select it. Click it again to remove it.
- You can select at most **5** interests. The other options are disabled when you reach five.
- The labels are shown in the interface language.

The list of interests is set by the administrator. If the list is empty, you see no options.

## 3.9 Social links

The section **Social links** lists the links that appear on your public profile.

- You can add at most **5** links.
- **Platform** is a drop-down with these values: **Mastodon**, **Bluesky**, **X (Twitter)**, **GitHub**,
  **LinkedIn**, **Instagram**, **YouTube**, **Website**, **Email**, **RSS**.
- **URL** must start with `http://` or `https://`, must not contain spaces and must not be empty
  after the scheme. Other links are refused with the message *The link must be a valid http:// or https:// URL.*
- To add a link, choose the **Platform**, type the **URL** and click **Add**.
- To remove a link, click **Remove** on its row. The row disappears at once.
- With no links, the section shows **No links added.**

Links on the public profile are marked `rel="nofollow ugc noopener noreferrer"`.

## 3.10 Email address

The **Email** section shows **Current address** and the button **Change email**. Changing the email
address is a two-step process that checks both mailboxes.

1. Click **Change email**.
2. Enter the **New email address** and click **Send code**. The new address must be valid and must
   differ from the current one. It must not belong to another account.
3. The page says that a code was sent to your **current** address (*A code was sent to your current
   email. Enter it to continue.*). Open that email and enter the **Code**. Click **Confirm**.
4. The page says that a code was sent to the **new** address (*A code was sent to the new address.
   Enter it to confirm the change.*). Open that email and enter the code. Click **Confirm**.
5. The page shows **Email updated.** The new address is used for sign-in and for the account emails.

To stop the process, click **Cancel** at any step. The codes are valid for **10 minutes**.

> **Note:** The address change does not change your username and does not close your sessions.

The same section contains the card **Personal SMTP for newsletters**. Use it only if you send your
newsletters through your own email provider. See [chapter 9](09-newsletter.md). The card is disabled
when the administrator turns off custom SMTP.

## 3.11 Verification: seal and custom domain

The section **Verification** shows your verification status.

> **Solo mode.** On a solo instance the section **Verification** and its link in the profile menu are hidden, and so are the seals. The API still works.

### 3.11.1 Verification seal

A seal is a badge next to your name. It has four tiers:

| Tier | Label in the interface | How it is assigned |
| --- | --- | --- |
| **Bronze** | *Verified — custom domain* | You verify a domain you own (see [3.11.2](#3112-verify-a-custom-domain)). |
| **Silver** | *Verified — silver* | Granted by the platform, from a list of accounts or domains kept by the administrator. |
| **Gold** | *Verified — gold* | Granted by the platform, from a list of accounts or domains kept by the administrator. |
| **Blue** | *Verified — blue* | Granted when your email domain is the domain of the instance, or is in the list of blue domains. |

When you have no seal, the section shows *No verification badge.* When you have one, it shows *Your
profile is verified.*

The seal is hidden in solo mode.

### 3.11.2 Verify a custom domain

> **Requires the `custom_domains` module.** The module is enabled by default.

Verifying a domain gives you a bronze seal and lets you sign posts with the verified domain.

1. In the section **Verification**, type the domain in the field **Domain**. The placeholder is
   `yourdomain.com`.
2. Click **Save domain**.
3. The page shows the status **Awaiting verification** and the instruction: *Add this TXT record to
   your domain's DNS, then press "Verify":*. The record name and value are shown below the text.
4. In the DNS settings of the domain, add a TXT record with the name and value shown. The name uses
   the form `_notturni-challenge.<domain>`.
5. Wait for the DNS change to spread. Then click **Verify**.
6. If the record is correct, the page shows **Domain verified.** and your seal becomes bronze.

If the check fails, the status changes to **Verification failed — check the DNS record and try again**.
Correct the record and click **Verify** again. To give up, click **Remove domain**.

Rules:

- You can link one domain per account.
- The platform username stays the default identifier. The domain is an addition, not a replacement.
- Removing the domain clears the seal that the domain gave you and the option **Verified username** in
  the sign-as choice.

### 3.11.3 Fediverse identifiers

The section **Fediverse identifiers** shows two identifiers: **AT Protocol (DID)** and **ActivityPub**.
They are computed from the instance address and your account identifier. They are not used yet: no
federation happens with these identifiers. A note in the section says *Reserved for a possible future
federation*.

## 3.12 Followers summary

The **Followers** block appears on the profile page, below the form that contains the **Identity** and
**Languages** sections. It is visible only to you.

- **Total followers** counts each person once. It adds the followers of your username and the
  followers of your spaces, and a person who follows both is counted one time.
- The list shows the count for your username and the count for each space, with the space alias in
  brackets when the space has one.

The text under the block says *Visible only to you*. Readers see only the counts of each space and
of your profile, shown separately on the space pages and on your profile.

## 3.13 Security and privacy settings

The **Security · MFA** section contains two-factor authentication and the password form. The procedures are
in [chapter 2](02-account.md#26-two-factor-authentication) and [2.5](02-account.md#25-change-your-password).

The **Privacy & data** section contains four items.

| Item | Label | What it does |
| --- | --- | --- |
| Directory | **Listed in the user directory** | Toggle. When it is off, your profile is not listed in `/users` and cannot be found by search in the directory. The profile is still reachable by its direct address. |
| Follow lists | **Keep my followers and following lists private** | Toggle, off by default. When it is on, other people cannot see who follows you or whom you follow. Other visitors see *This user keeps these lists private.* on your profile. Your follower count stays visible. You are also hidden from the follower lists of your spaces. You always see the full lists. See [3.16](#316-following-people). |
| Export | **Download my data** (button **Download**) | Starts the export of your data. The button shows **Preparing…** while the export runs. See [chapter 11](11-privacy-and-data.md). |
| Deletion | **Delete my account** (button **Delete**) | Opens a confirmation. You type your username to confirm and click **Confirm deletion**. The account is anonymized. See [chapter 11](11-privacy-and-data.md). |

> **Note:** The Super Admin account is always excluded from the directory. The toggle is shown
> disabled for that account, with the text *The Super Admin account is always excluded from the public
> directory, for security — it's not an editable option.*

## 3.14 Your public profile

The address of your public profile is `/u/<username>`. The page is visible to everyone, including
people who are not signed in. A verified domain can also open the profile: the address can be the
domain instead of the username.

The page shows:

- Your avatar.
- The name chosen in **Sign my posts as** (see [3.5](#35-sign-your-posts-as)). It is your username
  when that choice has no value to show.
- Your `@username`, and your country name when you set one.
- Your bio.
- The line *writes in ...* with your native and fallback languages.
- The date *on Notturni since ...*.
- The number of followers, and the **Follow** or **Unfollow** button (see [3.16](#316-following-people)).
- Your social links, with their platform name.
- Three tabs: **Posts**, **Blogs** and **Comments**.

The tabs show only what you have chosen to make public:

- **Posts** lists the public posts that you signed with your username, on public spaces. If there are none,
  the page says *No public posts.*
- **Blogs** lists your public spaces that do not use an alias. If there are none, the page says *No public
  blogs.*
- **Comments** lists your approved comments that you signed with your username.

The note at the bottom of the page says: *Counts show only what this author chose to make public.
Anonymous followers are never listed.*

## 3.15 The user directory

The directory is at `/users`. The header link is **People**.

- It lists the public profiles of accounts that are active, that have the directory toggle on, and that are
  not reader accounts. The Super Admin account is never listed.
- The title is **People on Notturni**. The subtitle shows the number of profiles.
- The list shows the newest profiles first. Each card shows the avatar, the alias, the bio and the number
  of followers. The **Follow** link on a card opens the profile, where you can follow the person.
- **Search people** looks for the text in the username, the public alias and the bio. It is not
  case-sensitive.
- Language chips filter by the native language of the account. **All** removes the filter.
- In platform mode, an interest chip filters by one interest. The page shows **Remove filter** while a
  filter is active.
- A search with no result shows *No users match.*

The page loads the newest 100 matching profiles at once. It has no page links, so a search narrows the
list when there are more profiles.

## 3.16 Following people

You can follow a person to see their posts in your feed. The feed is in [chapter 10](10-reading-and-discovery.md).

1. Open the public profile `/u/<username>`, or find the person in `/users`.
2. Click **Follow**. The button changes to **Unfollow**.
3. Click **Unfollow** to stop following. The count updates.

When you are not signed in, the button reads **Follow** and opens the sign-in page (`/login`). On your own
profile, no follow button is shown.

Followers are not listed on the profile page or in the directory. The profile shows only the number of
followers.

The public lists of followers and of followed people (on a profile, and the follower list of a space) show
only the people who can be listed. Reader accounts, accounts that are out of the directory, and accounts whose
owner set **Keep my followers and following lists private** are left out. The owner of a profile, or of a space,
sees the complete list.

The **Follow** or **Unfollow** button shows your own follow state, also when the other person hides the lists.

## 3.17 Problems with the profile

| Message or symptom | Cause and fix |
| --- | --- |
| *You can change your username at most once every 5 days. The next change is allowed from DATE.* | You changed the username less than 5 days ago. Wait for the date shown. |
| *Username already in use.* | Another account has the username. Choose another one. |
| *The username may contain only lowercase letters, digits, '-' and '_' (not at the start or end, not repeated).* or *This username is reserved.* | The username breaks the format rules or is a reserved name. See [3.2](#32-username). |
| *At most 5 fallback languages.* | You chose more than five fallback languages. Remove one. |
| *At most 5 social links per profile.* | Remove a link before you add another. |
| *The country code must be an ISO 3166-1 code of 2 uppercase letters (e.g. IT, FR, DE).* | The country field needs two letters, for example `IT`. |
| My profile does not appear in `/users` | The directory toggle is off, or the account is a reader account. Turn the toggle on. |
| A mention in an old post still shows the old name | The mention is text. It does not follow a rename. Edit the post to update it. |
| The seal does not appear after verification | Check that the status shows **Domain verified.** If not, check the DNS record and click **Verify** again. |

---

[Previous: 2. Account](02-account.md) · [Index](../README.md) · [Next: 4. Blogs](04-blogs.md)
