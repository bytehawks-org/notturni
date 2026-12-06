# 13. FAQ and troubleshooting

This chapter answers the questions that users ask most often. Each answer is short and points to the chapter
that describes the feature in full. The last part lists the messages and symptoms that users report, with the
cause and the action to take.

Use the table of contents to find your topic. The chapters of this manual are:
[1](01-introduction.md) introduction, [2](02-account.md) account, [3](03-profile.md) profile,
[4](04-blogs.md) spaces, [5](05-writing-posts.md) writing posts, [6](06-media-and-references.md) media and references,
[7](07-pages-publications-wiki.md) pages, publications and wiki, [8](08-comments-and-moderation.md) comments and moderation,
[9](09-newsletter.md) newsletter, [10](10-reading-and-discovery.md) reading and discovery,
[11](11-privacy-and-data.md) privacy and data, and [12](12-solo-personal-site.md) solo personal site.

> **Tip:** Sign-in uses your email address, not your username. Use the email address of your account in the **Email** field of
> the sign-in page.

## Contents

- [13.1 Account and sign-in](#131-account-and-sign-in)
- [13.2 Two-factor authentication](#132-two-factor-authentication)
- [13.3 Profile](#133-profile)
- [13.4 Spaces](#134-spaces)
- [13.5 Writing and publishing posts](#135-writing-and-publishing-posts)
- [13.6 Images, media and references](#136-images-media-and-references)
- [13.7 Pages, publications and wiki](#137-pages-publications-and-wiki)
- [13.8 Comments and reports](#138-comments-and-reports)
- [13.9 Newsletter](#139-newsletter)
- [13.10 Reading, search and discovery](#1310-reading-search-and-discovery)
- [13.11 Fragments and the connection map](#1311-fragments-and-the-connection-map)
- [13.12 Privacy and your data](#1312-privacy-and-your-data)
- [13.13 Solo mode](#1313-solo-mode)
- [13.14 Limits at a glance](#1314-limits-at-a-glance)
- [13.15 Troubleshooting by message](#1315-troubleshooting-by-message)
- [13.16 Troubleshooting by symptom](#1316-troubleshooting-by-symptom)
- [13.17 What to send to the administrator](#1317-what-to-send-to-the-administrator)

<!-- SCREENSHOT: Sign-in page at /login with the Email and Password fields and the Continue button -->
<!-- ![Sign-in page](../../images/en/13-faq-1.png) -->

## 13.1 Account and sign-in

**How do I create an account?**
Open `/register` and follow the steps in [2.1](02-account.md#21-create-an-account). In solo mode, the first account is the owner
and public registration then closes (see [12.1](12-solo-personal-site.md#121-the-owner-and-the-first-account)).

**Can I sign in with my username?**
No. Sign-in uses your email address and your password. The username works in your profile address and in mentions (see
[2.2](02-account.md#22-sign-in)).

**I forgot my password. What do I do?**
Open `/forgot-password`, enter your email address and follow the steps in [2.4](02-account.md#24-forgot-your-password).

**I entered the wrong password too many times. Can I still sign in?**
Wait for the limit to reset. The platform limits the attempts by IP address and by email address. The response shows the
time to wait. See [2.2.2](02-account.md#222-errors-and-limits).

**Can I change my password?**
Yes. Open the security settings and follow [2.5](02-account.md#25-change-your-password).

**I signed in with a provider and I have no password. How do I get one?**
Use the forgot-password page to set a password for your account. See [2.4](02-account.md#24-forgot-your-password).

**How do I sign out of all my devices?**
Open the session list and revoke the sessions you do not use. See [2.7](02-account.md#27-sessions-and-signing-out).

**How do I create an API token?**
Open `/dashboard/token`. The steps and the rules are in [2.8](02-account.md#28-api-tokens).

## 13.2 Two-factor authentication

**Can I use a code by email instead of an authenticator app?**
Yes. Both methods are described in [2.6](02-account.md#26-two-factor-authentication). The code by email is a second method.

**I lost my authenticator app. What now?**
Sign in with the method that still works, or ask the administrator to reset the second step. The administrator tasks are in the
Administrator Manual.

**Can I turn two-factor authentication off?**
Yes, from the security settings. The platform asks for a code first. See [2.6.3](02-account.md#263-turn-off-two-factor-authentication).

## 13.3 Profile

**How often can I change my username?**
Once every **5 days**. The profile shows the date of the next change. See [3.2](03-profile.md#32-username).

**What is the difference between my username and my public alias?**
The username is your unique address (`/u/<username>`, `@username`) and your sign-in does not use it. The public alias is the name
that readers see on your posts and profile. See [3.5](03-profile.md#35-sign-your-posts-as).

**How do I change the email address of my account?**
Use the **Email** section of the profile. Each address change needs a code sent to the old address and then to the new address.
See [3.10](03-profile.md#310-email-address).

**Who can see my profile?**
Everyone can open your public profile at `/u/<username>`. Your profile appears in the user directory when **Listed in the user
directory** is on. See [3.14](03-profile.md#314-your-public-profile) and [3.15](03-profile.md#315-the-user-directory).

**How many interests can I choose?**
Up to **5**, in the platform mode. The interests are not shown in solo mode. See [10.11](10-reading-and-discovery.md#1011-interests).

**What is the verification seal?**
A mark that shows a verification tier on your profile. The rules and the steps are in [3.11](03-profile.md#311-verification-seal-and-custom-domain).

**Can I use my own domain as my handle?**
Yes, when the domain is verified with a DNS record. The steps are in [3.11](03-profile.md#311-verification-seal-and-custom-domain).

## 13.4 Spaces

**How many spaces can I have?**
Up to **5** by default. The administrator can change the limit. In solo mode, the primary space does not count. See
[4.1](04-blogs.md#41-create-a-space) and [4.13](04-blogs.md#413-the-primary-space-solo-mode-only).

**What are the rules for a space name?**
The slug has 4 to 63 characters in platform mode, with lowercase letters, digits and single hyphens. Reserved names are refused.
See [4.2](04-blogs.md#42-name-and-address-rules).

**Can I change the address (slug) of my space?**
The address of a space is set when you create it. See [4.2](04-blogs.md#42-name-and-address-rules) for the rules.

**Who can write posts in my space?**
The owner, the co-authors and the authors. A reviewer approves posts, and a mediator moderates comments. See
[4.8](04-blogs.md#48-roles-and-what-they-can-do).

**How do I invite a collaborator?**
Open the **Collaborators** tab, enter the username or the email address, and choose the role. See
[4.7](04-blogs.md#47-collaborators-and-invitations).

**How do I delete a space?**
Open the danger zone in the settings of the space. See [4.11](04-blogs.md#411-danger-zone). The primary space of a solo site cannot be deleted. See [4.13](04-blogs.md#413-the-primary-space-solo-mode-only).

**Why can I not see the **Settings** tab?**
Only the owner changes the settings, the appearance and the members. See [4.8](04-blogs.md#48-roles-and-what-they-can-do).

## 13.5 Writing and publishing posts

**What are the statuses of a post?**
Draft, in review, published and scheduled. See [5.15](05-writing-posts.md#515-status-draft-in-review-published-scheduled).

**How many tags can a post have?**
Up to **5** tags. A tag has at most 30 characters, with lowercase letters, digits and single hyphens. A post with more tags is refused
with an error, and the tags are not cut silently. See [5.11](05-writing-posts.md#511-tags-and-hashtags).

**How do I schedule a post?**
Set a publication date and time in the publication section of the editor. The post goes online at that time. See
[5.13](05-writing-posts.md#513-publication) and [5.15](05-writing-posts.md#515-status-draft-in-review-published-scheduled).

**Can I write the same post in two languages?**
Yes. Add a translation to the post. See [5.17](05-writing-posts.md#517-translations).

**Can I restore a previous version of a post?**
The editor keeps revisions of the post. Open the revisions panel to see them. See [5.16](05-writing-posts.md#516-saving).

**How do I delete a post?**
Open the post in the posts list, and use the delete action. See [5.19](05-writing-posts.md#519-delete-a-post).

**My post is not visible to readers. Why?**
Check the status. A draft, a post in review or a scheduled post is not visible. A hidden post is not visible in the feed or in
the search. See [5.15](05-writing-posts.md#515-status-draft-in-review-published-scheduled).

## 13.6 Images, media and references

**How do I add an image to a post?**
Use the image button in the editor or drop the file in the editor. See [5.5](05-writing-posts.md#55-images).

**Can I crop or rotate an image after upload?**
Yes. Open the image in the media library and use the image editor. See [6.7](06-media-and-references.md#67-edit-an-image-rotate-flip-and-crop).

**What is the alt text and why is it required?**
The alt text describes the image for people who cannot see it. Write it for every image. See [6.4](06-media-and-references.md#64-image-details-title-alt-text-caption-and-warning).

**How do I mark a sensitive image?**
Use the content warning option on the image. Readers see the image blurred until they reveal it. See
[5.7](05-writing-posts.md#57-content-warnings-on-images-and-covers).

**Can I delete an image that a post uses?**
Check the usage first. The media library shows where an image is used. See [6.9](06-media-and-references.md#69-delete-images).

**What are the storage limits?**
The space has a storage limit set by the administrator. See [6.10](06-media-and-references.md#610-storage-limits-and-image-processing).

**Where are my footnotes and references?**
The bibliography collects the footnotes of your posts. See [6.11](06-media-and-references.md#611-bibliography-footnotes-across-your-posts).

## 13.7 Pages, publications and wiki

**What is the difference between a page and a post?**
A page is a static page of the space, for example an About page. A post is a dated piece of writing. See
[7.1](07-pages-publications-wiki.md#static-pages).

**What is a publication?**
A publication groups posts or pages as one document, for example a book or a report. See
[7.2](07-pages-publications-wiki.md#publications).

**Can I edit a wiki page?**
If you are an author or a co-author of a wiki or documentation space, yes. See [7.3](07-pages-publications-wiki.md#wiki-and-docs-spaces).

**Can I connect my Git repository to a space?**
Yes, for the owner of the space. See [7.4](07-pages-publications-wiki.md#git-sync-owner-only).

## 13.8 Comments and reports

**Can readers comment without an account?**
Yes, when the policy of the post allows anonymous comments. See [8.1](08-comments-and-moderation.md#81-comment-policies).

**Why does my comment not appear?**
The comment waits in the moderation queue. Anonymous comments and comments under a policy that needs approval wait for the owner. See
[8.4](08-comments-and-moderation.md#84-moderation-queue).

**How do I report a comment or a post?**
Use the report action. You can report once for the same content. See [8.3](08-comments-and-moderation.md#83-reporting).

**How do I block an author?**
Use the block action on the author in the moderation area of your space. See [8.5](08-comments-and-moderation.md#85-blocking-an-author).

## 13.9 Newsletter

**Why did I not receive the confirmation email?**
Check the spam folder. Subscribe again if the email is not there. The signup form accepts at most three requests for the same address in one hour.
See [9.2](09-newsletter.md#92-subscribe-to-a-space-newsletter).

**The confirmation link says the link is expired. What now?**
A confirmation link is valid for 48 hours. Subscribe again to get a new link. See [9.3](09-newsletter.md#93-confirm-the-subscription).

**How do I stop the newsletter?**
Use the unsubscribe link at the end of any newsletter email. See [9.6](09-newsletter.md#96-unsubscribe).

**Can I delete my data from the newsletter list?**
Yes. Use **Delete my data too** on the unsubscribe page. The action is final. See [9.7](09-newsletter.md#97-unsubscribe-and-delete-my-data).

**Can I send a newsletter to my readers?**
Yes, when you are the owner or a writer of the space. Write a manual campaign in the **Newsletter** tab. See
[9.11](09-newsletter.md#911-manual-campaigns).

**Can I edit a campaign after I created it?**
Only while it is scheduled and not yet sending. See [9.12](09-newsletter.md#912-schedule-edit-and-cancel-a-campaign).

## 13.10 Reading, search and discovery

**Why do I not see a post in the feed?**
The feed shows only published, visible posts of public spaces of the kind blog. See [10.1](10-reading-and-discovery.md#101-the-home-page).

**How many posts does the home feed show?**
The feed shows the 20 most recent posts that match the filters. It has no pagination. See [10.1](10-reading-and-discovery.md#101-the-home-page).

**How do I search for a word?**
Type at least 2 characters in the search box. The search matches the title and the body of published posts. See
[10.5](10-reading-and-discovery.md#105-search-with-the-search-box).

**Why is the search result order not by relevance?**
The search lists the newest posts first. It does not rank the results by relevance. See [10.5](10-reading-and-discovery.md#105-search-with-the-search-box).

**How do I follow a space or a user?**
Use the **Follow** button on the space card, on the space page, or on the user profile. See
[10.12](10-reading-and-discovery.md#1012-follow-spaces-and-users).

**Why is my space not in the spaces directory?**
Only public spaces that allow search engines to index them are listed. Spaces that are private, suspended or paused are not listed. See
[10.9](10-reading-and-discovery.md#109-browse-the-spaces-directory) and [4.6](04-blogs.md#46-visibility-search-and-ai-crawlers).

## 13.11 Fragments and the connection map

**How long can a fragment be?**
Up to **15%** of the text of the post. A passage that is longer is refused. See [10.15](10-reading-and-discovery.md#1015-fragments-save-a-passage-of-a-post).

**Can other readers see my fragments?**
No page of the current application shows the fragments of other readers. Fragments are private to you. See
[10.15](10-reading-and-discovery.md#1015-fragments-save-a-passage-of-a-post).

**Why is the connection map empty?**
The map shows the tags, the categories and the links between posts. A post without any of these is not shown when **Only posts connected to
something** is on. See [10.17](10-reading-and-discovery.md#1017-the-connection-map).

## 13.12 Privacy and your data

**How do I get a copy of my data?**
Open **Profile**, go to **Privacy & data** and click **Download my data**. The file is JSON and it downloads at once. See
[11.4](11-privacy-and-data.md#114-download-a-copy-of-your-data).

**How do I delete my account?**
Open **Profile**, go to **Privacy & data**, click **Delete my account** and type your username. The action is permanent. See
[11.6](11-privacy-and-data.md#116-delete-your-account).

**Will my posts be deleted with my account?**
No. Your posts and comments stay on the platform. The account is anonymised. See
[11.7](11-privacy-and-data.md#117-what-account-deletion-removes-and-what-it-keeps).

**How fast does the platform answer a GDPR request by email?**
The legal deadline is 30 days from receipt. See [11.9](11-privacy-and-data.md#119-requests-made-outside-the-application).

**Where are the privacy notice and the cookie policy?**
At `/p/privacy` and `/p/cookie-policy`. See [11.12](11-privacy-and-data.md#1112-legal-pages-privacy-notice-and-cookie-policy).

## 13.13 Solo mode

**What is solo mode?**
A mode for one owner who runs a personal site. The site has a primary space at `/`. See [chapter 12](12-solo-personal-site.md).

**Why is there no feed on the home page?**
In solo mode the home page is the primary space. See [12.2](12-solo-personal-site.md#122-the-primary-space).

**Why is there no Fragments item?**
Fragments are not available in solo mode. See [12.9](12-solo-personal-site.md#129-differences-between-solo-and-platform-mode).

**Why are interests not shown?**
Interests are not available in solo mode. See [12.9](12-solo-personal-site.md#129-differences-between-solo-and-platform-mode).

**Can readers have accounts?**
Yes, when the administrator enables reader accounts. See [12.6](12-solo-personal-site.md#126-reader-accounts).

## 13.14 Limits at a glance

| Item | Limit | Where |
| --- | --- | --- |
| Username change | Once every 5 days | [3.2](03-profile.md#32-username) |
| Interests per user | 5 | [10.11](10-reading-and-discovery.md#1011-interests) |
| Spaces per account | 5 by default, the primary space not counted in solo | [4.1](04-blogs.md#41-create-a-space) |
| Slug length | 4 to 63 characters (platform mode); up to 63 (solo) | [4.2](04-blogs.md#42-name-and-address-rules) |
| Tags per post | 5 | [5.11](05-writing-posts.md#511-tags-and-hashtags) |
| Tag length | 30 characters | [5.11](05-writing-posts.md#511-tags-and-hashtags) |
| Fragment length | 15% of the post text | [10.15](10-reading-and-discovery.md#1015-fragments-save-a-passage-of-a-post) |
| Search text | 2 characters at least; 100 in the search box | [10.5](10-reading-and-discovery.md#105-search-with-the-search-box) |
| Feed | 20 posts, no pages | [10.1](10-reading-and-discovery.md#101-the-home-page) |
| Trending tags | 8 tags, last 7 days | [10.3](10-reading-and-discovery.md#103-trending-this-week) |
| Newsletter confirmation link | 48 hours | [9.3](09-newsletter.md#93-confirm-the-subscription) |
| Newsletter signup requests | 3 per address per hour | [9.17](09-newsletter.md#917-limits-and-rules) |
| Reader comments | 5 every 10 minutes | [2.9.2](02-account.md#292-what-a-reader-can-do) |
| GDPR answer deadline | 30 days | [11.9](11-privacy-and-data.md#119-requests-made-outside-the-application) |

## 13.15 Troubleshooting by message

The table lists the messages that the application shows, what they mean, and what to do. Server messages use the interface language: with the interface in English, they appear in English, as quoted here. Each chapter has its own table of problems with more detail.

| Message | Meaning | What to do |
| --- | --- | --- |
| *The confirmation username is not correct.* | The username you typed to delete the account does not match | Type your username exactly. |
| *A Super Admin cannot delete their own account from here.* | The Super Admin account cannot be deleted from the profile | Ask another administrator for the next step. |
| *The primary blog cannot be transferred.* | The primary space of a solo site cannot change owner | The primary space stays with the owner. |
| *The maximum of N spaces per user has been reached.* (N is the platform limit) | You own the maximum number of spaces | Delete a space you do not use, or ask the administrator to raise the limit. |
| *'`<slug>`' is a name reserved by the platform.* | The slug is reserved | Choose another slug. |
| *The slug can only contain lowercase letters, digits and hyphens.* | The slug has an invalid character | Use lowercase letters, digits and single hyphens. |
| *The selected fragment exceeds 15% of the post text.* | The fragment is too long | Select a shorter passage. |
| *Sign in to save fragments* | You are not signed in | Sign in. |
| *Type at least 2 characters.* | The search text is too short | Type at least 2 characters. |
| *Too many requests. Wait a moment and try again.* | Too many requests in a short time | Wait and try again. |
| *Registration is not available: this instance is configured for a single owner.* | Solo mode has one owner, and registration is closed | Sign in with the owner account, or ask for a reader account when they are enabled. |
| *Search is not available. Try again.* | The search service did not answer | Try again later. |
| **Reader sign-up is not enabled on this site.** | Reader accounts are off | Ask the administrator. |
| **Invalid link: the unsubscribe code is missing.** | The unsubscribe link has no code | Use the complete link from the email. |
| **Expired or invalid link** (confirmation) | The link is wrong, expired or replaced by a newer one | Subscribe again. |
| **Couldn't send the report** | Network error, or the server refused the report, for example because the content is your own | Try again later. If the content is yours, there is nothing to report. |
| **Couldn't save the fragment.** | The selection is too long, or the network failed | Select a shorter passage and try again. |
| **Nothing to map** | No content to show on the map, or the filters hide it | Clear the filters. |

## 13.16 Troubleshooting by symptom

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| I cannot sign in, and the email is correct | The password is wrong, the account is deactivated, or the limit of attempts is reached | Reset the password. Wait for the limit to reset. Ask the administrator if the account is deactivated. |
| The second step of the sign-in does not accept my code | The code is wrong or expired, or too many attempts | Enter the latest code. Wait if the limit is reached. |
| My changes do not appear on the public site | The post is a draft, scheduled, in review or hidden, or the page is cached | Check the status of the post. Reload the page. |
| The image does not show | The file is still processing, or the image was removed | Upload the image again. Check the media library. |
| The image is blurred | The image has a content warning | Click the reveal control on the image. |
| The newsletter email does not arrive | The email is in the spam folder, or the address is wrong | Check the spam folder. Subscribe again with the correct address. |
| The **Newsletter** tab is missing | You are not the owner, an author or a co-author of the space | Ask the owner. |
| The feed does not show my post | The post is not published, is hidden, or the space is private | Check the status of the post and the visibility of the space. |
| Search does not find a word from my post | The word is not in the title or the body | Search for a word in the title or the text. |
| The map does not show a draft | **Include drafts and unpublished pages** is off | Turn the option on. |
| The download of my data does not start | Network error, or the session expired | Sign in again, and retry. |
| I cannot delete my account | The typed username does not match, or the account is the Super Admin | Type the username exactly. For the Super Admin account, ask the administrator. |
| A page shows the wrong language | The interface language cookie or the browser language is different | Choose the language in the language picker. |

## 13.17 What to send to the administrator

When you ask the administrator for help, send the information below. It helps the administrator find the cause quickly.

1. Your username and the email address of your account. Do not send your password.
2. The page address (URL) where the problem happens.
3. The exact message on the screen, if there is one.
4. The time of the problem, with the time zone.
5. The steps you took before the problem.
6. For a GDPR request: the type of request (export or deletion) and the date you sent it.

> **Warning:** Never send your password, a two-factor code or an API token by email or in a support request. The administrator never needs them.

---

[Previous: 12. Solo personal site](12-solo-personal-site.md) · [Index](../README.md)
