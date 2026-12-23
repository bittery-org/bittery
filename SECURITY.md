# Security

Bittery encrypts and decrypts vault data on your device. Your account password, full Secret Key, and Master Unlock Key are not sent to the server. Shared-vault confidentiality depends on using authentic recipient public keys. The server distributes those keys, so sharing and key rotation require you to verify them independently; see [Shared Vaults (Teams)](#shared-vaults-teams).

This document describes the security architecture, cryptographic design, and vulnerability reporting process.

## Reporting a Vulnerability

If you discover a security vulnerability, please report it responsibly:

- **Email**: security@bittery.com
- **Do not** open a public GitHub issue for security vulnerabilities
- Include steps to reproduce, affected versions, and potential impact
- You will receive an acknowledgment within 48 hours
- We aim to provide a fix or mitigation within 7 days for critical issues

We appreciate responsible disclosure and will credit reporters (with permission) in release notes.

## Security Model Overview

Bittery uses a **dual-key architecture**: your master password and a randomly generated **Secret Key** are both required to derive your account encryption keys. A stolen database snapshot alone does not provide either factor or enable decryption of your vault data. The dual-key design does not by itself cover an active attacker substituting recipient public keys during shared-vault sharing or key rotation; independent recipient-key verification protects against that attack.

### What the Server Stores

| Data | Format | Can the server read it? |
|------|--------|------------------------|
| Email address | Plaintext | Yes |
| Secret Key hint | First segment only (`A3-XXXXXX`) | Partial (for UX) |
| SRP salt and verifier | Hex strings | Cannot recover password |
| RSA public key | PEM plaintext | Yes (needed for sharing) |
| RSA private key | AES-GCM-AAD-V1 encrypted | No |
| Vault encryption keys | AES-GCM-AAD-V1 or RSA-OAEP encrypted | Not from stored ciphertext alone; see recipient-key verification below |
| Vault item data | AES-GCM-AAD-V1 encrypted | Not from stored ciphertext alone; see recipient-key verification below |
| Shared item snapshots | AES-GCM-AAD-V1 encrypted | No |
| Session tokens | SHA-256 hashed | No (only hash stored) |

The server supplies the recipient public keys used for shared-vault sharing and key rotation. If a client encrypted a vault key to a key substituted by a malicious or compromised server, that server could obtain the vault key and decrypt vault contents. Clients therefore encrypt vault keys only to recipient keys you have verified independently. Releases up to and including 0.5.2 do not have this verification and trust the server-supplied key. See [Shared Vaults (Teams)](#shared-vaults-teams).

These protections assume an authentic, uncompromised client and correct out-of-band fingerprint verification. They do not protect against malicious client code, a compromised device, or someone obtaining plaintext that was already disclosed. In particular, a server that can replace the Web client's delivered JavaScript can bypass client-side protections.

### What Clients Do Not Send to the Server in Plaintext

- Account password
- Full Secret Key
- Master Unlock Key
- Vault encryption keys (decrypted)
- RSA private key (decrypted)
- Plaintext passwords, notes, or any item data

## Cryptographic Architecture

### Key Derivation

Your master password and Secret Key are combined into a single input using length-prefixed concatenation (preventing collision attacks), then processed through two stages:

1. **PBKDF2-SHA256** with 600,000 iterations and your lowercase email as the salt, producing a 256-bit master key
2. **HKDF-SHA256** splits this master key into two purpose-specific keys:
   - **Auth Key** (info: `"bittery-auth-key"`) — used for SRP-6a authentication
   - **Master Unlock Key** (info: `"bittery-unlock-key"`) — encrypts your vault keys and RSA private key

The iteration count follows [OWASP recommendations](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html) for PBKDF2-SHA256. Intermediate keys are securely erased from memory using the Rust `zeroize` crate.

### Secret Key

Format: `A3-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX`

- **Version prefix**: `A3` (version 3)
- **Character set**: Base32 (`A-Z`, `2-7`) — excludes confusable characters (`0`, `1`, `8`, `9`, `O`, `I`, `L`)
- **Entropy**: ~130 bits from a cryptographically secure random generator
- **Storage**: Generated on signup, shown once to the user. Only the first segment (`A3-XXXXXX`) is stored server-side as a hint.

The Secret Key ensures that even a weak master password cannot be brute-forced from the server database alone — an attacker would need both factors.

### Symmetric Encryption

Bittery uses **AES-256-GCM** for symmetric encryption. Serialized payloads use the algorithm identifier **`AES-GCM-AAD-V1`**.

- **Key size**: 256 bits
- **IV/Nonce**: 96 bits, cryptographically random, generated fresh for every encryption operation
- **Authentication**: GCM provides authenticated encryption (AEAD) — tampering is detected automatically
- **Context binding**: Item and attachment payloads are bound to deterministic entity context (`vaultId`, `entityId`, `entityType`, `version`, `userId`) to prevent ciphertext swapping across entities
- **Output format**: JSON containing base64-encoded ciphertext, IV, and algorithm identifier

### Asymmetric Encryption

Each user has an **RSA-4096** key pair:

- **Padding**: OAEP with SHA-256 (randomized — same plaintext produces different ciphertexts)
- **Public key**: Stored on the server in SPKI PEM format (needed for vault sharing)
- **Private key**: Encrypted with the Master Unlock Key (`AES-GCM-AAD-V1` payload format backed by AES-256-GCM) before being stored on the server

RSA is used exclusively for encrypting vault keys when sharing vaults with other users. It is not used for bulk data encryption.

### All Crypto in Rust

All cryptographic operations are implemented in a single Rust codebase (`packages/crypto/core/`) and compiled to platform-specific bindings:

| Platform | Binding |
|----------|---------|
| Web | WebAssembly (WASM) |
| Server | Native Rust |
| Desktop | Tauri commands (direct Rust calls) |

This eliminates the risk of JavaScript crypto implementation bugs and ensures consistent behavior across all platforms.

## Authentication

### SRP-6a Protocol

Bittery uses the **Secure Remote Password (SRP-6a)** protocol ([RFC 5054](https://www.rfc-editor.org/rfc/rfc5054)) for authentication. SRP is a zero-knowledge proof protocol — the server verifies you know your password without ever receiving it, not even as a hash.

**Parameters**:
- **Prime group**: 4,096-bit safe prime (RFC 5054 group)
- **Generator**: g = 5
- **Hash**: SHA-256

**How it works**:

1. During **signup**, the client computes an SRP verifier (`v = g^x mod N`) from the Auth Key and sends it to the server along with a random salt. The server stores only the salt and verifier.
2. During **login**, a Diffie-Hellman-like key exchange occurs:
   - Client and server exchange ephemeral public values
   - Both sides independently compute a shared session key
   - Client sends a proof that it knows the password (without revealing it)
   - Server verifies the proof and responds with its own proof
3. If successful, the server creates a random **session token** for the client and keeps only its SHA-256 hash.

At no point does the server see the password, the Auth Key, or any value that could be used to derive them.

### Login KDF Policy and Pinning

During login challenge (`startLogin`), the server returns explicit KDF parameters (`schemaVersion`, `algorithm`, `iterations`, `salt`).

The client enforces:
- `schemaVersion` must be `1`
- `algorithm` must be `pbkdf2-sha256`
- `iterations` must fall within `600,000`–`1,200,000` — the upper bound keeps a tampered challenge from imposing unbounded work
- `salt` must be valid hex and at least 16 bytes
- after first successful login, the client pins values locally; future logins reject schema/algorithm/salt changes and iteration downgrades

This blocks KDF downgrade/tampering attempts if the login challenge path is manipulated.

The client bounds come from `packages/crypto/kdf-policy.json`, which the crypto core reads directly. The server declares the profile it serves independently, as constants in `apps/server/src/domains/auth/mod.rs` — the two are separate sources and must be changed together. See `docs/kdf-policy.md` for the deployment policy behind the numbers.

### Session Management

- **Session token**: 256 random bits without any content. The server stores the SHA-256 hash and looks it up on every request, so a copy of the database holds no usable token
- **Session duration**: 30 days, and 7 days in the browser extension
- **Device tracking**: Each session records platform, browser, OS, and device name for the user to review and revoke
- **Revocation**: Users can revoke individual sessions or all sessions from any device

### Login Rate Limiting

- **5 free attempts** per email + IP combination
- **Exponential backoff** after the 5th attempt: lockout duration doubles each attempt (capped at 30 minutes)
- Rate limit state is tracked via SHA-256 hash of email + IP address

## Encryption Layers

```
Account Password + Secret Key + Email
        │
        ▼
   PBKDF2-SHA256 (600k iterations)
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
   │  Vault Keys          RSA Private Key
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
2. The vault key is encrypted with your Master Unlock Key (`AES-GCM-AAD-V1`) and stored in the `vaultKey` table
3. Each item in the vault is encrypted with the vault key using AES-256-GCM with a fresh random IV and deterministic context binding

### Shared Vaults (Teams)

When you share a vault with another user:

1. Obtain the recipient's fingerprint from their **Settings → Security** page through an independent channel, such as an in-person conversation, and enter it in the verification dialog.
2. The Rust client runtime compares that fingerprint with the recipient public key supplied by the server. An unknown key requires verification; a mismatch blocks sharing.
3. Once verified, the vault key is encrypted with the recipient's **RSA-4096 public key** (OAEP padding) and stored in the `vaultKey` table for that recipient.
4. The recipient decrypts the vault key using their RSA private key, which is encrypted under their Master Unlock Key.

Fingerprints use the full SHA-256 digest of a versioned, domain-separated canonical public-key encoding. Your own fingerprint is derived locally from your decrypted RSA private key, not from a public key returned by the server.

Verification is stored locally for the recipient's User ID, scoped to your account, server and local account incarnation. It survives locking and restarting the app. A new device, account removal and re-addition, or a changed recipient key requires independent verification again. Verification is never established automatically on first contact or restored from server responses. Invalid or unavailable verification storage blocks sharing.

Verification exists because the client obtains the recipient's public key from the server. A malicious server operator or an attacker able to tamper with the server's public-key responses can supply a key they control. If a client used that key when sharing a vault or rotating its key, the attacker could decrypt the resulting wrapped vault key and access vault contents encrypted under it. The attacker could also re-encrypt the vault key to the real recipient, so that sharing appeared successful. This is an active key-substitution attack, not an attack enabled by a stolen database snapshot alone, and it applies equally to a compromised self-hosted server.

Sharing, invitation key provisioning and rotation encrypt keys only to verified recipient keys. A server-supplied replacement is rejected unless its fingerprint is independently verified. This protects an authentic client against API key substitution, including first contact; it does not protect against maliciously replaced client code or undo earlier disclosure.

Releases up to and including 0.5.2 have no independent recipient-key verification or contact-key pinning, so they remain exposed to this substitution. Upgrading does not re-check keys that such a release already used: a vault key it encrypted to a substituted key stays disclosed.

### Key Rotation

Losing access and replacing the key are two steps.

Someone who leaves a team, is removed from a team or vault, or deletes their account loses access at once: the server deletes their wrapped vault keys in a single transaction, and leaving or being removed from a team also ends their sessions. Nothing about keys can delay this.

Each vault that others still use is then due for a new key, because the person may have kept a copy of the old one. Only an owner or admin of that vault can replace it, never the person who lost access. The app of whoever removed the member does it right away for the vaults they manage; every other vault asks its owners and admins to do it.

1. A new random vault key is generated on the device of the owner or admin
2. Recipient keys are checked against local verification; unknown or changed keys require independent verification before the new key is encrypted for those members (RSA-OAEP for shared members, `AES-GCM-AAD-V1` for the initiating user's own copy)
3. All items in the vault are re-encrypted with the new key (each with a fresh random IV), and the attachment keys are wrapped again
4. The server applies everything in one transaction, or nothing if the vault changed in the meantime

Data written under the new key cannot be decrypted with a copy of the old one.

Every request that carries something encrypted or wrapped with a vault key names the version of that key, and the server stores nothing under a replaced one. A change that was made offline under the old key is refused once. The web app then encrypts it again with the new key; the desktop app and the extension show it as failed instead.

#### Which vault key the web app uses

For a shared vault the server hands out your wrapped copy of the key. The web app encrypts or shares something under a vault key only if it is the first key this device got for that vault, or a replacement that is confirmed. This covers new, edited, moved and imported items, files, invitations, adding a member and replacing the key again. A replacement is confirmed if:

- it is encrypted with your own Master Unlock Key and is not older than the key your device trusts, or
- it opens items your device already had, with the same content. At least two items and at least half of all that the vault had on this device have to agree, and none may differ, or
- you confirm it yourself, after asking the person who manages the vault.

Until then you can read the vault. New changes are refused, and changes you made before wait on your device. A vault you created starts with the key your device made. A vault that disappears and comes back is compared with the key it had.

This does not cover everything:

- **The first key.** A device that gets a vault for the first time, by an invitation or a new sign-in, has nothing to compare its key with and trusts it.
- **Somebody who already knows the old content.** A person who had access before the replacement knows what the items say. Together with the server they could offer a key that passes the comparison.
- **A replacement that the server does not report.** Your device then goes on with the key it trusts.
- **Your own confirmation.** Bittery cannot check what the manager of the vault told you, so ask through a channel you trust.
- **The desktop app and the extension.** They do not have this check yet.

## Secure Sharing (Share Links)

Items can be shared via encrypted links:

1. A random share key is generated client-side
2. The item data is decrypted with the vault key, then re-encrypted with the share key (`AES-GCM-AAD-V1`)
3. The encrypted snapshot and encrypted share key are sent to the server
4. The server generates a unique share token (32-character nanoid)

**Access controls**:
- **Email-restricted**: Only verified email addresses can access the link (6-digit verification code, max 5 attempts)
- **Expiration**: Configurable from 1 hour to 30 days
- **One-time use**: Optional single-access limit
- **Audit logging**: Every access attempt is logged with email, IP, user agent, and success/failure
- **Rate limiting**: Maximum 50 shares per user per day

## Local IPC (Desktop App ↔ Browser Extension)

The browser extension does not talk to the desktop app directly. Chrome launches a **native messaging host** (`bittery-native-host`), which connects to the running desktop app over a local IPC endpoint — a Unix domain socket on macOS and Linux, a named pipe on Windows.

This channel carries decrypted vault keys, session auth tokens and item snapshots once the vault is unlocked, so it is treated as a trust boundary rather than as plumbing.

### Access Controls

| Layer | macOS / Linux | Windows |
|-------|---------------|---------|
| Endpoint location | Per-user directory created at mode `0700` (`$XDG_RUNTIME_DIR` on Linux where available, otherwise a uid-scoped directory under the temp dir). The directory is rejected if it is a symlink or owned by another user, and its mode is re-read to confirm after creation. | Named pipe with an explicit security descriptor granting only the current user's SID and `SYSTEM`. Rights are enumerated individually so that pipe-instance creation is never granted to clients. |
| Endpoint permissions | Socket inode set to `0600` after bind, rather than relying on the process umask | Default permissive descriptor is never used |
| Name squatting | Server refuses to start rather than falling back to a weaker location | First pipe instance created with `FILE_FLAG_FIRST_PIPE_INSTANCE`; if the name is already owned the app reports a fatal error instead of silently disabling integration |
| Caller identity (kernel) | Peer uid via `SO_PEERCRED` (Linux) / `getpeereid` (macOS); connections from any other uid are rejected | Peer process id via `GetNamedPipeClientProcessId` |
| Caller identity (binary) | Peer executable resolved via `/proc/<pid>/exe` or `proc_pidpath` and required to be the installed native messaging host | Peer executable resolved via `QueryFullProcessImageNameW`, same requirement |
| Which extension | Chrome enforces the `allowed_origins` list written into the native messaging host manifest at install time | Same |

The desktop app fails closed: a peer it cannot identify is refused. The native messaging host applies the same check in the other direction, so a squatted endpoint is detectable from both ends.

### Known Limits

Stated explicitly rather than implied:

- **The peer check is path based.** It proves the process on the other end is the binary sitting in our install location. An attacker who can *write* to that location can replace that binary and satisfy the check. Verifying the peer's code signature (`SecStaticCodeCheckValidity` on macOS, `WinVerifyTrust` on Windows) is the stronger control and is the intended next step; the verification is funnelled through a single function so it can be added without changing call sites.
- **Process ids can be recycled.** The window between the kernel recording the peer's identity and the executable being resolved is small, but an attacker who can exit a trusted process and win the race for its pid could pass the check. Signature verification bound to the connection rather than the pid closes this as well.
- **No defence against root/SYSTEM**, or against an attacker who can attach a debugger to the desktop process. Those adversaries have already won.

## Data Storage

### What the Web App Stores on Your Device

The browser profile keeps what you need to unlock again and to read your items offline:

- your email address, the server address and your **full Secret Key**
- your vaults and items as the server stores them, encrypted, with the wrapped vault keys
- the session token, until the tab is closed

It keeps neither your master password nor any copy of the Master Unlock Key, wrapped or not. Unlocking derives that key again from your password and the stored Secret Key. Somebody with a copy of the profile therefore still needs your master password. The Secret Key does not protect it in that case, so its strength matters: every guess costs 600,000 PBKDF2 rounds.

Where an app offers biometric unlock through the shared Rust runtime, a wrapped copy of the Master Unlock Key and the key that opens it are stored only while biometric unlock is on for the account. Turning it off, signing out, removing the account and wiping the device delete both.

### Soft Deletes

Deleted items are not immediately removed — they are marked with a `deletedAt` timestamp, allowing recovery from the trash. This also preserves the audit trail.

### Audit Logging

Security-relevant actions are logged with:
- User ID, action type, and affected entity
- IP address and user agent
- Arbitrary metadata for context

Audit logs use a non-foreign-key user reference so they survive account deletion.

## Cryptographic Parameters Summary

| Parameter | Value |
|-----------|-------|
| Key derivation | PBKDF2-SHA256 + HKDF-SHA256 |
| PBKDF2 iterations | 600,000 (accepted range 600,000–1,200,000) |
| Master key size | 256 bits |
| Vault key size | 256 bits |
| Symmetric encryption | AES-256-GCM (`AES-GCM-AAD-V1`) |
| Ciphertext binding | Deterministic entity context for items and attachments |
| GCM IV length | 96 bits (random per operation) |
| Login KDF hardening | Baseline policy checks + local parameter pinning |
| Asymmetric encryption | RSA-4096 OAEP (SHA-256) |
| SRP group | 4,096-bit safe prime (RFC 5054) |
| SRP hash | SHA-256 |
| Secret Key entropy | ~130 bits |
| Session token | 256 random bits, stored as a SHA-256 hash |
| Session duration | 30 days, browser extension 7 days |

## Third-Party Audits

Bittery has not yet undergone a third-party security audit. If you are a security researcher interested in reviewing the codebase, please reach out at security@bittery.com.
