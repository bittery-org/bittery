# Keep biometric unlock local

Biometrics can release a wrapped master unlock key for an installed account. They cannot
create or renew a server session. Supporting biometric sign-in would require retaining a
credential that can authenticate to the server. Bittery keeps that capability separate
from the ability to open local data.

## Biometric unlock

[Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/biometric.rs)
requires local unlock material, an unexpired stored session, a current password re-entry
interval and a usable travel policy. The platform prompts the user and can also protect
the device key with its key store. Core checks that the account and its unlock material
still match after the prompt. Expiry or a required password re-entry sends the user back
to password unlock.

## Password unlock without a connection

The main app normally tries [online sign-in](../../packages/client-runtime/crates/bittery-client-core/src/runtime/local_access.rs)
first. If the server does not respond in time or a paired server presents a different key,
Core can [verify the password locally](../../packages/client-runtime/crates/bittery-client-core/src/runtime/password_here.rs)
against the stored encrypted private key. This requires the saved Secret Key, KDF profile
and a known travel policy. An explicit rejection by the server is final.

Local access opens the existing copy without a fresh session. A password changed elsewhere
may still open that copy while the device is offline. A server key warning stays visible and
the saved pin does not change. See [pairing](0018-the-address-opens-the-server.md).

The separate [iOS AutoFill runtime](../../packages/client-runtime/crates/bittery-client-core/src/runtime/answering.rs)
checks the password locally even when online. It leaves session management to the app.
