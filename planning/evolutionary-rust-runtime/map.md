# One Rust Runtime for every client

Authentication, keys, local data, pending work and Sync move out of TypeScript into one Rust Core
(`packages/client-runtime`). Every client becomes a thin host around it. Architecture:
[ADR 0014](../../docs/adr/0014-evolve-the-existing-product-around-a-shared-rust-runtime.md).

Finished tickets and older specifications are in Git under the tag `planning-archive-2026-12-22`.

## Principles

- **Simple first.** Build the smallest design that serves someone using the product today. A guarantee
  that needs its own subsystem has to be worth it. Remove code instead of generalising it.
- **No users yet** (maintainer, 2026-12-22). No upgrade paths, compatibility layers or old protocol
  versions on clients. Server, contracts and clients change together.
- **Unchanged:** cryptographic algorithms, the key hierarchy and persisted cryptographic formats.

## Decisions

| Topic | Decision |
| --- | --- |
| Hosting | Self-hosted only, without plans ([ADR 0016](../../docs/adr/0016-bittery-is-only-self-hosted.md)). The hosted service is still to be switched off: [135](issues/135-self-hosted-only.md). |
| Web | Runtime and crypto share one Worker with IndexedDB. Each tab has its own Session; locking one tab locks all. |
| Desktop | One Runtime in the Tauri process with SQLite and the OS keychain. The renderer never holds keys. |
| Extension | Chrome 127+, because before that it cannot open its own window. The popup and inline list use view data from Desktop. The service worker binds choices to the active document and asks Desktop through native messaging. The offscreen document coordinates the UI and clears the clipboard. Firefox and Safari are later work. |
| Mobile | Native apps: Kotlin with Compose, and Swift with SwiftUI. No Tauri app. |
| Desktop and Extension | Desktop owns the only Session, keys, Replica, writes and Sync. A browser profile needs approval in Desktop (ADR 0004). Both lock together. |
| Writes to Items and Vaults | Stored locally first, then sent until the Server gives a final answer; exactly one Server effect. The Server keeps that answer until the Account is deleted. |
| Rejected changes | Stay visible as "Not saved" until the person saves them as a new Item or discards them. |
| Online only, never queued | Team, settings, Vault images, share links, Key rotation, and moving an Item to another Account. |
| Moving to another Account | Copies the Item, checks the copy, then moves the original to the Trash. |
| Damaged local data | "Reset local data" and a fresh Sync. There is no export of unsent changes. |
| Sharing | The Server is trusted for the keys of other people. Comparing eight words is possible and never demanded. A person gives access, never the app by itself (ADR 0017). |
| Inviting | An owner or admin may learn from an Invitation that an address already has an Account; giving Vaults with it needs that person's public key. |
| Losing access | Leaving or being removed takes effect at once, also for share links the person made. An owner or admin who stays then replaces the Vault key ([ADR 0013](../../docs/adr/0013-rotation-plans-coordinate-vault-key-rotation.md)). |
| Passkeys | The counter is always 0. WebAuthn allows it, and several devices and people use one passkey. A website hears "user verified" only when somebody typed the master password for it. The Extension offers choices in its toolbar window. Only Desktop verifies the person. |
| Travel mode | Hidden Vaults lose keys, cached data and projections on the device. Only encrypted pending work stays. Desktop does not wait for the Extension, and an unreadable policy keeps the previous one. |
| Mail | Optional, through any SMTP server. Without it the clients do not offer recovery by code or links for certain addresses. |
| Without a connection | The master password opens a Device that has the Account already. |
| Data leaks | Each Device asks the service itself, with five characters of a hash, and only after the person agreed. |
| Last used | Stays on each Device; the Server learns nothing about use. |
| List and search | The phones ask Core. Web and Desktop arrange and search by themselves, because they hold every Item anyway: with 5,000 Items one key press takes 4 ms there and 45 ms through Core. Both sides read `packages/client-runtime/item-list-cases.json` in their tests, so they show the same. Words are made of the letters of every script; where one has no spaces, a word begins at every sign. |
| Copied secrets | Passwords, codes, card numbers, PINs, keys and links leave the clipboard after 30 seconds, on every client and without a setting. Desktop also keeps them out of the history of the system. |
| Choosing another kind | A new Item keeps everything somebody typed until it is saved, and the form says when some of it has no place in this kind. |
| Passwords made lately | Core keeps the last 20 for 30 days on this Device, sealed, and every one that a login still waits for. |
| Trash | Items are deleted for good after 90 days, and the page says so. |
| Biometrics | Local unlock only ([ADR 0015](../../docs/adr/0015-keep-biometric-unlock-local.md)). |
| Auto-lock | On every client, 10 minutes by default. |
| Removing an Account | Explicit, and never reported as done while data is left. |
| Tests that always stay | One Server effect after a lost reply, no keys or plaintext after a Lock, no accepted work lost in a crash, and nothing stored under an outdated Vault key. |
| Cargo workspaces | Server, Desktop, Runtime and crypto stay separate for now. Since `sqlx` 0.9 and `rusqlite` 0.43 they can probably share one; [131](issues/131-one-cargo-workspace.md) tries it. |

## Order

1. Done: a green build with fast tests, and current dependencies.
2. Done: review fixes and a simpler Core. The rest of [124](issues/124-simplify-core.md) can wait.
3. Web: done, also in the new look. [136](issues/136-new-design.md) is what the maintainer still has to look at.
4. Desktop runs on the Runtime. [73](issues/73-desktop-acceptance.md) is what a person has to try.
5. The Extension uses Desktop’s Runtime through specific browser actions. What is left is in 153 below.
6. Clean up: [131](issues/131-one-cargo-workspace.md)
7. The native apps read, write, fill in and use passkeys. [128](issues/128-android-app.md) and
   [129](issues/129-ios-app.md) say what is missing before somebody can install them.
8. Last: [126](issues/126-windows-acceptance.md)

Before this branch reaches `main`: [135](issues/135-self-hosted-only.md).

## What the prototypes show and Bittery cannot do yet

| Ticket | What it does |
| --- | --- |
| [153](issues/153-extension-addresses.md) | The Extension: taking back an address that was just added |

Later and separate: [140](issues/140-for-developers.md) for developers, and after the first release
[159](issues/159-railway-template.md), the template for Railway.
