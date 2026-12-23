# 128 — Native Android app

Status: ready-for-agent
Blocked by: 116, 124

Kotlin and Jetpack Compose on the shared Runtime. The first version only reads: sign in, unlock with
password or biometrics, browse and search offline, copy fields and codes, Lock, Sign out and Remove.
Then editing, attachments, sharing and settings; then autofill and passkeys.

Design, additions to Core and order of work: [android-design.md](../android-design.md). Steps 1 to 3
need nothing from Core. The defaults in its section 8 apply until the maintainer answers.

The app also reads the device-setup QR code, and Web and Desktop show that entry again (revert `4739d61b`).
The tag `tauri-mobile-final` has the NDK build script, the linker flags for 16 KB pages and the old
credential provider. Do not reuse the provider without a security review.

## Done when

The smoke test of the design passes on an emulator against the real Server, and the checks by hand on a
phone are listed for the maintainer.
