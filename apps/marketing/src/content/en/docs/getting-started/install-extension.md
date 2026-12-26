---
title: Install the browser extension
description: Set up Bittery in Chrome, Edge, or Brave to fill in and save passwords on websites.
order: 2
---

Use the extension to fill in logins and save new passwords without leaving the website. You’ll need a [Bittery account](/docs/getting-started/create-account) and Chrome, Edge, or Brave based on Chromium 127 or later.

## Install the extension

1. **Download the [ZIP file](https://github.com/bittery-org/bittery/releases/latest/download/bittery-extension.zip).** Unzip it into a folder you can leave in place.
2. **Open your browser’s extensions page.** In Chrome, go to `chrome://extensions`. Turn on **Developer mode**, select **Load unpacked**, and choose the folder.
3. **Update this copy manually.** When there’s a new release, replace the files in the folder. On the extensions page, click the reload arrow next to Bittery.

## First sign-in

1. **Pin Bittery.** Select the puzzle piece in your toolbar, then the pin next to Bittery. Click the Bittery icon.
2. **Sign in.** Enter the [full server address](/docs/self-hosting/address), including the part after the `#`. You’ll need your email address, Secret Key, and master password. Your Secret Key is on your Emergency Kit.

If you’re already signed in to the desktop app on this computer, choose **Connect to the desktop app** instead. Confirm it there with your fingerprint or master password. This connects every account that’s open in the desktop app. While both are running, they lock and unlock together. To turn this off, go to **Connect to the browser** in the desktop app’s settings.

> **Important:** Only approve a connection you just requested in your browser. Anyone who connects gets access to those accounts.

## Fill in a login

Click a username or password field. Bittery lists the logins that match the site. Select one to fill it in. If nothing matches, no list opens. If Bittery is locked, the list lets you unlock it.

- **Type to search.** If you have several logins, type part of the username or title in the username field.
- **Use the keyboard.** In an empty field, **Enter** fills in the highlighted login. Press the down arrow to move into the list and **Escape** to close it.
- **Choose a different login.** **Another login** at the end of the list shows all the others.

A login saved for another address on the same website shows that address. Bittery never highlights it, so you have to choose it yourself.

You can also fill in logins from the Bittery icon in the toolbar. An **exclamation mark** on the icon means that nothing matches, but you have a login for an address that looks similar. Open Bittery and compare the two addresses.

Cards and addresses have a list too. Each row tells you what Bittery will fill in.

The extension decrypts your password on your device. It doesn’t tell your server where you fill something in.

### Use a shortcut

Press `⌘⇧L` on a Mac or `Ctrl+Shift+L` on Windows and Linux to fill in the login you last used on the page. This works right away if the login is saved for exactly this address and the page is encrypted. Otherwise, you choose from the list. You can change the shortcut at `chrome://extensions/shortcuts`.

### Right-click a field

Right-click a field and choose **Bittery**.

- **Fill in the login** fills in the username and password.
- **Only the username**, **Only the password**, or **Only the code** fills in this one field.
- **Strong password** generates a new one.

The last four also work in text fields that Bittery doesn’t recognize.

### Set up one-time codes

When a website shows a QR code, click the field for the first code and choose **Set up one-time codes**. Bittery reads the QR code from the visible part of the page and shows which login will get it. Select **Set up**, and Bittery fills in the first code. The page must be encrypted, and you need a login for exactly this address that doesn’t have codes yet.

## Save a new password

When you sign up for a website or change your password, Bittery suggests a strong one. After you sign in with something new, it asks if you want to save it. Select the vault name to choose a different vault.

If only you can see the vault, Bittery saves a login with a password it generated without asking and tells you where. To add an item yourself, open Bittery from the toolbar and select **New**.

## If a field stays empty

1. **Make sure Bittery is unlocked.** Reload the page if it was open when you installed the extension.
2. **Open the extension.** If you see **Show the fields**, select it and point out the fields on the page.
3. **Copy and paste the sign-in details** from the item if you still need to. Bittery clears a copied password from the clipboard after 30 seconds.
