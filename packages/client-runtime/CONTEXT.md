# Client Runtime boundaries

The [product glossary](../../CONTEXT.md) defines account, session, replica and operation.
[ADR 0014](../../docs/adr/0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)
explains why the clients share one Rust implementation. Paths under `runtime/` and `replica/`
below are relative to [Core](crates/bittery-client-core/src).

## Where Core runs

[`bittery-client-core`](crates/bittery-client-core) owns the protocol, local state, errors and
projections. It uses [the crypto core](../crypto/core) and has no dependency on a UI or a
particular operating system. [`bittery-client-bindings`](crates/bittery-client-bindings)
exposes Core to WebAssembly using the same Serde definitions.

[`bittery-client-native`](crates/bittery-client-native) provides HTTP, SQLite, file transfers
and the `NativeRuntime` lifecycle. The app supplies biometrics and system-backed storage for
secrets. Desktop links the library directly. Android and iOS use UniFFI bindings generated
from the compiled library.

The [Web worker](src/web/worker-entry.ts) runs the WebAssembly build. The [main thread](src/web/composition.ts)
uses a [transport](src/worker) that correlates requests, handles cancellation and passes
structured messages. [The build script](../crypto/core/build-wasm.sh) compiles the bindings
and crypto core into `@bittery/crypto-wasm/runtime`. This dependency crosses Cargo and pnpm,
so the JavaScript package graph alone cannot tell when to rebuild the bindings.

The [browser extension](../../docs/adr/0004-reachable-desktop-app-owns-lock-state.md)
sends approved actions to Desktop. The [iOS AutoFill process](crates/bittery-client-core/src/runtime/answering.rs)
opens the app’s store with a separate, restricted runtime. It starts locked and checks local
credentials and travel policy without creating, renewing or ending a server session.

## Web tabs and locks

Web starts a runtime in each tab that needs an account. A share link recipient can use
`open_shared_item` directly without opening an account or starting sync.

Tabs on the same origin share IndexedDB and `localStorage`. Each has its own server session
in `sessionStorage`. [Messages](src/web/tabs.ts) prompt a tab to [check stored state](crates/bittery-client-core/src/runtime/other_tabs.rs).
A lock or replacement master unlock key advances a stored lock epoch, so a sleeping tab
can still detect a missed lock.

[Web Locks](src/web-storage.ts) coordinate background sync for each account and serialize
changes to the catalog and sign-in records. A waiting tab can take over a stalled turn after
five seconds. Each response is checked against the installed account before it can commit.
Resetting local data requires exclusive access to storage.

The in-memory [`Session`](crates/bittery-client-core/src/runtime/session.rs) owns the live keys,
decrypted views and lifetime of work for one unlocked account. A server session can outlive
this object. Lock invalidates the object and cancels work using its keys. An unlock that
started before a lock or sign-out cannot subsequently reopen the account. Hosts must not
call the runtime while receiving a response or frame.

[Inactivity](crates/bittery-client-core/src/runtime/inactivity.rs) uses the timeout of the
last active account. The deadline applies to every unlocked account. On mobile, `AppLeft`
can lock accounts immediately and cancel an unlock in progress. Sign-in, signup and recovery
can still finish installing credentials, leaving the account locked.

[Sign out](crates/bittery-client-core/src/runtime/lock.rs) clears local sign-in and pending
work. Core makes one background attempt to end the server session. An offline sign-out
discards the token even if that attempt fails. [Remove and wipe](crates/bittery-client-core/src/runtime/teardown.rs)
also delete account records and withdraw any publication approval they own. A connected
device can learn of a remote sign-out or a new travel policy while locked.

## Files and transfers

A `RequestFile` identifies an upload source or download destination. Core validates the
transfer. `ObjectStorage` moves the encrypted bytes. A download becomes available to the
caller when Core returns the result.

A [move between accounts](crates/bittery-client-core/src/runtime/move_to_account.rs) can span
two servers. Core copies the item and its files, opens the stored copy and checks that the
original is unchanged before moving it to Trash. An interruption can leave two copies.
Both accounts must stay unlocked.

## Host bindings and presentation

- [The client](src/client) provides `RuntimeTransport`, typed `RuntimeClient` calls and an
  observation registry. The registry shares subscriptions, counts observers and serializes
  work for each observation. Component lifetimes do not determine the lifetime of a write.
- [React bindings](src/react) derive feature hooks from a single `useSyncExternalStore`
  subscription mechanism. [Tests](src/react/runtime-hooks.test.tsx) enforce that boundary.
  React and TanStack Query are optional peers.
- [Presentation functions](src/presentation) derive views and dashboard counts for Web and
  Desktop. [Presentation hooks](src/react/presentation) compose those views and handle UI
  cleanup. Item payloads come from `@bittery/types` and roles from `@bittery/api-contract`.

The [server contract generator](scripts/generate-server-contract.mjs) starts from an explicit
list of OpenAPI types and follows their dependencies. Core compiles the generated Rust.
Use [ADR 0012](../../docs/adr/0012-one-generated-definition-per-cross-language-type.md) to
find the source of each cross-language type and the corresponding drift check.

## Account credentials

[Account setup](crates/bittery-client-core/src/runtime/account_setup.rs) creates keys in Core.
The UI receives newly issued secrets for the Emergency Kit. Prepared changes stay in
memory until submission. If a signup or recovery response is lost, signing in with the new
credentials establishes whether the server accepted the change.

Recovery requires the Recovery Key and, when the server sends email, a verification code.
Core derives a proof from the key. `PrepareRecovery` checks the key and returns the new
Secret Key and Recovery Key for the Emergency Kit. `RecoverAccount` installs the replacement
credentials together. See [the recovery flow](../../SECURITY.md#recovery-key).

[Credential changes](crates/bittery-client-core/src/runtime/credential_change.rs) verify the
current password, rewrap keys as needed and sign in with the new credentials. The server accepts no
change from a session alone. Every request proves the master password once, with the auth key that
the sign-in has already derived. When replacing
a key, `PrepareAccountKey` lets the user save it before `ChangeCredentials` makes it effective.

[Account deletion](crates/bittery-client-core/src/runtime/account_deletion.rs) requires sign-in and
such a proof.
Core removes the local account after the server confirms deletion. If the reply is lost, Core
records the uncertainty and checks on the next quick unlock or deletion attempt.

## Replica and vault keys

A [replica](crates/bittery-client-core/src/replica) has an account head and four kinds of rows
(`vault`, `item`, `operation` and `deviceNotes`). `Replica::update` runs on a copy and commits
the differences in one transaction. If another tab committed first, the update runs again
on the new state. Keep every precondition inside that update. SQLite and IndexedDB implement
the same [adapter cases](replica-adapter-cases.json).

The head keeps a reference to each confirmed vault key in `known_keys`, even when travel mode
removes the vault row. The [record of other users’ public keys](../../docs/adr/0017-the-server-is-trusted-for-the-keys-of-other-people.md)
lives separately in platform storage.

A refresh collects all pages before replacing vaults, items and travel policy together.
[Key confirmation](crates/bittery-client-core/src/runtime/confirmed_keys.rs) can compare old
and new items during this step. Reading uses `unwrap_vault_key`. Writes and grants use
`sealing_key`, which requires a [confirmed key](../../docs/adr/0013-rotation-plans-coordinate-vault-key-rotation.md).
Until then a vault that was here keeps its key and items (`AuthorityVaultRecord::offered_key`), and
nothing of it goes into a page or an app (`ShownVaults::is_confirmed`).

Locally created vaults are available before sync. Core derives `new_vaults` from pending
`CreateVault` operations and sends these before their contents. A refusal leaves unsaved
work marked `vault_not_created`. Starting travel mode first tries to send new vaults.
Unresolved local vaults block the trip. Vaults created during a trip stay available.

## Sync and recovery

[Sync](crates/bittery-client-core/src/runtime/sync.rs) commits each page with its cursor.
The cursor identifies a server history, sequence and event. An expired position needs a new
snapshot. A different history or a conflicting event in the retained log also sets
`wasRestored`. Bittery’s recovery and rollback commands change the history ID. A
[planned move](../../docs/adr/0020-one-container-brings-its-own-postgres.md#saving-the-server-and-moving-it)
keeps the existing history.

Restoring a database snapshot directly can preserve both the history ID and the device’s
last cursor while losing a later acknowledged edit. Core tracks item and vault IDs in
`unread` until it sees their sync events. If any IDs remain at the end of the log, Core
requests a fresh snapshot. It checks for deletions and revoked access, including
events since a restore. It can retain newer local items as unsaved changes with reason
`server_is_older`. Saving them again preserves item and vault IDs. Conflicting edits require
a choice. See the [restore tests](crates/bittery-client-core/src/runtime/restored_server_tests.rs).

Until the first snapshot is complete, the app distinguishes an offline device with no data
from an empty vault. Later refreshes keep the previous complete view available.

## Background work

[`run_background_work`](crates/bittery-client-core/src/runtime/worker.rs) runs sync workers,
inactivity checks, session cleanup and, on mobile, password rating. iOS AutoFill only runs
inactivity checks and listens for late travel policy responses.

Each sync worker sends pending operations in order, fetches changes and waits for a hint,
local write or timer. Network work holds no replica write lock. Core rechecks the account
before storing a response. Retry deadlines live in memory. The work survives a restart.
In Web, one tab takes the turn for an account. Hosts signal `NetworkReturned` when connectivity
returns. Foreground commands such as loading the team page can run independently.

[Device timers](crates/bittery-client-core/src/device_timer.rs) allow 30 seconds for an
ordinary request and 45 seconds of silence on an event stream. Large transfers have their
own limits. [Failure handling](crates/bittery-client-core/src/runtime/failure.rs) distinguishes
a server rejection from an interrupted request and decides whether to retry, refresh, retain
an unsaved change or ask for sign-in.

[Session renewal](crates/bittery-client-core/src/runtime/renewal.rs) starts halfway through
the session lifetime. The [server](../../apps/server/src/domains/sessions/service.rs) accepts
the replaced token for one more minute so a client can retry a lost response. The new token
renews nothing until then. If another
request used a stale token, Core can retry with the newer one. A rejected current session
can require a new sign-in. Explicit remote sign-out or team removal instead triggers
[local sign-out](crates/bittery-client-core/src/runtime/signed_out_tests.rs).

## Items and observations

Each edit names the item version it expects, including the effect of earlier pending edits.
Core sends edits in order. A terminal refusal can leave the latest contents as one
[unsaved change](crates/bittery-client-core/src/runtime/unsaved_changes.rs). After a confirmed
key rotation, [Core can re-encrypt rejected work](crates/bittery-client-core/src/runtime/reseal.rs)
under the replacement key. Starring an item changes a personal preference without increasing
the item version.

The `Items` observation includes vault roles and membership alongside items. This keeps the
view consistent at one revision and makes it usable offline. The first frame is complete.
The registry applies subsequent `ItemsUpdate` differences. A lock invalidates unread frames.
An unreadable item is flagged individually so other items remain available.

The list exposes `hasTotp`. [One-time code requests](crates/bittery-client-core/src/runtime/item_totp.rs)
return either the current code or, for a form that needs it, the secret. An edit that omits
the secret preserves it. An explicit empty value removes it.

## Browser actions and passkeys

Desktop controls which browser profiles may use each account. [Browser actions](crates/bittery-client-core/src/runtime/desktop_app.rs)
check the grant and current unlock. The service worker gets the tab, frame, document and
origin from Chrome. The extension has no server session, replica or pending operations of
its own. See [ADR 0004](../../docs/adr/0004-reachable-desktop-app-owns-lock-state.md).

[Login suggestions](crates/bittery-client-core/src/runtime/logins.rs) prefer exact matches.
[Website rules](crates/bittery-client-core/src/websites.rs) also cover registrable domains,
ports, encryption and lookalike names.

[Core](crates/bittery-client-core/src/runtime/passkeys.rs) checks the relying party, signs
with the passkey and uses a zero signature counter across devices. Requests come from a connected
browser or the system of a phone. The app's own pages have none. The Desktop browser path
sets the user verification flag after checking a master password supplied with the request.
[Mobile](crates/bittery-client-core/src/runtime/phone_passkeys.rs) can use a recent password
or biometric unlock for the account once, within one minute.

## What survives a lock

| Local data | Lifetime |
| --- | --- |
| [Device notes](crates/bittery-client-core/src/runtime/device_notes.rs) | One encrypted row per vault holds usage times, leak results, app associations and former member checklist progress. It goes away with the vault. New credentials can make an old row unreadable. |
| [Generated passwords](crates/bittery-client-core/src/runtime/made_passwords.rs) | The history survives a restart and lists passwords still waiting for a Login plus up to 20 others. Entries disappear from the list after 30 days. They can remain encrypted on the device until the next history write or sign-out. |
| [Form drafts](crates/bittery-client-core/src/runtime/form_drafts.rs) | Core keeps the last sealed draft per account in memory. It survives a lock and disappears when the process ends. Selected files are excluded. |

[Item forms](crates/bittery-client-core/src/runtime/item_form.rs) validate changes before
file transfers. The editor preserves untouched imported fields. Core manages passkeys and
password history separately. If the item, vault or write permission disappears, Core can
retain the edit as an encrypted unsaved change.
