# 128 — Native Android app

Status: needs-info
Blocked by: 76

Kotlin and Jetpack Compose on the shared Runtime through the UniFFI bindings. The first version signs
in, unlocks with biometrics and reads Items offline; then editing, attachments, sharing and settings;
then autofill and passkeys. The tag `tauri-mobile-final` has the Kotlin credential provider and its
domain matching vectors, the NDK build script and the linker flags for 16 KB memory pages.

The app also reads the device-setup QR code, and Web and Desktop show that entry again (hidden by 118).

Before work starts, fix the scope of the first version and the screen design.
