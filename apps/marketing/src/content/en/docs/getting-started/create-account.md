---
title: Sign up
description: Create your account and save your Emergency Kit with your Secret Key and Recovery Key.
order: 1
---

Once you’re signed in, you can start saving items in your vault. Your Emergency Kit helps you sign in on a new device or get back into your account if you forget your master password.

## What you need

- **An email address** to identify your account. If your server sends email, you’ll also need access to that inbox.
- **A safe place for your Emergency Kit**, such as a locked drawer for a printed copy.

## Where are you starting?

- **On this computer.** In the [desktop app](/apps), choose **On this computer** to start a [private server](/docs/self-hosting/desktop). You can create your account offline.
- **On a server you set up with Docker.** Choose **I have an address** in Desktop. Paste the whole link from the terminal, choose **Continue**, then **Let’s go**. If your browser trusts the server’s certificate, you can also open the [whole address](/docs/self-hosting/address) in your browser.
- **With an invitation.** Open the link your team sent you.

## Create your account

The first account on a new server gets the **Owner** role.

1. **Enter your name and email address.** An invitation already includes your email address. You’ll use it to sign in and recover your account.
2. **Choose a master password.** Try a long sentence only you know and don’t use anywhere else. Bittery requires at least eight characters. We recommend at least 14. Bittery never stores your master password or sends it to the server.
3. **Save your Emergency Kit.** Select **Download** before you create the account. Open the PDF or print it. Your full server address is at the top. Below it you’ll find your Secret Key, in the format `A3-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX`, followed by your Recovery Key.
4. **Check your Emergency Kit.** Enter the last five characters of your Secret Key, or choose **Later**. This checks the Secret Key, not the Recovery Key. Select **Open Bittery**. Bittery creates your account and sets up your first vault.

> **Important:** No one can retrieve lost keys for you. Keep the sheet somewhere safe. Don’t send it by email or chat or save it in a shared folder. If you create a new kit later, throw the old one away. Its Recovery Key no longer works.

## Your sign-in details

| What you use | When you need it | Can you change it? |
|---|---|---|
| Master password | Unlock Bittery on a device you’ve used before. | Yes. See [Change your master password](/docs/account/change-password). |
| Secret Key | Sign in on a new device with this key and your master password. | Yes, you can generate a new one. |
| Email address | Identifies your account and helps your device derive your keys. | Yes. |
| Recovery Key | Recover your account with this key. If your server sends email, you also need a code from your inbox. | Yes, with a new Emergency Kit. |

Your device uses your master password, Secret Key, and email address to derive a key with 600,000 rounds of PBKDF2. From that key it derives two more. One is for signing in. The other unlocks your vault keys. See [How encryption works](/docs/security/encryption-overview) for details.

## Forgot your master password?

Whoever runs your server can’t reset it for you, but you can set a new one yourself. Choose **Forgot your password?** when you sign in. You need the Recovery Key from your current Emergency Kit. If your server [sends email](/docs/self-hosting/configuration#email), you also need a code from your inbox. Choose a new master password and save the new Emergency Kit. Bittery replaces both your Secret Key and Recovery Key and ends all existing sessions. Each Recovery Key works only once.

## Your first items

You can now add passwords and secure notes, [import existing passwords](/docs/getting-started/import-passwords), or [install the browser extension](/docs/getting-started/install-extension) to fill in logins on websites.
