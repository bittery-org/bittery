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

All five steps are done. `apps/android/scripts/smoke-test.sh` runs the published build against a real Server; CI does not
start it. What is left is for a person: the checks on a phone (section 6 of the design), who signs, and where the app is
published. The release workflow does not build it yet.

Sign-in reads the code of the Emergency Kit with the camera. Importing from other managers and the administration stay on
the Web, and the app says so.

The tag `tauri-mobile-final` has the linker flags for 16 KB pages and the script that checks them. Its credential provider is
not reused.

## Done when

The smoke test of the design passes on an emulator against the real Server, and the checks by hand on a phone are listed
for the maintainer.
