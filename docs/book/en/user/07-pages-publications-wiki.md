# 7. Pages, publications and wiki

This chapter covers the parts of a space that are organised around posts rather than around a
single post: static pages, publications (ordered series of posts), wiki and docs spaces, the
notes library, and the Git backup. Writing a post is in [chapter 5](05-writing-posts.md).
Images and references are in [chapter 6](06-media-and-references.md). Comments are in
[chapter 8](08-comments-and-moderation.md).

Each part is a module or an optional feature. If a tab or feature is missing for you, check
with the space owner: the interface does not show it, and the availability depends on the
platform and on the space.

## Who can use what

The space dashboard shows a different set of tabs for each role. The rules come from the
dashboard code (`frontend/src/app/dashboard/blogs/[slug]/page.tsx`):

| Role | Tabs in the space dashboard |
| --- | --- |
| Owner | All tabs, including **Git sync** and **Settings** |
| Author and co-author | Overview, Posts, Outline, Pages, Publications, Notes, Media, Newsletter |
| Reviewer | Overview, Posts, Outline |
| Moderator | Overview, Comments |

The **Content** → **Outline** tab appears in wiki and docs spaces, and in blog spaces with the **Integrated wiki** on. Git sync is owner only: the dashboard
does not show it to other roles, and the API rejects requests from them.

## Static pages

A static page is a standalone page of a space, such as *About* or *Contact*. It has its own
address and is not part of the post list. Pages are written with the same editor as posts.

### Enable pages

Pages are a module (`pages`). The Pages tab shows the message *"Static pages are not active
for this space: you can enable them from the Settings tab."* To turn them on, the owner opens
**Settings** and enables the feature there. When pages are off, the Pages tab shows that
message and no list.

### Manage pages

Open the **Content** → **Pages** tab of the space dashboard. The tab appears once the owner turns on the static pages in **Settings**. The list shows each page with its status
(**Published** or **Draft**), a **View** action for published pages, and a **Publish** action
for drafts. Use **New page** to create one.

When the list is empty, the tab shows *"No pages."*

### Address of a page

A published page is served at:

```text
https://<host>/<space-slug>/pagina/<page-slug>
```

In solo mode, the pages of the primary space are served at the domain root, without the space
slug:

```text
https://<host>/pagina/<page-slug>
```

If you open the old form `https://<host>/<primary-space-slug>/pagina/<page-slug>` in solo mode, the
platform redirects it to the root form (HTTP 308).

The page slug comes from the title when you create the page. You can change it before publishing.
Links to the old address stop working after you change the slug: the platform does not redirect
them.

### Subpages and the parent field

In a wiki or docs space, a page can have a **Parent page** (the field *Parent page*, with the
value *None (top level)* when the page has no parent). Parents give the page tree and the
outline. In a blog space, the parent field is not shown, and pages are a flat list.

## Publications

A publication collects posts as **chapters** under one address, in reading order. Use it for
a series, a course or a book written in parts.

### Create a publication

Open the **Publications** tab of the space dashboard and choose **New publication**. Fill in:

- **Title**
- **URL name**: lowercase letters, digits and hyphens only. The address is
  `/<space-slug>/pub/<name>`.
- **Description** (optional)

The list of publications shows, for each one, the number of published chapters (*"X of Y
chapters published"*). When there are no publications, the tab shows *"No publications"*.

The public list of all publications of a space is at `/<space-slug>/pub`. It shows only
publications that have published chapters.

### Assign posts as chapters

A publication does not gain chapters from the dashboard tab. To add a post, open the post in
the editor and choose the publication in the right-hand rail (field **Publication**). A post
belongs to at most one publication. Posts without a publication are not shown in any series.

The Publications tab shows *"No chapters yet: assign a post to this publication from the
editor."* when a publication has no posts.

### Chapter order

The chapter order works in two ways:

- **Without a saved order**, chapters follow the publication date, oldest first.
- **With a saved order**, chapters follow the order you save. Drag a chapter, or use
  **Move up** and **Move down** (the arrows), then choose **Save order**. The tab confirms with
  *"Order saved"*.

The order hint in the interface says: *"Without an explicit order, chapters follow the
publication date, oldest first."*

Each chapter shows its reading time (*"X min"*). Drafts are not published, so they do not appear
in the public chapter list. The public page shows the index of the publication and the chapters in order, with
**Previous** and **Next** links between them.

### Edit and delete a publication

Use **Edit publication** to change the title, the URL name or the description. To delete a
publication, type its URL name in the confirmation dialog. The posts stay in the space; they
only lose their publication.

## Wiki and docs spaces

A space can be a **wiki** or a **docs** space instead of a blog. In these spaces the content is
organised as a tree of pages, with an outline, a revision history and links between pages.

Wiki and docs spaces are **experimental**. The platform offers them only when the installation
enables them with `NOCT_EXPERIMENTAL_FEATURES` (values `wiki` and/or `docs`, see
[configuration](../../../CONFIGURATION.md)). When the flag is off, you cannot create these
spaces, and the interface does not offer them. The rest of this section assumes the flag is on.

### Outline

The **Content** → **Outline** tab shows the page tree. Use it to arrange pages:

- **Move up** and **Move down** change the order among siblings.
- **Make a subpage of the previous one** nests a page under the page above it.
- **Move out one level** moves a page up one level in the tree.

Changes are not applied at once. Choose **Save outline** to apply them; **Discard changes**
restores the saved tree. The tab confirms with *"Outline saved"*. When there are no pages, it
shows *"No pages"* and asks you to create the first page.

A page and its translations are **one entry** of the outline. The language codes next to the title (for
example `IT` `EN`) open each translation. When you move a page, its translations move with it: each
translation goes under the translation of the new parent in the same language. A new translation takes the
place of its page. On the public site the index shows each page in the language of the page you are reading;
a page without that translation appears in the main language of the space.

### Revisions and history

Each save of a page creates a revision. The **History** panel of a page lists the revisions
with the current one marked as *current*. To return to an older text, choose **Restore this
version**. A restore creates a new revision: earlier revisions stay in the history.

If the history cannot be loaded, the panel shows *"Could not load the history."* If there are
no revisions, it shows *"No revisions."*

The history shows the edit note of each revision. The edit note is optional: when you leave it
empty, the revision has no note. Select a revision to see the differences from the previous one.

### Links between pages

Pages in a wiki can link to each other. A published wiki page shows the list **Pages linking here**
when at least one other page links to it, so you can see where a topic is used. The list is part
of the public page; readers see it too.

### Who sees the history

The owner, authors, co-authors and reviewers can see the history. A reviewer can read and
compare revisions, but does not see **Restore this version**: a restore is an edit. In a private
diary only the owner sees it.

Readers see the history only if the owner turns on **Settings → Features → Public history of the wiki
pages** (off by default). Then a published page shows the **History** link, which opens
`/{space}/cronologia/{page}`: the list of revisions, with who saved each one and the differences. Readers
cannot restore anything. Drafts and scheduled pages keep their history for the writers. Turn it on only if
the older texts can be public: a revision keeps also what you later removed from the page.

### Versions of the documentation

In a wiki or docs space, the **Content** → **Outline** tab has a **Documentation versions** section. A version (for example
`v1`, *Version 1*) is a read-only copy of the pages published at that moment, with their translations and
their place in the tree. The current pages keep changing; the version does not.

- **Create version**: choose a slug (1-40 characters among `a-z`, `0-9`, dot, hyphen and underscore) and a label.
  Only published pages enter the version. A space can have up to 20 versions.
- **Rename** changes the label. **Delete** asks you to type the slug, then removes the version and its pages.

Readers open the versions at `/{space}/versioni`, or with the **Version** selector above the index of every
page. A page of a version shows a notice with a link to the current version. Links `[[page]]` stay inside the
version. Pages of a version are not indexed by search engines. Images are not copied: if you delete a file
from the media, old versions lose it too.


### Publishing

In a wiki or docs space, publishing a page makes it visible on the public site, as for a post.
The visibility rules of the space (see [chapter 4](04-blogs.md)) still apply.

## Integrated wiki in a blog space

A blog space can have a wiki next to its articles and publications. Wiki pages have the tree
outline, the revision history and `[[page]]` links, as in a wiki space.

The integrated wiki is also **experimental**: it needs the value `wiki` in `NOCT_EXPERIMENTAL_FEATURES`.

### Turn on the wiki

The owner opens **Settings** → features and turns on **Integrated wiki**. The **Content** → **Outline** tab
appears in the dashboard, and the **Wiki** entry appears in the public menu of the space.

To turn it off, first convert the wiki pages to articles or delete them: while pages exist, the
platform rejects the change.

### Article or wiki page

In the editor, the **Content type** field has two values:

| Type | Where it is shown |
| --- | --- |
| **Article** | Home, feed, archive and RSS. It can be a chapter of a publication. |
| **Wiki page** | The wiki index, with revision history. Not on the home, in the feed or in RSS, and it cannot be a chapter. |

You can change the type of saved content: the conversion applies to the content and to all its
translations. In the **Content** → **Outline** tab, **+ New wiki page** opens the editor with the type already set.

Articles can use `[[page]]` links to wiki pages. The linked page lists the article under **Pages linking here**.

### Address of the wiki

The public index is at `https://<host>/<space-slug>/wiki` (in solo mode, `https://<host>/wiki`).
A wiki page has the same address as a post and uses the wiki layout (tree and breadcrumbs). The
slug `wiki` is reserved: you cannot use it for a post.

### Members-only spaces

In a **Members only** space, visitors who are not signed in see the page *"Members-only content"*
instead of the index, the home and the posts. The page shows **Sign in** and, when the instance
accepts new accounts, **Sign up**.

## Notes library

Notes are the library of footnotes of a space. Each footnote you add in a post is a note. The
library lets you reuse them, and it is the place to clean up duplicates. Footnotes themselves
are described in [chapter 5](05-writing-posts.md).

Open the **Notes** tab of the space dashboard. Module: `notes`.

- **New note**: add a note by hand. Fill in **Text**, **Kind** and, optionally, **URL / DOI**.
- **Search**: the field *Search notes…* filters the list.
- **Filter**: **All**, **Unused** (not cited in any post, shown as *"Not cited in any post"*) and
  **Duplicates?** (notes flagged as *possible duplicate*).
- The table shows the **Note**, **Kind**, **Used** and **Updated** columns.

### Merge duplicates

A note flagged as a possible duplicate offers **Merge into …**, with the choices **this one**
and **the other**. The merge keeps the target note and deletes the other one. Every footnote that
cited the deleted note now cites the kept note, and shows the text of the kept note. When the
merge is done, the interface shows *"Notes merged"*.

### BibTeX import and export

- **Export BibTeX** downloads the notes of the space as BibTeX entries.
- **Import BibTeX** opens a box where you paste entries (`@book`, `@article`, `@misc` and
  others). The title, author, year and URL or DOI fields are read. Entries that already exist
  are skipped. The result says how many notes were imported, or *"No new notes"*.

The public bibliography of a space is described in [chapter 6](06-media-and-references.md).

## Git sync (owner only)

Git sync exports the published texts of a space as Markdown files to a branch of a Git
repository. It keeps a copy of your texts outside the platform. The module is `git_sync`.

The interface says that the sync is **export only**: changes made by hand in the repository do
not come back to the platform, and the next export overwrites them.

### Connect a repository

Open the **Git sync** tab (owner only) and fill in **Settings**:

- **Repository address**. Use `https://` without credentials, or an SSH address
  (`git@host:user/repo.git` or `ssh://git@host/user/repo.git`).
- **Branch**: the default is `notturni-backup`. It cannot be the default branch of the
  repository.
- **Access**: choose one method.
  - **Personal token (HTTPS)**: a token with write access to this repository only. Add a
    **Username** if the provider needs one (default `git`). The token is stored; when it is
    already set, leave the field empty to keep it.
  - **SSH deploy key**: the platform generates a key on save and shows the public half in
    **Public deploy key**. Add it to the repository as a deploy key with write access, then copy
    it with **Copy**. **Generate a new key** replaces it. The platform also records the host key
    of the provider. You can enter an **Expected host fingerprint** (`SHA256:…`): the sync is
    rejected when the fingerprint does not match.
- **Include drafts too**: off by default. When on, drafts and posts in review are exported as
  well.
- **Sync enabled**.

Choose **Save**. The tab confirms with *"Settings saved"*.

### Run and read the status

**Sync now** starts an export and shows *"Sync started"*. The **Status** box shows the last
result:

| Status | Meaning |
| --- | --- |
| Running… | An export is in progress |
| Pushed | Files were sent to the repository |
| Nothing new | No text changed since the last export |
| Error | The export failed; the box shows the error |

The box also shows the last run, the number of pages exported and the last commit. *Never run*
means no export has started yet.

### Remove the sync

**Remove sync** deletes the stored token and the configuration in the platform. It does not
touch the repository: files already pushed stay there. Type the space slug to confirm.

### Privacy

The destination repository is a service you choose. The texts sent to it leave the platform,
and what happens to them there is your responsibility. Deleting content or your account on the
platform does not delete it from the remote repository. Remove the files from the repository
yourself if you need them gone.

## Problems

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| The Pages tab says pages are not active | The **pages** feature is off for the space | Owner: enable it in **Settings** |
| Publication page is empty | No chapter is published, or chapters are drafts | Publish at least one chapter |
| Outline changes are lost | **Save outline** was not chosen | Choose **Save outline** before leaving the tab |
| No **Content** → **Outline** tab | The space is a blog without the **Integrated wiki** | Owner: turn on **Integrated wiki** in **Settings** (experimental feature) |
| The integrated wiki does not turn off | The space still has wiki pages | Convert the pages to articles or delete them, then retry |
| A wiki page is not in the feed | Wiki pages are not articles | Change the **Content type** to **Article** |
| Git sync shows *Error* | Wrong address, token without write access, or a host key mismatch | Check the address, the token scope or the expected fingerprint, then choose **Sync now** |
| A footnote shows another text after a merge | The footnote now cites the kept note | Check which note you kept in the merge |

---

[Previous: 6. Media and references](06-media-and-references.md) · [Index](../README.md) · [Next: 8. Comments and moderation](08-comments-and-moderation.md)
