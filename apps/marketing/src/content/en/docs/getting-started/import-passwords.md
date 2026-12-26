---
title: Import passwords
description: Move items from 1Password, Bitwarden, KeePassXC, Chrome, or Firefox into new or existing vaults.
order: 3
---

You choose where your items go before you import them. Bittery reads the file and encrypts the items on your device before sending them to your server.

> **Important:** Anyone who opens the export file can read your passwords. Keep it on your device. Once you’ve moved everything over, delete the file and empty the trash.

To leave out individual items, delete them in your current app before you export. Save attachments yourself. No import brings them over, not even from a Bittery export.

## Choose a file format

| Where are your passwords? | What to export |
|---|---|
| 1Password | `.1pux` |
| Bitwarden | `.json` or `.csv` from your individual or organization vault |
| KeePassXC 2.0 or later | `.csv` |
| Chrome or Chromium | `.csv` |
| Firefox | `.csv` |

Bittery can’t read KDBX databases from KeePassXC or KeePass. It also doesn’t support CSV files from KeePass 1.x, KeePass 2, LastPass, Dashlane, Safari, or Apple Keychain.

## Export from your current app

### 1Password

Choose **1PUX** when you export. This brings over custom fields and the secret keys for one-time codes. Bittery skips documents and attachments, so save those separately.

### Bitwarden

Export your **individual vault** or an **organization vault** as JSON or CSV. We recommend JSON because it also includes cards, identities, and password history. Turn off password protection and encryption for this export. Leave out attachments. Bittery can’t read encrypted exports or ZIP files with attachments.

### KeePassXC

1. **Open your database.** Check the Recycle Bin. If you no longer need the deleted items, empty it before exporting. Otherwise, they’ll appear in the export without any indication that you deleted them and arrive as an ordinary group.
2. **Choose Database → Export → Export to CSV.** In a terminal, `keepassxc-cli export --format csv` followed by the path to your database creates the same export. Use KeePassXC 2.0 or later.
3. **Check your one-time codes.** KeePassXC includes the keys in CSV exports starting with version 2.6.3. For Steam, Bittery imports the key but can’t use Steam’s custom alphabet. The codes will differ. The preview flags each affected item.

The file includes the group, title, username, password, URL, and notes. Bittery skips the icon and the dates the item was created and modified.

KeePassXC leaves custom fields, attachments, tags, expiration dates, and password history out of the CSV file. If you also have the data in 1Password or Bitwarden, you can import custom fields from there. Save attachments separately.

> **Note:** KeePass 1.x and KeePass 2 also produce CSV files, but their columns differ from KeePassXC’s. Bittery rejects those files.

### Chrome and Chromium

1. **Open the password manager.** In Chrome, go to `chrome://password-manager/settings` or choose **Settings → Passwords and autofill → Google Password Manager → Settings**. In Chromium without Google Password Manager, choose **Settings → Autofill and passwords → Password Manager → Settings**.
2. **Download the file.** Under **Export passwords**, select **Download file**.

Chrome exports only logins. It leaves out passkeys, keys for one-time codes, and groups. If you saved one login for several related sites, Chrome writes one row per domain. Each row becomes a separate item.

### Firefox

1. **Open `about:logins`.** In the **⋯** menu, choose **Export Logins…** or **Export Passwords…**.
2. **Save the CSV file.** It might be named `logins.csv`.

Firefox exports website logins. Bittery imports the URL, username, and password and names each item after the website. For HTTP authentication, it also saves the realm in the **HTTP Realm** field.

The file doesn’t include custom item names, notes, folders, or keys for one-time codes. Bittery skips internal details like the form’s destination, the item ID (GUID), and the dates the login was created, last used, and last changed.

> **Note:** If you use Firefox Sync, the file may include an item for `chrome://FirefoxAccounts`. It contains your sync keys. Bittery skips it and lets you know in the preview.

## Import into Bittery

Use a computer for this step. The mobile apps can’t import files.

1. **Open Settings** in the web or desktop app. Under **Data**, select **Import** and choose the app you exported from.
2. **Open your export.** Select **Choose a file** and find the file you saved. Bittery shows you a preview before saving anything.
3. **Review the items and warnings.** For each vault in the file, choose a new or existing vault in Bittery. Everyone with access to a shared vault can see what you put there.
4. **Confirm the import.** Bittery encrypts and saves the items. Check for anything missing and add those items by hand while you still have the file.

## How groups appear

| Source | What you’ll see in the preview |
|---|---|
| 1Password | Each vault appears separately. |
| Bitwarden | Folders or collections appear as vaults. Unassigned items appear under **No Folder** or **No Collection**. If an item belongs to several collections, the preview shows which one Bittery uses. |
| KeePassXC | Each group appears separately. Nested groups keep their full path. `Work/Servers` appears as a separate vault alongside `Work`. Items in the top-level group appear under **No Group**. |
| Chrome and Chromium | All items appear under **Chrome Passwords**. |
| Firefox | All items appear under **Firefox**. |

## After import

1. **Delete the export file** once all your items are in Bittery. Empty the trash.
2. **Try a few logins.** Visit the websites and sign in with the imported details.
3. **Organize your vaults.** Check who should have access. The file doesn’t include your old sharing permissions.
4. **Remove old copies if you want to.** Wait until you’re sure you have everything you need before deleting passwords from your old app.
