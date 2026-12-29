---
title: What the server can read
description: See what’s in a copy of the database and how to compare eight words before sharing a vault.
order: 1
---

Someone who copies your server’s database can’t use it to read your items. Your device encrypts them before sending them to the server. When you share a vault, there’s one point where you trust the running server. It tells your app which public key belongs to the other person.

## What zero knowledge means here

Bittery encrypts and decrypts passwords, notes, and other items on your device. Your master password, full Secret Key, and master unlock key stay on that device. Even when you sign in, Bittery uses SRP-6a to verify your credentials without sending your master password to the server.

The person running the server can’t reset your master password for you. If you forget it, you’ll need the Recovery Key on your Emergency Kit. If your server sends email, you’ll also need a code from your inbox.

## How your device opens a vault

1. **Your device derives a key.** It combines your master password and Secret Key and uses your email address as a salt. It runs Argon2id, which needs 48 MiB of memory for every try.
2. **That key yields two separate keys.** HKDF with SHA-256 produces an **auth key** for sign-in and a **master unlock key** for unlocking your vault keys and private key.
3. **Your device unlocks the vault key.** Each vault has a random 256-bit AES key. The server stores a separately encrypted copy for each person with access. Your master unlock key opens your own vault keys. For a vault shared with you, your device uses your private key.
4. **The vault key opens your items.** Each time you save an item, your device encrypts it with a fresh random value. For items and attachments, it also checks that the data belongs to the right vault, object, type, version, and person. Swapping encrypted data between items makes this check fail.

At sign-in, Bittery checks the version (`schemaVersion`), algorithm (`algorithm`), and number of rounds (`iterations`). Your device remembers these settings after your first successful sign-in. For example, it will reject a later request to use fewer rounds. It checks the SRP salt separately. See [How encryption works](/docs/security/encryption-overview).

## What’s in the database

| Data | What the server sees |
|---|---|
| Name and email address | Both in plain text |
| Team and vault names | Plain text |
| Secret Key and Recovery Key | The first part of each as a hint, such as `A3-XXXXXX` and `R1-XXXXXX` |
| Account recovery | A hash for verification and an encrypted copy of the master key |
| Devices | Name, browser, operating system, IP address, and last activity |
| Files | Size and who uploaded them. Names, file types, and contents are encrypted. |
| Share links | The email addresses a link is for, and when it was opened |
| Sign-in data | The SRP salt and a verifier that doesn’t reveal your master password |
| Items | Vault, type, favorites, who last changed the item and when. Contents are encrypted with `AES-GCM-AAD-V1`. |
| Vault keys | Encrypted with `AES-GCM-AAD-V1` or, for other members, X25519 with ML-KEM-768 |
| Private key | Encrypted with `AES-GCM-AAD-V1` |
| Public key | Plain text so others can share vaults with you |

Keep secrets out of vault names. Your server can also read each vault’s icon and color.

## Icons and data leaks

To get a website icon, the app sends your server the domain name. The server keeps a shared list of icons. The list doesn’t identify who requested each icon, but the operator can see the IP address that made the request. To stop these requests, turn off **Load icons of websites** under **Settings → This device**. Bittery then shows letters instead.

You can turn on data leak checks separately on each device. Your device sends the first five characters of a password’s SHA-1 hash directly to Have I Been Pwned. The service sees your IP address and, on the web, your server’s address. Your device checks the response and keeps the result to itself.

## Where you trust the server

When you share a vault, your device encrypts the vault key with the other person’s public key. Someone who controls the running server could substitute their own key on the first exchange. They could then read the shared vault, including items you add later. This doesn’t affect vaults you keep to yourself.

Your device remembers the first key it sees for each account and rejects any different key later. It remembers the key even if you sign out and back in, as long as your account stays on the device.

On a new device, or if you remove your account and add it again, Bittery asks the server for that first key again. If the other person creates a new account, it has a new key.

## Before you share

You can check that your device has the right key by comparing eight words. Do this over the phone or in person before you first share a vault.

1. **Find the other person’s eight words.** Select **Eight words** when you share or open that person’s page in **Team**.
2. **Ask them to read their own words aloud.** They’ll find them under **Settings → Access → Your eight words**.
3. **Compare all eight words in order.** If they match, you can share the vault. Neither of you needs to enter or confirm anything in Bittery for this check.

> **Important:** If even one word differs, don’t share the vault. Tell whoever runs your server. Bittery displays the words but can’t tell whether you’ve compared them.

## What the server controls

The server decides what to send you. It can leave items out, show an older version, or attach a file to a different item in the same vault. A device with a newer copy can flag a discrepancy. A new device has nothing to compare against.

## What you can do

[Keep your server up to date](/docs/self-hosting/updating) and [limit access](/docs/self-hosting/address) to your team if you can. Encryption depends on being able to trust your device and the app. Anyone who can replace the web app on the server can change the code your browser runs.
