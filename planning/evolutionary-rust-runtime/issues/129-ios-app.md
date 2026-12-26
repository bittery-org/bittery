# 129 — Native iOS app

Status: claimed
Blocked by: none

The whole app in Swift and SwiftUI on the shared Runtime: the phone version of the new design with the behaviour of iOS. What
differs from Android and why: [ios-design.md](../ios-design.md). Everything else is in [android-design.md](../android-design.md).

1. Foundation
2. Reading
3. Writing
4. AutoFill, one-time codes and passkeys through the credential provider extension of the system
5. Leaving the workshop: smoke test, signing, version, privacy manifest, CI

All five steps are done. `apps/ios/smoke-test.sh` runs the published build against a real Server; CI does not start it. What is
left is for a person: the checks on an iPhone (section 6 of the design), who signs, and where the app is published. The release
workflow does not build it yet.

Importing from other managers and the administration stay on the Web, and the app says so.

## Done when

The smoke test passes on a simulator against the real Server, and the checks by hand on an iPhone are listed for the
maintainer.
