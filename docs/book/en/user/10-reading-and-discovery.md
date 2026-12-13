# 10. Reading and discovery

This chapter explains how readers find content on Notturni and how they keep what they read. It covers
the home feed and its filters, the **Trending this week** list, tag pages, the search (the search
box, the results page, the search inside one space, and the results from other instances), the
directories of spaces and users, the interests that users choose, following spaces and users, the
personal fragments (text that a reader saves from a post), and the connection map.

The chapter describes what a reader sees. Writing posts is in [chapter 5](05-writing-posts.md).
Spaces and their visibility are in [chapter 4](04-blogs.md). Your profile and the interests you choose are
in [chapter 3](03-profile.md). Comments are in [chapter 8](08-comments-and-moderation.md). Solo mode, where
the root URL shows the owner's space instead of the platform home page, is in
[chapter 12](12-solo-personal-site.md).

> **Note:** Several features in this chapter belong to optional modules: `discovery`, `interests`,
> `fragments`, `graph`, `taxonomy` and `federation`. Each section says which module is required. An
> administrator can turn a module off. A feature that depends on a disabled module is not shown.

## Contents

- [10.1 The home page](#101-the-home-page)
- [10.2 Filter the feed](#102-filter-the-feed)
- [10.3 Trending this week](#103-trending-this-week)
- [10.4 Tag pages](#104-tag-pages)
- [10.5 Search with the search box](#105-search-with-the-search-box)
- [10.6 The search results page](#106-the-search-results-page)
- [10.7 Search inside one space](#107-search-inside-one-space)
- [10.8 Results from other instances](#108-results-from-other-instances)
- [10.9 Browse the spaces directory](#109-browse-the-spaces-directory)
- [10.10 Browse the users directory](#1010-browse-the-users-directory)
- [10.11 Interests](#1011-interests)
- [10.12 Follow spaces and users](#1012-follow-spaces-and-users)
- [10.13 The Following tab](#1013-the-following-tab)
- [10.14 Reads](#1014-reads)
- [10.15 Fragments: save a passage of a post](#1015-fragments-save-a-passage-of-a-post)
- [10.16 My fragments](#1016-my-fragments)
- [10.17 The connection map](#1017-the-connection-map)
- [10.18 The public map of a space](#1018-the-public-map-of-a-space)
- [10.19 Limits and rules](#1019-limits-and-rules)
- [10.20 Problems with reading and discovery](#1020-problems-with-reading-and-discovery)

<!-- SCREENSHOT: Home page of the platform showing the manifesto, the Trending this week list, the language chips, the feed of latest posts and the spaces directory in the sidebar -->
<!-- ![Home page with feed, trending tags and spaces directory](../../images/en/10-reading-and-discovery-1.png) -->

## 10.1 The home page

In platform mode, the home page is `/`. It shows these parts:

1. The manifesto text and the links **Start a blog** and **Browse blogs**. The text **Up to 5 blogs per
   account** appears under them.
2. **Trending this week**, a list of tags (see [10.3](#103-trending-this-week)).
3. The filter chips for language (see [10.2](#102-filter-the-feed)).
4. The feed, titled **Latest from all blogs**. It shows the newest published posts of all public spaces.
   The feed shows **Showing N** with the number of posts on the page.
5. A sidebar with the spaces directory (the six most recently active public spaces, with the link
   **All blogs →** to `/blogs`) and the platform newsletter signup (see [chapter 9](09-newsletter.md)).
6. The RSS link **RSS ↗** in the feed header. It points to `/feed.xml`.

The feed shows only posts that are published, not hidden, and whose publication time has passed. It shows
only posts of spaces that are public and not suspended, paused or in deletion. The feed shows spaces of
the kind **blog** only: wiki and documentation spaces are not in the feed. Their pages are in the search
results and in their own spaces.

The feed has no pagination. It shows the 20 most recent posts that match the current filters.

If no post matches, the page shows **No posts found.** when a filter is active, or **Nothing published
yet.** when the feed is empty.

If the root page shows a primary space instead of the feed (see [chapter 12](12-solo-personal-site.md)),
the feed described in this section is not shown.

## 10.2 Filter the feed

The home page has two kinds of filter. Both work with the address bar, so you can share a filtered page.

| Filter | Where | URL parameter | What it does |
| --- | --- | --- | --- |
| Tag | **Trending this week** pills, or a tag link in a post | `/?tag=<name>` | Shows the posts with that tag. The heading is **Posts tagged** followed by the tag. |
| Category | A category link (see [chapter 5](05-writing-posts.md)) | `/?category=<slug>` | Shows the posts of that category. The heading is **Posts in** followed by the category. Requires the `taxonomy` module. Without it, no post matches. |
| Language | The chips in the feed header | `/?locale=<code>` | Shows the posts in one language. The chip **All** removes the filter. |

Rules:

- Each filter is an exact match: a tag or category name must match exactly.
- A category is per space. Two spaces can each have a category with the same slug; the feed shows posts of
  both.
- The language chips list up to **5** languages. The list is ordered by the number of published posts in
  each language, the most used first.
- To remove a tag or category filter, click **Remove filter**, or open `/`.

## 10.3 Trending this week

The **Trending this week** list shows the tags of the posts published in the last **7 days**. The list shows
up to **8** tags. Each tag is a pill that links to `/?tag=<name>`.

The ordering is by the number of published posts with the tag in that period, the most used first. Equal
counts are ordered by the tag name. Only posts that are visible in the feed count.

## 10.4 Tag pages

Each tag has a page at `/tag/[tag]`, where `[tag]` is the tag name. The title is **Posts tagged** followed
by the tag name.

1. Open a tag from a post, from the **Trending this week** list, or type `/tag/<name>` in the address bar.
2. The page lists the posts with the tag, newest first, 20 per page.
3. Use **← Newer** and **Older →** to move between pages. The page number is shown as **Page N**.
4. If the tag has no post, the page shows **No posts with this tag.**
5. The link **All posts** returns to the feed.

The tag page searches all public spaces of the kind **blog**. It does not separate posts by space.

## 10.5 Search with the search box

The search box is in the site header. The search applies to posts of every kind of space (blog, wiki and
documentation).

How the search box works:

1. Type at least **2 characters**. Below 2 characters, the suggestion box shows **Type at least 2 characters.**
2. The search runs about 300 ms after the last key press.
3. The suggestion box shows up to **8** posts, under the heading **Suggestions**, with the count **N suggestions**.
4. Use the arrow keys **↑** and **↓** to move in the list, and **Enter** to open the selected post. Without a
   selection, **Enter** opens the full results page.
5. The text is limited to **100 characters**. Longer text is cut.
6. If the search is not available, the box shows **Search is not available. Try again.** When too many
   searches are made in a short time, it shows **Too many requests. Wait a moment and try again.**

The search matches the text in two fields of each post:

- the **title**, and
- the **body**, as it is stored (Markdown syntax is part of the text).

The match is not case sensitive, and it is a partial match: a word that is inside another word also matches.
The search does not look at tags, categories or the names of authors. It does not filter by the kind of space,
so wiki and documentation posts can appear in the results.

Results are listed newest first. The search does not rank by relevance.

Only posts that are visible in the feed can appear in the results. The same rules as in [10.1](#101-the-home-page) apply.

## 10.6 The search results page

The results page is `/search?q=<text>`. It opens when you press **Enter** without a selected suggestion, or
when you submit the search form.

The page shows:

- the title **Search** and the search field, with the placeholder **Search posts on Notturni…**,
- the count **N results for "\<text\>"**, or the range **Results X–Y for "\<text\>"** on pages after the first,
- the list of posts, 20 per page,
- the pager with **← Previous** and **Next →**, and the page number **Page N**,
- an empty state: **Type something to search.** when the text is empty, and **No results for "\<text\>".**
  when nothing matches,
- below the local results, the section **From other instances** (see [10.8](#108-results-from-other-instances)),
  when the search has a text.

The results page uses the same matching rules as the search box.

## 10.7 Search inside one space

Each space has its own search page at `/[blogSlug]/search?q=<text>`. Its title is **Search** followed by
the space name.

- The search looks only in that space.
- It searches the same two fields (title and body), and it returns the published posts of the space.
- The page is not indexed by search engines.
- The search field has the placeholder **Search this blog…**.
- The pager and the messages are the same as on the results page.

Search results in a space link to the posts of that space.

## 10.8 Results from other instances

> **Requires the `federation` module.** This module is off by default. An administrator enables it and links
> other instances.

The results page shows the section **From other instances** below the local results. It shows posts that
other linked instances publish.

- The section has the hint **Your search text is also sent to the linked instances.** Your search text
  leaves your instance.
- Each result shows the source (**Source: \<instance\>**) and the author (**by \<author\>**).
- If some instances do not answer, the section shows **Some instances did not answer: \<instances\>**.
- The button **Load more** loads the next page of the remote results. If the load fails, the section shows
  **Could not load more results.**


## 10.9 Browse the spaces directory

The spaces directory is at `/blogs`. Its title is **Blogs on Notturni** followed by the total count.

- The directory lists the public spaces that allow search engines to index them, and that are not suspended,
  paused or in deletion.
- The search box matches the slug, the title and the subtitle of the space.
- The locale filter matches the default language of the space.
- The order is by the last published post, the most recent first.
- Each card shows the number of posts, the number of followers, and the button **Follow**.
- The directory shows up to **100** spaces. The page has no pager.
- The text **No blogs match.** appears when the search finds nothing.

A space that is private, hidden from search engines, suspended or paused does not appear in the directory.

## 10.10 Browse the users directory

The users directory is at `/users`. It lists the people who chose to appear in the directory.

Rules:

- A user appears only when the user is active, and has the option to appear in the directory enabled in the
  profile (see [chapter 3](03-profile.md)).
- Readers (accounts that only read) and the super administrator do not appear.
- The search box matches the username, the display name and the bio.
- The language filter matches the native language of the user.
- The list shows up to **100** users. It is ordered by the date of registration, the newest first.
- Each card shows the number of followers and the button **Follow**.
- The text **No users match.** appears when the search finds nothing.

### 10.10.1 Filter by interest

> **Requires the `interests` module.** In solo mode the interests are not shown.

Each user card can show the interests of that user, as links. A link opens `/users?interest=<key>`. The page
then shows only the users with that interest, under the text **with interest** followed by the name of
the interest. Remove the filter to see all users.

## 10.11 Interests

> **Requires the `interests` module.** In solo mode the interests are not shown.

Interests are topics that the platform administrator defines. A user chooses them in the profile.

1. Open **Profile** (`/dashboard/profile`).
2. Find the interests field, which shows the counter **N interests of 5**.
3. Click an interest to select it. Click it again to remove it.
4. You can choose up to **5** interests. Selecting a sixth one is not possible.
5. Save the profile.

The chosen interests appear on your public profile and in the users directory. They are the filter for the
users directory (see [10.10.1](#10101-filter-by-interest)).

The list of interests is set by the platform administrator. The administrator can have up to **200** interests.

## 10.12 Follow spaces and users

You can follow a space or a user. Following keeps a list of the spaces and users you choose, and it feeds the
**Following** tab (see [10.13](#1013-the-following-tab)).

To follow a space, click **Follow** on the space card in the spaces directory, or on the space page. The
button shows **Following** while you follow the space. Click it again to stop following.

To follow a user, click **Follow** on the user card in the users directory. On the public profile of the user,
the button is **Follow**, and it changes to **Unfollow** when you follow the user.

Other rules:

- Following requires sign-in.
- A user who keeps the follow lists private does not show them to others. The button still shows your own follow state.
- The follower counts appear on the cards and on the profile pages.

> **Note:** The follow feature is part of the `discovery` module. If the module is off, the **Follow** buttons
> and the **Following** tab are not shown.

## 10.13 The Following tab

The home page has two tabs: the default tab (**Latest from all blogs**) and **Following**. The **Following**
tab is at `/?tab=following`.

- The tab shows the posts of the spaces you follow, and the posts of the users you follow, when those posts are
  signed with the username of that user.
- A post signed with a pen name (alias) does not appear under the following of the user. The feed does not
  reveal the author of such a post to the followers.
- If you are not signed in, the tab shows **Sign in to see who you follow** with the button **Sign in**.
- If you follow nobody, the tab shows **You don't follow anyone yet**, with the button **Browse blogs**.

## 10.14 Reads

A post page records a read when the page is opened. The record is sent in the background with the browser
beacon. The record does not use cookies. The system counts a repeated read from the same IP address and post
only once in a 6-hour window.

The owner and the writers of a space see the number of reads per day in the **Overview** tab of the space
(see [chapter 4](04-blogs.md)).

## 10.15 Fragments: save a passage of a post

> **Requires the `fragments` module.** Fragments do not exist in solo mode. In solo mode the save option is not
> shown.

A fragment is a passage of a post that you select and save. You can see your saved passages again when you
read the post. Fragments are always private: only you can see them.

To save a fragment:

1. Open a published post.
2. Select the text you want to save with the mouse or the touch screen.
3. A small menu appears next to the selection. It has these actions:
   - **Save fragment**,
   - **Copy link**, which copies the address of the post,
   - **Quote**, which copies the selected text, the author and the address of the post.
4. To save the fragment, click **Save fragment**. The button shows **Saving…** while the request runs.
5. The message **Fragment saved to your shelf** confirms the save. The text is highlighted in the post the next
   time you open it.

If you are not signed in, the menu shows **Sign in to save fragments** instead of the save action.

Rules for a fragment:

- A fragment cannot be empty. Spaces at the start and the end, and repeated spaces between words, are removed.
- A fragment cannot be longer than **15%** of the text of the post. The limit is measured in characters of the
  post as stored. A selection that is longer than 15% cannot be saved.
- A post with very few characters still accepts one character.
- A passage that you save again on the same post is not duplicated. The system returns the fragment that you
  already saved.
- You can save fragments only on published, visible posts, and only on posts you are allowed to read.

When the text of a fragment cannot be saved, the menu shows **Couldn't save the fragment.** The message
**Couldn't remove the fragment.** appears when the removal fails.

To remove a fragment from a post:

1. Select the highlighted text in the post.
2. Click **Remove fragment**, or **Remove**.
3. The highlight disappears. The removal is final.

Fragments of a post are listed in the line **Your fragments here**, with the count **N saved from this post**. Click
**open shelf** to open your shelf (see [10.16](#1016-my-fragments)).

> **Note:** Fragments have no visibility setting. No page shows a fragment to anyone but the user who saved it.

## 10.16 My fragments

The shelf of your fragments is at `/dashboard/frammenti`. Its title is **Fragments**.

- The summary line shows **N saved · N authors**.
- Use the groups **All**, **By post** and **By author** to organise the list.
- Each fragment shows its text, the title of the post and the author.
- **Open in post** opens the post at the fragment.
- Click **Remove fragment** to delete a fragment. The message **Couldn't remove the fragment.** appears when the
  removal fails.
- The empty state says: **No fragments yet** and describes how to save a passage. The button **Browse the feed**
  opens the home page.

<!-- SCREENSHOT: Fragments shelf at /dashboard/frammenti with the group selector All, By post and By author, and one fragment card showing Open in post and the Private visibility label -->
<!-- ![Fragments shelf with groups and visibility controls](../../images/en/10-reading-and-discovery-2.png) -->

The fragments you saved are part of your personal data. The data export includes them, and the deletion of
your account removes them. See [chapter 11](11-privacy-and-data.md).

## 10.17 The connection map

> **Requires the `graph` module.** The map is available to signed-in users.

The connection map is a graph of the content you publish. It has these kinds of nodes:

- **Space** (blog),
- **Post**,
- **Tag**,
- **Category**.

It has links between the nodes, and links between posts that cite each other. A post that uses an image with tags is also linked to each of those tags. These links belong to the **Tags** layer. The map title is **Connection map**.

Open the map from the dashboard at `/dashboard/mappa`. Use the controls:

| Control | Options | What it does |
| --- | --- | --- |
| View | **Map**, **List** | **Map** shows the graph. **List** shows the same data as text. |
| Layers | **Spaces**, **Tags**, **Categories**, **Links between posts** | Shows or hides each kind of node and link. |
| Space | **All spaces** or one space | Shows only the content of one space. |
| Search | **Search the map** | Finds the nodes by name. The count shows **N results**. |
| Drafts | **Include drafts and unpublished pages** | Adds unpublished posts and pages to the map. |
| Connected only | **Only posts connected to something** | Hides the posts that have no link. |
| Scope | **Whole platform (public content only)** | Shows the public content of the whole platform. Only administrators can use this scope. |

Click a node to see its connections. The panel shows **Connections (N)**, with the lines **links to** (the node
links to) and **cited by** (the node is linked from). The panel also has the buttons **Open**, **Edit** and **Manage**. A node with no connection shows **Not connected to any other visible item.**

The map shows the most recent posts up to a limit of **300** posts. If there are more, the message **Showing the N
most recent posts: narrow with the filters to see the rest.** appears. Narrow the map with the filters to see the
other posts. The limit is **800** posts at most.

If no content can be mapped, the page shows **Nothing to map**.

For accessibility, the map has a text summary: **Connection graph: N nodes and N connections.** Use the **List** view
to read the same data as text.

## 10.18 The public map of a space

> **Requires the `graph` module.**

Each space has a public map at `/[blogSlug]/mappa`. The map has the title **Connection map** and the line **N items ·
N connections**.

- The public map shows only the published content of the space. Drafts and unpublished pages are not shown.
- It shows the nodes **Space**, **Post**, **Tag** and **Category**, with the same meaning as on the dashboard map.
- Click **Open** to go to the post or the tag.
- The public map shows up to **300** posts. The map is empty when the space has no content to map, and the page
  shows **Nothing to map yet.**

## 10.19 Limits and rules

| Item | Rule |
| --- | --- |
| Home feed | 20 posts. No pagination. |
| Feed languages | Up to 5 languages in the language chips. |
| Trending tags | Tags of the last 7 days. Up to 8 tags. |
| Tag page | 20 posts per page. |
| Search text | At least 2 characters. Up to 100 characters in the search box. The search API accepts up to 200 characters. |
| Search suggestions | Up to 8 posts. |
| Search results page | 20 posts per page. |
| Search matching | Partial, case-insensitive match in the title and the body. Newest first. |
| Spaces directory | Up to 100 spaces. |
| Users directory | Up to 100 users. |
| Interests per user | Up to 5. |
| Platform interests | Up to 200. |
| Fragment | 1 to 15% of the post text. Duplicate passages are not saved twice. |
| Reads | One count per visitor address every 6 hours per post. |
| Connection map | 300 posts by default, 800 at most. |

## 10.20 Problems with reading and discovery

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| A post is missing from the feed | The post is not published yet, is hidden, is scheduled for later, or belongs to a space that is private, suspended or paused | Check the status of the post and of the space. |
| A wiki or documentation page is not in the feed | The feed shows spaces of the kind **blog** only | Search for the page, or open its space. |
| The category filter shows nothing | The `taxonomy` module is off, or no post has that category | Check the category name, and check that the module is on. |
| **No posts with this tag.** | The tag has no visible post | Check the spelling of the tag. |
| *Type at least 2 characters.* | The search text is too short | Type at least 2 characters. |
| *Too many requests.* | Too many searches in a short time | Wait a moment and search again. |
| The search does not find a word that is in a post | The word is not in the title or the body, or it is in a tag | Search for a word from the title or the text. |
| Search results from other instances do not load | The other instance did not answer | Click **Load more** again later. |
| The **Following** tab shows nothing | You follow nobody, or the posts are signed with an alias | Follow a space or a user, see [10.12](#1012-follow-spaces-and-users). |
| The **Save fragment** action is missing | The `fragments` module is off, you are in solo mode, or you are not signed in | Sign in. In solo mode fragments are not available. |
| *Sign in to save fragments* | You are not signed in | Sign in and select the text again. |
| *Couldn't save the fragment.* | The selection is longer than 15% of the post, or the network failed | Select a shorter passage and try again. |
| The map says **Nothing to map** | The content has no tags, categories or links, or the filters hide it | Clear the filters, or publish posts with tags or links. |
| The map does not show a draft | **Include drafts and unpublished pages** is off | Turn the option on in the dashboard map. |
| The interests are missing from the users directory | The `interests` module is off, or you are in solo mode | Ask the administrator. |

---

[Previous: 9. Newsletter](09-newsletter.md) · [Index](../README.md) · [Next: 11. Privacy and data](11-privacy-and-data.md)
