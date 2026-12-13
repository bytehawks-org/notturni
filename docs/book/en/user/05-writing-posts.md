# 5. Writing posts

A **post** is a piece of writing on a space: an article, a note, a page of a wiki or a chapter of
a documentation space. This chapter explains how to create a post, how the editor works, how to
add images, links, footnotes, tags and categories, and how a post moves from draft to published.
It also covers scheduling, translations, the list of posts and deletion.

Spaces, their names and their settings are in [chapter 4](04-blogs.md). Media files in the media
library, the bibliography and the link index are in [chapter 6](06-media-and-references.md). Static
pages, publications and wiki pages are in [chapter 7](07-pages-publications-wiki.md). Comments and
their moderation are in [chapter 8](08-comments-and-moderation.md).

> **Note:** The owner, an author and a co-author can write posts. A reviewer approves posts in review.
> A mediator moderates comments and cannot write posts (see [4.8](04-blogs.md#48-roles-and-what-they-can-do)).

<!-- SCREENSHOT: Space dashboard /dashboard/blogs/<slug> on the Posts tab, with the New post button and the filter chips All, Drafts, In review, Scheduled and Published -->
<!-- ![Posts tab of a space with the filter chips](../../images/en/05-writing-posts-1.png) -->

## Contents

- [5.1 Create a post](#51-create-a-post)
- [5.2 The editor screen](#52-the-editor-screen)
- [5.3 Text formatting toolbar](#53-text-formatting-toolbar)
- [5.4 Links and link previews](#54-links-and-link-previews)
- [5.5 Images](#55-images)
- [5.6 Image galleries](#56-image-galleries)
- [5.7 Content warnings on images and covers](#57-content-warnings-on-images-and-covers)
- [5.8 Cover image](#58-cover-image)
- [5.9 Footnotes](#59-footnotes)
- [5.10 Mentions](#510-mentions)
- [5.11 Tags and hashtags](#511-tags-and-hashtags)
- [5.12 Category](#512-category)
- [5.13 Publication](#513-publication)
- [5.14 Comments, search engines and AI crawlers for one post](#514-comments-search-engines-and-ai-crawlers-for-one-post)
- [5.15 Status: draft, in review, published, scheduled](#515-status-draft-in-review-published-scheduled)
- [5.16 Saving](#516-saving)
- [5.17 Translations](#517-translations)
- [5.18 The posts list](#518-the-posts-list)
- [5.19 Delete a post](#519-delete-a-post)
- [5.20 Problems with writing posts](#520-problems-with-writing-posts)

## 5.1 Create a post

> **Note:** Only signed-in users with write access to the space can create a post.

Procedure:

1. Open the space dashboard at `/dashboard/blogs/<slug>` and select the **Content** → **Posts** tab.
2. Click **New post**. The page `/dashboard/blogs/<slug>/posts/new` opens.
3. Type the **Title** in the large field at the top. The title is required.
4. Check the **slug** under the title. It is filled in from the title while you type. Once you
   edit the slug by hand, it no longer follows the title.
5. Write the body in the editor (see [5.2](#52-the-editor-screen) and [5.3](#53-text-formatting-toolbar)).
   The **Save** button stays disabled until the body contains text.
6. Choose the options in the right-hand rail (see [5.6](#56-image-galleries) to [5.15](#515-status-draft-in-review-published-scheduled)).
7. Click **Save** at the top right of the page.

The platform creates the post, applies the options you set, and then applies the status you chose.
When the process ends, the page opens the editor of the new post at `/dashboard/blogs/<slug>/posts/<postId>`.

> **Note:** A new post is always created as a draft first. The status control on the new post page
> sends the post to review or publishes it right after the draft is created.

What the new post form saves, in order:

1. It creates the post with the title, slug, body, cover image, cover warning, cover alt text, tags,
   category, publication, footnotes and, on wiki and documentation spaces, the parent page.
2. If you changed **Comments**, **Search engines** or **AI/LLM crawlers**, it updates the post with these values.
3. If the status is **In review**, it submits the post for review. If the status is **Publish now**, it publishes the post.
4. It opens the editor of the post.

> **Warning:** If a step after the first one fails, the draft already exists. The form shows the error and stays
> open, and it does not redirect. Open the posts list before you try again to avoid two drafts with
> the same content (see [5.20](#520-problems-with-writing-posts)).

### 5.1.1 Slug of a post

The slug is the last part of the address of the post. The address is `/<space slug>/<post slug>`, for
example `/my-journal/first-steps`. The rules are:

| Rule | Value |
| --- | --- |
| Allowed characters | Letters, digits, and the characters `.`, `_`, `~` and `-`. The first character must be a letter or a digit. |
| Maximum length | 255 characters. |
| Uniqueness | The slug must be unique on the space for each language. Two posts on the same space can share a slug only when their languages differ. |
| Reserved slugs | `archivio`, `bibliografia`, `cronologia`, `link`, `mappa`, `media`, `pagina`, `pub`, `search`, `versioni`, `wiki`, `feed.xml` and `atom.xml`. These are routes of the public site. A post with one of these slugs is refused with the message *'\<slug\>' is reserved by the frontend (bibliography/map/media/link/page) and cannot be used as a post slug.* |

> **Note:** The slug of a published post is part of its public address. Changing the slug changes the link.
> The editor shows the slug in the rail under **Slug**, but the slug field is editable only when you create the post.

## 5.2 The editor screen

The editor has two columns on large screens. On small screens the rail moves below the body.

**Main column:**

- **Title**: a large field. It is required. The maximum length is 255 characters.
- **Slug** (new post only): shown after the space slug, as `<space slug>/<post slug>`.
- **Cover image**: a 16:9 block above the body (see [5.8](#58-cover-image)).
- **Body**: the rich text editor. Its placeholder is *Write something...* when the body is empty.
- **Footnotes**: a list below the body, shown when the post has footnotes (see [5.9](#59-footnotes)).

**Header of the editor (existing post):**

- A link **‹ `<space slug>`** returns to the dashboard of the space.
- The status label and the save state, for example *Draft · saved*. While a save runs, the second part reads *saving…*.
- **Preview ↗**: appears when the post is a draft, in review or scheduled. It opens the last saved version in a
  new tab, as readers will see it, with a bar that shows the status. Comments, sharing and reports are not
  shown. The link is valid 2 hours and works for people without an account too: you can send it to a
  reviewer. Save first: unsaved changes are not shown.
- **View ↗**: replaces **Preview ↗** when the post is published. It opens the public page of the post.
- **Save**: saves the post (see [5.16](#516-saving)).

> **Note:** The save state reads *saved* when no save is running. It does not show that you have unsaved changes.
> Click **Save** after each change you want to keep.

**Right rail, tab Post:**

| Control | Label in the UI | Where it is described |
| --- | --- | --- |
| Status | **Status** | [5.15](#515-status-draft-in-review-published-scheduled) |
| Slug | **Slug** | [5.1.1](#511-slug-of-a-post) (read-only on the existing post) |
| Category | **Category** | [5.12](#512-category) |
| Publication | **Publication** | [5.13](#513-publication) |
| Parent page | Page selector (wiki and documentation spaces only) | [7.4](07-pages-publications-wiki.md) |
| Edit note | **Edit note** (wiki and documentation spaces only) | [7.4](07-pages-publications-wiki.md) |
| Tags | **Tags** | [5.11](#511-tags-and-hashtags) |
| Comments | **Comments** | [5.14](#514-comments-search-engines-and-ai-crawlers-for-one-post) |
| Search engines | **Search engines** | [5.14](#514-comments-search-engines-and-ai-crawlers-for-one-post) |
| AI/LLM crawlers | **AI/LLM crawlers** | [5.14](#514-comments-search-engines-and-ai-crawlers-for-one-post) |

> **Note:** The parent page selector, the edit note and the **History** tab require the `wiki` module and a wiki or documentation space.

On wiki and documentation spaces the rail also has the tabs **History** (revisions, see [chapter 7](07-pages-publications-wiki.md))
and **Translations** (see [5.17](#517-translations)). On a blog the rail has the tab **Post** and the tab **Translations**.

> **Note:** The new post page has the tab **Post** only. The translation and history tabs appear on the editor of an existing post.

<!-- SCREENSHOT: Post editor /dashboard/blogs/<slug>/posts/<postId> on a blog, showing the title, the cover block, the toolbar, the body and the right rail with Status, Slug, Category, Tags and the three selectors -->
<!-- ![Post editor with the right rail](../../images/en/05-writing-posts-2.png) -->

## 5.3 Text formatting toolbar

The toolbar sits above the body. It has a first row with the most used tools. The button **More tools**
opens a second row. The **Hide more tools** button closes it. The toolbar stays at the top of the screen
while you scroll a long body.

Each button shows its name as a tooltip. The tooltip text is the name in the table below.

### 5.3.1 First row

| Button (tooltip) | Effect |
| --- | --- |
| **Undo** | Undoes the last change in the body. |
| **Redo** | Repeats the change that you undid. |
| **Heading 1**, **Heading 2**, **Heading 3**, **Heading 4** (shown as H1 to H4) | Turns the current paragraph into a heading of that level. Click the same heading again to return to a paragraph. |
| **Bold** (B) | Bold text. |
| **Italic** (I) | Italic text. |
| **Underline** | Underlined text. |
| **Strikethrough** (S) | Struck-through text. |
| **Align left**, **Align center**, **Align right** | Aligns the current paragraph or heading. |
| **Quote** | Turns the paragraph into a block quote. |
| **Code** (`</>`) | Inline code in the current text. |
| **Link** | Opens the link dialog (see [5.4](#54-links-and-link-previews)). |
| **Image** | Opens the image dialog (see [5.5](#55-images)). It appears only on a space. |
| **More tools** | Shows the second row. |

> **Tip:** The editor supports the usual keyboard shortcuts of its editing engine, for example Ctrl+B
> (Cmd+B on macOS) for bold. The shortcut list is not documented in the interface.

### 5.3.2 Second row

| Button (tooltip) | Effect |
| --- | --- |
| **Ordered list** (**Numbered list**) | Numbered list. |
| **Bullet list** | Bulleted list. |
| **Table** | Inserts a table with 3 columns and 3 rows. The first row is the header. |
| **Add column** (shown as `+col`) | Shown only while the cursor is in a table. Adds a column after the current one. |
| **Add row** (shown as `+row`) | Shown only while the cursor is in a table. Adds a row after the current one. |
| **Delete table** (shown as `✕tab`) | Shown only while the cursor is in a table. Deletes the whole table. |
| **Footnote** | Inserts a footnote marker and opens the footnote dialog (see [5.9](#59-footnotes)). |
| **Code block** (`{ }`) | Turns the current paragraph into a code block. |
| Code block bar | Shown at the top inside every code block. The language field (placeholder *language…*) sets the language for syntax highlighting: pick a suggestion (for example `bash`, `sql`, `python`) or type another name. The value is saved in lower case and without spaces when you press Enter or leave the field; Enter puts the cursor back in the code, Esc cancels. **`#`** turns line numbers on or off. **Copy** copies the whole block to the clipboard. On public pages every code block has a **Copy** button and every inline code (`` `...` ``, outside links and headings) shows a copy icon on hover or keyboard focus. |
| **Tab** / **Shift+Tab** in a code block | Indents the line by two spaces / removes the indentation. Outside a code block Tab moves the focus out of the editor, as usual. |
| **Diagram (Mermaid)** | Inserts a code block with the language `mermaid` and a sample flowchart. While the cursor is in a `mermaid` block, a live preview of the diagram shows above the text, with the error when the syntax is not valid. Public pages draw the diagram (flowcharts, sequence, Gantt, class, state, pie charts and the other [Mermaid](https://mermaid.js.org) types) in the light or dark theme of the reader. Without JavaScript, in newsletters and in feeds the reader sees the source. |

> **Note:** The table is saved as Markdown. Column widths cannot be resized. The editor does not keep a
> column width.

### 5.3.3 Markdown output

The editor stores the body as Markdown. The platform does not store HTML from the editor. This has three
effects:

- Anything you write is saved as Markdown text. The reader sees the rendered result.
- Raw HTML is not kept. The editor is set up without HTML support.
- A link you type as a full address (for example `https://example.com`) becomes a link automatically.

### 5.3.4 Snippets and short-tags

> **Note:** Requires the `snippets` module.

A snippet is a block of content you can use again. In the text you write a short-tag; the reader sees the expanded content.

| Form | Example |
| --- | --- |
| No parameters | `[[noct:divider]]` |
| One parameter (positional) | `[[noct:latest_posts:5]]` |
| Named parameters | `[[noct:button:url=https://example.com,label=Read]]` |

- The **Snippets** panel in the editor rail lists the available snippets with their parameters and an example to copy.
- The base snippets are `field`, `latest_posts`, `latest_media`, `latest_links`, `button` and `divider`. The space owner
  creates more snippets in the **Snippets** tab of the space; administrators create snippets for the whole platform.
- A tag alone in a paragraph becomes a block; a tag inside a sentence stays in the line.
- At most 20 tags per post. A tag inside code (`` `...` `` or a code block) is not expanded.
- If a tag is not valid (unknown name, wrong parameters) the reader sees the tag as text.
- Excerpts and new-post notifications remove the tags. Newsletters expand them.
- Wiki links `[[page]]` do not include `[[noct:...]]` tags.

## 5.4 Links and link previews

### 5.4.1 Insert a link with the dialog

1. Select the text that becomes the link, or put the cursor where you want the link.
2. Click **Link**. The dialog **Link** opens.
3. Fill in the fields (see the table below).
4. Click **Done**. Click **Cancel** to close the dialog without a change.

| Field | Label | Rule |
| --- | --- | --- |
| Address | **Address (URL)** | Required. Accepts `http://`, `https://`, `mailto:` addresses and a site path, for example `/my-journal/first-steps`. Any other value is refused with *Invalid address: use http(s), mailto or a site path.* |
| Text | **Text to display** | Optional. If you leave it empty, the address is shown as the link text. Placeholder: *E.g. the installation guide*. |
| Search | **Search the platform** | Searches posts, spaces and users on the instance. Click a result to fill in the address. The result kinds are **Post**, **Space** and **User**. The field placeholder is *A post, a space, a @user…*. |

If the cursor is on an existing link, the dialog opens with the address and the text of that link. Click **Remove link**
to delete the link and keep the text.

### 5.4.2 Link preview card

> **Note:** Requires the `link_preview` module.

When you paste a single address on a line by itself (for example `https://example.com/article`), the editor:

1. Keeps the address as a link in the text, which you can edit or delete.
2. Adds a preview card below the paragraph. The card shows the title, the description and the image of the page, when they are available.
3. Adds an empty paragraph after the card, so that you can keep writing.

The card loads its data through the platform, not from your browser. While the data loads, the card shows the text
*Caricamento anteprima…*. If the platform cannot load the page, the card shows the address. Click the button with the tooltip
*Rimuovi anteprima* to remove the card. The card is a separate block, so removing it does not remove the link from the text.

> **Warning:** The card's loading text and its remove tooltip are written in Italian in the current build. They are not
> translated by the language setting.

> **Note:** The platform caches the preview data. A change on the external page can take up to one week to appear in the card.

## 5.5 Images

Click **Image** in the toolbar. The dialog **Insert image** opens. It has three tabs:

| Tab | Label | What it does |
| --- | --- | --- |
| Upload | **Upload** | Uploads a new image or several images at once. |
| Space library | **Space library** | Shows the images of the current space in the media library. |
| All my spaces | **All my spaces** | Shows the images of all your spaces. |

<!-- SCREENSHOT: Insert image dialog on the Upload tab, showing the Upload an image button, the Keep original checkbox and the text Maximum 25 MiB per image -->
<!-- ![Insert image dialog, upload tab](../../images/en/05-writing-posts-3.png) -->

### 5.5.1 Upload an image

Procedure:

1. In the **Upload** tab, click **Upload an image** and choose one or more files. You can also select the file in the file picker.
2. Leave **Keep original** unchecked, unless you need the file exactly as it is.
3. Wait until the image is uploaded. The status **Uploading…** shows during the upload.
4. Click the image in the list of the tab to insert it at the cursor.

Upload rules:

| Rule | Value |
| --- | --- |
| Accepted formats | PNG, JPEG, WebP and GIF. |
| Maximum size per file | 25 MiB (**Maximum 25 MiB per image.**). |
| Number of files at once | Up to 10 files. Selecting 2 to 10 files inserts them as a gallery (see [5.6](#56-image-galleries)). Selecting more than 10 files shows the error *You can add at most 10 images*. |
| Keep original | **Keep original** is off by default. Without it, the platform removes the metadata of the image, including the GPS position, and resizes an image larger than 2500 px on its long side. With it, the file is stored as it is. |

> **Note:** A single file that you upload and insert is stored in the media library of the space. It stays
> there after you delete the post. Media management is in [chapter 6](06-media-and-references.md).

If the upload fails, the message *Image upload failed.* appears, or the error message from the server.

### 5.5.2 Insert an image from a library

1. Open the **Space library** or **All my spaces** tab.
2. Click the image you want. The image is inserted at the cursor.

Images in the library that carry a content warning are shown blurred in the list. When you insert such an image, it keeps the
sensitive warning, but not the individual categories (see [5.7](#57-content-warnings-on-images-and-covers)).
The library shows the message *No images here yet.* when the space has no images.

### 5.5.3 Alt text on an inline image

Every inline image has a button in its top left corner. The button shows **+ ALT** when the image has no alt text,
and **ALT** when it has one. The alt text describes the image for readers who use a screen reader or cannot see the image.

Procedure:

1. Click **+ ALT** on the image.
2. Type the alt text in the field labelled **Testo alternativo**. Keep it short and describe what the image shows.
3. Click **Salva** to keep it, or **Annulla** to close the field without a change.

The alt text is saved as the alt text of the Markdown image.

> **Warning:** The field label **Testo alternativo**, the buttons **Salva** and **Annulla**, and the warning dialog of
> [5.7](#57-content-warnings-on-images-and-covers) are written in Italian in the current build.

### 5.5.4 Remove an inline image

Click the **×** button in the top right corner of the image. The button has the tooltip *Rimuovi immagine*. The image is removed from the
body only. The file stays in the media library.

## 5.6 Image galleries

A gallery is a block of several images shown together. The editor stores it as a fenced code block with the info string `gallery`.
Each line of the block is one image.

How to create a gallery:

1. Click **Image** and open the **Upload** tab.
2. Select between 2 and 10 files, or in a library tab select between 2 and 10 images. The dialog shows **Select up to 10 images**.
3. Click **Insert gallery**. The gallery is inserted at the cursor.

Gallery rules:

| Rule | Value |
| --- | --- |
| Maximum images per gallery | 10 (**GALLERY_MAX**, shown as *You can add at most 10 images*). |
| Enforcement on save | The server refuses to save a post where a `gallery` block has more than 10 image lines. The error is *A gallery can contain at most 10 images (at least N found).* |
| Other code blocks | Only blocks with the info string `gallery` are checked. Other code blocks have no image limit. |

**Display: grid or carousel.** A gallery of two or more images has the choice **Display: Grid | Carousel** at the top
of its block in the editor. **Grid** is the layout above (one large image and up to three small ones, "+N" for the
others). **Carousel** shows one image at a time, whole and not cropped, as in the multi-image posts of LinkedIn or
Bluesky: the reader swipes, scrolls or uses the arrow keys, and the arrow buttons and the counter (**2 / 5**) show once
the page is loaded. The Markdown block is ```` ```gallery carousel ````, with the same limit of 10 images. In
newsletters, feeds and exports both displays become the list of images.

Gallery controls in the editor:

- **Move image up** and **Move image down** change the order of the images.
- **Remove image** removes one image from the gallery.
- While a multi-file upload runs, the gallery shows **Uploading x of y**. An image that fails shows **Retry** and the message *name: upload failed*.
- The label of the block is **Image gallery**.

> **Note:** The gallery block is stored as Markdown. The editor shows it as a gallery with the controls above.

## 5.7 Content warnings on images and covers

A content warning hides an image behind a blurred overlay. The reader clicks the image to see it. Warnings have four categories:

| Category | Label in the UI | Group in the dialog |
| --- | --- | --- |
| `suggestive` | **Suggestive** | **Adult content** |
| `nudity` | **Nudity** | **Adult content** |
| `explicit` | **Explicit** | **Adult content** |
| `other` | **Sensitive content** | **Other** |

The labels follow the interface language. In Italian they are *Suggestivo*, *Nudità*, *Esplicito* and
*Contenuto sensibile*, in the groups *Contenuto per adulti* and *Altro*.

### 5.7.1 Set a warning on an inline image

1. Hover over the image in the body. Click the button at the bottom centre of the image. Its label is **Aggiungi un avviso**
   when the image has no warning, and **Avviso sul contenuto** when it has one.
2. The dialog **Aggiungi un avviso sul contenuto** opens. Check one or more categories.
3. Click **Fatto** to save. The dialog closes.

Warnings are stored in the title of the Markdown image as `sensitive` or `sensitive:nudity,explicit`.
An image with a warning is blurred in the editor. Click the image to show it. A blurred image shows the text
*Contenuto sensibile — clicca per vedere*.

> **Note:** The warning on an image is a visual control. It does not stop a reader from reading the image.
> A reader sees it only after a click. Set the warning on every image that needs it before you publish.

### 5.7.2 Automatic detection

> **Note:** Requires the `image_moderation` module.

When you upload an image, the platform runs an automatic classifier. The classifier runs on the server, inside the
platform, and no image leaves the infrastructure. If it marks the image as sensitive, the editor inserts the image with the
`sensitive` warning already set, so the image is blurred from the start. You can still change the categories.

If the classifier does not answer in time, the image is treated as not sensitive, and the upload is not blocked. Check
the warning yourself on every image that needs it.

### 5.7.3 Warnings on a cover image

The cover image has its own warning. The button **Add a warning** (or **Content warning** when the cover has a warning)
sits at the bottom centre of the cover. The dialog and the categories are the same as for inline images.
While the cover is blurred, the overlay reads *Sensitive content — click to reveal*.

Automatic detection also applies to covers. A cover that the classifier marks as sensitive is blurred until a reader clicks it.

## 5.8 Cover image

The cover is a banner above the body of the post.

Procedure to set a cover:

1. Click the cover block, which reads **Upload a cover image (16:9, 800 × 450 px)**.
2. Choose an image. The image uploads and appears in the 16:9 block.

Cover controls, visible when a cover is set (they appear when you hover over the cover on a computer):

| Control | Label | Effect |
| --- | --- | --- |
| Library | **Choose from library** | Opens the image picker on the library tab. It is offered only where the library is available. |
| Remove | **Remove** | Removes the cover. The post has no cover after you save. |
| Warning | **Add a warning** or **Content warning** | Opens the content warning dialog (see [5.7.3](#573-warnings-on-a-cover-image)). |
| Alt text | **Alt text** | A text field below the cover. Placeholder: *Describe the image for people who can't see it*. Maximum 300 characters. The value is saved when the field loses focus. |

The cover is shown in a 16:9 frame. The image is cropped to fit the frame. The text *Upload a cover image (16:9, 800 × 450 px)* is a
recommendation. The editor does not reject other sizes.

Cover limits:

| Rule | Value |
| --- | --- |
| Alt text | Maximum 300 characters. |
| Accepted formats | PNG, JPEG, WebP and GIF. |
| Maximum size per file | 25 MiB. |

> **Note:** A cover image uploaded in the editor is stored in the media library of the space. Changing or removing the cover does not delete the file.

## 5.9 Footnotes

> **Note:** Requires the `notes` module.

Footnotes give a number to a point in the text, and show the text of the note at the end of the post. Readers see a numbered
reference that they can click.

How to add a footnote:

1. Place the cursor where the reference number goes.
2. Click **Footnote** in the second row of the toolbar. The dialog **Footnote** opens.
3. Type the note in the field **Text**. This field is required.
4. Optional: click **Add bibliographic details** to show the fields listed below.
5. Click **Done** to insert the reference at the cursor. Click **Cancel** to close the dialog without a change.

Fields of the footnote dialog:

| Field | Label | Note |
| --- | --- | --- |
| Text | **Text** | Required. Maximum 2000 characters. The message *The note is longer than 2000 characters.* appears if the text is longer. |
| Details | **Add bibliographic details** | Opens the fields below. |
| Title | **Title** | Title of the source. |
| Author | **Author** | Author of the source. |
| Type | **Type** | **Author's note** (default), **Book**, **Article** or **Web**. |
| Publisher | **Publisher / journal / site** | Publisher, journal or site. |
| Year | **Year / date** | Year or date of the source. |
| URL | **URL** | Address of the source. |
| ISBN | **ISBN** | ISBN of a book. |
| DOI | **DOI** | DOI of an article. |
| Page | **Page** | Page number. |

The list **Footnotes** under the body shows every note in order of number. For each note:

- Change the text in the box. The text has the same limit of 2000 characters.
- Click **Edit** to change the bibliographic details. A dot (●) after **Edit** shows that the note has details.
- Click **Remove** to delete the note. The reference marker in the text is removed too.

The hint under the list reads *The reference in the text is the clickable number inserted with the "Note" button.*


<!-- SCREENSHOT: Footnote dialog with the Text field, the Add bibliographic details toggle opened and the Type list, and below the body the Footnotes list with two notes -->
<!-- ![Footnote dialog and the footnotes list](../../images/en/05-writing-posts-4.png) -->

## 5.10 Mentions

> **Note:** The autocomplete requires the `discovery` module.

To mention another user in the body:

1. Type `@` and at least one letter of the username, for example `@ann`.
2. A list of users of the space appears. Click the user, or use the arrow keys and **Enter**.
3. The editor inserts `@username` as plain text, followed by a space.

The reader sees the mention as a link to the profile of the user when the page is rendered.

Rules:

- The list appears only when the space enables **@mentions** (see [4.12](04-blogs.md#412-features-and-comments-policy)).
  If the feature is off, no list appears and the text stays plain.
- The suggestions are the owner, the collaborators and the followers of the space whose username starts with the typed text,
  or whose public name contains it. The autocomplete starts after `@` and reads lower-case letters, digits, `_` and `-`.

## 5.11 Tags and hashtags

Tags group posts by topic. A post has at most **5 tags** in total. The tags come from two sources:

- The field **Tags** in the rail. Type a word and press **Enter** or the comma key (`,`) to add it. A tag also becomes
  part of the post when the field loses focus with text in it.
- Hashtags in the body. Any `#word` in the text is a tag, unless the word is not a valid tag.

How the field works:

- A leading `#` is removed when you add the tag. `#Travel` becomes `travel`.
- Upper-case letters become lower-case letters. Spaces and underscores become hyphens.
- Press **Backspace** in an empty field to remove the last tag.
- Click the **×** in a tag to remove it. The button has the label *Rimuovi tag \<name\>*.
- When the post has 5 tags, the field is replaced by the text *massimo 5*. Remove a tag to add another one.

> **Warning:** The placeholder *Aggiungi un tag…*, the text *massimo 5* and the button label *Rimuovi tag* are written in Italian in the current build.

Tag rules:

| Rule | Value |
| --- | --- |
| Characters | Lower-case letters, digits and single hyphens between parts, for example `travel-notes`. |
| Maximum length | 30 characters. |
| Maximum per post | 5, counting the tags of the field and the hashtags of the body together. |
| Duplicates | A tag that appears twice is kept once. |

Hashtag rules:

- A hashtag is `#` followed by a letter or a digit, then up to 29 more letters, digits, `_` or `-`.
- A `#` directly after a letter or a digit is not a hashtag, for example the `#` in an address.
- A `#` in a Markdown link target, such as the markers of footnotes, is not a hashtag.
- A hashtag that is too long is ignored. It does not stop the save.

Saving with more than 5 tags fails with the message *At most 5 tags per post (dedicated field and hashtags in the text together), found N: ...*.
The message lists the tags it found. Remove a tag from the field or from the body, and save again.

> **Note:** The platform never cuts tags silently when you save. It shows the error and keeps your text.

## 5.12 Category

> **Note:** Requires the `taxonomy` module.

A category is one topic of the space. Each post has at most one category. The space owner creates categories in the
**Settings** tab, in the card **Categories** (see [4.9](04-blogs.md#49-space-identity-title-subtitle-description-cover-and-favicon)).

- The **Category** selector appears in the rail only when the space has at least one category.
- The first option is **Nessuna categoria** (no category). Choose a category from the list to assign it.
- Deleting a category does not delete the posts. The posts that had it have no category afterwards.

> **Warning:** The label **Categoria** and the option **Nessuna categoria** are written in Italian in the current build.

## 5.13 Publication

> **Note:** Requires the `publications` module.

A publication groups posts as chapters, in reading order. The **Publication** selector in the rail assigns the post to one publication.
The option **No publication** removes the assignment. Publications are described in [chapter 7](07-pages-publications-wiki.md).

## 5.14 Comments, search engines and AI crawlers for one post

> **Note:** The **Comments** control requires the `comments` module.

The rail has three settings for the current post. Each setting has a default that follows the space. Choose a value for one post only
when that post must differ from the space.

**Comments**

| Option | Label | Effect |
| --- | --- | --- |
| Inherit | **Same as space** | The post uses the comments policy of the space. This is the default. |
| Everyone | **Everyone** | Registered and anonymous readers can comment. Anonymous comments wait in the moderation queue. |
| Members | **Members** | Only registered readers can comment. |
| Closed | **Closed** | No new comments on this post. |

The labels in the long form are *Open to everyone (requires captcha)*, *Registered users only* and *Closed*. The captcha must be configured on the instance.
Comment moderation is in [chapter 8](08-comments-and-moderation.md).

**Search engines**

| Option | Label | Effect |
| --- | --- | --- |
| Inherit | **Same as space** | The post follows the space setting (see [4.6](04-blogs.md#46-visibility-search-and-ai-crawlers)). |
| Allow | **Allow** | The post can be indexed. |
| Block | **Block** | The post is not indexed. |

**AI/LLM crawlers**

| Option | Label | Effect |
| --- | --- | --- |
| Inherit | **Same as space** | The post follows the space setting. |
| Allow | **Allow** | The post is open to AI crawlers. |
| Block | **Block** | The post asks AI crawlers not to use it. |

> **Note:** A post can only restrict what the space allows. If the space blocks search engines or AI crawlers, the post cannot allow them.
> A post can block a crawler that the space allows.

> **Note:** The AI crawler setting asks crawlers to skip the post through `robots.txt`-style rules. It is not a technical block.

### 5.14.1 Reading password

In the side column of the editor, **Reading password** protects a single post:

1. Type a password (4 to 200 characters) and save.
2. To remove it, select **Remove password** and save.

Those who are not owner or members of the space see the title, cover, author and date, then a form
that asks for the password. After unlocking, the text stays readable in the same browser tab for 12
hours at most. If you change or remove the password, the unlocks already done no longer work.

A protected post shows no excerpt in lists and feeds, the search finds only its title, and its
images and links are not in the Media and Link pages. The newsletter notification has no excerpt. A
translation created from a protected post has the same password.

## 5.15 Status: draft, in review, published, scheduled

Every post has one of these states:

| State | Label in the UI | Meaning |
| --- | --- | --- |
| Draft | **Draft** | The post is private to the writers of the space. Readers do not see it. |
| In review | **In review** | The post waits for a reviewer or an owner. |
| Published | **Published** | The post is public, subject to the visibility of the space. |
| Scheduled | **Scheduled** | The post is published, but its publication date is in the future. Readers see it from that date. |

The status control in the rail shows three choices: **Draft**, **In review** and **Publish now**. When the post is published,
the last choice reads **Published**. When the post is scheduled, it reads **Scheduled**.

### 5.15.1 Send a draft to review

1. Open the post in the editor.
2. In the rail, click **In review** in the control **Status**.

Only a draft can go to review. A post that is already in review or published cannot go to review.

### 5.15.2 Return a post in review to draft

1. Click **Draft** in the control **Status** of a post that is in review.

Only the owner of the space or a reviewer can return a post to draft. Other writers receive the message
*You must be the blog owner or a reviewer.*

> **Warning:** Clicking **Draft** on a published post does not unpublish it. The request fails with the message *The post is not under review.*
> To take a published post back to draft, use **Unpublish** in the posts list (see [5.18](#518-the-posts-list)).

### 5.15.3 Publish a post

1. Click **Publish now** in the control **Status**.
2. The post is published at once, with the current time as its publication date.

The owner, an author and a co-author can publish a draft or a post in review. A reviewer can approve a post that is in review.
The message for a user who cannot publish is
*You must be the owner, author, co-author or a reviewer to approve a post under review.*

Publishing a post that is already published does nothing. The request succeeds and the post stays as it is.

### 5.15.4 Schedule a post

1. Click **Schedule publication…** under the control **Status**. The text changes to **Change date** when the post is already scheduled.
2. Choose the date and time in the field. The field allows the local time zone of your browser.
3. Click **Schedule** to confirm, or **Cancel** to close the field.

Rules:

- The earliest time you can choose is 5 minutes from now.
- The time is saved as a UTC instant. The label **Scheduled for \<date\>** shows the date in your local time.
- The post is public from that time. Until then, readers do not see it.
- Click **Change date** to choose a different time. Click **Publish now** to publish at once.

> **Note:** A scheduled post has the published status with a future date. The rail shows it as **Published**, and the posts
> list shows it under **Scheduled**.

### 5.15.5 Unpublish a post

Use **Unpublish** in the row actions of the posts list (see [5.18](#518-the-posts-list)). The post goes back to draft.
The publication date is removed. The message *Post moved back to draft.* confirms the change. The public address of the post stops working.

## 5.16 Saving

Saving is manual. The editor does not save automatically.

- On an existing post, click **Save** in the header, or in the rail. The button reads **Saving…** while the save runs.
- On a new post, click **Save**. See [5.1](#51-create-a-post).
- The message **Saved.** appears below the body after a successful save. Revisions of wiki pages are kept in the **History** tab (see [chapter 7](07-pages-publications-wiki.md)).

Saving sends everything on the page: the title, the body, the cover, the tags, the category, the publication, the footnotes and the three settings of
the rail. A field that you did not change keeps its value.

> **Warning:** Changes that you did not save are not stored. Save before you leave the editor.

Changes to a published post reach readers after you save.

## 5.17 Translations

A translation is a separate post in another language. The translations of one post form a group. Readers see the
version in their language when it exists. Otherwise they see the primary language of the space (see [4.4](04-blogs.md#44-languages)).

The **Translations** tab in the rail shows:

- **Also in**: the languages in which the post exists. Each one is a link to its translation.
- The badge with the number of translations.

Procedure to add a translation:

1. Open the post in the editor and select the **Translations** tab.
2. Click **+ Add language**.
3. Choose the language in the list **Language…**. The list shows the languages of your profile first (see [3.6](03-profile.md#36-languages)).
   To use another language, choose **Another language…** and type its two-letter code in the field **Language (e.g. en)**.
   Only languages that the post does not already have are offered.
4. Type the **Slug** and the **Title** of the translation.
5. Write the body of the translation in the editor.
6. Click **Create translation**. The platform opens the new post.

Rules:

- The language code is two lower-case letters, for example `en` or `de`.
- The slug of the translation follows the slug rules of [5.1.1](#511-slug-of-a-post). It must be unique for the space in that language.
- The translation is created as a new post. Set its status separately.
- Click **Cancel** to close the form without creating the translation.

## 5.18 The posts list

The posts list is in the **Content** → **Posts** tab of the space dashboard, at `/dashboard/blogs/<slug>` (the tab is called **Posts**).
A list of all the posts of all your spaces is at `/dashboard/post`.

Filters:

| Filter | Label | Shows |
| --- | --- | --- |
| All | **All** | Every post. |
| Drafts | **Drafts** | Posts in draft. |
| In review | **In review** | Posts waiting for review. |
| Scheduled | **Scheduled** | Published posts with a future date. |
| Published | **Published** | Published posts. |

Each row shows the title, the date, the status and the row actions:

| Action | Label | Shown when | Effect |
| --- | --- | --- | --- |
| View | **View ↗** | The post is published. | Opens the public page of the post. |
| Publish | **Publish** | The post is a draft and you can write the space. | Publishes the post at once. |
| Edit | **Edit** | Always. | Opens the editor. |
| Unpublish | **Unpublish** | The post is published. | Moves the post back to draft. |
| Delete | **Delete** | Always. | Deletes the post (see [5.19](#519-delete-a-post)). |

The button **New post** opens the form of [5.1](#51-create-a-post). When the space has no posts, the list shows the title **No posts yet**
and the text *The first post of this space is waiting to be written.*

> **Note:** The row actions are labelled **Post actions** for screen readers. The filter with no result shows *No posts in this view.*

## 5.19 Delete a post

Deleting a post is permanent. The post, its comments, its footnotes and its fragments are removed. Tags and cited media and links
are removed from the post too. Images in the media library are not removed by this action.

Procedure:

1. In the posts list, click **Delete** on the row of the post. The dialog **Delete this post?** opens.
2. Type the slug of the post in the field of the dialog.
3. Click **Delete permanently**.

> **Warning:** There is no grace period and no restore for a deleted post. Export the space first if you need a copy (see [4.11](04-blogs.md#411-danger-zone)).

Only the owner, an author or a co-author can delete a post.

## 5.20 Problems with writing posts

| Message or symptom | Cause and fix |
| --- | --- |
| *'\<slug\>' is reserved by the frontend (bibliography/map/media/link/page) and cannot be used as a post slug.* | The slug is a reserved route. Choose another slug. |
| *The post slug can only contain letters, digits and the characters . _ ~ - (max 255).* | The slug has a character that is not allowed, or it is too long. |
| *Invalid tag: ...* | A tag has a character that is not allowed, or it is longer than 30 characters. Use lower-case letters, digits and single hyphens. |
| *At most 5 tags per post ...* | The post has more than 5 tags, counting hashtags. Remove a tag or a hashtag. |
| *A gallery can contain at most 10 images ...* | A gallery block has more than 10 images. Split it into two galleries. |
| *Invalid categories: ...* | A content warning category is not one of the four allowed values. |
| *Only a draft can be sent for review.* | The post is not a draft. Only a draft can go to review. |
| *The post is not under review.* | You tried to return a post to draft, but it is not in review. Use **Unpublish** for a published post. |
| *The post is not published.* | You tried to unpublish a post that is not published. |
| *You must be the blog owner or a reviewer.* | You tried to return a post in review to draft without the owner or reviewer role. |
| *You must be the owner, author, co-author or a reviewer to approve a post under review.* | You do not have the role to publish. Ask an owner, an author or a co-author. |
| The form stays open after **Save** on a new post, and an error appears | A step after the creation failed. The draft already exists. Open the posts list, check for the draft, and edit it instead of creating the post again. |
| The changes are gone after I left the page | The post was not saved. Click **Save** before you leave the editor. |
| The image is blurred and I cannot see it | The image has a content warning. Click the image to show it, or remove the warning in the dialog if it is wrong. |
| The preview does not show the last changes | The preview shows the last saved version. Click **Save** and open **Preview ↗** again. |
| The preview link gives "page not found" | The link is valid 2 hours. Open **Preview ↗** again from the editor to get a new one. |

---

[Previous: 4. Blogs](04-blogs.md) · [Index](../README.md) · [Next: 6. Media and references](06-media-and-references.md)
