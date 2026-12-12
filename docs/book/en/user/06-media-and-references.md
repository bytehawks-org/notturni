# 6. Media and references

This chapter covers the files that you use in your posts and the lists that the platform builds from your writing:
the **media library** (images), the **bibliography** (footnotes), and the **links** index (URLs cited in your posts).
It also covers the public pages that readers use to browse these lists.

Writing the posts that use these files is in [chapter 5](05-writing-posts.md). Static pages, publications and wiki
pages are in [chapter 7](07-pages-publications-wiki.md). Comments are in [chapter 8](08-comments-and-moderation.md).

> **Note:** The lists are built from the text of your posts. You do not maintain them by hand. A library entry, a footnote
> or a link appears when a post cites it, and disappears when no post cites it any more.

<!-- SCREENSHOT: Media library /dashboard/media showing the subtitle with the number of files, the filter chips All, Unused, No alt and With warning, and the grid of image cards with their badges -->
<!-- ![Media library with filters and badges](../../images/en/06-media-and-references-1.png) -->

## Contents

- [6.1 Where your media lives](#61-where-your-media-lives)
- [6.2 Upload an image](#62-upload-an-image)
- [6.3 Find images](#63-find-images)
- [6.4 Image details: title, alt text, caption and warning](#64-image-details-title-alt-text-caption-and-warning)
- [6.5 Tags of an image](#65-tags-of-an-image)
- [6.6 Copy an image URL or Markdown](#66-copy-an-image-url-or-markdown)
- [6.7 Edit an image: rotate, flip and crop](#67-edit-an-image-rotate-flip-and-crop)
- [6.8 Import images that posts already cite](#68-import-images-that-posts-already-cite)
- [6.9 Delete images](#69-delete-images)
- [6.10 Storage limits and image processing](#610-storage-limits-and-image-processing)
- [6.11 Bibliography: footnotes across your posts](#611-bibliography-footnotes-across-your-posts)
- [6.12 Links: URLs cited in your posts](#612-links-urls-cited-in-your-posts)
- [6.13 Link previews](#613-link-previews)
- [6.14 Public media, bibliography and links pages](#614-public-media-bibliography-and-links-pages)
- [6.15 Problems with media and references](#615-problems-with-media-and-references)

## 6.1 Where your media lives

Each space has its own media library. The files of one space are not shared with other spaces. You can see the library in two places:

| Place | Address | What it shows |
| --- | --- | --- |
| Media tab of a space | `/dashboard/blogs/<slug>` with the tab **Media** | The library of that space. Writers see the tab. Readers and reviewers do not. |
| All my media | `/dashboard/media` | The images of all your spaces in one list. Each file shows the space it belongs to. |

The subtitle of the page reads *N files from all of your spaces.* An empty library shows the title **No images** and the text
*Images uploaded to your spaces will show up here.* In a space, the empty state reads *Upload an image or import the ones already cited in posts.*

The library stores the files on the storage of the instance. The text in the library reads *Images uploaded from the editor or here, stored on the
instance storage (S3-compatible or local).*

> **Note:** You can upload to a space when you are a writer of that space. On `/dashboard/media`, the **Upload to** selector picks the space
> when you write to more than one. Read-only spaces appear in the list, but you cannot change their files.

## 6.2 Upload an image

You can upload an image from the library, or from the image dialog of the post editor (see [5.5](05-writing-posts.md#55-images)).
Both ways store the file in the library of the space.

Procedure from the library:

1. Open the **Media** tab of the space, or `/dashboard/media`.
2. Click **Upload**. In `/dashboard/media`, first choose the space in **Upload to** if you have more than one.
3. Choose the file in the file picker. The picker accepts PNG, JPEG, WebP and GIF files.
4. Leave **Keep original** unchecked, unless you need the file exactly as it is (see the table below).
5. The message *Image uploaded* confirms the upload. The new file appears in the list.

Upload rules:

| Rule | Value |
| --- | --- |
| Accepted formats | PNG (`image/png`), JPEG (`image/jpeg`), WebP (`image/webp`) and GIF (`image/gif`). The platform checks the content of the file, not only its name. |
| Maximum size per file | 25 MiB (**Maximum 25 MiB per image.**). |
| Maximum pixels | 60 megapixels. A larger image is refused with a 400 error. |
| Keep original | Off by default. See below. |
| Space quota | Set by the platform administrator. A file that exceeds it is refused. See [6.10](#610-storage-limits-and-image-processing). |

**Keep original** controls what the platform does with the file:

- **Off** (default): the platform removes the metadata of the image, including the GPS position. It also resizes an image
  whose longer side is larger than 2500 px to 2500 px.
- **On**: the platform stores the file as it is, with its metadata and its size.

> **Tip:** Keep the default for photos from a phone. The GPS position of a photo is personal data, and the default removes it.

The label in the dialog reads *Without this option, metadata (including the GPS position) is removed and images larger than 2500 px on the long side are resized.*

### 6.2.1 Automatic check of the content

> **Note:** Requires the `image_moderation` module.

Every upload runs an automatic classifier on the server. The classifier marks an image as sensitive when it finds nudity or sensitive
content. The result appears in the details of the image, in the field **Auto-moderation** (**flagged** or **clean**). The text under it reads
*the image never leaves the server*: the classifier runs inside the platform.

> **Warning:** The automatic check is an aid for the author. It is not a legal safety barrier. Read every image before you publish it, and
> set the content warning yourself when the classifier misses it (see [6.4](#64-image-details-title-alt-text-caption-and-warning)).

If the classifier cannot answer in time, the upload still succeeds and the image is marked as **clean**. A **clean** mark does not prove that the image is safe.

## 6.3 Find images

The library has three ways to narrow the list. They work together.

**Search and sort**

| Control | Label | Effect |
| --- | --- | --- |
| Search | **Search** (placeholder *Title, alt text or file name*) | Searches the title, the alt text and the file name. |
| Sort | **Sort** | **Newest first** (default), **Oldest first**, **Largest first** or **Smallest first**. |
| Space | **Blog** (only on `/dashboard/media`) | **All blogs** or one of your spaces. |
| Period | **Year** and **Month** | Filters by the date of first use: the date of the first published post that uses the image. An image that no published post uses is filtered by its upload date. |

The card shows the date as *Used `<date>`* when the image is in use, and as *Uploaded `<date>`* otherwise.

**Filters** (chips above the grid, label **Filter media**):

| Filter | Label | Shows |
| --- | --- | --- |
| All | **All** | Every image. |
| Unused | **Unused** | Images that no post, page, comment or other item uses. Each card shows the note **Not used in any post** in the details. |
| No alt | **No alt** | Images without alt text. |
| With warning | **With warning** | Images that have a content warning, set by you or by the classifier. |

The count of the subtitle does not change when you filter. The filters only change the cards you see.

Each card shows badges:

| Badge | Label | Meaning |
| --- | --- | --- |
| No alt | **No alt** | The image has no alt text. |
| Unused | **Unused** | No item uses the image. |
| In use | **In use** | At least one item uses the image. The image cannot be deleted. |
| Sensitive | **Sensitive** | The image has a content warning. |

Selecting several images: each card has a checkbox with the label *Select \<name\>*. Once you select files, the bar shows **N selected**, with
the buttons **Select unused**, **Clear selection** and **Delete selected (N)**. Any change of search, filter, space, sort or page clears the selection.

## 6.4 Image details: title, alt text, caption and warning

Click a card to open its details panel. Writers can change these fields. Readers see only the fields that the public pages show.

| Field | Label | Rule | Where it is used |
| --- | --- | --- | --- |
| Title | **Title** (placeholder *Optional, shown in the library*) | Optional. Maximum 200 characters. | Shown in the library. The library shows the alt text when the title is empty. |
| Alt text | **Alt text · required** | Shown with the label **required**. | Describes the image for readers who cannot see it. Posts keep the alt text that they wrote in their own Markdown. |
| Caption | **Caption** (placeholder *Optional, shown under the image*) | Optional. | Shown under the image on the public pages where the image appears. |
| Content warning | **Content warning** | **None**, or one or more of **Suggestivo**, **Nudità**, **Esplicito** and **Contenuto sensibile**. | Blurs the image on the public pages. The labels are in Italian in the current build. |
| Tags | **Tags** | See [6.5](#65-tags-of-an-image). | Used in the library and in the link index. |

Procedure:

1. Click the image card.
2. Change the fields in the details panel.
3. Click **Save**. The message *Details saved* confirms the save.

> **Note:** The library value is the default for future uses of the image. A post that already uses the image keeps the alt text and the warning
> that it wrote in its own Markdown. To change them in that post, edit the post (see [5.5](05-writing-posts.md#55-images)).

> **Note:** The alt text field is marked as required in the interface. Fill it in for every image that readers need to understand.

The details panel also shows these facts:

| Item | Label | Content |
| --- | --- | --- |
| Usage | **Used in** | The items that use the image, with their kind and link. Kinds include **Post**, **Post cover**, **Revision**, **Blog cover**, **Page**, **Publication**, **Note**, **Comment**, **Newsletter**, **Legal document**, **Site text**, **Avatar** and **Profile**. |
| Blog | **Blog** | The space that owns the file. |
| First used | **First used** | The date of the first published post that uses the image. Shown only when the image is in use. |
| Uploaded | **Uploaded** | The date of the upload. |
| Size | **Size** | The size of the stored file. |
| Auto-moderation | **Auto-moderation** | **flagged** or **clean**. |
| Manual marking | **Images are marked as sensitive manually by the author.** | Explains that the warning is set by you. |

## 6.5 Tags of an image

Image tags group images by topic. They are separate from the tags of the posts.

Rules:

- An image has up to **5 tags** of its own.
- A tag uses unaccented letters, digits and hyphens, with a maximum of **30 characters**. The field hint reads *Optional, up to 5: unaccented letters, digits and hyphens, 30 characters at most. Press Enter or comma to add.*
- Press **Enter** or the comma key to add a tag. Click the **×** of a tag, labelled *Remove the tag \<name\>*, to remove it.
- The field shows *Limit of 5 tags reached* when the image has 5 tags. Remove one to add another.
- The section **Tags of the posts that use it (read-only)** lists the tags that the posts using the image have. You cannot change these tags here. They change when you change the posts.


## 6.6 Copy an image URL or Markdown

The details panel has two buttons:

| Button | Label | Result |
| --- | --- | --- |
| **Copy URL** | **Copy URL** | Copies the public address of the file. A confirmation reads *URL copied*. |
| **Copy Markdown** | **Copy Markdown** | Copies the Markdown image line, for example `![Alt text](<address>)`. A confirmation reads *Markdown copied*. |

> **Warning:** **Copy Markdown** does not add the content warning. If the image is sensitive, add the warning yourself in the editor
> (see [5.7](05-writing-posts.md#57-content-warnings-on-images-and-covers)), or insert the image from the library with **Image** in the editor.
> If the copy fails, the message *Copy failed* appears.

## 6.7 Edit an image: rotate, flip and crop

The editor for images creates a **new copy** of an image. The original file does not change. Open it with the button **Edit image** in the details panel.

> **Note:** Only PNG, JPEG and WebP images can be edited. GIF images and imported images without a stored file cannot be edited.

The editor has these controls:

| Control | Label | Effect |
| --- | --- | --- |
| Rotate | **Rotate left**, **Rotate right** | Turns the image by 90 degrees. |
| Flip | **Flip horizontally**, **Flip vertically** | Mirrors the image. The button is pressed while the flip is on. |
| Crop | **Crop** with the chips **No crop**, **Free**, **1:1**, **4:3**, **16:9** and **21:9** | Sets the shape of the crop area. **No crop** keeps the full image. Choosing a shape other than **No crop** shows the crop area. |
| Save | **Save copy** | Saves the new copy. The text **Saving…** shows during the save. |
| Cancel | **Cancel** | Closes the editor without a save. |

Keyboard use of the crop: focus the crop area or one of its handles, then use the arrow keys.

What the platform does with an edited copy:

- The order is: EXIF orientation, rotation, flips, then crop.
- The copy keeps the format of the source file.
- The copy has no EXIF or GPS metadata.
- The longer side of the copy is at most 2500 px.
- The copy gets its own entry in the library. The alt text, the title, the caption and the content warning are copied from the source.
- The copy is a sensitive image when the source is sensitive, or when the classifier flags the copy.
- Edited JPEG files are saved at quality 88, WebP at 90, and PNG without loss. A lossless WebP becomes lossy. The colour profile of a WebP file is lost.
- You need at least one change to save. A save with no change is refused.
- The crop must stay inside the image.

Errors on the edit:

| Message or status | Cause |
| --- | --- |
| The image cannot be loaded. | The file is missing or cannot be read. |
| 400 for a GIF, an animated WebP or an APNG | These formats cannot be edited. |
| 400 for an image over 60 megapixels | The image is too large to edit. |
| 400 for a copy over 25 MiB | The edited file would be too large. |
| 413 | The space quota is reached (see [6.10](#610-storage-limits-and-image-processing)). |

**Use as cover**: the copy of an image can also become the cover of the space. This is done from the **Cover image** card in the **Settings** tab of the space. The cover editor says *Saving creates a new copy and sets it as the cover. The original does not change.* Only the owner can set the cover (see [4.9](04-blogs.md#49-space-identity-title-subtitle-description-cover-and-favicon)).

## 6.8 Import images that posts already cite

Some images are cited in posts but are not in the library. This happens for spaces created before the library existed.

1. Open the **Media** tab of the space.
2. Click **Import from posts**. The message *Images from posts imported* confirms the import.

The import adds these images to the library. Their size shows as zero, and they have no uploader. Running the import again adds nothing new.

> **Note:** An imported image has no stored file in the library. You cannot edit it. You can still change its title, alt text, caption, warning and tags.

## 6.9 Delete images

You can delete an image only when no item uses it. The platform checks these items:

- A post, a post cover, a page, or a revision.
- A comment.
- A newsletter campaign.
- A legal document, branding text or site text.
- A profile or an avatar.
- The cover of the space.
- Any reference in a space that you do not own. A reference in any space blocks the deletion.

A used image shows the badge **In use**. Its **Delete** action is disabled, with the text *In use: remove the references first*.

### 6.9.1 Delete one image

1. Open the details panel of the image.
2. Click **Delete**.
3. Confirm in the dialog. The text reads *Delete this image? This cannot be undone.*

If the image is in use, the message *In use: remove it from the content first* appears. Remove the image from the posts, the pages or the other items first, then delete it. The message *Image deleted* confirms the deletion.

### 6.9.2 Delete several unused images

1. Select the images. Use **Select unused** to select all the unused images on the page, or select them one by one.
2. Click **Delete selected (N)**.
3. Confirm. The text reads *Delete N unused files? This cannot be undone.*

The platform deletes at most **100 images** in one request. Images in use are not deleted. The result line reads *N deleted, M not deleted.* Blocked files
are listed with the reason, **in use** or **not found**.

> **Warning:** A deletion removes the file from the storage. It cannot be undone.

> **Note:** The reference check looks for the address of the image as text inside the posts. An external address that contains the address of
> your image blocks the deletion. An address in a percent-encoded form is not found by the check.

## 6.10 Storage limits and image processing

**Space quota.** The platform administrator can set a maximum storage for each space. The total of the files of the space, including the
resized copies, must stay under this limit. When an upload would exceed it, the platform refuses the upload with the message
*The maximum storage for this blog has been exceeded (N MB).* If the administrator has not set a limit, there is no quota check.

**Responsive copies.** For PNG, JPEG and WebP files, the platform creates smaller WebP copies for readers, at 100 %, 75 %, 50 % and 25 % of the
stored size. A copy narrower than 320 px is not created. The copies count toward the space quota. Deleting an image also deletes its copies.
GIF files and animated images have no copies.

**Metadata.** Uploads without **Keep original** lose their metadata. The orientation of the image is applied to the pixels before the metadata is removed.

## 6.11 Bibliography: footnotes across your posts

> **Note:** Requires the `notes` module.

The bibliography collects the footnotes of your posts. A footnote is written once in a post (see [5.9](05-writing-posts.md#59-footnotes)).
The bibliography shows each distinct note once, with the posts that cite it.

Rules of the grouping:

- Notes with the same text are one entry. The comparison ignores upper and lower case and extra spaces.
- Each entry lists the **citations**: the posts that use the note. The label **Cited in** introduces the list.
- The entries are sorted by the recency of the first post that cites them, newest first.
- The bibliographic fields of the note are shown in the entry: author, title, publisher, year, page, ISBN, DOI (as a link) and the type.

The type labels are **Book**, **Article**, **Web** and **Author's note**.

### 6.11.1 The bibliography of a space

Open `/<space slug>/bibliografia` (the **Bibliography** item of the public menu of the space). Readers see the bibliography of the published posts of the space.

On this page:

- **Filter by type** lists **All · N** and one filter for each type that the space uses. Each filter shows the number of notes of that type.
- **Sort order** has **Citation order** (default) and **Most cited**.
- **Search and filters** lets readers search by text, year and month.
- The page shows 20 entries at a time, with pagination.

The page title and description read *N notes across N posts, deduplicated.*

### 6.11.2 Your bibliography across all spaces

Open `/dashboard/bibliografia`. It lists the notes of all your spaces, with the search, year and month filters and pagination of the other archives.
This list includes the notes of your drafts. A citation from a draft has no publication date until the post is published.

The page title reads **Bibliography**. Its subtitle reads *Every note across all your spaces' posts, deduplicated.* An empty list reads *No notes*.

## 6.12 Links: URLs cited in your posts

The link index collects the web addresses that appear in your posts, as links in the text. Each address is listed once, with the posts that cite it.

Rules of the grouping:

- Links are grouped by **site**: the host name of the address. For example, all links to `example.com` form one group.
- Inside the page, the groups with the most links come first.
- Each link shows its text and the posts that cite it.
- Images and footnote markers are not links in this index.

### 6.12.1 The links of a space

Open `/<space slug>/link` (the **Links** item of the public menu of the space). Readers see the links of the published posts.

On this page:

- **Site index** lists the sites of the space.
- Each site group lists its links. Each link shows its citations.
- **Search and filters** lets readers search by address, link text and post title, and filter by year and month.
- The page shows 20 links at a time, grouped by site, with pagination.

The subtitle reads *Every URL shared in the posts, grouped by site. Previews are fetched once by the server; your browser never contacts the third party.*

### 6.12.2 Your links across all spaces

Open `/dashboard/link`. It lists the links of all your spaces, grouped by site. The list includes the links of your drafts.
The subtitle reads *Every URL cited across all your spaces' posts, grouped by site.* An empty list reads *No links*.

## 6.13 Link previews

> **Note:** Requires the `link_preview` module.

A link preview is the card that shows the title and the image of a web page. The editor adds a card when you paste a single address
on a line by itself (see [5.4.2](05-writing-posts.md#542-link-preview-card)). The same data also appears on the public post page.

How the platform loads a preview:

- The platform fetches the page once for each address, on the server. Your browser and the readers' browsers do not contact the third party.
- The data comes from the Open Graph tags of the page. For YouTube, the platform uses the oEmbed data.
- The platform keeps a preview for one week. Then it checks the page again.
- A failed check (host unreachable, not an HTML page, no tags) is kept for 6 hours. This avoids repeated attempts to a host that does not answer.
- A live fetch times out after 8 seconds. It reads at most 3 MiB of HTML, and it does not follow redirects.
- The platform keeps the preview for an address for all the posts that cite it. Two posts with the same address make one request.

> **Note:** A preview shows the data of the external page at the time of the last check. A change on the external page appears after the cache expires.

## 6.14 Public media, bibliography and links pages

Readers browse the public lists of a space at these addresses:

| Page | Address | Content |
| --- | --- | --- |
| Media | `/<space slug>/media` | Images of the published posts. |
| Bibliography | `/<space slug>/bibliografia` | Footnotes of the published posts (see [6.11.1](#6111-the-bibliography-of-a-space)). |
| Links | `/<space slug>/link` | Links of the published posts (see [6.12.1](#6121-the-links-of-a-space)). |

Only published posts feed these pages. A post in draft or in review adds nothing to them.

The owner can turn each page off in the **Features** card of the space (see [4.12](04-blogs.md#412-features-and-comments-policy)). A page that is off answers *not found*.

On the bibliography, link and media pages, the search and filters are in a **Search and filters** section. The section opens by itself when a filter is active. The **View** switch of the media page stays outside the section.

### 6.14.1 Public media page

The page title is **Media**. The subtitle reads *N images cited across published posts. Every image carries its alt text; flagged images stay blurred until you choose to reveal them.*

- **View** chooses **Grid** (default) or **By post**. **By post** groups the images under the post that cites them.
- A sensitive image is blurred. The reader selects **Show sensitive image** to reveal it. The overlay shows the category of the warning.
- **Expand** opens an image at full size.
- The page shows *No images yet.* when no published post has an image.

> **Note:** The media page relies on the same warning as the post. An image that you mark as sensitive in the library is blurred here too.

### 6.14.2 Public bibliography and links pages

The filters and the search work as described in [6.11.1](#6111-the-bibliography-of-a-space) and [6.12.1](#6121-the-links-of-a-space).
The page shows *No results for the active filters.* when a filter returns no result.

## 6.15 Problems with media and references

| Message or symptom | Cause and fix |
| --- | --- |
| *The maximum storage for this blog has been exceeded (N MB).* | The space quota is reached. Delete unused images, or ask the platform administrator to raise the limit. |
| 413 on upload | The same cause as above. |
| *Image upload failed.* | The upload failed. Check the format (PNG, JPEG, WebP or GIF), the size (25 MiB at most) and the number of pixels (60 megapixels at most). Try again. |
| *In use: remove the references first* | An item uses the image. Find the item in **Used in** and remove the image from it. Then delete the image. |
| The bulk delete reports *N not deleted* | The selected images are in use or not found. The result lists the reason for each blocked file. |
| *The image cannot be loaded.* in the editor | The editor cannot read the image file. Insert the image again from the media library. |
| The image is not blurred in a post | Set the content warning on the image in the post (see [5.7](05-writing-posts.md#57-content-warnings-on-images-and-covers)). |
| A new footnote or link does not appear in the bibliography or links page | The post is not published. Readers see only published posts. |
| A link preview is missing or shows only the address | The page could not be read, or the last check failed. The platform retries after 6 hours. |

---

[Previous: 5. Writing posts](05-writing-posts.md) · [Index](../README.md) · [Next: 7. Pages, publications and wiki](07-pages-publications-wiki.md)
