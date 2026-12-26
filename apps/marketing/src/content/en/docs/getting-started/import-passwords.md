---
title: Import passwords
description: Move passwords, one-time codes and attachments into Bittery. Choose a file format and review the preview before importing.
order: 3
---

Open **Settings → Data → Import** in the web or desktop app. Choose the app your data comes from. Bittery reads the file on your device. Once you confirm the preview, Bittery encrypts the items and sends them to your server.

## Which file should I choose?

| App | File | What comes over |
|---|---|---|
| KeePass or KeePassXC | **.kdbx** | Groups, logins, notes, custom fields, tags, one-time codes and attachments |
| Bitwarden | **Password-protected JSON**, plain JSON or CSV | Folders, collections, logins and notes. JSON also includes cards, identities and password history. |
| 1Password | **.1pux** or CSV from 1Password 8 | 1PUX also includes vaults, custom fields and files. CSV is limited to logins and passwords. |
| Apple Passwords or Safari | CSV | Title, website, username, password and, when present, notes and one-time codes |
| Chrome or Chromium | CSV | Logins and any notes |
| Firefox | CSV | Logins and HTTP authentication realms |
| LastPass | CSV | Groups, favorites, logins, secure notes and any one-time codes |
| Dashlane | ZIP, folder or multiple CSV files | Logins, secure notes, payments, IDs and personal information |
| NordPass | CSV | Folders, logins, additional URLs, custom fields, cards, identities and notes |
| KeePassXC | CSV | Groups, logins, notes and any one-time codes |
| KeePass 1.x | CSV with the five standard columns | Title, username, password, website and notes |
| Bittery | .bttrx | Vaults and items with favorites, passkeys and included attachments |

**Protect your files.** CSV, 1PUX, BTTRX and Dashlane ZIP exports contain readable passwords. Keep these temporary copies on your device. Leave columns and filenames unchanged. Spreadsheet apps can change leading zeros and special characters.

## Open an encrypted file

**KeePass and KeePassXC.** Choose the database itself. Bittery reads KDBX 3 and 4 with the database password and, if needed, a key file. If you use only a key file, leave the password blank. Hardware keys such as YubiKey and older KDB files are unsupported. Items in the recycle bin and previous versions stay in the database. The preview tells you how many were skipped. For AES-KDF, the web app supports up to 20 million rounds and the desktop app up to 100 million rounds. Use the desktop app if your database exceeds the web limit.

**Bitwarden.** Choose password-protected JSON when exporting. Enter the password you set for the export in Bittery. Only the original Bitwarden account can open account-restricted exports. Choose an export without ZIP attachments. Passkeys, SSH keys, archived and deleted items stay in Bitwarden.

The limit is 32 MiB per selection. BTTRX and 1PUX archives can be up to 256 MiB. Once unpacked, they can contain 32 MiB of item data and 512 MiB of attachments, with up to 100 MiB per attachment. Bittery skips oversized attachments in BTTRX and 1PUX archives and warns you in the preview. A KeePass key file can be up to 64 KiB. Bittery also limits the memory and processing time needed to unlock a file. If a file is too large, try exporting individual vaults where possible.

## What to check in your export

**1Password.** Choose 1PUX when possible. Bittery attaches files to their items and imports documents as secure notes with attachments. The 1Password 8 CSV includes favorites, tags and one-time codes. It leaves out custom fields, security questions, linked items and apps, and passkeys. Bittery skips archived items. Bittery skips SSH keys and warns you in the preview. Transfer them separately.

**Apple.** Choose the password CSV from Passwords or Safari. The Safari browsing-data ZIP is unsupported. Bittery reads one-time codes when the `OTPAuth` column contains a supported key. CSV leaves out passkeys.

**Dashlane.** Choose the original ZIP or the entire export folder. You can also select the CSV files together. The preview identifies missing and unknown files. If a recognized table is damaged, Bittery stops the entire import. Bank accounts become secure notes. Wi-Fi lists, passkeys and attachments stay behind.

**LastPass.** Structured notes such as cards retain their full text in a secure note. The preview flags these items.

**KeePass CSV.** In KeePassXC choose **Database → Export → Export to CSV**. The recycle bin can appear as an ordinary group. CSV leaves out custom fields, tags, attachments and password history. KeePass 1.x also leaves out groups and one-time codes. Custom column layouts and CSV from KeePass 2 are unsupported. Use the KDBX database for KeePass 2.

### Chrome and Chromium

1. **Open the password manager.** In Chrome, go to `chrome://password-manager/settings` or choose **Settings → Passwords and autofill → Google Password Manager → Settings**. In Chromium without Google Password Manager, choose **Settings → Autofill and passwords → Password Manager → Settings**.
2. **Download the file.** Under **Export passwords**, select **Download file**.

Chrome exports only logins. It leaves out passkeys, keys for one-time codes, and groups. If you saved one login for several related sites, Chrome writes one row per domain. Each row becomes a separate item.

### Firefox

1. **Open `about:logins`.** In the **⋯** menu, choose **Export Logins…** or **Export Passwords…**.
2. **Save the CSV file.** It might be named `logins.csv`.

Firefox exports website logins. Bittery imports the URL, username, and password and names each item after the website. For HTTP authentication, it also saves the realm in the **HTTP Realm** field.

The file doesn’t include custom item names, notes, folders, or keys for one-time codes. Bittery skips internal details like the form’s destination, the item ID (GUID), and the dates the login was created, last used, and last changed.

> If you use Firefox Sync, the file may include an item for `chrome://FirefoxAccounts`. It contains your sync keys. Bittery skips it and lets you know in the preview.

## Review and import

1. **Read the warnings.** Check for missing files and one-time codes. Special settings such as the Steam alphabet can produce different codes. Bittery saves unreadable keys in a hidden field when possible.
2. **Choose the destination vaults.** Pick new or existing vaults. The preview counts items whose titles already appear in the selected vault. Bittery keeps both items. Nested groups like `Work/Servers` keep their full path. When an item belongs to several Bitwarden collections, the preview shows which one Bittery uses. Previous sharing permissions stay behind. Everyone with access to the destination vault can see the imported items.
3. **Confirm the import.** Keep the page open until the attachments finish uploading. If interrupted, choose the same files again to continue.
4. **Check the result.** Try a few logins and one-time codes and open the attachments. Then delete temporary unencrypted export copies and empty the trash. Keep your original database and key file.
