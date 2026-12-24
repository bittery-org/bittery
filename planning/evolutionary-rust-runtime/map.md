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
| Last used | Stays on each Device; the Server learns nothing about use ([145](issues/145-what-i-use.md)). |
| Trash | Items are deleted for good after 90 days, and the page says so. |
| Biometrics | Local unlock only ([ADR 0015](../../docs/adr/0015-keep-biometric-unlock-local.md)). |
| Auto-lock | On every client, 10 minutes by default. |
| Removing an Account | Explicit, and never reported as done while data is left. |
| Cargo workspaces | Server, Desktop, Runtime and crypto stay separate for now. Since `sqlx` 0.9 and `rusqlite` 0.43 they can probably share one; [131](issues/131-one-cargo-workspace.md) tries it. |

## Order

1. Done: a green build with fast tests, and current dependencies.
2. Review fixes and a simpler Core: [124](issues/124-simplify-core.md)
3. Web: done. Then [136](issues/136-new-design.md), the new look, before the other clients take over the shared components, and
   [137](issues/137-data-leaks.md), the check for data leaks, and [138](issues/138-vault-short-form.md), a short form for
   Vaults that the import finds, and [139](issues/139-share-links-say-who-sends.md), share links that say who sends them.
4. Desktop: [66](issues/66-desktop-cutover.md), [73](issues/73-desktop-acceptance.md)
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
| [138](issues/138-vault-short-form.md) | Short form and colour of a Vault, moving in with many Vaults |
| [139](issues/139-share-links-say-who-sends.md) | Who sends a share link, all links on one page |
| [142](issues/142-who-is-in-a-vault.md) | Who is in a Vault, who changed an Item |
| [143](issues/143-give-access.md) | Many Vaults for a person at once and with an Invitation, Team role |
| [144](issues/144-what-somebody-could-see.md) | What somebody could see before they lost access |
| [145](issues/145-what-i-use.md) | Last used, and Favorites for each person |
| [146](issues/146-open-without-a-connection.md) | Open without a connection, how fresh, master password before an export |
| [147](issues/147-what-a-device-gives-up.md) | A signed-out device clears itself, Travel mode names what stays |
| [148](issues/148-which-one-counts.md) | Two people changed the same password |
| [149](issues/149-account-page.md) | Name, dates, an Emergency Kit that can be read back |
| [150](issues/150-new-items.md) | Passwords from words, PIN, files on a new Item |
| [151](issues/151-clipboard.md) | A copied password does not stay |
| [152](issues/152-extension-fills-in.md) to [156](issues/156-extension-small-window.md) | The Extension: filling in, addresses, saving, Basic Auth, the small window |

**Can start now**, because it touches neither Core nor the WASM files: 151 for Desktop, and the function in 152 that says
what a field is for, with its test pages. The Server parts of 138, 139, 142, 143, 144 and 149 are done. The
trial of 155 in Chrome is done too.

**After steps 10 and 11 of 124**, in lanes that can run side by side. Inside a lane the order counts, because the tickets
change the same files. Every lane changes the Core protocol and the WASM files, so rebuild those after each merge.

1. People: 142, then 143, [160](issues/160-sign-ins-in-the-log.md), 144 and 148
2. Vaults and Items: 145, then 137, the rules of 153, 138 and 150
3. Access to the device: 147, 146, 149. 147 comes first, because it goes on where step 11 ends.
4. On its own: 139

**The Extension** follows 76: 153, then 152, 154 and 155 side by side, then 156. 76 then moves only what the
Extension can do today; filling in over several steps, the suggested Vault and Basic Auth are in these tickets.

**Before the pages of 136**

| Pages | Need |
| --- | --- |
| Items, Vaults, share links | 138, 139, 142, 143, 145, 148, 150 |
| Before the app | 146 and 149 |
| Around it | 137, 143, 144, 146, 147, 149 |
| Desktop | 66 and 151 |
| Extension | 76, 152 to 156 |

A page does not wait for all of them. It leaves out what is missing and gets it with the ticket.

Later and separate: [140](issues/140-for-developers.md) for developers, [157](issues/157-server-away-from-the-internet.md) a
Server that strangers cannot reach, then [159](issues/159-railway-template.md) the template for Railway, and
[158](issues/158-lock-an-account.md) locking the Account of somebody who left.
