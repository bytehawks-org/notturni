# 9. Newsletter

The newsletter sends emails to the readers of a space. Readers subscribe with their email address
and confirm the subscription by a link in a confirmation email. Owners and writers of a space then
send two kinds of email to the confirmed subscribers: an **automatic notification** for each new
published post, and **manual campaigns** that they write and, optionally, schedule.

This chapter covers the reader side (subscribe, confirm, unsubscribe, delete my data), the space
owner and writer side (the **Newsletter** tab, subscriber counts, notifications, campaigns, the
sender name and banner, and the custom SMTP settings), and the rules and limits that apply.

> **Note:** The newsletter is an optional module (`newsletter`). It is enabled by default. The module
> requires the `users`, `blogs`, `posts`, `events` and `audit` modules.

Spaces and their settings are in [chapter 4](04-blogs.md). Writing and publishing posts, which
trigger the automatic notifications, is in [chapter 5](05-writing-posts.md). Your account and your
personal data are in [chapter 2](02-account.md) and [chapter 11](11-privacy-and-data.md). Solo
mode, where the root site is the personal site of one owner, is in
[chapter 12](12-solo-personal-site.md).

## Contents

- [9.1 Two kinds of newsletter](#91-two-kinds-of-newsletter)
- [9.2 Subscribe to a space newsletter](#92-subscribe-to-a-space-newsletter)
- [9.3 Confirm the subscription](#93-confirm-the-subscription)
- [9.4 Subscribe to the platform newsletter](#94-subscribe-to-the-platform-newsletter)
- [9.5 Receive and read the emails](#95-receive-and-read-the-emails)
- [9.6 Unsubscribe](#96-unsubscribe)
- [9.7 Unsubscribe and delete my data](#97-unsubscribe-and-delete-my-data)
- [9.8 The Newsletter tab of a space](#98-the-newsletter-tab-of-a-space)
- [9.9 Subscriber counts](#99-subscriber-counts)
- [9.10 Automatic notification on new posts](#910-automatic-notification-on-new-posts)
- [9.11 Manual campaigns](#911-manual-campaigns)
- [9.12 Schedule, edit and cancel a campaign](#912-schedule-edit-and-cancel-a-campaign)
- [9.13 Campaign status and delivery counts](#913-campaign-status-and-delivery-counts)
- [9.14 Sender name, banner and banner text](#914-sender-name-banner-and-banner-text)
- [9.15 Custom SMTP for a space](#915-custom-smtp-for-a-space)
- [9.16 What subscribers receive](#916-what-subscribers-receive)
- [9.17 Limits and rules](#917-limits-and-rules)
- [9.18 Problems with the newsletter](#918-problems-with-the-newsletter)

<!-- SCREENSHOT: Public space home page /[blogSlug] with the subscribe box in the side column, showing the email field, the consent checkbox and the Subscribe button -->
<!-- ![Subscribe box on the public space home page](../../images/en/09-newsletter-1.png) -->

## 9.1 Two kinds of newsletter

The newsletter has two kinds of campaign. The **Newsletter** tab and the campaign list show the
kind in the **Automatic notification** or **Manual campaign** label.

| Kind | Created by | When it is sent | Editable |
| --- | --- | --- | --- |
| Automatic notification (`post_notification`) | The system, when a post of the space is published | Right away, or at the post's publication time if that time is in the future | No. You can only cancel it while it is scheduled |
| Manual campaign (`manual`) | An owner or writer, with **New campaign** | Right away, or at the scheduled time | Yes, while it is scheduled |

Each space has its own list of subscribers. Subscribers of one space do not receive the posts or
campaigns of another space. The platform newsletter is a separate list (see [9.4](#94-subscribe-to-the-platform-newsletter)).

## 9.2 Subscribe to a space newsletter

Readers subscribe from the public page of a space. The subscribe box is in the side column of the
space home page (`/[blogSlug]`).

1. Open the public home page of the space, for example `/[blogSlug]`.
2. In the side column, find the box with the title **Subscribe to the newsletter**.
3. Type your address in the **Your email** field.
4. Select the consent checkbox. It contains the text **I accept the privacy notice and agree to
   receive the confirmation email**. The link **privacy notice** opens the privacy page.
5. Click **Subscribe**. The button is disabled until the checkbox is selected.
6. The button shows **Sending…** while the request runs.
7. The box shows **Check your inbox: we've sent you an email to confirm the subscription.**

The signup form does not show whether an address already exists. The same message appears for a new
address and for an address that is already subscribed. If the request fails, the box shows **We
couldn't complete the subscription. Please try again in a few minutes.**

The request sends the email address and the locale of the page (if the page has one). The system
stores the IP address of the request and the user agent (the first 512 characters) as proof of
consent.

If you are signed in, the system links the subscription to your account. An account link is
optional. A signed-in reader gets the same confirmation email as an anonymous reader.

> **Note:** A subscription is not active until you confirm it. Until then the address is in the
> state **Awaiting confirmation** and receives no newsletter email.

## 9.3 Confirm the subscription

The system sends one confirmation email to the address. The language follows the primary language of the
space: Italian when it is `it`, English for any other language. The English subject is *Confirm your
subscription to the `<space name>` newsletter*. The Italian subject is *Conferma la tua iscrizione alla
newsletter di `<space name>`*. The email contains a link to `/newsletter/confirm?token=…`. A subscription
without a space (the platform digest) gets the English email.

1. Open the confirmation email.
2. Click the link. The page **Confirm subscription** opens and checks the link.
3. Read the result:

| Page title | Meaning | What to do |
| --- | --- | --- |
| **Subscription confirmed**. Text: *You'll now receive newsletter emails. Thank you!* | The subscription is active. | Nothing. |
| **Subscription already confirmed**. Text: *This link has already been used: your subscription is already active.* | The link was used before, or the subscription was already active. | Nothing. |
| **Expired or invalid link**. Text: *This confirmation link is no longer valid. If you'd still like to subscribe, request a new email from the signup form.* | The link is wrong, the subscription was removed or unsubscribed, or the link is older than 48 hours. | Subscribe again from the signup form to get a new email. |

The confirmation link is valid for **48 hours**. Each new subscribe request creates a new link, and
the new link makes the older link invalid. A reader who unsubscribed cannot reactivate the
subscription with an old confirmation link; the reader must subscribe again.

The confirmation page has a **Back to home** button that opens `/`.

## 9.4 Subscribe to the platform newsletter

In platform mode, the home page `/` shows a second signup box under the sidebar content. It subscribes
the reader to the platform newsletter, which is not tied to a space. The steps are the same as in
[9.2](#92-subscribe-to-a-space-newsletter), and the confirmation is the same as in [9.3](#93-confirm-the-subscription).

The platform newsletter sends the automatic digest and the manual campaigns that an administrator
creates in the administration area. Campaigns of the platform list use the label **Notturni** as
the sender name. The administrator tasks are in the Administrator Manual.

## 9.5 Receive and read the emails

Every newsletter email (confirmation, automatic notification and manual campaign) has an
unsubscribe link at the end.

- The text version ends with the line *Per non ricevere più queste email, disiscriviti qui:* followed
  by the link.
- The HTML version ends with a footer that shows the list name, the date of your confirmation and
  the unsubscribe link.

The emails are sent to the address you gave. Campaign and notification emails contain the banner
of the space, if the space has one (see [9.14](#914-sender-name-banner-and-banner-text)).

## 9.6 Unsubscribe

To stop the emails, use the unsubscribe link in any newsletter email.

1. Click the link in the email. It opens `/newsletter/unsubscribe?token=…`.
2. The page **Unsubscribe from the newsletter** opens. If the link has no token, the page shows
   **Invalid link: the unsubscribe code is missing.**
3. Optional: in **Reason (optional)**, type why you leave. The placeholder is *Tell us why you're
   leaving, if you'd like…*.
4. Click **Unsubscribe me**. The button shows **Unsubscribing…** while the request runs.
5. The page shows **Done: you've been unsubscribed from the newsletter.**

The subscription changes to **Unsubscribed**. The system keeps the record, the time and the reason.
The unsubscribe request is idempotent: a second click on the same link shows the same result, and a
link for a subscription that is already unsubscribed still succeeds.

A link with an invalid token returns the error **Invalid link.** Unsubscribing does not remove the
address from the database. For full removal, see [9.7](#97-unsubscribe-and-delete-my-data).

## 9.7 Unsubscribe and delete my data

The unsubscribe page also deletes the record of your subscription, for the right to erasure under
the GDPR.

1. Open the unsubscribe page from the link in an email, as in [9.6](#96-unsubscribe).
2. Read the text: *Instead of a plain unsubscribe, you can request permanent deletion of your email
   address and every piece of data tied to this subscription (right to erasure, GDPR). This action
   cannot be undone.*
3. Click **Delete my data too**. The button shows **Deleting…** while the request runs.
4. The page shows **Done: your data has been deleted.**

The deletion removes the subscriber row. This deletion cannot be undone. The page does not ask for
confirmation before it deletes. Use **Unsubscribe me** if you only want to stop the emails and keep
the record of the subscription.

Your general rights and the other personal data are described in [chapter 11](11-privacy-and-data.md).

## 9.8 The Newsletter tab of a space

The **Newsletter** tab is in the dashboard of a space, at `/dashboard/blogs/[slug]`. Use the tab
name **Newsletter** in the tab bar.

The tab is visible to:

- the **owner** of the space,
- the **author** and the **co-author** of the space.

The tab has these parts, from top to bottom:

1. Three counters: **Awaiting confirmation**, **Confirmed**, and **Unsubscribed**.
2. The switch **Notify subscribers on every new post** with the explanation *When enabled, an email
   is automatically sent to this space's confirmed subscribers every time you publish a post.*
3. The **Email configuration** card (sender name and banner), see [9.14](#914-sender-name-banner-and-banner-text).
4. The **Blog SMTP** card, shown only to the owner, see [9.15](#915-custom-smtp-for-a-space).
5. The **Campaigns** list with the **New campaign** button, see [9.11](#911-manual-campaigns).

The tab shows an error box if the data cannot load. The counters and the list show a placeholder
while they load.

<!-- SCREENSHOT: Dashboard of a space on the Newsletter tab, showing the three counters, the Notify subscribers toggle, the Email configuration card and the Campaigns list with the New campaign button -->
<!-- ![Newsletter tab of a space dashboard](../../images/en/09-newsletter-2.png) -->

## 9.9 Subscriber counts

The three counters count the subscriptions of the space. They are not filtered by date.

| Counter | Subscription state | Meaning |
| --- | --- | --- |
| **Awaiting confirmation** | `pending` | The reader requested a subscription and did not click the confirmation link yet, or the link expired. |
| **Confirmed** | `confirmed` | The reader receives the notifications and the campaigns. |
| **Unsubscribed** | `unsubscribed` | The reader used the unsubscribe link. The record stays, with the time and the reason. |

The tab does not show a list of subscriber addresses, and it does not export the list.

## 9.10 Automatic notification on new posts

When the switch **Notify subscribers on every new post** is on, the system creates a campaign for
each post that is published in the space.

The system creates the notification when all these conditions are true:

- The post is in the status `published`.
- The post is not hidden.
- The switch is on for the space.

Rules for the notification:

- The system creates at most one notification for each post. A post that is published again does
  not create a second notification.
- The subject is **New post on** followed by the space name, a colon, and the post title. The subject
  is cut to 255 characters.
- If the post has a publication time in the future, the notification is **scheduled** for that
  time. If the time is past or empty, the notification is sent right away.
- The notification is sent to the subscribers of the space who confirmed before the post was published.
  A reader who subscribes later does not receive an older post as news.
- The body of the email is built from the post. It contains the post title, an excerpt, the link to
  the post and the banner of the space, if set. The post has no separate summary field: the excerpt
  is the raw Markdown of the post, cut at 400 characters at a word boundary, with `…` at the end.

To disable the automatic notifications, turn the switch off. The switch affects only the posts
published after the change. A notification that already exists is not removed. To remove a
scheduled notification, cancel it (see [9.12](#912-schedule-edit-and-cancel-a-campaign)).

The automatic notification is always a campaign of kind **Automatic notification**. You cannot edit
its content or subject. You can only cancel it while it is scheduled.

A post that is hidden (see [chapter 5](05-writing-posts.md)) does not trigger a notification.

## 9.11 Manual campaigns

A manual campaign is an email that an owner or a writer writes and sends to the confirmed subscribers
of the space.

1. Open the **Newsletter** tab of the space.
2. In the **Campaigns** card, click **New campaign**. The dialog **New campaign** opens.
3. In **Subject**, type the subject. The field is required.
4. In **Content**, type the body of the email. The hint says **Markdown supported**. The placeholder
   is *Write the email content…*. The content is required: a body with only spaces shows the error
   **The email content can't be empty.**
5. Optional: in **Schedule for (optional)**, pick a date and time in your local time zone. The hint
   says **leave empty to send right away**.
6. Click **Create campaign**. The button shows **Creating…** while the request runs.
7. The dialog closes and the campaign appears in the list.

If the date is empty, or the date is in the past, the campaign is sent right away. The status becomes
**Sending** and the worker sends the emails in the background. If the date is in the future, the
status is **Scheduled** until that time.

The campaign text is Markdown. The system renders the Markdown to HTML and removes unsafe HTML before
sending. The body of the email uses the sender name and the banner of the space (see
[9.14](#914-sender-name-banner-and-banner-text)).

## 9.12 Schedule, edit and cancel a campaign

A manual campaign can be edited or canceled only while its status is **Scheduled**. A campaign that
is **Sending**, **Sent**, **Canceled** or **Failed** cannot be changed.

To edit a scheduled campaign:

1. In the **Campaigns** list, click **Edit** on the row of the campaign.
2. The dialog **Edit campaign** opens with the current subject, content and time.
3. Change the subject, the content or the **Schedule for** time.
4. Click **Save**.

Rules for the edit:

- The change of the time to a past time, or the clearing of the time field, makes the campaign
  send right away.
- The backend locks the campaign while it saves. If the worker has already started the campaign, the
  edit fails with the message *Only a scheduled campaign (not yet sending) can be edited or canceled.*
- An automatic notice cannot be edited. The message is *An automatic notice cannot be edited: it can only be canceled.*

To cancel a scheduled campaign:

1. In the **Campaigns** list, click **Cancel** on the row of the campaign.
2. Confirm in the browser dialog: *Cancel this scheduled campaign? It won't be sent.*
3. The status becomes **Canceled**. The campaign is not sent.

Cancel is available for scheduled campaigns, including automatic notifications. A canceled campaign
cannot be scheduled again. Create a new campaign to send the content again.

## 9.13 Campaign status and delivery counts

Every campaign has one status. The status appears as a label in the list.

| Status | Meaning |
| --- | --- |
| **Draft** | The campaign is a draft. The interface does not create drafts from the **New campaign** dialog. |
| **Scheduled** | The campaign waits for its time. You can edit or cancel it. |
| **Sending** | The worker is sending the campaign, or the campaign is queued for sending. |
| **Sent** | The worker sent the campaign to all recipients it could reach. |
| **Canceled** | The campaign was canceled, or the space was suspended, paused or deleted before sending. |
| **Failed** | The worker could not send the campaign, for example because the email settings are not valid. |

Each row also shows:

- the kind (**Automatic notification** or **Manual campaign**),
- the date: **sent on** the date when the status is **Sent**, **scheduled for** the date when the
  status is **Scheduled**, or the creation date for other statuses,
- the number of recipients, with the text *N recipients*,
- the number of failed deliveries, with the text *N failed*, when the number is greater than zero.

The list shows the campaigns of the space, the newest first.

## 9.14 Sender name, banner and banner text

The card **Email configuration** sets how the campaign emails look. The text says: *Sender name and
banner shown in campaign emails. Leave blank to use the defaults.*

| Field | Label in the UI | Rule |
| --- | --- | --- |
| Sender name | **Sender name** (placeholder *e.g. Space editors*) | Free text. An empty value uses the space name. |
| Banner | **Banner** (placeholder `https://...`), with the button **Upload** | An `http://` or `https://` URL. The button uploads an image from your computer to the media library of the space. |
| Banner alt text | **Banner alt text**, with the hint *For people who can't see the image* | The text that describes the banner. Placeholder *Describe the banner*. |

Steps:

1. Open the **Newsletter** tab and find the card **Email configuration**.
2. In **Sender name**, type the name.
3. To set a banner, either type its URL in **Banner**, or click **Upload** and select an image file.
   The preview **Banner preview** shows the image after the upload. An upload error shows **Upload
   failed.**
4. In **Banner alt text**, describe the image.
5. Save the card. The message **Settings saved.** confirms the save.

Rules:

- A banner URL that does not start with `http://` or `https://` is refused with the error *L'URL del
  banner deve iniziare con http:// o https://.* The banner goes into an image tag of the email.
- A field that is left blank is cleared, and the default is used again.

The sender name is the name shown in the **From** field of the campaign and notification emails of the
space. The banner and its alt text are shown in those emails.

## 9.15 Custom SMTP for a space

Newsletter emails use the SMTP server of the platform by default. Two forms let a space or a user use
their own SMTP server for newsletters. The platform administrator can turn this off for everyone. When
it is off, all newsletters use the site SMTP, and saved settings are kept and can be deleted.

| Form | Where | Who | Used for |
| --- | --- | --- | --- |
| **Blog SMTP** | **Newsletter** tab of the space, card **Blog SMTP** | Owner only | Newsletter emails of this space |
| **Personal SMTP for newsletters** | `/dashboard/profile`, card **Personal SMTP for newsletters** | The user | Newsletters of your spaces that have no blog SMTP |

The subscription confirmation email always uses the site SMTP. Account emails also use the site SMTP.

The form has these fields:

| Field | Rule |
| --- | --- |
| **Host** | Up to 253 characters. |
| **Port** | One of **25**, **465**, **587** or **2525**. Other ports are refused. |
| **Security** | **None**, **STARTTLS** or **TLS**. **None** sends the password and the messages in clear text. |
| **User** | Optional. Leave it empty for no authentication. Up to 255 characters. |
| **Sender (From)** | An address, optionally as `Name <address>`. Up to 255 characters. |
| **Password** | Up to 1024 characters. A password requires a **User**. |

Steps to save the form:

1. Open the card and fill in the fields.
2. Click **Save SMTP settings**. The message **SMTP settings saved** confirms the save.
3. Optional: click **Send test email**. The test message goes to your account email. The test uses the
   values in the form and saves nothing. You can send at most **3 tests per hour**.
4. To remove the settings, click **Delete SMTP settings**, then type the confirmation text shown in the
   dialog. The saved password is deleted with the settings.

Rules:

- The host must resolve to a public address. A host that resolves to a private or reserved address is
  refused. A host name that does not resolve within 10 seconds is refused.
- A password can only be saved when the server has the secrets key (`NOCT_SECRETS_KEY`). Without it,
  saving is not possible.
- A saved password that cannot be read (for example after a key change) shows the message *The saved
  password cannot be read.* Enter the password again and save, or delete the settings.
- Plain text (**Security** set to **None**) is allowed only when the administrator allows it. A saved
  plain-text setting that the administrator has since disallowed makes sending fail until you save it with
  STARTTLS or TLS, or delete it.
- When the administrator turns off custom SMTP, the card shows that email uses the site SMTP and that
  you can only delete the saved settings.
- If the saved settings cannot be used, the card shows **Sending fails** with the form that failed
  (**blog SMTP**, **personal SMTP** or **site SMTP**), and it does not try the next form.

> **Note:** The subscribers' addresses are processed by the SMTP provider you choose. The card shows
> this as a notice when you save a custom SMTP.

## 9.16 What subscribers receive

A subscriber gets these emails:

| Email | When | Content |
| --- | --- | --- |
| Confirmation | After **Subscribe** | A link to confirm the subscription, valid for 48 hours. |
| Automatic notification | When a post of the space is published, if the switch is on | The post title, an excerpt, the link to the post, the banner, and the unsubscribe link. |
| Manual campaign | When the campaign is sent | The content written by the owner or writer, the sender name, the banner and the unsubscribe link. |

Only confirmed subscribers receive the notifications and the campaigns. A subscriber who is pending or
unsubscribed receives nothing.

## 9.17 Limits and rules

| Item | Rule |
| --- | --- |
| Confirmation link | Valid for 48 hours. A new subscribe request replaces the link. |
| Signup requests for one address | At most **3** subscribe requests per address in **1 hour**. Further requests return a *too many requests* error. |
| Signup form | The address must be valid. The consent checkbox must be selected. |
| Locale | If set, the locale must be a valid locale code. The system stores it in lowercase. |
| Sender name | Free text, empty means the default. |
| Banner URL | Must start with `http://` or `https://`. |
| Banner alt text | Free text, empty means no alt text. |
| Excerpt in notifications | Up to 400 characters. |
| Subject of an automatic notification | Up to 255 characters. |
| Test of the SMTP settings | At most **3** tests per hour. |
| Campaign delivery | The worker retries a failed send up to **5** times. |
| Scheduled campaigns | The worker looks for due campaigns every minute. A campaign starts within about one minute after its time. |
| Edit and cancel | Only while the status is **Scheduled**. |
| Automatic notification | One per post. Cannot be edited. |
| Unsubscribe | Idempotent. Deletion is final. |

Other limits that apply to the space itself, such as the number of spaces you can have, are in
[chapter 4](04-blogs.md).

## 9.18 Problems with the newsletter

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| *Check your inbox* appears, but no email arrives | The email is in the spam folder, or the address is wrong | Check the spam folder. Subscribe again with the correct address. |
| The confirmation link shows **Expired or invalid link** | The link is older than 48 hours, or a newer link replaced it | Subscribe again to get a new link. |
| The subscription shows **Unsubscribed** | You used the unsubscribe link | Subscribe again from the signup form. |
| The **Newsletter** tab is missing | You are a reviewer or moderator of the space, or the module is off | The tab is for owners, authors and co-authors. |
| No notification for a new post | The switch is off, the post is hidden, or the post is not published | Turn the switch on and check the status of the post. |
| A campaign shows **Failed** | The email settings are not valid, or the worker could not send | Check the custom SMTP settings. Test them. Create a new campaign. |
| A campaign shows **Canceled** without your action | The space was suspended, paused or deleted | Check the status of the space. Create a new campaign when the space is active. |
| The **Edit** or **Cancel** button fails with a conflict | The campaign is already sending | Wait for the status **Sent** or **Failed**. |
| The banner does not appear | The banner URL does not start with `https://` or `http://`, or the image was removed | Upload the image again in **Email configuration**. |
| The **Blog SMTP** card is missing | You are not the owner of the space | Ask the owner. Your own **Personal SMTP for newsletters** card is on your profile page. |
| *Couldn't complete the subscription* | Network error or a repeated request | Try again in a few minutes. |

---

[Previous: 8. Comments and moderation](08-comments-and-moderation.md) · [Index](../README.md) · [Next: 10. Reading and discovery](10-reading-and-discovery.md)
