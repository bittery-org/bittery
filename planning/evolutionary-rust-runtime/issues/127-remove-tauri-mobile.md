# 127 — Remove the Tauri mobile app

Status: ready-for-agent
Blocked by: none

Maintainer decision, 2026-12-22: Android and iOS become native apps. Delete `apps/mobile` with its CI
jobs, scripts, release steps and dependencies, and the mobile adapters in `packages`. The tag
`tauri-mobile-final` keeps the code; the Kotlin credential provider and the screens are the reference
for 128. Keep the generated Kotlin and Swift bindings.

## Done when

Nothing in the repository refers to the Tauri app, and both CI commands pass.
