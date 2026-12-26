---
title: How encryption works
description: See how Bittery derives keys, verifies sign-ins, and shares a vault with another person.
order: 2
---

Your device uses separate keys to sign in and unlock your vaults. Each vault also has a key of its own. When you share a vault, that’s the only key Bittery encrypts for the other person.

## At a glance

| Task | Method | How Bittery uses it |
|---|---|---|
| Encrypt and verify | AES-256-GCM | Protects items, attachments, your own vault keys, and private keys |
| Derive a key | PBKDF2-SHA256 | Runs 600,000 rounds with your master password and Secret Key, using your email address as the salt |
| Derive separate keys | HKDF-SHA256 | Produces the auth key for sign-in and the master unlock key for unlocking |
| Share a vault | HPKE with X25519 and ML-KEM-768 | Encrypts the vault key for the other person |
| Sign in | SRP-6a | Your device and the server verify each other’s proofs |
| Check settings | Key derivation rules and a local comparison | Your device detects invalid changes to sign-in settings. |

## Items and files

Bittery uses AES-256-GCM for encryption. GCM stands for Galois/Counter Mode. The stored format carries the identifier `AES-GCM-AAD-V1`.

For each encryption, a cryptographically secure random number generator produces a fresh 96-bit initialization vector (IV). An authentication tag lets Bittery detect changes when it decrypts the data.

For items and attachment metadata, the check includes five fields in a fixed order.

| Field | What it identifies |
|---|---|
| `vaultId` | The vault the data belongs to |
| `entityId` | The object the data belongs to |
| `entityType` | The kind of object |
| `version` | The version the data was encrypted for |
| `userId` | The person associated with the data |

For example, Bittery can tell if the encrypted contents of one item turn up in another. Even in the same vault, the authentication tag won’t match.

Each file has its own key. When Bittery encrypts the file key, name, and type, `entityId` identifies the file itself. This check can’t tell which item in the vault the file belongs to.

## SRP-6a sign-in

With the **Secure Remote Password** protocol, your device can prove that you know your credentials without sending the server your master password or a hash of it.

1. **When you create your account**, your device uses the auth key and a random salt to calculate an SRP verifier. The server stores the salt and verifier.
2. **When you sign in**, your device and the server exchange short-lived public values. Each independently derives the same session key.
3. **Each side verifies the other’s proof.** Once verification succeeds, the server issues a random session token and stores only its SHA-256 hash.

The SRP verifier alone can’t open a vault. The proofs protect the sign-in exchange and assume the app running on your device hasn’t been tampered with.

## No second factor at sign-in

Bittery doesn’t have two-factor authentication (2FA). When you sign in, it doesn’t ask for a one-time code, a passkey, or a security key. The one-time codes and passkeys you save in Bittery are for other websites. You can’t use them to sign in to Bittery itself.

On a new device, you need your master password and your Secret Key. The Secret Key is random and practically impossible to guess. So a stolen or guessed master password isn’t enough there on its own.

To reach the sign-in at all, you also need the [full server address](/docs/self-hosting/address), including the secret part after the `#`. This keeps strangers out, but it isn’t a second factor. Everyone on your server uses the same address, and browsers keep it in their history.

### What this doesn’t cover

- **Someone has your master password and your Secret Key**, for example because you entered both on a fake page. There’s no further check to stop them.
- **Someone has a device you’re signed in on.** Your Secret Key is stored there. All they still need is your master password or, if you’ve turned it on, something like your Windows Hello PIN. If Bittery is unlocked at that moment, they need nothing else.
- **Someone controls your device**, for example with malware. They can record your master password as you type it and see what you open in Bittery.
- **Someone has your Emergency Kit and can read your email.** With the Recovery Key and a code sent by email, they can set a new master password. They don’t need your current one.

## Key derivation rules

At the start of sign-in, the server returns a key derivation (KDF) profile in its `startLogin` response. Your device checks the values before deriving any keys.

| Field | Allowed value |
|---|---|
| `schemaVersion` | `1` |
| `algorithm` | `pbkdf2-sha256` |
| `iterations` | 600,000 to 1,200,000 rounds |

Your device saves the profile after your first successful sign-in. It then rejects changes to the schema or algorithm and any decrease in the number of rounds. Bittery checks the SRP salt (`salt`) separately. It must contain an even number of hexadecimal characters and represent at least 16 bytes. The salt changes when you change your password, so Bittery leaves it out of the saved KDF profile.

## Share a vault

1. **Choose a person and a vault.** Your device gets the person’s public key from the server. If it’s seen a key for that account before, the two must match.
2. **Confirm access.** Your device encrypts the vault key with the other person’s public key. It uses HPKE with X25519 and ML-KEM-768 together.
3. **The other person opens the vault.** On their device, their master unlock key unlocks their private key. The private key decrypts their copy of the vault key. Your device never needs their master password or their private key.

> **Important:** Your app trusts the server to supply the first key for an account. Someone who controls the server could substitute their own key and read that shared vault. You can [compare eight words before sharing](/docs/security/zero-knowledge#before-you-share).

### Why Bittery uses two methods

Someone could copy a database today and wait for a quantum computer. ML-KEM is designed to withstand one, but it’s still young. That’s why X25519 works alongside it. The vault key stays secret as long as one of the two holds.

This protects the keys of shared vaults. It doesn’t make everything in Bittery safe from a quantum computer. Sign-in, passkeys, and the connection between the desktop app and the browser extension use older methods.

## When someone loses access

Someone who leaves a vault may still have a copy of the old key. That’s why the vault needs a new key. If you remove someone and manage the vault, your app replaces the key right away. Otherwise, Bittery asks a vault Owner or Admin to do it.

The app encrypts the items again with the new key. For files, it only needs to re-encrypt the file keys. Before you save or share anything with a replacement key, the app checks the change. If it asks you to confirm, check with the person who manages the vault first.

## Source

The shared Rust code in `packages/crypto/core/` implements these cryptographic operations. The web app and browser extension use it as WebAssembly (WASM). The desktop app, Android and iOS apps, and server run the Rust code natively. Bittery doesn’t need a separate JavaScript implementation of these operations.

[Read the source on GitHub](https://github.com/bittery-org/bittery).
