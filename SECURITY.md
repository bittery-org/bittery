# Security

Bittery encrypts and decrypts vault data on your device. Your account password, full Secret Key, and Master Unlock Key are not sent to the server. Sharing a vault trusts the server in one point: it tells your app the public key of the other person. Whoever controls the server at that moment can put a key of their own in its place and read that vault. See [Shared Vaults (Teams)](#shared-vaults-teams).

This document describes the security architecture, cryptographic design, and vulnerability reporting process.

## Reporting a Vulnerability

If you discover a security vulnerability, please report it responsibly:

- **Email**: developer@qrawall.com
- **Do not** open a public GitHub issue for security vulnerabilities
- Include steps to reproduce, affected versions, and potential impact
- You will receive an acknowledgment within 48 hours
- We aim to provide a fix or mitigation within 7 days for critical issues

We appreciate responsible disclosure and will credit reporters (with permission) in release notes.

## Security Model Overview

Bittery uses a **dual-key architecture**: your master password and a randomly generated **Secret Key** are both required to derive your account encryption keys. A stolen database snapshot alone does not provide either of them or enable decryption of your vault data. The dual-key design does not cover somebody who controls the running server and hands out a false public key when a vault is shared for the first time. Vaults that nobody shares are not affected: your device takes no key for them that somebody else has made, unless you say yes to it.

### What the Server Stores

| Data | Format | Can the server read it? |
|------|--------|------------------------|
| Email address and name | Plaintext | Yes |
| Vaults: name, icon, color, who is in it with which role | Plaintext | Yes |
| Items: which vault, category, times of changes, star, who changed it last | Plaintext | Yes |
| Files: size and who uploaded them. Their names are encrypted | Plaintext | Yes |
| Websites whose icon an app asked for | Plaintext | Yes, see [Website Icons](#website-icons) |
| Devices: name, browser, system, IP address, time of the last use | Plaintext | Yes |
| Email address that a share link is for, and who opened it when | Plaintext | Yes |
| Secret Key hint | First segment only (`A3-XXXXXX`) | Partial (for UX) |
| Recovery Key hint | First segment only (`R1-XXXXXX`) | Partial (for UX) |
| Recovery Key proof | SHA-256 of a value derived from the Recovery Key | No (only hash stored) |
| Master key, for a recovery | AES-GCM-AAD-V1 encrypted with a key from the Recovery Key | No |
| SRP salt and verifier | Hex strings | Cannot recover password |
| Public key | Plaintext | Yes (needed for sharing) |
| Private key | AES-GCM-AAD-V1 encrypted | No |
| Vault encryption keys | AES-GCM-AAD-V1 encrypted, or wrapped for the public key of a person | Not from what is stored. For shared vaults see below |
| Vault item data | AES-GCM-AAD-V1 encrypted | Not from what is stored. For shared vaults see below |
| Shared item snapshots | AES-GCM-AAD-V1 encrypted | Not from what is stored. For the running server see [Secure Sharing](#secure-sharing-share-links) |
| Session tokens | SHA-256 hashed | No (only hash stored) |

A stolen copy of the database opens nothing. The running server is another matter for vaults that are shared: it names the public key of the person who gets a vault. A server under somebody else's control can name a false key when a vault is given to a person for the first time, and then read that vault. Bittery does not promise that whoever runs the server can never read a shared vault. Anybody who wants to be sure compares eight words with the other person. See [Shared Vaults (Teams)](#shared-vaults-teams).

Whoever runs the server also sees everything that the table calls plaintext, and when you use Bittery. So do not put a secret into the name of a vault.

Keeping strangers away from the server therefore matters. Run it where only your team can reach it if you can, and keep it up to date.

These protections assume an authentic, uncompromised client. They do not protect against malicious client code, a compromised device, or someone obtaining plaintext that was already disclosed. In particular, a server that can replace the Web client's delivered JavaScript can bypass client-side protections.

### Who Reaches the Server

The whole address includes a shared secret after the `#`. A server-generated secret has 20 random characters, about 99 bits. The server checks the matched route and HTTP method before reading the request body. Anyone who can reach the server can read `/`, `/healthz` and `/api/meta`. The metadata describes API versions, limits and capabilities, including mail delivery and support for plain HTTP. It does not disclose whether anyone has registered. Web assets are served separately.

The four recipient operations are available without the secret when an administrator allows share links. Pictures and file transfers can use the narrower credentials described below. See [ADR 0018](docs/adr/0018-the-address-opens-the-server.md#which-requests-get-through).

- **Files with a signed address** are the one addition on a server that keeps them in its own folder, as the image for one container does. The server signs for exactly one file, method and end, and for an upload also its type and size, with a key made from `JWT_SECRET` (HMAC-SHA256). An address for an upload takes one file, once: whatever is stored under it is never replaced. An address for a download lives for five minutes, also if the person loses access in that time. Both hold for S3 storage as well. The door opens only for such a request. What comes back is encrypted, and a browser never shows it as a page.
- **It is a first door.** It replaces neither the sign-in nor any key. Whoever knows it can reach the sign-in.
- **Browsers** exchange it once for a cookie (`__Host-`, `HttpOnly`, `Secure`, `SameSite=Lax`). No script can read the cookie itself, but the page of Bittery can ask the server for the secret, because it shows the address on the Emergency Kit and in the settings. Apps keep it beside the address of the account and send it as the header `Bittery-Door`, to that server only and after no redirect.
- **Pictures** in an app cannot send a header, so their address has a key derived from the secret (HMAC-SHA256). It opens pictures and nothing else.
- **What still knows it:** the history of a browser, everybody who was ever on the server, and any proxy of yours that logs headers. A link that opens the desktop app is an argument of its start on Linux and Windows, so other programs of the same computer can see it in the list of processes for as long as that takes.
- **A new secret closes the server for every device** until somebody opens the new address there. That includes a device that was signed out, or whose user was removed or deleted their account, and has not heard of it yet: it cannot be told to delete its data any more. So sign out or remove first, wait until the device was online, and change the secret then. A device that stays offline keeps its encrypted copy.

### What Clients Do Not Send to the Server in Plaintext

- Account password
- Full Secret Key
- Master Unlock Key
- Vault encryption keys (decrypted)
- Private key (decrypted)
- Plaintext passwords, notes, or anything else that is written in an item, with one exception: the websites, for their icons

### Website Icons

Web and Desktop can show the icon of a website beside a login. They ask your server for it with the name of the website, such as `example.com`, and never with the rest of the address, your user name or who you are. The server fetches the icon from the website, keeps it for everybody and renews it after 30 days. So the server knows which websites its users have logins for. The list does not say whose they are, but whoever runs the server can see in its requests which address asked. The websites themselves only hear from the server.

Icons, and the pictures of vaults and teams, stay in the memory of the app and go with the next lock. The server tells browsers not to store them, because their addresses would name the websites on the disk.

Whoever does not want that turns off "Load icons of websites" in the settings. It counts for one account on one device. The app then asks for no icon on any page and shows a letter instead.

The Extension uses the browser’s [local favicon API](https://developer.chrome.com/docs/extensions/how-to/ui/favicons) for this setting. The popup asks for the origin alone and never sends an icon request to the Server. You can turn icons off separately for each Account in that browser profile.

### Data Leaks

Bittery can look for your passwords in known data leaks. The check is off until you turn it on, for each device. Your device then asks the service [Have I Been Pwned](https://haveibeenpwned.com/Passwords) itself. It sends the first five characters of the SHA-1 hash of a password and compares the answer on the device. It sends no name, no cookie and no key, asks for padded answers, and asks in random order.

- **The service** sees five characters and an address on the internet. Many different passwords share the same five characters. When you use Bittery in a browser, the browser also tells it the address of your Bittery server.
- **Your server** hears nothing. It knows whose passwords these are, and for somebody who knows that, five characters make guessing a password easier.
- **The result** stays on your device, encrypted like everything else there.

## Cryptographic Architecture

### Key Derivation

Your master password is brought into one spelling first (Unicode NFKC), because an "ü" is one character on some keyboards and two on others. Upper and lower case count, and nothing is cut off at the ends. Characters that only look different become the same, for example the different kinds of spaces. The password and your Secret Key are then combined into a single input using length-prefixed concatenation (preventing collision attacks) and processed through two stages:

1. **Argon2id** with 48 MiB of memory, six passes and one lane, producing a 256-bit master key. The salt is a SHA-256 of a label and your email address in one spelling
2. **HKDF-SHA256** splits this master key into two purpose-specific keys:
   - **Auth Key** (info: `"bittery-auth-key"`) — used for SRP-6a authentication
   - **Master Unlock Key** (info: `"bittery-unlock-key"`) — encrypts your vault keys and your private key

Argon2id needs its memory for every single guess, which is what makes guessing on graphics cards expensive. The numbers are above what [OWASP recommends](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html), and [ADR 0021](docs/adr/0021-argon2id-and-a-sign-in-for-one-server.md) says why they are not higher. The keys and intermediate values of this derivation are erased from memory with the Rust `zeroize` crate. Three things are not: a few characters at a time while the spelling of your password is unified, the numbers that the SRP-6a proof calculates with, because the library for them has no way to do it, and in a browser the copies of your password and of keys that JavaScript has held. They go when the memory is used again or the page is closed.

### Secret Key

Format: `A3-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX`

- **Version prefix**: `A3` (version 3)
- **Character set**: Base32 (`A-Z`, `2-7`). The digits `0`, `1`, `8` and `9` never appear, so an `O`, `I`, `L` or `B` is always a letter
- **Entropy**: 135 bits from a cryptographically secure random generator
- **Storage**: Made on your device at the signup. The server gets only the first segment (`A3-XXXXXX`) as a hint, so 105 bits stay unknown to it. Your devices keep the whole key, see [Data Storage](#data-storage)

The Secret Key ensures that even a weak master password cannot be brute-forced from the server database alone — an attacker would need both.

### Recovery Key

Format: `R1-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX`, with the character set of the Secret Key and 185 bits from a cryptographically secure random generator. It gives two values that say nothing about each other:

- **Encryption key**: PBKDF2-SHA256 with 100,000 iterations and your lowercase email as the salt. It encrypts the master key, and the server stores only the result.
- **Proof**: HKDF-SHA256 without a salt (info: `"bittery-recovery-key-proof-v1"`), 32 bytes. The server stores only its SHA-256.

**A recovery** needs a code from your email and the Recovery Key. The code alone changes nothing: whoever sets a new master password has to send the proof, and the server compares it in constant time. A wrong one counts like a wrong code. Your device opens the master key itself and sends neither it nor the Recovery Key.

**On a server that sends no email the Recovery Key alone is enough.** The proof takes the place of the code, with the same limit for wrong tries, and before the right one the server hands out nothing. The key is random and too long to guess, but your Emergency Kit is then all that somebody needs who reaches the server. Keep it where nobody else finds it, or set up email. A server that sends email never accepts the Recovery Key without the code.

**Enter it only at the address on your Emergency Kit.** Unlike a sign-in, a recovery does not name the server that it is for. A server that you were lured to could use the proof at yours, if it also knows the secret part of your address and, where your server sends email, gets the code from you. It opens no vault with that, because the proof decrypts nothing. But it could set another master password, and you could lose the account.

**A Recovery Key counts once.** You save a new kit with a new Secret Key and a new Recovery Key first. The new password and both keys then replace the old ones in one step, every session ends, and you get an email that it happened, if the server sends any. A new master password, email address or Secret Key ends the Recovery Key as well.

### Symmetric Encryption

Bittery uses **AES-256-GCM** for symmetric encryption. Serialized payloads use the algorithm identifier **`AES-GCM-AAD-V1`**.

- **Key size**: 256 bits
- **IV/Nonce**: 96 bits, cryptographically random, generated fresh for every encryption operation
- **Authentication**: GCM provides authenticated encryption (AEAD) — tampering is detected automatically
- **Context binding**: Items, and the key, the name and the type of an attachment, are bound to deterministic entity context (`vaultId`, `entityId`, `entityType`, `version`, `userId`) to prevent ciphertext swapping across entities
- **Output format**: JSON containing base64-encoded ciphertext, IV, and algorithm identifier

**The content of an attachment** has a format of its own, because a file is too large to open in one go. It is sealed in pieces of 64 KiB, each with AES-256-GCM and a tag of its own, under a key that is made anew for every upload and bound to the vault, the attachment and the person who uploaded it. Nothing of a piece is used before its tag was checked. Pieces cannot be exchanged, left out or added, and a file that was cut off is refused. The format is in [ADR 0022](docs/adr/0022-attachments-are-sealed-in-pieces.md).

### Asymmetric Encryption

Each user has a key pair that combines **X25519** and **ML-KEM-768**. Other users wrap shared vault keys for the recipient’s public key. The client also [wraps keys for its own account](packages/client-runtime/crates/bittery-client-core/src/runtime/vault_key.rs) to preserve pending edits and drafts.

- **Method**: HPKE ([RFC 9180](https://www.rfc-editor.org/rfc/rfc9180)) in base mode, with X-Wing (`0x647a`), HKDF-SHA256 and AES-256-GCM. Wrapping the same key twice gives two different results
- **Public key**: 1,216 bytes, stored on the server as `BPK1-` and Base64 (needed for vault sharing)
- **Private key**: a seed of 32 bytes. It is encrypted with the Master Unlock Key (`AES-GCM-AAD-V1`) before it is stored on the server
- **Context binding**: a wrapped key opens only for the vault, the person and the version of the key that it was made for. So the server cannot pass the key of one vault off as that of another

**What this is for.** Somebody may copy a database today and wait for a quantum computer. X25519 would fall to it, as RSA would have. ML-KEM is made to withstand one, but it is young. Together they keep the vault key secret as long as one of the two holds.

**What it does not cover.** It protects the keys of shared vaults against somebody who records now and computes later. It does not make everything in Bittery safe from a quantum computer:

- The sign-in (SRP-6a) encrypts nothing. Somebody who has the database and such a computer could sign in as you, and would get what is encrypted, but not the keys for it.
- Whether the connection to your server uses a method of this kind depends on the browser, the system and the proxy.
- X-Wing and its use in HPKE are still drafts, and nobody has audited the libraries for them independently.

The decision, the formats and what speaks against it are in [ADR 0019](docs/adr/0019-vault-keys-for-people-use-x25519-and-ml-kem.md).

### Account and Vault Cryptography in Rust

The [Rust crypto core](packages/crypto/core) implements the account and vault formats across platforms.

| Platform | Binding |
|----------|---------|
| Web | WebAssembly (WASM) |
| Server | Native Rust |
| Desktop, Android and iOS | Native Rust |

[ADR 0001](docs/adr/0001-single-rust-crypto-core-for-every-platform.md) describes the scope and the tests that check compatibility.

## Authentication

### SRP-6a Protocol

Bittery uses the **Secure Remote Password (SRP-6a)** protocol ([RFC 5054](https://www.rfc-editor.org/rfc/rfc5054)) for authentication. SRP is a zero-knowledge proof protocol — the server verifies you know your password without ever receiving it, not even as a hash.

**Parameters**:
- **Prime group**: 4,096-bit safe prime (RFC 5054 group)
- **Generator**: g = 5
- **Hash**: SHA-256

**How it works**:

1. During **signup**, the client computes an SRP verifier (`v = g^x mod N`, with `x` from HKDF-SHA256 over the Auth Key and the salt) and sends it to the server along with a random salt. The server stores only the salt and verifier.
2. During **login**, a Diffie-Hellman-like key exchange occurs:
   - Client and server exchange ephemeral public values
   - Both sides independently compute a shared session key
   - Client sends a proof that it knows the password (without revealing it)
   - Server verifies the proof and responds with its own proof
3. If successful, the server creates a random **session token** for the client and keeps only its SHA-256 hash.

**The proof is for one server.** It contains the name of the server that your device means: its TLS key on a device that was paired with it, and its address everywhere else. A server refuses a name that is not its own. So a server that you were lured to cannot pass your sign-in on to the real one. For that your server has to know its addresses, from `WEB_APP_URL` and `CORS_ORIGIN`.

At no point does the server see the password or the Auth Key. The verifier only lets somebody test guesses, and each guess needs the right Secret Key as well.

### No Second Factor Yet

Bittery sign-in has no second-factor challenge. The one-time codes and passkeys you keep in a vault are for other sites.

Signing in on a new device requires your email address, master password and Secret Key. An Emergency Kit can contain the Secret Key, the Recovery Key or both. Anyone with your current [Recovery Key](#recovery-key) and access to your email can set a new master password. On a server without email, the Recovery Key alone is sufficient once someone reaches the server.

### Login KDF Policy and Pinning

During login challenge (`startLogin`), the server returns explicit KDF parameters (`schemaVersion`, `algorithm`, `memoryKib`, `iterations`, `parallelism`, `salt`).

The client enforces:
- `schemaVersion` must be `2`
- `algorithm` must be `argon2id`, with a `parallelism` of `1`
- `memoryKib` must fall within `49,152`–`98,304` and `iterations` within `6`–`12`. The upper bounds keep a tampered challenge from imposing unbounded work
- `salt` must be valid hex and at least 16 bytes
- after the first successful login, the client pins the profile locally; later logins reject another schema or algorithm, less memory and fewer iterations. A higher number replaces the pinned one once the login has succeeded

The salt is not pinned, because a new password brings a new one. It protects only the proof that you know the password: the keys that open your vaults are derived with your email address as the salt, and a different salt from the server makes the login fail.

This blocks KDF downgrade/tampering attempts if the login challenge path is manipulated.

The client bounds come from `packages/crypto/kdf-policy.json`, which the crypto core reads for the clients and the server. See `docs/kdf-policy.md` for the deployment policy behind the numbers.

### Session Management

- **Session token**: 256 random bits without any content. The server stores the SHA-256 hash and looks it up on every request, so a copy of the database holds no usable token
- **Session duration**: 24 hours on the web and 30 days in the apps for desktop and phones. An app that is in use renews its session when half of that is over
- **Device tracking**: Each session records platform, browser, system, device name and IP address. You see your devices in the settings
- **Revocation**: You can sign out each of your other devices, however often they have renewed their sessions. A new master password or email address ends every session, and a new Secret Key every other one
- **A session alone changes no credentials.** Whoever sets a new master password, email address, Secret Key or Recovery Key, or deletes the account, proves the current master password in the same request. You get an email about each new one, if the server sends any

### Signing Out a Device

You can sign out another of your devices, for example one that you lost. The server remembers why a session ended until it would have expired anyway, and tells the device that comes back with it. That device then deletes its keys, its encrypted copy, the Secret Key, and changes that it has not sent yet. It keeps your email address, your name, the server address with its secret part, and the random IDs of vaults and people with the checksums of their keys, to check them after the next sign-in. The same is left when you sign out yourself. Removing the account from the device deletes that as well. A browser does not erase at once what it deletes, see [What the Web App Stores](#what-the-web-app-stores-on-your-device). It needs no password for that and also does it while it is locked. The same happens on every device of a person who is removed from a team, or who deleted their account. If the server says that the account was deleted, the device keeps one record without a name or an address: random IDs of vaults and people, and the checksums of their keys. It counts if you can still sign in, because then the server was wrong, or lied. Every other end of a session keeps the encrypted copy and asks for the master password.

What this cannot do:

- **A device that never comes online again** keeps its encrypted copy. So does a browser that was closed: it keeps the session only as long as its tab is open, and nobody can be told anything without one.
- **If Bittery was unlocked** when the device went missing, somebody may have read what is in it. Change those passwords.
- **A server that was restored from a backup** does not know what ended after it. `./bittery restore` ends every session, so each device asks for the master password. But the server tells no device to delete anything, and people who were removed and share links that had ended are back until you end them once more. After any other way of restoring, so are devices that were signed out.

### What Phones Keep

An app on a phone keeps an encrypted copy of your vaults, so that it works without a connection. Titles, user names, addresses and everything secret in it are encrypted with your keys. Readable for whoever can read the files of the phone are the address of your server, the names of vaults and of the people in them with their email addresses, the kind of each item, IDs and times. The Secret Key, the session and what biometrics open are encrypted once more with a key of the device.

| | iOS | Android |
| --- | --- | --- |
| Key of the device | In the Keychain, for this device only, never in iCloud | In the Android Keystore, never exported. From Android 15 it works only while the phone is unlocked |
| Key for biometrics | In the Secure Enclave. A new face or finger makes it useless, and the code of the phone does not replace it | In the Android Keystore. A new face or finger makes it useless, and the code of the phone does not replace it |
| Files | Unreadable while the phone is locked | Encrypted by the system, and unreadable until the phone is unlocked for the first time after a start |
| Backups | Left out | Left out |

An attachment that you open or save on iOS lies decrypted in a folder of the app until you are done with it, because the system takes files only from there. It is unreadable while the phone is locked and in no backup. It goes when you close it and with the next lock of Bittery, and after a crash when the app starts again. A new Emergency Kit lies there until you have said where it goes. Bittery shows a PDF itself. Every other file is shown by Quick Look, a part of iOS, which can leave a copy of its own that Bittery cannot delete. On Android an attachment stays in memory.

To fill in other apps, iOS starts a process of its own that knows nothing of an open app, so it needs your face, your finger or your master password for each answer. On Android, Bittery fills in as long as it is unlocked, and only after you touched a login. While it is locked, it asks you to unlock and does not say whether there is a login. Android learns the names and user names of the logins that fit while it shows them, and for which host one was saved if that is not the page itself. It learns the password only of the one you touched.

If you choose suggestions above the keyboard on iOS, the system learns for which websites you have a login and with which user name, and for a passkey its ID and the ID of your account at that website. It never learns a password or a code. When you choose such a suggestion, iOS tells Bittery only the domain and not whether the page is encrypted. So Bittery cannot warn you there. It does in its own list, which you open with the key above the keyboard. iOS keeps this list itself and shows it while Bittery is locked. Without suggestions it learns nothing.

### The Clipboard

What you copy can be read by every program on the device. A password, a code and any other secret should not stay there, so Bittery clears the clipboard after 30 seconds. A user name or an address stays. How sure that is depends on the app:

- **The desktop app** clears it even when its window is closed.
- **The phone apps** do the same. On iOS the system does it, even if the app is gone.
- **The web app** can only try. The browser may refuse while you are in another window, and then Bittery tries again when you come back. If you close the page before that, the secret stays until you copy something else.

A program that keeps a history of the clipboard may keep a copy. The desktop app and the Android app mark a secret, so that such a program can leave it out.

### Travel Mode

For a journey you name the vaults that stay with you. The server then leaves every other vault out of everything it sends you, and your devices delete theirs as soon as Bittery runs there and is online, together with the passwords that Bittery made before the journey. A new sign-in does not bring them back, and neither does somebody who shares a vault with you on the way. Only your master password ends it. While it is on you cannot change your master password, your email or your Secret Key, because that has to reach every vault.

**Do not take the web app on such a journey as it is.** A browser only marks what a page deletes, and erases it some time later. Until then the names of vaults and of the people in them, and after a sign-out also your Secret Key, can stay in the files of the browser profile, where somebody with special tools finds them. Use the desktop app, which overwrites what it deletes in its database, or delete the browser profile before you leave and sign in with a new one.

A recovery is the exception. It needs your Recovery Key and, if the server sends email, a code from your email. It replaces every vault key that you have wrapped yourself. So the server then sends the ID and the wrapped key of every vault whose key you have wrapped yourself, also of those at home, but neither their names nor what is in them. Travel Mode stays on. Leave your Recovery Key at home if that matters.

The app does not show that something is missing. Somebody who reads the files of the device with special tools can still see that Travel Mode is on, which vaults stay, and for each vault the device has had an ID and two checksums, of its key and of the encrypted key. These say nothing about what a vault is called or what is in it, but there are as many as there were vaults. The device keeps them to check the keys of the vaults that come back. Names and stored items are deleted, and so is the number of items. So after the journey the app asks you when somebody else has replaced the key of one of them. Changes that the server has not taken stay, encrypted.

### Login Rate Limiting

Only refused sign-ins count, so nobody runs into a limit by signing in. The numbers for one address can be changed in the settings of the server:

- **One email from one address**: 10 refused sign-ins in 15 minutes
- **One address**: 20 refused sign-ins in 15 minutes, for all emails together, and 200 that are only started
- **One email from everywhere**: 100 refused sign-ins in an hour

The last number is high on purpose. Everybody who knows your email address can use it up, and until the hour is over the server refuses a new device of yours too. A device that is still signed in is not affected by any of these: it shows its session when you unlock it, and then only its own refused tries count, ten in 15 minutes. A browser has a session only as long as its tab is open. Guessing gains nothing from all this, because every try needs the Secret Key as well.

A sign-in counts as refused before the server looks at it, and is taken back if it was right. So many tries at the same moment are no more than one after the other. An IPv6 address counts together with all others of its /64 network. The server stores the email address as a SHA-256 hash for this, and the IP address as it is. It deletes both two days after the last try.

**A recovery** can be blocked in the same way, but only for one person an hour from one address: whoever knows your email address and the address of the server can ask for five codes in your name, and until the hour is over you get none. Each new code also ends the one before. On a server that sends no email five wrong Recovery Keys block it for 15 minutes instead, unless the settings of the server say otherwise.

**Codes from an email** take five tries. The server counts each before it compares the code. A share link for one email address gets five codes in its life. Everything that somebody does with share links without an account is limited to 300 requests in 15 minutes for each address.

**Whether an email address has an account** is not told. The first segment of the Secret Key, which a sign-in shows as a hint, exists for every address: where there is no account, the server makes one up that looks real and stays the same. There is one exception: on a server that sends no email, somebody who is signed in and wants to change their own address to one that is taken hears that it was not changed.

## Encryption Layers

```
Account Password + Secret Key + Email
        │
        ▼
   Argon2id (48 MiB, 6 passes)
        │
        ▼
   HKDF-SHA256 split
        │
   ┌────┴────┐
   ▼         ▼
Auth Key   Master Unlock Key
   │         │
   │    ┌────┴─────────────────┐
   │    ▼                      ▼
   │  Vault Keys          Private Key
   │  (AES-GCM-AAD-V1)    (AES-GCM-AAD-V1)
   │    │
   │    ▼
   │  Item Data
   │  (AES-GCM-AAD-V1, random IV per item, context-bound)
   │
   ▼
SRP-6a Authentication
(zero-knowledge proof)
```

### Personal Vaults

1. A random 256-bit vault key is generated when a vault is created
2. The vault key is encrypted with your Master Unlock Key (`AES-GCM-AAD-V1`) and stored in the `vault_key` table
3. Each item in the vault is encrypted with the vault key using AES-256-GCM with a fresh random IV and deterministic context binding

### Shared Vaults (Teams)

When you share a vault with another user:

1. You choose the person and the vaults, and confirm with one click. The app never gives access by itself, whatever the server says.
2. The Rust client runtime takes the public key of that person from the server. If this device has seen a key for them before, it has to be the same one.
3. The vault key is wrapped for their **public key** (see [Asymmetric Encryption](#asymmetric-encryption)) and stored in the `vault_key` table for them.
4. They open the vault key with their private key, which is encrypted under their Master Unlock Key.

An invitation carries no keys. It can name vaults, and after the person has joined, these vaults wait until somebody who manages them gives access.

**What the first key means.** The key pair of a user is made with the account and never changes. Your device remembers the first key it uses for an account and refuses every other one, when you share and when a vault key is replaced. This is stored locally for your own account and server. It survives locking, restarting the app, and signing out and in again. It says nothing about who is behind an account: somebody with a new account, or an account that only looks like theirs, has a new key, and your device takes it for a new person. A new device, or an account that is removed and added again, starts from what the server says then. A server cannot bring that about: if it says that your account was deleted, and you can still sign in, your device goes on with what it knew.

**What this does not cover.** The first key comes from the server. A malicious server operator, or an attacker who controls the server at that moment, can name a key of their own. Your app would encrypt the vault key for it, and they could read that vault and everything added to it. They could also pass the vault key on to the real person, so that everything looks right. This needs control over the running server. A stolen database is not enough, and vaults that nobody shares are not affected (see [below](#which-vault-key-an-app-uses)). The list of members comes from the server too. So a vault gets a new key only for people you have confirmed on this device: you gave them access here, or you were shown them in the list and said that it is right. Look at that list before you say so, and remove anybody you do not know. The name in the list comes from the server as well, and only the eight words tell who is behind it.

**Eight words, if you want to be sure.** Where you give access, and in the list of your team, you can open eight words for every person. Your own eight words are in the settings. They stand for the key: the SHA-256 digest of a label with a version and the bytes of the public key, read as a number and written with a list of 7,776 words, which gives 103 bits. Your own words are made on your device from your private key, and the words of somebody else from the key your device uses for them. Call the other person and compare. If the words differ, share nothing with them and tell whoever runs the server. There is nothing to confirm in the app, and nothing is blocked if you do not compare.

The decision behind this is [ADR 0017](docs/adr/0017-the-server-is-trusted-for-the-keys-of-other-people.md).

### Key Rotation

Losing access and replacing the key are two steps.

Someone who leaves a team, is removed from a team or vault, or deletes their account loses access at once: the server deletes their wrapped vault keys in a single transaction, and leaving or being removed from a team also ends their sessions. Nothing about keys can delay this.

Whoever removes a member can also lock their account, if it was made with an invitation of this team. A locked account gets no session, and recovery and its share links end. The server says so only to somebody who has proved the password. Nothing is deleted: the owner and the admins of the team can unlock it, and so does the end of the team. Locking cannot reach what the person has copied before, or a device that stays offline.

Each vault that others still use is then due for a new key, because the person may have kept a copy of the old one. Only an owner or admin of that vault can replace it, never the person who lost access. The app of whoever removed the member does it right away for the vaults they manage; every other vault asks its owners and admins to do it.

1. A new random vault key is generated on the device of the owner or admin
2. It is encrypted for every member you have confirmed on this device (for the public key of each of them, and with `AES-GCM-AAD-V1` for the own copy). If the server names somebody else, nothing is replaced: the app shows them in the list and asks you to look at it first. The same key for an account as before is needed too
3. All items in the vault are re-encrypted with the new key (each with a fresh random IV), and the attachment keys are wrapped again
4. The server applies everything in one transaction, or nothing if the vault changed in the meantime

Data written under the new key cannot be decrypted with a copy of the old one. The files that were already there keep their own key, which is only wrapped again. So if you rename such a file later, somebody who has copied its key and gets hold of the database can read the new name.

Every request that carries something encrypted or wrapped with a vault key names the version of that key, and the server stores nothing under a replaced one. A change that was made offline under the old key is refused once. The app then encrypts it again with the new key, as soon as that key is confirmed.

#### Which vault key an app uses

For a shared vault the server hands out your wrapped copy of the key. Every app of Bittery encrypts or shares something under a vault key only if it is the first key this device got for that vault, or a replacement that is confirmed. This covers new, edited, moved and imported items, files, giving access and replacing the key again. A replacement is confirmed if:

- it is encrypted with your own Master Unlock Key and is newer than the key your device trusts, or is the same key, or
- it opens items your device already had, with the same content. At least two items and at least half of all that the vault had on this device have to agree, and none may differ. After a journey with [Travel Mode](#travel-mode) that number is unknown, so items prove nothing then, or
- you confirm it yourself, after asking the person who manages the vault.

**In a vault of your own, the first key does not count by itself.** You wrap the key of a vault that you make with your own Master Unlock Key, which nobody else can do. If the server names another kind of key for a vault that belongs to you, the app asks whether you know who it comes from. That is right if you took the vault over after its owner left, or if an admin of the vault replaced the key. Otherwise say no.

Until then a vault that was on your device keeps the items it had, and you see nothing new of others in it. A vault that is new on the device is shown as the server sends it. Nothing of either is offered for a website or an app. New changes are refused, and changes you made before wait on your device. A vault you created starts with the key your device made, also the first one of a new account. A vault that disappears and comes back is compared with the key it had.

This does not cover everything:

- **The first key of a vault that somebody else owns.** A device that gets such a vault for the first time, by an invitation or a new sign-in, has nothing to compare its key with and trusts it. Whose vault it is comes from the server too. So on a new device, a server under somebody else's control could show a vault of yours as one that another person owns. You would see that person as its owner.
- **Somebody who already knows the old content.** A person who had access before the replacement knows what the items say. Together with the server they could offer a key that passes the comparison.
- **A replacement that the server does not report.** Your device then goes on with the key it trusts.
- **The old key of a vault that you own, on a new device.** It takes every key that you have wrapped yourself, and as long as your master password, your email address and your Secret Key stay the same, that includes one from before a replacement. New ones end that if the device where you change them has had the vault under its new key. A recovery on a new device does not end it. Your other devices also take a key from a replacement that never came to its end. A server under somebody else's control could hand out that one. The person who lost access could then read what this device writes, together with the server.
- **Your own confirmation.** Bittery cannot check what the manager of the vault told you, so ask through a channel you trust.

### What a Server Under Somebody Else's Control Could Still Do

Without a key of its own in a shared vault (see [above](#which-vault-key-an-app-uses)), it cannot read your items or write one that your device accepts. It decides what it sends, though, and some of that is not tied to a key:

- **Show an old state.** It can send an earlier version of an item, or leave items out. A device that had the newer version keeps it, says so, and asks you which one counts, also if the server gives the old content a new number or only says that it has saved your change. A new device has nothing to compare with, and neither has one on which the server has deleted the item, or taken the vault away, before.
- **Hang a file on another item of the same vault.** A file is tied to its vault, and not to its item.
- **Bring back an earlier name of a file.** The name is tied to the file and to no version. The content of a file never changes.
- **Exchange the names of two vaults.** The name, the icon and the color of a vault are not encrypted. Look at what is in a vault before you put something into it that others must not see.
- **Refuse, delay or delete.** Keep a backup if the server is yours, and export your vaults from time to time if it is not.

### What Administrators Can See and Do

Two kinds of administrators can do more than you may expect:

- **The owner and the admins of a team** see for every member which vaults of the team they are in, also those that the administrator is not in: the name, the role and the number of items. They see the member's devices, and the share links the member made to items of the team, with the email address that a link is for. They cannot read an item of a vault they are not in, and do not see personal vaults.
- **An admin of a vault** can replace its key, and the server cannot check what is in the wrapped copies for the others. So an admin who means harm, or an app that somebody has changed, can make the vault unreadable for everybody else, including its owner. Only a backup of the server from before brings it back. Make somebody an admin of a vault only if you would trust them with its content.

## Secure Sharing (Share Links)

1. The app makes a snapshot of the selected item and encrypts it with a new random share key (`AES-GCM-AAD-V1`). Passkeys, tags and password history stay out of the snapshot. Sharing a TOTP secret requires an explicit choice.
2. The app generates a separate 32-character token. At creation the server receives the encrypted snapshot and the SHA-256 digest of the token.
3. When someone opens the link, the recipient API receives the token in the request path. Treat paths in access logs as sensitive. The share key stays in the URL fragment after `#`. The browser uses it to decrypt the snapshot locally. See [ADR 0003](docs/adr/0003-secret-tokens-are-stored-only-as-digests.md#share-links).

The snapshot alone tells the server nothing. But the running server delivers the page that opens a link, and names the address that a new link begins with. A server under somebody else's control could change either and get the key as soon as somebody opens the link.

**Access controls**:
- **Email-restricted**: Only verified email addresses can access the link (6-digit verification code, five tries for each)
- **Expiration**: Configurable from 1 hour to 30 days
- **One-time use**: Optional single-access limit
- **The end of a link**: The server deletes the encrypted snapshot when a link is used up or revoked, and about 15 minutes after it has expired at the latest. A link also ends when the person who made it loses access to the item, for example because it moves to a vault that they are not in
- **Log**: Whoever made the link, and whoever manages the vault, sees when it was opened or refused and why, and the email address that somebody typed for it. Refusals for the same reason within an hour are one entry with their number. The log has neither an IP address nor a browser
- **Rate limiting**: 50 new links per user per day, unless the settings of the server say something else

### Links for people outside

By default share links use the private Web address. Desktop’s local Server cannot create a
link until you configure a reachable HTTPS address for it. To publish links, use a separate
hostname with a browser-trusted certificate. A pairing code cannot establish browser trust.
Bittery opens a separate HTTP listener for your proxy, on loopback only in Desktop. Publish
only that listener. Keep the main Server private.

In Desktop, enabling publication or changing the address requires an unlocked local
Account and its master password. Core checks both. Locking leaves approved links
available. Desktop binds approval to the local installation of the Account that gave it.
Removing that Account or wiping the Device stops the listener. Even if the saved file cannot
be removed, signing in again creates a fresh installation and cannot restore this consent.
Turning the switch off closes the socket first. If the disk cannot record the change,
remove the saved address before restarting Desktop.

That port has its own router for the share page, its script, styles, fonts and decryption
module, and four operations under `/api/v1/public/share-links/{token}`. They check the link,
open it, request a verification code or open it with a code. The page loads everything
from its own origin. Neither Host, a door cookie, the secret header nor a Session can reach
a private route. There is no sign-in, Sync, health check, API metadata or file storage here.

All live links work at either address. Publishing makes even previously created links usable
on the new host. Unpublishing preserves private access. Revocation, expiry, one-time use,
rate limits and the administrator switch apply across both. Closing links also stops people
who know the whole address. A recipient who already saw the Item can keep it.

The proxy sees the token in the path. Suppress request logs and caching. A compromised proxy
can change the page to steal the key from the fragment, even though browsers never send
it in HTTP. Trust only a proxy you control, restrict access to its upstream port and have
it replace visitor headers. Only the configured peer can supply the last forwarded visitor
address. Desktop trusts its loopback proxy, so another local process can supply that address
too. There is no relay. See [the setup guide](apps/marketing/src/content/en/docs/self-hosting/share-links.md).

## Connecting to a private server

Treat the entire pairing code as confidential. Obtain it from your own terminal or an administrator
you trust. A substituted code could send you to a different server. The code includes the secret
part of the server address and, for paired HTTPS, the SHA-256 fingerprint of the leaf public key
(DER SubjectPublicKeyInfo). It contains no account credentials. Android, iOS and Desktop use that
key as the trust anchor for the named endpoint. They still verify the name, certificate validity,
key usage and TLS handshake signature. They do not consult the issuer or its revocation service
for a pinned key. Web needs a certificate the browser trusts.

A different key stops requests before any HTTP data leaves the device. Verify a planned change
through a separate trusted channel before accepting a new code and signing in again. Without a pin
at first setup, the operating system decides which issuers to trust. Only a planned move carries the Server's private
`tls-key.der`. For a terminating proxy, protect and rotate its key there. See [the pairing decision](docs/adr/0018-the-address-opens-the-server.md).

## Server backups and recovery

Desktop and the single container write the same encrypted file. See the [backup and move guide](apps/marketing/src/content/en/docs/self-hosting/one-container.md#backups). The Server saves what reached it. Devices can still have pending work. External databases, S3 files, proxy credentials and settings supplied through the environment need their own backups.

**Docker Compose is different: its backups are not encrypted.** `./bittery backup` and `./bittery update` write a plain archive into `backups` with the database, the stored files and `.env`. Vaults in it stay encrypted, but it has everything that the server can read and every secret of the server. Keep these files as safe as the server itself, and encrypt them before you copy them elsewhere.

Never give a synced folder the Server data directory, private update folders or restore staging area. They contain plaintext metadata and Server secrets.

**File alone.** The filename, size, timing and the presence of backups are visible. A copy alone gives no way to read a Vault, sign in, open the door or impersonate the Server. A storage provider can still delete, replace or withhold files, including by replaying an older valid file. Keep an independent copy of ordinary backups. Never duplicate a move file. Check the date and source before restoring.

**Backup key.** The trusted terminal or native dialog shows a randomly generated hybrid age identity (ML-KEM-768 and X25519) during setup. Keep the paper key offline, apart from the files. It is independent of every Account key. Desktop takes the paper key for setup, move or restore in a native secure field. The renderer and its command arguments never receive this key. Never put it in a command argument, environment variable, terminal recording, log or support request. The Server retains the public recipient and a separate authentication key derived with HMAC-SHA256. Neither decrypts a backup. This extra authentication matters because knowing a public recipient alone would otherwise let somebody supply a database dump of their own.

The age library encrypts the archive and its authentication tag with authenticated streaming encryption. A second, fresh in-memory recipient lets the writer decrypt the completed file and check its contents before publication. It is discarded after the check. Setup and the final move also open the file with the actual paper key. Automatic runs check the saved recipient and authentication material against the checksum recorded at setup. This detects accidental damage. A compromised Server can change its settings and must be isolated. Restore verifies the full stream and HMAC before unpacking, then checks the manifest and hashes before the database transaction. A backup from an untrusted or compromised Server can still contain malicious SQL. Use a known good copy from before the incident. A lost paper key cannot be recovered from the Server. If the Server still runs, choose a new key and create a fresh backup immediately.

**File and key together.** They reveal database metadata, encrypted Vault data and stored files. Session tokens are random and stored as digests. Only a final move carries `secrets.env` and the direct HTTPS private key when present. Its door key reaches sign-in and `JWT_SECRET` can authorize access to local files. These secrets alone do not open Vaults. Whoever has it and its paper key can impersonate that endpoint. A planned move must be a one-time transfer between trusted computers. The source records the verified digest and retires before publication. Desktop keeps existing local Accounts locked, including for browsers. The destination checks the digest in the original filename against the ciphertext it authenticated. Keep the name unchanged so a receipt can block a repeat import. A failed import stays staged and leaves the Server offline. If ordinary recovery cannot finish, leave that installation offline and restore an older good copy into a new volume or a separate Desktop user profile. Preserve a staged move and its receipt together.

Only an unfinished export can be redirected with `move --to DIR`. First rule out delivery to another Server. Keep the original file even if the success message was interrupted. Use a complete original when available. Remove duplicate copies only after verifying the destination. After success the source removes its pending file. If the handoff is lost before import, it cannot be reissued. Keep the source offline and recover from an ordinary backup without `--move`. Changes since that backup may be lost. Copies made independently cannot be detected offline. Never restart a cloned volume or trust a new address just because a computer says it is the replacement.

**Loss or suspected compromise.** Isolate the old computer. Recover with an ordinary backup. Bittery changes the direct HTTPS key, door key and file signing secret, clears Sessions, login attempts and outstanding verification codes, and closes pending Invitations and active share links. Remove environment overrides first and rotate external secrets, proxy keys, storage and mail credentials separately. Verify a new pairing code through a trusted channel on each device. Never accept a key mismatch automatically. Set up a fresh backup key. Review people and Vault access restored from the old database before reopening the Server. Older master passwords, Secret Keys and Recovery Keys can work again. Replace exposed Account credentials and Emergency Kits and rotate affected shared Vault keys. A private update rollback keeps the current Server secrets and revokes the same grants as recovery. Recovery cannot recall copies already read, sign out a device on an isolated old Server or erase a lost device.

## Private access on a laptop

Desktop starts with private access off. An unlocked local Account can grant access on a selected
private IPv4 address. The page sees the adapter name and address. The OS may require location
permission to read the current Wi-Fi access point identifier (BSSID). Bittery never requests a
location fix. It compares identifiers locally and keeps the choice only until Off or quit.

On Wi-Fi the BSSID comes from CoreWLAN on macOS, the wireless driver on Linux or WLAN on Windows.
A missing, redacted or ambiguous identity cannot grant access. Changing access points, even within
one mesh, suspends access. After a sleep, DHCP change or interruption, Desktop checks the adapter
and approved access point again before binding. A separate point-to-point tunnel grant is for a
single continuous connection. An address or interface change, failed check or gap of five seconds
ends that grant. A tunnel with a /32 address may receive private peers outside its own subnet.

On macOS and Linux the listening socket is bound to the selected interface. On Windows Desktop
checks every adapter for duplicate addresses and requires a network GUID and IPv4 strong-host reception on all interfaces.
Bittery checks before TLS, on HTTP requests and once a second while idle. Switching off invalidates
pending choices and cancels reconnection before it closes private sockets, including handshakes
and Sync streams. A write may have committed. Sync reconciles it using its original Operation ID.

These safeguards reduce accidental exposure. An attacker can imitate an access point. Neither a
network identifier nor the checks between packets authenticate a network. Keep the firewall
restricted to trusted private interfaces. Never publish or forward TCP 48220. Devices there can
see the TLS certificate and public metadata. PostgreSQL and Desktop's in-process address stay private.

For automatic rediscovery, an approved Wi-Fi adapter answers multicast DNS questions on UDP 5353
for a local name derived from a public TLS fingerprint. Queries and answers can reveal the presence
of the app and link visits to the same Server. A native client with a paired private Desktop
address tries its saved routes first. If none connects, it asks the OS for this local name and
treats a private IPv4 answer only as a candidate. The original pin and the IP in the certificate
must both match before HTTP. A resolver that cannot use multicast DNS, a firewall or an exclusive
system DNS listener may make discovery unavailable. The owner can still scan a fresh code.

The pairing code contains the door secret and TLS pin. A manually added address must first pass
a credential-free HTTPS check. After a move, Core uses the capabilities returned by that
pinned check to distinguish Desktop from the container. A pasted pairing link is masked
during setup. To pair again through a saved or rediscovered address, confirm
any new Server key and sign in. Core checks the User ID and the Account key envelope from the
previous unlock before using the existing Replica and key history. When saving a route, Core
also remembers the public key fingerprint derived from the unlocked Account’s private key.
This lets it verify the same Account after Recovery reseals that key, even if a connection
breaks during the reset. A Server’s own claim about the public key cannot establish this match.

Each Account owns its routes. A route change cancels pending requests, response bodies, pictures,
event streams and file transfers, including moves between Accounts. Store Server pictures under
the original origin and check the same pin when transferring Server files. Do not retry on another
route after HTTP may have been sent.
A reassigned address does not prevent local master-password verification. A locked Device may
check public metadata with the existing pin, without identifying itself or sending the door secret
or Session. A silent route cannot clear a key warning. Only a verified route can. A different key still
requires the separate pairing procedure above. Revocation affects the Session as soon as the
device reaches the Server. See [private network setup](apps/marketing/src/content/en/docs/self-hosting/desktop.md).

## Desktop App

The app has two halves. The page in its window shows what you see. The process behind it, written in Rust, owns the accounts, the keys, the local database and every request to the server.

- **The page never receives a live Vault key or a session token.** It sends typed requests and gets back what it shows. Only the page that came with the app can send them, and it cannot load anything from another address into its window.
- **What the page may do is a closed list** (`capabilities/default.json`): ask the runtime, copy, save a file where you choose, choose a backup folder or file, confirm a Server move, configure the separate share listener, connect the browsers of this computer, allow or stop private access, start the app again when it cannot open its data, and move the window. A web link opens in the browser.
- **A link from a website** (`bittery-app:open`) can only name a server. The app shows its host and sends and changes nothing before you agree.
- **Before you sign in**, the page has a few questions for a server, for example whether it is there at all. They go through the process as well, to the address you typed and nowhere else, and never carry anything of an account.
- **Its content security policy** allows no script but its own and no connection but the one to the process. Pictures may come from any address, because every server has its own.
- **A file that you save** gets the mark of a download on macOS and Windows, so that the system asks before it runs one. A disk that cannot keep such marks, for example a USB stick with FAT, drops it. Its suggested name has no signs that nobody sees or that turn the order of the letters around.

### New Releases of the Desktop App

The app does not update itself and asks nobody whether there is a newer one. It only compares itself with your server and says so when the server is newer. **If the app hosts its own server, both always have the same version, so it never tells you about a release, not even one that closes a security hole.** Look at the [releases](https://github.com/bittery-org/bittery/releases) yourself, or let GitHub tell you: choose **Watch**, **Custom** and **Releases** there.

Every file of a release is in its `SHA256SUMS` and has a signed proof that the release workflow of this repository has built it. Check it with the [GitHub CLI](https://cli.github.com) before you install, for example `gh attestation verify Bittery.dmg --repo bittery-org/bittery`. The other installers are `Bittery-setup.exe`, `Bittery.AppImage` and `Bittery.deb`. The notes of a release say whether its files for macOS and Windows are signed as well.

### The Browser Extension

Use the [Extension with Desktop](docs/adr/0004-reachable-desktop-app-owns-lock-state.md) on the same computer. Where you cannot install Desktop, open Web over HTTPS with a certificate your browser trusts.

**Approve only a connection you just requested.** Check the browser and the Accounts shown in Desktop. A fresh browser profile has no access to them. Desktop asks you to confirm with your master password or biometrics. Two simultaneous requests cancel one another. A request expires after a minute or when the connection ends. After a refusal, open Desktop settings before trying again.

- Chrome starts the installed native messaging host for the allowed Extension ID. The host and Desktop verify each other's executable and local user at a private socket or local pipe. The host forwards length-limited messages. Treat both the host and the Extension as trusted code. They see the fields you choose to fill. After you submit a form, Desktop checks the submitted username and password locally to avoid offering to save an existing login. A generated password used to create a Login can be saved automatically in a personal Vault. Otherwise, choose whether to save or change it in the Extension.
- Desktop creates a random local credential for this profile. Chrome stores it in local Extension storage restricted to trusted contexts. Desktop stores only its SHA-256 digest under each approved Account generation in protected Device storage. An approved profile can request a Desktop unlock prompt. Only Desktop can verify the person and open an Account. The Account menu identifies approved, unlocked Accounts by email. You can grant the same browser access to another Account through that menu. Signing out removes the grant. Disable **Connect to the browser** in Desktop to revoke all profiles.
- The Extension has no Server transport, Session, Vault database or Sync. Only Desktop decides Server trust. Offline writes go into the same local Replica as Desktop edits. Only the requested values cross the connection for a fill. Desktop computes the current one-time code and performs WebAuthn without exporting a seed or private key.
- Use the toolbar window, the inline list at a field, or a browser shortcut. A web page cannot approve a browser or request an unlock. Only the popup can request those actions. The inline list requires an identifier for the current tab and list. Chrome identifies the active tab and top-level document. The worker checks them and the address again before delivery. Navigation cancels pending requests. After a successful fill, a multi-page sign-in can request the remaining password or code once in the same tab and origin for up to three minutes. Each step checks the chosen Login again. Crossing an origin requires another fill choice. A redirect within the same site can still show a save prompt for the original site. No password is passed to the destination by that prompt. A new connection or a change to Account access invalidates outstanding requests. A lock in either app locks both. With a tray or menu bar, closing the Desktop window leaves approved Accounts unlocked until auto-lock, explicit Lock or Quit. Other Accounts lock on close.
- Search runs in Desktop. The Extension holds display rows in memory and requests an individual value for copy or reveal, one Item for details or one Login to edit. It discards the view and unfinished forms when access ends. Its offscreen document clears copied secrets after 30 seconds or on loss of access. Chrome cannot tell whether you have since copied something else, so this may clear a newer clipboard entry.
- A website can read values you fill into it. Locking cannot recall values already delivered or undo a write already accepted in Desktop. A compromised Extension can lie about where you clicked. The fixed Extension ID alone does not authenticate code. A program running as you may be able to read your browser profile, replace the native host or read process memory. Keep the computer and profile private.

## Data Storage

### What the Web App Stores on Your Device

The browser profile keeps what you need to unlock again and to read your items offline:

- your email address, the server address and your **full Secret Key**
- a cookie with the secret part of the address
- your vaults and items as the server stores them, encrypted, with the wrapped vault keys
- the session token, until the tab is closed

Signing out, removing the account and Travel Mode delete what has to go. The browser only marks it as deleted, though, and it can stay in the files of the profile until the browser cleans up, also after a restart. That includes the Secret Key and the names of vaults and members. Only deleting the browser profile is sure.

The web app keeps neither your master password nor any copy of the Master Unlock Key, wrapped or not. Unlocking derives that key again from your password and the stored Secret Key. Somebody with a copy of the profile therefore still needs your master password. The Secret Key does not protect it in that case, so its strength matters: every guess costs six passes of Argon2id over 48 MiB of memory.

Every app also remembers, on this device only, the last 20 passwords that Bittery made and you took along, and every older one that a login still waits for, so that a password you set on a website is not lost when Bittery locks before you saved it. It shows them for 30 days. They are sealed under the Master Unlock Key, never reach the server, and go when you sign out. One that is older than 30 days is deleted when the next password is made, and stays sealed on the device until then.

Except in the Extension, what you are writing in the form of an item when Bittery locks is there again after you unlock. Files that you chose are not. Until then it is only in the memory of the app or the browser, sealed so that it opens with your account alone. It is never written to the disk, and it goes when you save or discard it, sign out, or close the app or the browser.

Where an app offers biometric unlock, a wrapped copy of the Master Unlock Key and the key that opens it are stored only while biometric unlock is on for the account. That second key is itself sealed, by a key that the system uses only after its prompt. A system without such a key gets no biometric unlock. Turning it off, signing out, removing the account and wiping the device delete all of it.

### What the Desktop App Stores on Your Device

- in local databases: your vaults and items as the server stores them. Titles, user names, addresses and everything secret in an item are encrypted. **Not encrypted** are your email address and name, the server address with its secret part, the first segment of your Secret Key, the name of your team, the names of vaults and of the people in them with their email addresses, the kind of each item, IDs and times
- in a file beside them, sealed with AES-256-GCM: your **full Secret Key**, the session token, and, while biometric unlock is on, what your finger or face opens
- in the password store of the system: the random key that opens this file. That is the Keychain on macOS, the Credential Manager on Windows, and the Secret Service on Linux, such as GNOME Keyring or KWallet

Somebody with a copy of the files alone reads what is not encrypted, and nothing of the rest. With the secret part of the address they also reach the sign-in of your server, where they still need your master password and your Secret Key. Encrypt the disk of the computer if these names matter to you. Without the key in the password store, the app counts as signed out.

Wiping the device deletes the key in the password store as well, and so does removing the last account. The next secret gets a new one, so an older copy of the file stays closed. On Windows the files and the key stay on this computer, also if your company lets your profile follow you to others.

What opens the wrapped Master Unlock Key is bound to the prompt of the system:

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Key for biometrics | In the Secure Enclave, for each account | Made for each account from a signature of Windows Hello, which keeps the signing key, in the TPM if the computer has one | None, so there is no biometric unlock |
| Opens with | A finger. The password of the computer does not replace it | A face, a finger or the PIN of Windows Hello | |
| Ends when | Somebody adds or removes a finger | Somebody sets up Windows Hello anew. Windows does not say when a finger or a face is added | |

A program that runs as you can still ask the system for the same prompt. Answer one only if you wanted to unlock Bittery or approve a browser.

No key that opens your items is kept anywhere else, so the app is locked after every start.

### Soft Deletes

A deleted item stays in the trash, encrypted as before, and can be restored. The server removes it for good 90 days later, or at once if you delete it there.

### Audit Logging

The owner and the administrators of a team can read what happened in it:

- **Every entry** belongs to the team in which it happened. It has the person with their name at that time, the time, what was done, and the ID of the vault, item, link or person it was done to
- **It stays when somebody leaves**, is removed or deletes their account, with their name and without their email address. What a person did before they joined, or does after they have left, is not in it
- **Vaults, items, files and links** are only in it if the vault belongs to the team. What happens in a personal vault is not written down. The edits of one item by one person are one entry for an hour. Who opened a link is there as long as its item is
- **The team itself**: its name and picture, who joined or left, roles, invitations with the email address they went to, and whether share links are open
- **Sign-ins, recoveries**, new credentials and signed out devices are in it for every member. Only sign-ins and recoveries, also failed ones, have an IP address and a browser

An entry is deleted after one year. That an account was deleted stays, with its ID and without a name or an email address.

## Cryptographic Parameters Summary

| Parameter | Value |
|-----------|-------|
| Key derivation | Argon2id + HKDF-SHA256 |
| Argon2id | 48 MiB, 6 passes, 1 lane (accepted: 48–96 MiB, 6–12 passes) |
| Master key size | 256 bits |
| Vault key size | 256 bits |
| Symmetric encryption | AES-256-GCM (`AES-GCM-AAD-V1`) |
| Ciphertext binding | Deterministic entity context for items and attachments |
| Attachment content | AES-256-GCM in pieces of 64 KiB, a key for each upload |
| GCM IV length | 96 bits, random for each operation. The pieces of an attachment are counted instead, under a key of their own |
| Login KDF hardening | Baseline policy checks + local parameter pinning |
| Asymmetric encryption | HPKE with X25519 and ML-KEM-768 (X-Wing), HKDF-SHA256 and AES-256-GCM |
| SRP group | 4,096-bit safe prime (RFC 5054) |
| SRP hash | SHA-256 |
| SRP identity | The server that the sign-in is for |
| Secret Key entropy | 135 bits |
| Session token | 256 random bits, stored as a SHA-256 hash |
| Session duration | Web 24 hours, desktop and phones 30 days |

## Third-Party Audits

Bittery has not yet undergone a third-party security audit. If you are a security researcher interested in reviewing the codebase, please reach out at developer@qrawall.com.
