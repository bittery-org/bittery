# Keep biometric unlock local

Biometrics can release a wrapped master unlock key for an installed account. They cannot
create or renew a server session. Supporting biometric sign-in would require retaining a
credential that can authenticate to the server. Bittery keeps that capability separate
from the ability to open local data.

## Biometric unlock

[Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/biometric.rs)
requires local unlock material, an unexpired stored session, a current password re-entry
interval and a usable travel policy. Core checks that the account and its unlock material
still match after the prompt. Expiry or a required password re-entry sends the user back
to password unlock.

**Only the prompt releases the key.** Core stores the device key as a key of the system has sealed it,
and the system uses that key only after its own prompt. A system that can't bind one gets no
biometric unlock. Approving a browser opens the same key. Every account has its own prompt.

- **macOS** makes a P-256 key in the Secure Enclave for each account and seals with the same ECIES as
  iOS. It ends when someone adds or removes a finger. The key isn't in the Keychain, because that
  takes an app with an Apple certificate. The Enclave hands it out wrapped.
- **Windows Hello** only signs. Its signature over a labelled challenge with a random salt is the
  seed of an X25519 key pair, and [HPKE](https://www.rfc-editor.org/rfc/rfc9180.html) seals for the public
  half. Core accepts only a valid PKCS#1 v1.5 signature, because a message has exactly one of those.
  Hello also takes the PIN, and Windows doesn't say when someone adds a finger or a face.
- **Linux**, a Mac without a Secure Enclave and Windows without Hello have no biometric unlock.

**The clock can't be set back.** Password re-entry and session expiry go by the clock of the device, so Core
stores the latest time it has seen. While the clock is more than five minutes behind it, only
the master password unlocks. The time of that moment counts from then on.

## Password unlock without a connection

The main app normally tries [online sign-in](../../packages/client-runtime/crates/bittery-client-core/src/runtime/local_access.rs)
first. If the server says nothing about the password, Core can [verify the password locally](../../packages/client-runtime/crates/bittery-client-core/src/runtime/password_here.rs)
against the stored encrypted private key. This requires the saved Secret Key, KDF profile
and a known travel policy. That is the case when nobody answers within ten seconds, when a paired
server presents a different key, when the server wants the [secret part of its address](0018-the-address-opens-the-server.md)
and when it doesn't go by [this address](0021-argon2id-and-a-sign-in-for-one-server.md).

An explicit rejection by the server is final. It stays final if nobody answers when Core then asks
whether the account was deleted.

Local access opens the existing copy without a fresh session. A password changed elsewhere
may still open that copy while the device is offline. A server key warning stays visible and
the saved pin does not change. See [pairing](0018-the-address-opens-the-server.md).

The separate [iOS AutoFill runtime](../../packages/client-runtime/crates/bittery-client-core/src/runtime/answering.rs)
checks the password locally even when online. It leaves session management to the app.
