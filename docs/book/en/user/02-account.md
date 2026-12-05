# 2. Account

Your account is your identity on the instance. It holds your email address, your password (or
your single sign-on link), your two-factor settings and your sessions. This chapter explains how
to create an account, sign in and out, recover a lost password, protect the account with a
second factor, and create API tokens.

Use your **email address** to sign in. The username is never used to sign in.

<!-- SCREENSHOT: Sign-in page at /login, with the fields Email and Password, the link Forgot your password?, the button Continue, and the link Create one -->
<!-- ![Sign-in page](../../images/en/02-account-1.png) -->

## Contents

- [2.1 Create an account](#21-create-an-account)
- [2.2 Sign in](#22-sign-in)
- [2.3 Sign in with a provider (single sign-on)](#23-sign-in-with-a-provider-single-sign-on)
- [2.4 Forgot your password](#24-forgot-your-password)
- [2.5 Change your password](#25-change-your-password)
- [2.6 Two-factor authentication](#26-two-factor-authentication)
- [2.7 Sessions and signing out](#27-sessions-and-signing-out)
- [2.8 API tokens](#28-api-tokens)
- [2.9 Reader accounts (solo mode only)](#29-reader-accounts-solo-mode-only)
- [2.10 Confirming a sensitive action (step-up)](#210-confirming-a-sensitive-action-step-up)
- [2.11 Account problems](#211-account-problems)

## 2.1 Create an account

Open `/register` or click **Create account** in the header. Registration can be closed by the
administrator. The page then shows a notice and no form. See [2.1.3](#213-registration-modes).

### 2.1.1 Fields

| Field | Rule |
| --- | --- |
| **Username** | 3 to 32 characters. Lowercase letters and digits. A single `-` or `_` can separate two parts. It cannot start or end with a separator, and two separators cannot be next to each other. Reserved names are refused (see below). The form checks availability while you type. |
| **Email** | A valid email address, at most 255 characters. The address is stored in lowercase. It must not belong to another account. |
| **Password** | At least 10 characters. At most 1024 bytes. There are no other composition rules. |
| **Repeat password** | Must match the password. The form shows **Passwords don't match.** until they do. |

Reserved usernames cannot be used: `me`, `admin`, `api`, `www`, `root`, `system`, `notturni`,
`support`, `help`, `moderator`, `moderatore`, `null`, `undefined`, `search` and `users`. The
list is fixed in the code.

The availability messages are **Username available.** and **Username already taken.** The form
also shows **Invalid username.** when the format is wrong.

The form ends with a notice that you have read the privacy policy and the cookie policy. The
links go to `/p/privacy` and `/p/cookie-policy`. Both pages are static pages of the instance.

### 2.1.2 Steps

1. Open `/register`.
2. Enter a **Username** that fits the rules above. Wait for **Username available.**
3. Enter your **Email**.
4. Enter a **Password** of at least 10 characters.
5. Enter the same password in **Repeat password**.
6. Click **Create an account** (shown as **Creating…** while the request runs).
7. The platform creates the account, signs you in and opens `/dashboard`.

After you register, you have no space yet. Create one from **My spaces** (see
[chapter 4](04-blogs.md)). Set your display details in [chapter 3](03-profile.md).

> **Note:** The default platform role of a new account is **User**. Accounts with a higher role
> are created by an administrator.

### 2.1.3 Registration modes

The administrator sets the registration mode in the platform configuration. There are three modes.

| Mode | What you see on `/register` |
| --- | --- |
| **Open** (default) | The form. |
| **Invitation** | The notice **Registration by invitation only: ask whoever runs the platform.** and no form. |
| **Closed** | The notice **Registrations are closed on this platform.** and no form. |

The backend also refuses the request in these two modes, so a form submitted by other means does
not create an account.

**Solo mode only:** The first account that registers becomes the **Super Admin** of the
instance, and its primary blog is created with it. After that, `/register` does not create
accounts for other people. The backend answers with the message *Registration not available: this
instance is configured for a single owner.* Other accounts in solo mode are created by an
administrator, and reader accounts are created as described in [2.9](#29-reader-accounts-solo-mode-only).

## 2.2 Sign in

1. Open `/login` or click **Sign in**.
2. Enter your **Email** and **Password**.
3. Click **Continue** (shown as **Signing in…** while the request runs).
4. If your account has two-factor authentication enabled, go to step 2 of the sign-in (see
   [2.2.1](#221-second-step-two-factor)).
5. Otherwise the page opens `/dashboard`, or the page in the `next` parameter of the address if
   the platform recognized it as a safe internal path.

### 2.2.1 Second step (two-factor)

After a correct password, the page shows **Step 2 of 2** and the title **Confirm it's you**.

- If the method is the authenticator app, the page asks for the six-digit code from the app.
- If the method is email, the page says that a code was sent to your email address. Enter the
  six-digit code from that message.

The second step has a **Back** button that returns to the password step. Enter the six digits
and click **Verify** (shown as **Verifying…** while the request runs). The sign-in is completed
only when the code is correct.

> **Note:** The challenge of the second step is valid for 5 minutes. After that, sign in again
> from the password step.

> **Note:** A code from an app works only once. If you just used a code, wait for the next one.

### 2.2.2 Errors and limits

| Situation | What happens |
| --- | --- |
| Wrong email or password | The message is the same for an unknown email and a wrong password. The platform does not show which one is wrong. |
| Deactivated account | The sign-in is refused. An administrator reactivates the account. |
| Too many attempts | The platform limits attempts by IP address (20 per 5 minutes) and by email address (5 per 5 minutes). When the limit is reached, the request returns HTTP `429` with a retry time. Wait and try again. |
| Wrong or expired second-step code | The page shows the error and keeps the second step. The second step accepts at most 8 attempts per account in 5 minutes. |
| Account without a password | The account signs in only with a provider. Use [2.4](#24-forgot-your-password) to set a password. |

> **Note:** Sign-in is by email only. The username works only in the profile address and in
> mentions.

## 2.3 Sign in with a provider (single sign-on)

> **Requires the `auth_sso` module.** The administrator enables the module and configures each
> provider. The provider buttons appear only for the providers that the instance has configured.

Under the password form, the sign-in page can show **Continue with Google**, **Continue with
Microsoft**, **Continue with GitHub** or **Continue with LinkedIn**, after the divider **or**.
The same buttons can appear on the registration page.

To sign in with a provider:

1. Click the provider button.
2. Sign in at the provider and approve the request.
3. The platform returns you to Notturni and opens `/dashboard`.

If the provider sign-in fails, the page shows *Sign-in with this provider failed. Try again or
use email and password.* This happens when the provider is not configured, when you deny the
request, or when the provider does not give an email address.

Rules that apply to single sign-on:

- **A new account** is created from the provider email. The username is generated from the
  email. You can change it later, following the rule in [3.2](03-profile.md#32-username).
- **An existing account** with the same email is linked to the provider only after you confirm
  with the second factor, if the account has one. If the account has no second factor, the link
  is made directly.
- **An account created by a provider** has no password. To set one, use
  [2.4](#24-forgot-your-password). The password change form in [2.5](#25-change-your-password)
  refuses the request for such an account.

## 2.4 Forgot your password

1. On the sign-in page, click **Forgot your password?**.
2. On `/forgot-password`, enter the **Email** of your account and click **Send code** (shown as
   **Sending…** while the request runs).
3. The page shows *If that address matches an account, you'll shortly get an email with a
   6-digit code.* The same message appears whether or not the address belongs to an account.
4. Open the email. Copy the six-digit **code**.
5. On the same page, enter the **code**, a **New password** of at least 10 characters, and click
   **Reset password** (shown as **Resetting…** while the request runs).
6. The page shows *Password updated. You can now sign in with the new password.* Click **Back
   to sign in**.

Rules:

- The code is valid for **10 minutes**.
- A new request invalidates the previous code. Only the most recent code works.
- A code can be used once. An expired, wrong or used code returns the same error.
- A password reset closes every open session of the account. You must sign in again on every
  device.
- Requests are limited by IP address (20 per 5 minutes) and by email address (5 per 5 minutes).
- A deactivated account receives no email.

> **Note:** If you have no access to the email address of the account, the password cannot be
> reset from the interface. Contact the administrator of the instance.

## 2.5 Change your password

You can change your password from your profile. Open `/dashboard/profile`, go to the section
**Security · MFA**, and find the sub-section **Change password**.

1. Enter your **Current password**.
2. Enter the **New password** (at least 10 characters).
3. Enter the same password in **Repeat new password**. The form shows **Passwords don't match.**
   until they do.
4. Click **Change password** (shown as **Changing…** while the request runs).

> **Warning:** Saving closes every open session of the account, including the current one. You
> must sign in again. Save your work first.

If the current password is wrong, the page shows *The current password is incorrect.* If the account has no password,
it shows *This account has no password set (sign-in only via SSO).*
Use [2.4](#24-forgot-your-password) in that case.

## 2.6 Two-factor authentication

Two-factor authentication (2FA) adds a second check to the password. The platform supports two
methods. The module that provides them is `auth_mfa`, which is enabled by default.

| Method | How the code arrives | Code | Validity |
| --- | --- | --- | --- |
| **Authenticator app (TOTP)** | Your app generates the code. | Six digits, a new code every 30 seconds. HMAC-SHA1, as in RFC 6238. | The server accepts the code of the current 30-second step and of the step before and after it. |
| **Code by email** | The platform sends a code to your account email. | Six digits. | 10 minutes. |

Only one method is active at a time. Activating a method replaces the other.

### 2.6.1 Activate the authenticator app

1. Open `/dashboard/profile`, section **Security · MFA**.
2. Under **Authenticator app (TOTP)**, click **Set up**.
3. Scan the QR code (**QR code to set up the authenticator app**) with your app. If you cannot
   scan it, open **Can't scan the QR? Enter the code manually** and type the secret in your app.
4. Enter the six-digit code that the app shows, in the field with the placeholder `123456`.
5. Click **Confirm**. The page shows **Two-factor authentication (app) enabled.**

The secret is active only after step 5. If you close the page before that, the old setting stays.

### 2.6.2 Activate code by email

1. In section **Security · MFA**, under **Code by email**, click **Send code**.
2. Open the email and copy the six-digit code.
3. Enter the code in the field and click **Confirm**. The page shows **Two-factor authentication
   (email) enabled.**

### 2.6.3 Turn off two-factor authentication

1. In section **Security · MFA**, click **Disable**.
2. The page asks for a **Verification code**:
   - With the app, enter the current code from the app.
   - With email, the page sends a code to your address and asks for it. Enter it.
3. Click **Disable**. The page shows **Two-factor authentication disabled.**

By default the platform asks for a code before it turns 2FA off. The administrator can change
this setting. Super Admin accounts always need a code.

### 2.6.4 Changing the method as a Super Admin

If two-factor authentication is on and you are a Super Admin, changing the method requires a
step-up confirmation (see [2.10](#210-confirming-a-sensitive-action-step-up)). Other roles do
not need it.

### 2.6.5 Administrators and two-factor

The administrator can require two-factor authentication for administrator accounts. An
administrator without 2FA is then blocked from the administration area until 2FA is on. Set up
2FA before you need the administration area.

> **Warning:** The platform does not give recovery codes. If you lose the device for the app and
> you cannot receive the email code, you cannot sign in. Contact the administrator of the
> instance. Keep your app backed up, or keep a second method in mind.

## 2.7 Sessions and signing out

When you sign in, the platform creates a session:

- An **access token** is valid for 15 minutes by default. The browser renews it in the background.
- A **refresh token** keeps the session open for 30 days by default. The token is stored in a
  cookie that scripts cannot read (`noct_refresh_token`).
- Each renewal issues a new refresh token and closes the previous one.

To sign out, click **Sign out** in the dashboard header or in the menu. The current session closes.

Actions that close all sessions of your account:

- A password change in your profile ([2.5](#25-change-your-password)).
- A password reset ([2.4](#24-forgot-your-password)).
- An account deletion ([chapter 11](11-privacy-and-data.md)).

The interface does not show a list of open sessions. You cannot close one session from another
device. Use one of the actions above to close all of them.

## 2.8 API tokens

An API token lets a script or an integration call the Notturni API without the editor. The page is
`/dashboard/token`, and the menu item is **API tokens**.

The page has three parts:

- **New token**: a form with the field **Name** and the button **Create**.
- **Active tokens**: the list of tokens that you have not revoked. The columns are **Name**,
  **Prefix**, **Created** and **Last used**. A token that has never been used shows **Never**.
- **Revoke**: the button on each row. It asks **Revoke this token? Whoever uses it will lose API
  access.** before it acts.

To create a token:

1. Open `/dashboard/token`.
2. Enter a **Name** that tells you the use, for example `newsletter-integration`. The name is only
   a label.
3. Click **Create**.
4. Copy the full token now. The page shows **This is the only time the full value is shown: copy
   it now, it cannot be recovered later.**
5. Store the token in a secret store or a protected configuration file.

To use a token, send it in the `Authorization` header:

```http
Authorization: Bearer noct_<token value>
```

Facts about tokens:

- Every token starts with `noct_`. The list shows the first 16 characters as the **Prefix**, so
  you can recognize a token without showing its full value.
- The platform stores only a SHA-256 hash of the token. A lost token cannot be shown again. Create
  a new token and revoke the old one.
- A token has the rights of the account that created it. Revoking a token takes effect on the next
  request.
- The interface does not ask for an expiry date and does not show scopes.
- A revoked token is kept in the database for the audit trail. It does not appear in **Active tokens**.

> **Warning:** A token gives full access to your account through the API. Treat it like a
> password. Revoke it as soon as a script or integration does not need it.

The endpoints that accept a token are described in the reference `docs/API.md`.

## 2.9 Reader accounts (solo mode only)

> **Solo mode only.** Reader accounts are off by default. The administrator turns them on. They
> also need a working email service and an anti-abuse captcha.

A reader account is for a visitor who wants to comment on the site or follow it. A reader does
not write posts and has no space.

When the feature is on, `/register` shows a reader form instead of the account form. If the
feature is off, the page shows **Reader sign-up is not enabled on this site.**

### 2.9.1 Create a reader account

1. Open `/register` and enter your **Email**.
2. Click **Send the code** (shown as **Sending…** while the request runs).
3. The page shows *If the address is valid, we sent a 6-digit code to ... It is valid for 30
   minutes.* Open the email and copy the **6-digit code**.
4. Enter the **6-digit code**, a **Username**, a **Password** and **Repeat password**.
5. Complete the anti-abuse check. If the check is missing, the page shows **Complete the
   anti-abuse check.**
6. Click **Confirm and create the account** (shown as **Confirming…** while the request runs).
7. The platform signs you in and opens `/dashboard/profile`.

To use another address, click **Use a different email**.

The code is valid for **30 minutes**. The username and password rules are the same as in
[2.1](#21-create-an-account).

### 2.9.2 What a reader can do

- Comment on the site. Reader comments wait for moderation until three of them are approved. A
  reader can post at most 5 comments every 10 minutes.
- Report content. See [chapter 8](08-comments-and-moderation.md).
- Follow authors and spaces.
- Export the data of the account and delete it. See [chapter 11](11-privacy-and-data.md).

### 2.9.3 What a reader cannot do

- A reader cannot open any part of the dashboard except **My profile**. Every other authenticated
  route returns HTTP `403`.
- A reader does not appear in the user directory.
- A reader cannot write on a space.

## 2.10 Confirming a sensitive action (step-up)

Some actions ask you to confirm your identity again. The dialog is titled **Confirm your identity**
and says: *This action is sensitive. Enter your current password to continue.*

- Enter your **Current password**, or the code from your app or email when the account has
  two-factor authentication.
- If the account has two-factor authentication, the code from the app appears in the
  **Verification code** field. For email, the page sends a code to your address.
- The confirmation is valid for **5 minutes**.
- The number of attempts is limited. When the limit is reached, the page shows *Too many
  attempts. Wait a few minutes and try again.*

The actions that ask for step-up are administrator actions (for example, changing platform
settings or the roles of other accounts) and the change of the second factor by a Super Admin.
[2.11](#211-account-problems) lists the messages you may see.

> **Note:** If your account has no password (provider sign-in only), the dialog says *Your account
> has no password (SSO sign-in only). Set one with the “forgot password” procedure.* Set a password
> as described in [2.4](#24-forgot-your-password).

## 2.11 Account problems

| Message or symptom | Cause and fix |
| --- | --- |
| *Registration not available: this instance is configured for a single owner.* | Solo mode. The first account already exists. Ask the owner for an account. |
| *Registrations are closed on this platform.* | Registration is closed. Ask an administrator. |
| *Registration by invitation only.* | Invitation mode. Ask an administrator. |
| *Username already taken.* (availability check) or *Username or email already in use.* | Choose another username, or use another email address. |
| *Passwords don't match.* | Enter the same password in both fields. |
| The code from the app is rejected | Check the time on your device. The app and the server must agree on the time. Wait for the next code. A code works only once. |
| The email code is not received | Check the spam folder. Wait a minute. Request a new code. The code of the previous request no longer works. |
| *Too many attempts* or HTTP `429` | Wait for the window to end (5 minutes for sign-in and reset). |
| *Sign-in with this provider failed.* | Try again, or use email and password. If it keeps failing, the provider is not configured. Ask the administrator. |
| Signed out after changing the password | This is expected. Every session closed. Sign in again. |
| Cannot sign in after 2FA was turned on and the device is lost | Contact the administrator. The platform has no recovery codes. |

---

[Previous: 1. Introduction](01-introduction.md) · [Index](../README.md) · [Next: 3. Profile](03-profile.md)
