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
| Extension | Chrome 116+. One offscreen document owns the Runtime; the service worker only passes messages. Firefox and Safari are later work. |
| Mobile | Native apps: Kotlin with Compose, then Swift with SwiftUI. No Tauri app. |
| Desktop and Extension | Desktop decides the lock state and hands keys to the connected Extension. The Extension keeps its own data and pending work. |
| Writes to Items and Vaults | Stored locally first, then sent until the Server gives a final answer; exactly one Server effect. The Server keeps that answer until the Account is deleted. |
| Rejected changes | Stay visible as "Not saved" until the person saves them as a new Item or discards them. |
| Online only, never queued | Team, settings, Vault images, share links, Key rotation, and moving an Item to another Account. |
| Moving to another Account | Copies the Item, checks the copy, then moves the original to the Trash. |
| Damaged local data | "Reset local data" and a fresh Sync. There is no export of unsent changes. |
| Sharing | The recipient's key is verified out of band before the first share. No trust on first use. |
| Inviting | An owner or admin may learn from an Invitation that an address already has an Account; giving Vaults with it needs that person's public key. |
| Losing access | Leaving or being removed takes effect at once, also for share links the person made. An owner or admin who stays then replaces the Vault key ([ADR 0013](../../docs/adr/0013-rotation-plans-coordinate-vault-key-rotation.md)). |
| Passkeys | The counter is stored locally before an assertion is released. |
| Travel mode | Hidden Vaults lose keys, cached data and projections on the device. Only encrypted pending work stays. Desktop does not wait for the Extension, and an unreadable policy keeps the previous one. |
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
5. Extension: [74](issues/74-extension-runtime.md), [75](issues/75-extension-passkeys.md), [76](issues/76-extension-cutover.md)
6. Clean up: [78](issues/78-delete-typescript-owners.md), [131](issues/131-one-cargo-workspace.md)
7. Native apps: [128](issues/128-android-app.md), [129](issues/129-ios-app.md)
8. Last: [126](issues/126-windows-acceptance.md)

Before this branch reaches `main`: [135](issues/135-self-hosted-only.md).

Can start at any time: [141](issues/141-server-sends-mail.md), a Server that sends mail. Account recovery needs it.

Later and separate: [102](issues/102-authenticated-invitations.md), [140](issues/140-for-developers.md) for developers.
