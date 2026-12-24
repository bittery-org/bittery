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
| Extension | Chrome 127+, because before that it cannot open its own window. One offscreen document owns the Runtime; the service worker only passes messages. Firefox and Safari are later work. |
| Mobile | Native apps: Kotlin with Compose, then Swift with SwiftUI. No Tauri app. |
| Desktop and Extension | Desktop decides the lock state and hands keys to the connected Extension. The Extension keeps its own data and pending work. |
| Writes to Items and Vaults | Stored locally first, then sent until the Server gives a final answer; exactly one Server effect. The Server keeps that answer until the Account is deleted. |
| Rejected changes | Stay visible as "Not saved" until the person saves them as a new Item or discards them. |
| Online only, never queued | Team, settings, Vault images, share links, Key rotation, and moving an Item to another Account. |
| Moving to another Account | Copies the Item, checks the copy, then moves the original to the Trash. |
| Damaged local data | "Reset local data" and a fresh Sync. There is no export of unsent changes. |
| Sharing | The Server is trusted for the keys of other people. Comparing eight words is possible and never demanded. A person gives access, never the app by itself (ADR 0017). |
| Inviting | An owner or admin may learn from an Invitation that an address already has an Account; giving Vaults with it needs that person's public key. |
| Losing access | Leaving or being removed takes effect at once, also for share links the person made. An owner or admin who stays then replaces the Vault key ([ADR 0013](../../docs/adr/0013-rotation-plans-coordinate-vault-key-rotation.md)). |
| Passkeys | The counter is always 0. WebAuthn allows it, and several devices and people use one passkey. A website hears "user verified" only when somebody typed the master password for it. The Extension asks in its own window at the icon, which no website can cover. |
| Travel mode | Hidden Vaults lose keys, cached data and projections on the device. Only encrypted pending work stays. Desktop does not wait for the Extension, and an unreadable policy keeps the previous one. |
| Mail | Optional, through any SMTP server. Without it the clients do not offer recovery by code or links for certain addresses. |
| Without a connection | The master password opens a Device that has the Account already ([146](issues/146-open-without-a-connection.md)). |
| Data leaks | Each Device asks the service itself, with five characters of a hash, and only after the person agreed ([137](issues/137-data-leaks.md)). |
| Last used | Stays on each Device; the Server learns nothing about use. |
| Trash | Items are deleted for good after 90 days, and the page says so. |
| Biometrics | Local unlock only ([ADR 0015](../../docs/adr/0015-keep-biometric-unlock-local.md)). |
| Auto-lock | On every client, 10 minutes by default. |
| Removing an Account | Explicit, and never reported as done while data is left. |
| Cargo workspaces | Server, Desktop, Runtime and crypto stay separate for now. Since `sqlx` 0.9 and `rusqlite` 0.43 they can probably share one; [131](issues/131-one-cargo-workspace.md) tries it. |

## Order

1. Done: a green build with fast tests, and current dependencies.
2. Review fixes and a simpler Core: [124](issues/124-simplify-core.md)
3. Web: done, also in the new look of [136](issues/136-new-design.md). What it still misses is in the table below.
4. Desktop runs on the Runtime. [73](issues/73-desktop-acceptance.md) is what a person has to try.
5. Extension: it can host the Runtime, and Core has the passkeys. Next is [76](issues/76-extension-cutover.md),
   then 152 to 156 below
6. Clean up: [78](issues/78-delete-typescript-owners.md), [131](issues/131-one-cargo-workspace.md)
7. Native apps: [128](issues/128-android-app.md), [129](issues/129-ios-app.md)
8. Last: [126](issues/126-windows-acceptance.md)

Before this branch reaches `main`: [135](issues/135-self-hosted-only.md).

## What the prototypes show and Bittery cannot do yet

| Ticket | What it does |
| --- | --- |
| [137](issues/137-data-leaks.md) | Which passwords are in a data leak |
| [138](issues/138-vault-short-form.md) | The import: suggested short forms, going on after a break, Bitwarden organisations |
| [144](issues/144-what-somebody-could-see.md) | What somebody could see before they lost access |
| [146](issues/146-open-without-a-connection.md) | Open without a connection, how fresh, master password before an export |
| [147](issues/147-what-a-device-gives-up.md) | A signed-out device clears itself, Travel mode names what stays |
| [148](issues/148-which-one-counts.md) | Two people changed the same password |
| [151](issues/151-clipboard.md) | A copied password does not stay |
| [152](issues/152-extension-fills-in.md) to [156](issues/156-extension-small-window.md) | The Extension: filling in, addresses, saving, Basic Auth, the small window |

They change the same files of Core and its protocol, so they come one after the other: 144, 148, 137, 147, 146. 147 comes
before 146, because both change what a Device keeps. The rest of 138 changes no Core.

**The Extension** follows 76: 152, 154 and 155 side by side, then 156. 76 then moves only what the Extension can do today;
filling in over several steps, the suggested Vault and Basic Auth are in these tickets.

Later and separate: [140](issues/140-for-developers.md) for developers, [157](issues/157-server-away-from-the-internet.md) a
Server that strangers cannot reach, then [159](issues/159-railway-template.md) the template for Railway, and
[158](issues/158-lock-an-account.md) locking the Account of somebody who left.
