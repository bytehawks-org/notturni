# 4. Blogs

A **space** is a collection of posts with its own address, name, appearance and members. The
interface calls it a **space** in most places (**My spaces**, **New space**). Some labels and
the code call it a *blog*. This chapter uses **space** for the product object and keeps the
labels as the interface shows them.

This chapter explains how to create a space, which names and limits apply, and how to configure
it: identity, languages, visibility, appearance, features, collaborators and deletion. Writing
posts is in [chapter 5](05-writing-posts.md). Comments and moderation are in
[chapter 8](08-comments-and-moderation.md). The newsletter is in [chapter 9](09-newsletter.md).

<!-- SCREENSHOT: My spaces page /dashboard with the "New space" form open, showing the fields Slug, Title, Subtitle, Default author name, Space type and Visibility, and the counter "N of 5 left" -->
<!-- ![My spaces page with the new space form](../../images/en/04-blogs-1.png) -->

## Contents

- [4.1 Create a space](#41-create-a-space)
- [4.2 Name and address rules](#42-name-and-address-rules)
- [4.3 Space type](#43-space-type)
- [4.4 Languages](#44-languages)
- [4.5 Default author name and your alias on a space](#45-default-author-name-and-your-alias-on-a-space)
- [4.6 Visibility, search and AI crawlers](#46-visibility-search-and-ai-crawlers)
- [4.7 Collaborators and invitations](#47-collaborators-and-invitations)
- [4.8 Roles and what they can do](#48-roles-and-what-they-can-do)
- [4.9 Space identity: title, subtitle, description, cover and favicon](#49-space-identity-title-subtitle-description-cover-and-favicon)
- [4.10 Appearance](#410-appearance)
- [4.11 Danger zone](#411-danger-zone)
- [4.12 Features and comments policy](#412-features-and-comments-policy)
- [4.13 The primary space (solo mode only)](#413-the-primary-space-solo-mode-only)
- [4.14 Problems with spaces](#414-problems-with-spaces)
- [4.15 Import contents from another site](#415-import-contents-from-another-site)
- [4.16 Export contents to another site](#416-export-contents-to-another-site)
- [4.17 Custom fields](#417-custom-fields)
- [4.18 Page layouts](#418-page-layouts)
- [4.19 Personal domain of a space](#419-personal-domain-of-a-space)

## 4.1 Create a space

> **Note:** Only signed-in users can create a space.

The counter on the **My spaces** section shows how many spaces you can still create. In platform
mode the default limit is **5 spaces for each account**. The administrator can change it in the
platform settings. Every space you own counts, including spaces that are paused or waiting for
deletion. In solo mode, the primary space does not count (see [4.13](#413-the-primary-space-solo-mode-only)).

> **Note:** The counter **N of 5 left** uses the number 5 fixed in the dashboard code. It does not read
> the platform limit. If the administrator sets a different limit, the server enforces the new limit, but
> the counter still shows 5.

Procedure:

1. Sign in.
2. Open `/dashboard`. The section **My spaces** lists your spaces. If you have none, it shows
   **No spaces yet**.
3. In the form **New space**, fill in the fields (see the table below).
4. Click **Create**. The new space appears in **My spaces** at once. Its dashboard is
   `/dashboard/blogs/<slug>`.

| Field | Label | Required | Rule |
| --- | --- | --- | --- |
| Slug | **Slug (subdomain)** | Yes | The address part of the space. See [4.2](#42-name-and-address-rules). |
| Title | **Title** | Yes | Shown on the space. Cannot be empty. Maximum 255 characters. |
| Subtitle | **Subtitle** | No | Maximum 64 characters. Shown under the title. |
| Default author name | **Default author name on this space** | No | Maximum 255 characters. See [4.5](#45-default-author-name-and-your-alias-on-a-space). |
| Space type | **Space type** | Yes | **Blog**, **Wiki** or **Documentation**. Cannot be changed after creation. See [4.3](#43-space-type). |
| Visibility | **Visibility** | Yes | **Public** (default), **Members only** or **Private diary**. See [4.6](#46-visibility-search-and-ai-crawlers). |

> **Note:** The create form does not ask for the primary language. A new space takes the interface
> language you use (**Italian** or **English**) as its primary language. You can change it later and add
> other languages (see [4.4](#44-languages)).

> **Tip:** The slug cannot be changed after creation. Choose it with care.

## 4.2 Name and address rules

The slug is the name of the space in its address. The rules depend on the mode of the instance.

| Rule | Platform mode | Solo mode |
| --- | --- | --- |
| Length | 4 to 63 characters | Up to 63 characters. No minimum. |
| Characters | Lowercase letters `a` to `z`, digits `0` to `9`, single hyphens between parts (for example `my-journal`). | The same. |
| Reserved names | Refused. The list includes `blog`, `www`, `mail`, `journal`, `api`, `admin`, `monitor`, `stats`, `status`, `search`, `users` and `s3`. The Super Admin can add more names. | Refused when the name is a site page, for example `dashboard`, `login`, `media`, `tag` or `users`. |
| Uniqueness | The slug must be unique on the instance. | The same. |

> **Note:** In platform mode the form shows the hint *min 4 chars · reserved names blocked*.

The address of a space depends on how the instance is set up:

- With subdomains enabled, the address is `<slug>.<site host>`, for example `my-journal.example.com`.
- Otherwise the address is `<site address>/<slug>`.

The **Custom domain** card in the **Settings** tab has a disabled field and the note *Disabled until
subdomain routing lands.* You cannot connect your own domain to a space from the dashboard yet. On a solo instance this card is hidden.

## 4.3 Space type

The space type decides the layout of the public space. You choose it once, when you create the
space.

| Type | Label in the form | Public layout |
| --- | --- | --- |
| Blog | **Blog — articles in chronological order** | Posts in date order. The display mode is **feed**. |
| Wiki | **Wiki — linked, editable pages (experimental)** | A page tree with breadcrumbs. Pages can link to each other. |
| Documentation | **Documentation — a guide structured in chapters (experimental)** | A side index, the contents of the page on the right, and previous and next links. |

> **Note:** The wiki and documentation types are experimental. The instance must enable them with the
> `NOCT_EXPERIMENTAL_FEATURES` setting. If the instance does not enable them, the platform refuses
> the creation with the message *The experimental feature «wiki» is not enabled on this instance
> (NOCT_EXPERIMENTAL_FEATURES).* The message names the feature that is off.

The space type cannot be changed after creation. A blog uses the feed display mode only.

A wiki or documentation space has a **Display** section in the **Settings** tab. It offers the two
layouts **Wiki** (page tree, breadcrumbs and pages that link to the current one) and **Documentation**
(side index, on-page contents on the right and previous/next page). The owner can switch between
them. The section is read-only for other roles.

## 4.4 Languages

Each space has one **primary language** and can have more languages.

- The **Languages** card in the **Settings** tab shows the primary language as a label, for example
  *it · primary*.
- To change the primary language, open the **Languages** section of the **Settings** tab and choose
  it in the **Primary language** drop-down. Save. A language that becomes primary is removed from the
  extra languages. The primary label updates after the save completes.
- **Add from your profile languages** adds a language that is already in your profile (see
  [3.6](03-profile.md#36-languages)). Click the language chip to remove it.
- The primary language is not listed again among the extra languages. The platform refuses any
  language code that is not two lowercase letters, for example `it`, `en` or `de`.

The card shows this note: *Readers see posts in their language first; untranslated posts fall back
to the primary.* A reader sees a post in the language that the reader prefers when a translation
exists. Otherwise the reader sees the primary language.

## 4.5 Default author name and your alias on a space

Posts show an author name. The name comes from the first choice that has a value:

1. The alias that a space sets for its authors, in the field **Default author name on this space**
   (placeholder: *empty = the writer's username*). A collaborator can also set an alias on the space
   for the posts that they sign there.
2. The choice made in your profile under **Sign my posts as** (see [3.5](03-profile.md#35-sign-your-posts-as)).
3. Your username.

> **Note:** A space alias always wins over your personal choice. Clear the field on the space to
> use your personal choice again.

The owner of a space sets **Default author name on this space** in the **Identity** card of the
**Settings** tab. A co-author sets an alias for the same space in **Collaborators** (see
[4.7](#47-collaborators-and-invitations)).

## 4.6 Visibility, search and AI crawlers

The **Visibility** card in the **Settings** tab controls who can read the space.

| Option | Label | Effect |
| --- | --- | --- |
| Public | **Public** | Anyone can read. The space is listed in the directory when indexing is on. |
| Members only | **Members only** | Only signed-in users of Notturni can read. Visitors who are not signed in see the page *"Members-only content"*, with **Sign in** and, when the instance accepts new accounts, **Sign up**. |
| Private diary | **Private diary** | Only you. There are no followers, no comments and no newsletter. |

Two toggles follow the visibility card:

| Toggle | Label | Effect |
| --- | --- | --- |
| Search indexing | **Allow search engines to index this space** | Also controls the listing in the public directory. Turn it off to hide the space from search engines and the directory. |
| AI crawlers | **Allow AI/LLM crawlers** | Applied through `robots.txt`. It asks crawlers not to use the content. It does not block them by a technical control. |

## 4.7 Collaborators and invitations

You can add other users to a space as collaborators. Only the owner can invite, change roles and
remove collaborators. The **Collaborators** tab is visible only to the owner.

### 4.7.1 Invite a collaborator

1. Open the space in **My spaces** and click the tab **Collaborators**.
2. In the card **Invite a collaborator**, type the **Username** of the account.
3. Choose the **Role**: **co-author** or **mediator**.
4. Click **Send invitation**.

The invitation stays pending until the other user accepts it. The list **Invitations** on the same tab
shows the pending invitations as `@username`, and you can click **Revoke** to cancel one.

> **Note:** The dashboard offers only the roles **co-author** and **mediator**. The roles **author** and
> **reviewer** exist in the backend but cannot be assigned from the dashboard.

### 4.7.2 Accept or decline an invitation

1. Sign in as the invited user.
2. On `/dashboard`, the section **Invitation** lists the invitations that wait for you. Each one reads
   that the owner invites you to the space with a role, and that you can sign posts there with an alias.
3. Click **Accept** to become a member, or **Decline** to refuse.

The dashboard header shows the number of pending invitations, for example *1 collaboration invite*.

### 4.7.3 Remove a collaborator and change a role

1. Open the **Collaborators** tab.
2. In the list of members, change the role with the selector, or click **Remove** on the row.

## 4.8 Roles and what they can do

| Role | Who | Dashboard tabs visible |
| --- | --- | --- |
| **owner** | The creator of the space, or the account that received the ownership. | All tabs, including **Appearance**, **Import**, **Export**, **Git**, **Collaborators** and **Settings**. |
| **co-author** | A collaborator that the owner invited. | **Overview**, **Posts**, **Outline**, **Pages**, **Publications**, **Notes**, **Media** and **Newsletter**. |
| **mediator** | A collaborator that moderates comments. | **Overview** and **Comments**. |
| **author** and **reviewer** | Roles that the backend supports. | **Overview**, **Posts** and **Outline** for a reviewer. Not offered in the dashboard. |

- The **Overview** tab is always visible to every member.
- The tabs **Appearance**, **Import**, **Export**, **Git**, **Collaborators** and **Settings** are for the owner only.
- A collaborator can sign posts with an alias that the space allows (see [4.5](#45-default-author-name-and-your-alias-on-a-space)).
- The dashboard header shows your role in the space, for example *you are co-author*.

## 4.9 Space identity: title, subtitle, description, cover and favicon

The **Identity** card in the **Settings** tab (owner only) holds these fields.

| Field | Label | Rule |
| --- | --- | --- |
| Title | **Title** | Cannot be empty. Maximum 255 characters. |
| Slug | **Slug** | Read-only in the settings. It cannot be changed after creation. |
| Subtitle | **Subtitle** | Maximum 64 characters. Empty removes it. |
| Description | **Short description** | Maximum 256 characters. Empty removes it. |
| Default author name | **Default author name on this space** | See [4.5](#45-default-author-name-and-your-alias-on-a-space). |
| Cover image | **Cover image** | Optional banner on the public home page of the space. Button **Edit cover image**. |
| Cover format | **Cover format** | **Panoramic** (default), **Standard** or **Tall**. |
| Vertical focus | **Vertical focus** | The part of the image that stays visible when the image is cropped. |
| Favicon | **Favicon** | Optional icon shown in the browser tab on the public pages of the space. |

The cover and favicon upload follows these rules:

- An image can be up to **25 MiB**.
- Without the option **Keep original**, the platform removes the metadata of the image, including the GPS
  position. It also resizes an image larger than **2500 px** on its long side.
- Turn on **Keep original** only if you need the file as it is. Then the platform stores the file without
  changes.
- The preview **Cover preview** shows the cover. It shows *Upload a cover to see the preview.* when there
  is no cover.

Procedure to save the identity fields:

1. Open the **Settings** tab (`/dashboard/blogs/<slug>?tab=settings`).
2. Change the fields in the **Identity** card.
3. Click **Save changes**. The toast *Settings saved* confirms the save.

## 4.10 Appearance

The **Appearance** → **Theme** tab (owner only) controls the colours, fonts and layout of the public pages of the
space. It has a live preview, *Live preview · reader view*, that updates as you change the settings.

| Setting | Options and rules |
| --- | --- |
| **Presets** | **Notturni**, **Paper**, **Slate** and **Lavender**. A preset replaces the palette. |
| **Palette** | Up to **5 colours**: **Background**, **Text**, **Primary**, **Muted** and **Border**. The saturation of each colour must stay under 90%. |
| **Contrast** | Shows the contrast ratio of the text, the primary colour and the muted colour against the background, with an AA check. |
| **Typography** | **Heading font**, **Body font** and **Monospace font (code)**. The space can use at most **3 different fonts**. |
| **Body size** | **17**, **18** or **19** pixels. |
| **Measure** | **Narrow** or **Normal**. The measure is the line length. |
| **Space home** | The view of the public home page: **List** (the default), **Masonry**, **Stream**, **Featured** or **Chronological index**. Each option has a preview. **List** has the card style **Standard** or **Minimal**. **Stream** shows the latest **5** or **10** articles in full. |
| **Space footer** | Optional Markdown that replaces columns 1 and 2 of the platform footer for this space only. Column 3 and the bottom bar stay the platform's. |
| **Dark variant** | **Generate dark variant** creates a dark palette from the light palette. **Regenerate dark variant** rebuilds it and **Remove dark variant** deletes it. The dark variant is used when a reader chooses the dark theme. |

The home page of the space also has an **Archive** box in the side column, in every view. It lists the years with the number of posts, and the months of the latest year. Each entry opens the archive page of the space (`/<space>/archivio`, or `/archivio` for the primary space). That page searches the posts by text and filters them by year and month. A space saved with the former **Magazine** layout now shows the **Masonry** view. Other saved spaces keep the **List** view and their card style.

The heading font must be a serif font. The body font must be a sans-serif font. The monospace font must be a
monospace font. The font lists are fixed:

- Serif: **Lora**, **Merriweather**, **Playfair Display**, **Source Serif 4** and **Crimson Pro**.
- Sans-serif: **Inter**, **Nunito Sans**, **Work Sans**, **Source Sans 3** and **Karla**.
- Monospace: **JetBrains Mono**, **Fira Code**, **IBM Plex Mono**, **Source Code Pro** and **Space Mono**.

Procedure:

1. Open the **Appearance** → **Theme** tab.
2. Choose a preset or change the palette, the fonts and the layout.
3. Check the preview and the contrast check.
4. Click **Save appearance**. The page shows *Saved.*

> **Warning:** The platform refuses a palette or font setting that breaks the rules above. The error
> message names the rule that is broken.

## 4.11 Danger zone

The **Danger zone** card (owner only) holds the actions that change the status of the space. It is at
the bottom of the **Settings** tab.

### 4.11.1 Transfer ownership

1. Click **Transfer…**.
2. Choose a current co-author in the list. Only co-authors appear in the list.
3. Click **Confirm**.

You stay as a co-author after the transfer, unless you leave the space.

> **Note:** On a solo instance, the primary space cannot be transferred (see [4.13](#413-the-primary-space-solo-mode-only)).

### 4.11.2 Pause and reopen

- **Pause** shows readers a *paused* page. Nothing is deleted. The newsletter stops.
- While the space is paused, you keep working on it from the dashboard. The notice *The space is paused: readers
  see a waiting page, you keep working on it from here.* appears in the **Settings** tab.
- **Reopen** makes the space public again.

### 4.11.3 Export everything

Only the owner can export a space.

1. Click **Request export**. The button shows **Loading…** while the file is prepared.
2. The browser downloads the file `notturni-<space-slug>.zip` at once. The platform does not keep a
   download link.
3. Open the ZIP file. It contains:
   - one Markdown file per post, with the metadata in the front matter;
   - `blog.json` with the settings of the space;
   - `media.json` with the URL of each image. The image files are not in the ZIP;
   - `links.json`;
   - the pages, comments, categories and notes, when the modules that hold them are on.

> **Note:** The ZIP does not contain the image files. If you need them, download them from the media
> library before you delete the space.

### 4.11.4 Delete a space

Deleting a space is a soft delete with a grace period.

1. Click **Delete…**.
2. In the confirmation dialog, type the **slug** of the space.
3. Click **Delete in 30 days**.

What happens after the deletion:

- The notice *Space pending deletion since `<date>`: it will be erased for good after 30 days.* appears in
  the **Settings** tab.
- You have **30 days** to restore it. Click **Restore** in the notice or in the danger zone.
- After 30 days, the platform erases all posts, pages and images of the space. The erase cannot be undone.
- Followers are not notified.

> **Warning:** Deleting a space removes all its content after the grace period. Export the space first if
> you need a copy.

On a solo instance, the primary space cannot be deleted. The danger zone shows the note *The primary space
of this site cannot be deleted.* in place of the **Delete…** action. The API answers `409` (see
[4.13](#413-the-primary-space-solo-mode-only)).

## 4.12 Features and comments policy

The **Features** card in the **Settings** tab turns on or off these features for the space:

| Feature | Label | Effect |
| --- | --- | --- |
| Mentions | **@mentions** | Autocomplete and profile links in posts. |
| Static pages | **Static pages** | Pages under `/pagina/<slug>`, for example an *About* page. See [chapter 7](07-pages-publications-wiki.md). |
| Public map | **Public map** | Readers see the connection map under `/mappa`. |
| Bibliography | **Bibliography** | Readers see the footnotes list under `/bibliografia`. |
| Media | **Media** | Readers see the images of the published posts under `/media`. |
| Links | **Links** | Readers see the links of the published posts under `/link`. |

When you turn off **Bibliography**, **Media** or **Links**, the menu entry disappears and the page answers *not found* for readers. The public endpoints answer `404` too.

The **Comments** policy in the same tab has three options:

| Option | Label | Effect |
| --- | --- | --- |
| Members | **Registered readers only** | The default. Comments are published at once. You can hide them later. |
| Everyone | **Registered + anonymous** | Anonymous comments wait in the moderation queue. The instance must have the captcha configured. |
| Closed | **Comments off** | New comments are not accepted. Existing comments stay visible. |

Comment moderation is in [chapter 8](08-comments-and-moderation.md).

## 4.13 The primary space (solo mode only)

> **Solo mode only.** In solo mode, the instance has one primary space. The platform creates it at the first
> registration and at start-up, and marks it as the primary space of the instance.

- Its address is the site address, not a space address.
- It does not count in the limit of spaces per account.
- It cannot be transferred to another user.
- It cannot be deleted. The API answers `409` and writes nothing.
- Its name comes from the site name (`NOCT_SITE_NAME`). Without it, the name is the username of the owner.

## 4.14 Problems with spaces

| Message or symptom | Cause and fix |
| --- | --- |
| *The maximum of 5 spaces per user has been reached.* | You own the maximum number of spaces. Delete a space that you no longer use, or ask the administrator to raise the limit. |
| *'`<slug>`' is a name reserved by the platform.* | The slug is a reserved name. Choose another slug. |
| *The slug can only contain lowercase letters, digits and hyphens.* | Use lowercase letters, digits and single hyphens. |
| *The display mode `<mode>` is not available for this type of space.* | The display mode does not match the space type. A blog uses only the feed display mode. |
| *The typed slug does not match.* | The slug that you typed in the deletion dialog is not the slug of the space. |
| *Only the owner can edit the blog.* | You are a collaborator. Only the owner changes the settings, the appearance and the members. |
| *The primary blog cannot be transferred.* | Solo mode: the primary space cannot change owner. |
| The space shows *pending deletion* | The space is in the grace period. Click **Restore** to keep it. |
| A collaborator does not see the space | Check that the invitation was accepted (**Accept** on `/dashboard`). A declined or revoked invitation gives no access. |

## 4.15 Import contents from another site

> **Owner only.** The tab exists when the administrator keeps the `import` module on.

You can bring the posts of another site into a space you own. Export the contents from the old site, then open the
**Backup** → **Import** tab of the space.

| Source | What to export |
| --- | --- |
| WordPress | **Tools → Export → All content** (a WXR `.xml` file). |
| Ghost | **Settings → Labs → Export your content** (a `.json` file). |
| Drupal, Joomla | A CSV, JSON or XML export of the content table (for example with phpMyAdmin or Views Data Export). The fields are already mapped. |
| Other sites | A CSV, JSON or XML file. You map its fields to the fields of the post. |

1. Choose the **Format** and the **Export file** (at most 50 MiB and 10,000 items).
2. Choose the options:
   - **Status**: keep the status of the source, or import everything as drafts.
   - **Address already used**: skip the item, or import it with a new address (`-2`, `-3`...).
   - **Copy the images**: the images of the text and the cover go into the media library of the space.
   - **Address of the source site**: needed for images with a relative path, and for Ghost.
3. Select **Preview**. Nothing is saved. You see how many items the file has and the first items converted.
4. For a CSV, JSON or XML file, associate the fields of the file with the fields of the post. **Title** and **Text** are
   required. Then select **Update the preview**.
5. Select **Start the import**. The import continues in the background: you can close the page. The list below shows
   the progress, the counters and the items that were not imported, with the reason.

Only one import at a time runs in a space. The texts become Markdown. Categories are created when the space has
categories on. Imported posts do not send the newsletter to the subscribers. An image that cannot be downloaded keeps
its original address.

## 4.16 Export contents to another site

> **Owner only.** The tab exists when the administrator keeps the `export` module on.

The **Backup** → **Export** tab of a space prepares a ZIP archive with its posts, ready for another platform or for a copy of your
own. It is different from **Export everything** in the danger zone (see [4.11.3](#4113-export-everything)), which gives
the whole space in open formats at once.

1. Choose the **Format**: WordPress, Ghost, Drupal, Joomla, or a CSV, JSON or XML file.
2. For CSV, JSON and XML, choose the **Text format**: Markdown or HTML. The other formats always use HTML.
3. Choose whether to include drafts and texts under review, and the image files of the media library.
4. Select **Prepare the archive**. The archive is prepared in the background. When it is ready, select **Download**.

The archive stays downloadable for some days (7 by default), then it is deleted. It contains the file of the format and,
in the `media/` folder, the images with an `index.csv` file that links each address to its file. In WordPress, use
**Tools → Import → WordPress**; in Ghost, **Settings → Labs → Import**. You can also import the archive file into
another space of Notturni (see [4.15](#415-import-contents-from-another-site)).

## 4.17 Custom fields

> **Owner only.** The tab exists when the administrator keeps the `custom_fields` module on.

The **Fields** tab of a space adds fields of your own to its posts, for example a place, a rating or the date of an
event. A space has at most 30 fields.

1. Type the **Label**. The **Key** is suggested from it: it is the stable name used by the API and in exports, and it
   cannot change later.
2. Choose the **Type**: short text, long text, number, date, link, yes/no, or choice. For a choice, type one choice per
   line.
3. Optionally add a **Help text**, shown under the field in the editor.
4. Keep **Show to readers** on for a public field. A private field is visible only to you and to the members of the
   space.

Use the arrows to change the order, **Edit** to change the label, the choices, the help or the visibility, and **Delete**
to remove a field with its values in every post. Writers fill the fields in the **Post** tab of the editor; the public
fields with a value appear under the post. A translation starts with the values of the original post.

## 4.18 Page layouts

> **Owner only.** The tab exists if the administrator keeps the `layouts` module on.

The **Appearance** → **Layout** tab of a Space builds three pages from blocks, one per tab:

- **Home**: the home page of the space. In a wiki or documentation space it replaces the page index: use the **Index**
  block to show it.
- **Category**: the home page filtered by a category (`?category=`). The **Page content** block shows the posts of the
  category. Without this layout the home layout is used.
- **Newsletter**: the frame of every email of the space newsletter. It takes only text, posts, image, button and divider,
  in one column; the **Page content** block places the campaign or the new-post notification. The unsubscribe link is always
  added at the end.

Without a saved layout every page stays the default one.

1. Choose **Start from the default layout** (the current home page, already split into blocks) or **Start from an empty
   page**.
2. At the bottom of each column choose a block type and press **Add**. The main column takes every block; the side column
   does not take **Columns**. If the side column is empty, the page has one column.
3. Click a block for its options: for example the Markdown text (with `[[noct:...]]` snippets), the view and the number of
   **Posts**, the tag or category to show, the address and the alternative text of an **Image**.
4. Drag the blocks or use the arrows to change the order; use ⧉ to duplicate and ✕ to remove.
5. Press **Save**. **View the page** opens the home page in a new tab.

The **Page outline** on the right shows where the blocks are; click one to open it. **Restore the default** deletes the
layout and goes back to the default home page. A **Posts** block with **Follows the page filters** shows the posts of the
category chosen with the **Categories** block.

**Live preview** shows the page with the unsaved changes under the builder and updates it after every change. For the
newsletter it shows the email with a sample text, also as plain text. For the **Category** page choose a sample category.
The preview link works for 10 minutes.

## 4.19 Personal domain of a space

You can serve a public space on a domain of yours, for example `journal.example.com`. Only the owner sets it, and
only in platform mode.

1. Open the space in the dashboard, tab **Settings**, section **Domain**.
2. Type the domain and press **Set domain**.
3. Publish the TXT record shown (`_notturni-challenge.<domain>`) in the domain's DNS.
4. Point the domain to the platform with the CNAME shown. For an apex domain (no `www.` or other prefix, where DNS
   allows no CNAME) the card shows the A/AAAA records to create instead; if it shows none, ask the administrator.
5. Press **Verify DNS**. The TLS certificate can take a few minutes.

With the domain active:

- the domain becomes the main address of the space: `<slug>.<platform>` and `<platform>/<slug>` redirect to the
  domain;
- canonical links, feeds, sitemaps and newsletter links use the domain;
- the dashboard stays on the platform. **Sign in** on your domain passes through the platform sign-in and comes back
  to the domain already signed in (a one-time code, valid one minute);
- if the space is not public the domain stays verified but does not serve it.

To go back to the platform addresses press **Remove domain**.

---

[Previous: 3. Profile](03-profile.md) · [Index](../README.md) · [Next: 5. Writing posts](05-writing-posts.md)
