# 128 — Native Android app

Status: claimed
Blocked by: none

The whole app in Kotlin and Jetpack Compose on the shared Runtime: the phone version of the new design with Android's own
behaviour. Design, security, additions to Core and the tests: [android-design.md](../android-design.md).

1. Foundation
2. Reading
3. Writing
4. Autofill and passkeys as system services
5. Leaving the workshop: smoke test, signing, version, CI

Steps 1 to 4 are done, and so are the version, CI and signing with a key from outside. The smoke test is under way. Nobody
has decided yet who signs and where the app is published, and the release workflow does not build it.

Sign-in reads the code of the Emergency Kit with the camera. Importing from other managers and the administration stay on
the Web, and the app says so.

The tag `tauri-mobile-final` has the linker flags for 16 KB pages and the script that checks them. Its credential provider is
not reused.

## Done when

The smoke test of the design passes on an emulator against the real Server, and the checks by hand on a phone are listed
for the maintainer.
