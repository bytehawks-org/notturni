# 8. Comments and moderation

This chapter explains how readers comment on posts, how comments are approved or hidden, how
readers report a post, a space or a comment, how a space owner or mediator works through the
moderation queue, and how authors are blocked. Writing posts is in [chapter 5](05-writing-posts.md).
The space settings are in [chapter 4](04-blogs.md).

Comments are a module (`comments`) and reports are a module (`reports`). If the `comments` module
is off, no comment section and no **Comments** tab appear. If the `reports` module is off, the
report buttons for posts and spaces do not work.

## Contents

- [8.1 Comment policies](#81-comment-policies)
- [8.2 Writing a comment](#82-writing-a-comment)
- [8.3 Reporting](#83-reporting)
- [8.4 Moderation queue](#84-moderation-queue)
- [8.5 Blocking an author](#85-blocking-an-author)
- [8.6 Platform moderation](#86-platform-moderation)
- [8.7 Problems](#87-problems)

## 8.1 Comment policies

Each space has a comment policy. A post can override it. The post setting wins over the space
setting. A post with no override uses the space policy.

The policy has three values. The labels below are the ones the interface shows.

| Policy value | Label | Who can comment | What happens to a new comment |
| --- | --- | --- | --- |
| `members` | **Registered readers only** | Signed-in accounts only | Published at once, except reader accounts (see [8.2.1](#821-signed-in-readers)). The default. |
| `everyone` | **Registered + anonymous, pre-moderated** | Signed-in accounts and anonymous visitors | Signed-in accounts: same as `members`. Anonymous comments always wait in the moderation queue. |
| `closed` | **Comments off** | Nobody | No new comments. Existing comments stay visible. |

The space policy is set in the **Comments** tab of the space dashboard, under **Comment rules**. The
options are the three rows of the table. Only the space owner can save a change (see
[8.1.4](#814-who-can-change-the-policy)).

### 8.1.1 Post policy

The post editor has a **Comments** control in the right rail (**Post** tab). It shows these
options:

| Option | Meaning |
| --- | --- |
| **Same as space** | The post uses the space policy. This is the default. |
| **Everyone** | Same as `everyone` for this post only. |
| **Members** | Same as `members` for this post only. |
| **Closed** | Same as `closed` for this post only. |

The post setting is saved with the post.

### 8.1.2 What the comment section shows

The comment section at the end of a published post shows a line of policy text next to the title.
The text depends on the effective policy of the post:

- *Registered readers only. Comments from new reader accounts wait for moderation until three of them are approved.*
- *Open to everyone. Anonymous comments are moderated before publishing.*
- *Comments are closed for this post.*

### 8.1.3 Automatic closing after 90 days

The **Comment rules** card of the **Comments** tab has the option **Close comments after 90 days**.
When it is on, a post closes 90 days after its publication date. After that date, the effective
policy of the post is **Comments off**, even if the post or the space says otherwise. New
comments are refused with *"Comments are closed for this post."* Existing comments stay visible.

Automatic closing does not apply to a post that is not published, and it does not apply to a
policy set to **Comments off**.

### 8.1.4 Who can change the policy

Only the space owner saves the space policy and the automatic closing option. Mediators see the
same **Comment rules** controls in the **Comments** tab, but saving a change fails with *"Only the owner can edit the blog."*

> **Note:** Setting the space policy to **Registered + anonymous** needs two things on the
> instance. The platform administrator must allow anonymous comments, and the instance must have a
> captcha configured. Without them, the save fails. Setting a post to **Everyone** needs the
> captcha only.

## 8.2 Writing a comment

<!-- SCREENSHOT: Comment section of a published post, signed in as a registered reader, showing the policy line, the comment form and one reply under an approved comment -->
<!-- ![Comment section of a published post](../../images/en/08-comments-and-moderation-1.png) -->

A comment section shows the approved comments of the post, oldest first. Comments that are
pending or hidden are not shown to readers. A reader who is not signed in sees the comment form
only when the policy is **Registered + anonymous**. Under **Registered readers only**, the reader
sees a sign-in link instead of the form.

### 8.2.1 Signed-in readers

To comment as a signed-in account:

1. Write in the field *Write a comment…*.
2. Choose **Send**. The button shows *"Sending…"* while the comment is sent.

A signed-in account that is not a reader account publishes its comment at once. The comment
appears in the list straight away.

A **reader account** (see [2.9](02-account.md#29-reader-accounts-solo-mode-only)) is different:

- A reader comment waits in the moderation queue until three comments of that reader are approved.
  The interface then shows *"Comment sent: it will be visible after moderation."*
- A reader can post at most 5 comments every 10 minutes. The limit applies to the account.
- Under the policy **Comments off**, no comment is accepted, reader accounts included.

### 8.2.2 Anonymous commenters

Anonymous comments are allowed only under the policy **Registered + anonymous**. To comment
without an account:

1. Enter a **Name** and an **Email (not published)**.
2. Complete the Cloudflare Turnstile check that appears under the fields. The check appears only
   when the instance has a Turnstile site key.
3. Write the comment and choose **Send**.

Anonymous comments always wait in the moderation queue. After you send one, the interface shows
*"Comment sent: it will be visible after moderation."* The comment does not appear in the list until
a moderator approves it.

If the platform administrator has turned anonymous comments off, the server refuses every anonymous
comment, also on a space set to **Registered + anonymous**. The refusal reads *"I commenti anonimi
sono disattivati su questa piattaforma."* (English: anonymous comments are turned off on this
platform).

The platform does not store the email of an anonymous commenter in clear. It keeps only a keyed hash of it, and
the comment API does not return it. The email is not shown on the post. A block (see
[8.5](#85-blocking-an-author)) uses the same kind of hash, not the email itself.

The server checks the following for an anonymous comment:

- The email has one `@`, a domain with a dot, and no spaces.
- The captcha token is valid. If it is missing or invalid, the comment is refused with *"The captcha
  check failed."*
- The email is not on the block list of the space.

### 8.2.3 Replies

Choose **Reply** under a comment to write a reply. The field changes to *"Write a reply…"*. The
reply follows the same rules as a comment. The reply button is hidden under the policy **Comments
off**.

A visitor who is not signed in sees the **Reply** button only under the policy **Registered + anonymous**,
because that is the only policy where a visitor can write. Under **Registered readers only**, no **Reply**
button is shown.

The interface shows one level of replies. A reply is shown under its parent comment. A reply has no
**Reply** button of its own.

### 8.2.4 Messages you can see when a comment fails

The form shows the message that the server returns. The most common messages are:

| Message (as shown) | English meaning | Cause |
| --- | --- | --- |
| *Comments are closed for this post.* | Comments are closed for this post. | Policy **Comments off**, or automatic closing. |
| *This blog accepts comments only from registered users.* | This space accepts comments only from registered users. | Anonymous comment under **Registered readers only**. |
| *Name and email are required to comment without an account.* | Name and email are required to comment without an account. | An anonymous comment without name or email. |
| *Invalid email.* | Invalid email. | The email format check failed. |
| *The captcha check failed.* | The captcha check did not pass. | Missing or invalid Turnstile token. |
| *You cannot comment on this blog.* | You cannot comment on this space. | The author is on the block list. |
| *The comment you are replying to is not valid.* | The comment you reply to is not valid. | The parent comment belongs to another post. |

## 8.3 Reporting

Readers can report a comment, a post or a space. A report goes to the platform moderators. It does
not remove the content by itself. A platform moderator decides what to do.

### 8.3.1 Report a comment

A signed-in user can report an approved comment. Choose **Report** under the comment. The form asks
*"Why do you report this comment?"*. Write the reason and choose **Send report**. The button stays
disabled until the field has text. The form then shows *"Report sent. Thank you."*

Rules for comment reports:

- You can report one comment once. A second report on the same comment changes nothing.
- You cannot report your own comment.
- You cannot report a comment that is pending or hidden. The server answers *"Comment not found."*
- The note is required. An empty note is refused with *"The report note is required."*
- The first note is the one that moderators see. Later reports on the same comment do not replace it.
- A user can send at most 10 reports per hour.

Signed-out visitors do not see the **Report** button.

### 8.3.2 Report a post or a space

Choose **Report** in the header of a post to report the post. Use the same header to report the
space. The dialog title is **Report this post** or **Report this space**.

| Field | Options |
| --- | --- |
| **Reason** (required) | **Spam or advertising**, **Abuse or harassment**, **Illegal content**, **Other** |
| **Details (optional)** | Free text. The server keeps the first 500 characters. |

The dialog says *"The report goes to the platform moderators. One per content."* After you send it,
the interface shows *"Report sent to the moderators"*. If the request fails, it shows *"Couldn't send
the report"*.

Rules for post and space reports:

- You can report a post once, and a space once. A second report for the same target returns the
  first report.
- You cannot report your own post or your own space.
- A post is reportable only when it is published and visible to you.
- A signed-out visitor who clicks **Report** goes to the sign-in page.
- In solo mode, signed-in users do not see the report button on the post header.

Reports for posts and spaces are read by the platform administrators. See [8.6](#86-platform-moderation).

## 8.4 Moderation queue

The space owner and the mediators use the **Comments** tab of the space dashboard. Other roles do
not see the tab. A mediator is a space member with the role **mediatore**.

The tab has four queues. Each queue has a counter and a filter:

| Queue | What it contains | Empty message |
| --- | --- | --- |
| **Pending** | Comments waiting for a decision | *No pending comments* |
| **Approved** | Comments visible on the post | *No approved comments* |
| **Hidden** | Comments that were rejected or hidden | *No hidden comments* |
| **Reported** | Comments that someone reported to the platform, in any state | *No reported comments* |

The **Reported** queue keeps a comment until the platform clears the flag. No action in the
interface clears it. Each row shows the author, whether the author is a **registered** account or
an **unregistered, pre-moderated** anonymous commenter, the post (*"on …"*), and the report note if
there is one.

<!-- SCREENSHOT: Space dashboard, Comments tab, Pending queue with two comments selected and the bulk buttons Approve N and Hide N visible, and the Comment rules card on the right -->
<!-- ![Comments tab with the moderation queue](../../images/en/08-comments-and-moderation-2.png) -->

### 8.4.1 Act on one comment

| Button | Effect |
| --- | --- |
| **Approve** | Sets the comment to approved. It is visible on the post. |
| **Hide** | Sets the comment to hidden. It leaves the post but stays in the **Hidden** queue. |
| **Reply** | Writes a reply signed with your account. The reply is published at once. |
| **Report to platform** | Flags the comment for the platform moderators. The note is required. The button is not shown if the comment is already flagged. |
| **Block author** | Blocks the author and hides this comment. See [8.5](#85-blocking-an-author). |

The **Report to platform** form says: *"The note is required and lands in the audit register: tell
the moderators what is wrong."* A moderator note replaces the earlier note on the comment.

### 8.4.2 Act on several comments

Select the check box of each comment, or choose **Select all**. The bulk buttons then read
**Approve N** and **Hide N**, where N is the number of selected comments.

### 8.4.3 Who can moderate

| Role | Can see the tab | Can approve, hide, reply and block |
| --- | --- | --- |
| Space owner | Yes | Yes |
| Mediator | Yes | Yes |
| Author, co-author, reviewer | No | No |
| Platform administrator or moderator | Only if they are also a mediator of the space | Yes, on the platform queue and through the API |

The server decides who can moderate: the space owner, a mediator of the space, and the platform
roles Super Admin, Administrator and Moderator. The interface only shows the tab to owners and
mediators.

The tab also contains the text *"Only the owner and the space mediators can moderate comments."* It appears
only when the tab is opened without moderation rights.

### 8.4.4 Audit log

Each moderation action writes an entry to the audit log: approve, hide, report, and block. The
entries are for the platform administrators.

## 8.5 Blocking an author

A block stops one author from commenting in one space. It does not affect other spaces.

To block an author, choose **Block author** under a comment in the **Comments** tab. The effect is:

1. The author is added to the block list of the space. The label is the username with `@` for a
   signed-in author, or the name the anonymous commenter wrote.
2. The comment you chose is hidden.
3. Other comments of the same author stay as they are. The block does not hide them. Hide them
   separately if needed.
4. From then on, the author cannot comment or reply in the space. The server refuses with *"You cannot comment on this blog."*

Rules for blocks:

- A signed-in author is blocked by account. An anonymous commenter is blocked by a keyed hash of the
  email address. An anonymous commenter who uses another email address is not blocked. Blocks created
  before the 0.3.2 release keep working. If the administrator changes the site's secret key, the blocks of
  anonymous commenters stop working, and the blocked commenters must be blocked again.
- You cannot block the owner of the space. The server answers *"You cannot block the blog owner."*
- The dashboard does not ask for a note.
- Blocking the same author twice has no further effect.

The **Blocked** list is at the bottom of the **Comment rules** card. Each row shows the label, and
*anonymous, hashed email* for anonymous authors. To remove a block, choose **Unblock**. Unblocking
does not approve the comments that were hidden by the block. Approve them again in the queue if you
want them back.

## 8.6 Platform moderation

Platform administrators and moderators have a queue for the whole platform: **Comment moderation**
(`/admin/moderazione-commenti`). Its filters are **Reported**, **Pending**, **Approved** and
**Hidden**. Each row shows the space. A reported comment also shows the report note. The actions are
**Approve** and **Hide**.

A reported comment also has a **Dismiss report** button. It clears the platform report (the flag, the
note and the date) and removes the comment from the **Reported** filter. The comment keeps its status.
The action is written to the audit log as `comment.report_dismissed`.

Readers do not see this queue.

Reports on posts and spaces are handled in the platform administration area, by Super Admins and
Administrators. For a space, they see the open reports with the reason, the note and the
reporter's username. The action that closes the open reports of a space requires a note of at least
3 characters. Another action hides the posts that have open reports. See
[chapter 4](04-blogs.md) for spaces.

## 8.7 Problems

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| No comment section on a post | The module is off, or the post policy is **Comments off** | Ask the space owner to check the policy |
| No comment form, only a sign-in link | The policy is **Registered readers only** and you are not signed in | Sign in |
| Your comment does not appear | You are a reader account, or you are anonymous, or the comment is pending | Wait for a moderator to approve it |
| *The captcha check failed.* | The captcha check did not pass, or the instance has no captcha | Complete the check again. If it keeps failing, contact the platform administrator |
| *Couldn't send the report* | Network error, or the report was refused | Try again later |
| No **Comments** tab | You are not the owner or a mediator | Ask the owner to add you as a mediator |
| The policy does not save for you | Only the owner can change the space policy | Ask the owner |

---

[Previous: 7. Pages, publications and wiki](07-pages-publications-wiki.md) · [Index](../README.md) · [Next: 9. Newsletter](09-newsletter.md)
