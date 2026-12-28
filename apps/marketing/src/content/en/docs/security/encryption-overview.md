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
| Derive a key | Argon2id | Takes 48 MiB of memory and 6 passes with your master password and Secret Key, using your email address as the salt |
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

The content of a file is encrypted in pieces of 64 KiB. Each has its own authentication tag, and your device uses nothing of a piece before it has checked the tag. Pieces can’t be exchanged, left out, or added.

## SRP-6a sign-in

With the **Secure Remote Password** protocol, your device can prove that you know your credentials without sending the server your master password or a hash of it.

1. **When you create your account**, your device uses the auth key and a random salt to calculate an SRP verifier. The server stores the salt and verifier.
2. **When you sign in**, your device and the server exchange short-lived public values. Each independently derives the same session key.
3. **The proof names the server.** It contains the address or, on a paired device, the TLS key of the server you mean. Another server can’t pass your sign-in on.
4. **Each side verifies the other’s proof.** Once verification succeeds, the server issues a random session token and stores only its SHA-256 hash.

The SRP verifier alone can’t open a vault. The proofs protect the sign-in exchange and assume the app running on your device hasn’t been tampered with.

## No two-factor authentication yet

Bittery doesn’t have two-factor authentication (2FA) yet. It’s coming later. The one-time codes and passkeys you save in Bittery are for other websites. You can’t use them to sign in to Bittery itself.

On a new device, you need your master password and your Secret Key. A stolen or guessed master password isn’t enough there on its own.

Keep your Emergency Kit safe. Anyone who has it can get into your account without your master password. If your server [sends email](/docs/self-hosting/configuration#email), they also need access to your inbox.

## Key derivation rules

At the start of sign-in, the server returns a key derivation (KDF) profile in its `startLogin` response. Your device checks the values before deriving any keys.

| Field | Allowed value |
|---|---|
| `schemaVersion` | `2` |
| `algorithm` | `argon2id` |
| `memoryKib` | 49,152 to 98,304 (48 to 96 MiB) |
| `iterations` | 6 to 12 passes |
| `parallelism` | 1 |

Your device saves the profile after your first successful sign-in. It then rejects changes to the schema or algorithm and any decrease in memory or passes. Bittery checks the SRP salt (`salt`) separately. It must contain an even number of hexadecimal characters and represent at least 16 bytes. The salt changes when you change your password, so Bittery leaves it out of the saved KDF profile.

## Share a vault

1. **Choose a person and a vault.** Your device gets the person’s public key from the server. If it’s seen a key for that account before, the two must match.
2. **Confirm access.** Your device encrypts the vault key with the other person’s public key. It uses HPKE with X25519 and ML-KEM-768 together.
3. **The other person opens the vault.** On their device, their master unlock key unlocks their private key. The private key decrypts their copy of the vault key. Your device never needs their master password or their private key.

> **Important:** Your app trusts the server to supply the first key for an account. Someone who controls the server could substitute their own key and read that shared vault. You can [compare eight words before sharing](/docs/security/zero-knowledge#before-you-share).

### Why Bittery uses two methods

Someone could copy a database today and wait for a quantum computer. ML-KEM is designed to withstand one, but it’s still young. That’s why X25519 works alongside it. The vault key stays secret as long as one of the two holds.

This protects the keys of shared vaults. It doesn’t make everything in Bittery safe from a quantum computer. Sign-in and passkeys use older methods.

## When someone loses access

Someone who leaves a vault may still have a copy of the old key. That’s why the vault needs a new key. If you remove someone and manage the vault, your app replaces the key right away. Otherwise, Bittery asks a vault Owner or Admin to do it.

The new key only goes to people you’ve confirmed on this device. Anyone you gave access to here is confirmed already. If someone else is in the vault, Bittery shows you who before it replaces the key. If you don’t know them, remove their access first.

The app encrypts the items again with the new key. For files, it only needs to re-encrypt the file keys. Before you save or share anything with a replacement key, the app checks the change. If it asks you to confirm, check with the person who manages the vault first.

## Source

The shared Rust code in `packages/crypto/core/` implements these cryptographic operations. The web app uses it as WebAssembly (WASM). The browser extension asks the desktop app. The desktop app, Android and iOS apps, and server run the Rust code natively. Bittery doesn’t need a separate JavaScript implementation of these operations.

[Read the source on GitHub](https://github.com/bittery-org/bittery).
