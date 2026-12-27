# Client Runtime boundaries

`bittery-client-core` is the single behavioral and semantic source for the Runtime protocol,
the local store, errors, and projections. It depends on the unchanged `bittery-crypto-core`, but it
has no binding-generator, browser, UI, or platform dependency.

`bittery-client-bindings` is the Web binding. It does not restate the protocol: it serializes the
Core's Serde definitions directly.

`bittery-client-native` is what every native app hands to Core: HTTP, the SQLite files, the files on their
way, and the life of the Runtime from its start to its end (`NativeRuntime`). It knows no app framework. The
app adds a `BiometricPort` and the key for `SealedSecrets`, which the system keeps for it. Desktop links it,
and the Android and iOS apps get their bindings from it. `uniffi-bindgen` writes them out of the finished
library, and is a crate of its own so that nobody compiles the Runtime a second time for it.

The generic Worker transport lives in `src/worker/`. It carries correlation, cancellation,
lifetime and a clone-safe wire vocabulary, and contains no crypto. `src/web/` holds
the two Web composition roots: `worker-entry.ts` inside the Worker and `composition.ts` on the main
thread.

`packages/crypto/wasm` holds `crates/bittery-client-bindings` as WebAssembly, with the crypto core in it. A
Runtime host loads it through `@bittery/crypto-wasm/runtime`. `packages/crypto/core/build-wasm.sh` builds it,
so the package graph holds a cycle neither pnpm, turbo, nor `scripts/check-architecture.mjs` can see.

A host starts its Runtime where an Account is needed, once per tab. Opening a share link needs no Account
and therefore no Runtime: `open_shared_item` is a plain function next to the one that seals a link, so
nothing is stored in the browser of whoever opens it.

Every browser tab runs its own Runtime over the same IndexedDB and `localStorage`; `sessionStorage` and
the Session belong to one tab. `runtime/other_tabs.rs` compares what a Runtime holds with what is
stored, and the lock epoch in the stored head tells a tab about a lock it missed. A new master unlock
key advances it too, so that no tab goes on with the replaced one. Messages between tabs, in
`src/web/tabs.ts`, only say when to look. One tab at a time talks to the Server for an Account
(`LocalDatabases::turn`, a Web Lock), so a change that every tab knows is sent once. The same lock keeps
the other tabs out while the list of Accounts (`Runtime::catalog`) or what opens an Account
(`sign_in_of`) changes, because the platform storage has no transactions. Nobody waits for the network
with it, and after five seconds the turn of a tab that sleeps is taken over. What an answer of the Server
brings is stored only when the Account is still signed in here.

Everything that was opened lives in one `Session` per Account (`runtime/session.rs`): the keys, the Items
that are shown, and the lifetime of whatever still works with them. A Lock takes it away in one step, and
what needs a key across a request runs in `Alive::run`, which drops it there and then. So a Lock waits for
its own work to be dropped and never for the network. One mutex guards the Sessions, and a host gets an
answer or a frame only under it, after a look at the Session: nothing that was opened reaches a host once
a Lock has begun. An unlock takes its lifetime before its first wait, so one that a Lock or a Sign-out
overtakes stores nothing and opens nothing. Hosts must not call the Runtime while they are handed
something.

On a phone somebody can choose that leaving the app locks it (`runtime/inactivity.rs`). The host says `AppLeft`, after
it has kept what somebody is writing. Then an unlock that still runs opens nothing either, whatever the Account in use
says. A sign-in, a signup and a recovery go on, because the Server may have the new keys already, and their Account
stays locked. The password opens other Accounts only along with one that is open.

Locking, signing out, removing an Account and wiping the Device (`lock.rs`, `teardown.rs`) begin the same
way. Signing out also ends the Session at the Server, once and in the background: without a connection it
is over here at once, and the token is not kept. Travel mode takes a hidden Vault out of the Session in
the change that stores the policy, and ends every running transfer of the Account.

A file travels with its request. `RequestFile` is what the person chose or where a download goes, and the
target becomes a file only when Core hands over the answer. `ObjectStorage` moves the encrypted content;
it knows an address and bytes, and Core checks and limits everything.

A Move to another Account is `runtime/move_to_account.rs`. No Server knows both Accounts, so Core copies the
Item and its files, opens the copy as the Server has it, and only then accepts the original into the Trash, in
one step with a last look that it has not changed. It runs in the Sessions of both Accounts. A crash or a Lock
in between leaves two Items, never none.

The host binding above the transport is three layers. `src/client/` is platform-neutral: a
`RuntimeTransport` seam, a `RuntimeClient` of typed calls over the generated protocol, and the
observation registry. The registry mints observation ids, reference counts them by logical
observation, defers and cancels teardown, and serializes per-key work, so observation identity and
lifetime never depend on a component's lifecycle. The Runtime bindings in
`src/react/`, everything outside `src/react/presentation/`, hold one `useSyncExternalStore` and no
effect at all; every feature hook is a derivation of it. `src/testing/` holds the fake transport
those tests run against. A host supplies a transport and nothing else; only `src/react/` imports
React, and both React and TanStack Query are optional peers.

Host presentation shared by every app sits on top. `src/presentation/` (`./presentation`) holds
pure derivations from Runtime data to UI state, such as the Items view and Dashboard counts, with
no React. `src/react/presentation/` composes the bindings into presentation hooks exported from
`./react`. Those hooks never subscribe on their own, and their effects only retire a UI selection
or abort the caller's own pending request.

Presentation reads the decrypted Item payload types from the leaf `@bittery/types` and the closed
server sets from `@bittery/api-contract`, never from `@bittery/shared`, which re-exports the same payload
types unchanged.

Signup and Account recovery run in `runtime/account_setup.rs`. Core creates every key; a host sees only
the Secret Key and the Recovery Key, once, for the Emergency Kit. What has to wait between two requests
lives in one slot in memory. After a submission Core always signs in with the new credentials, so an
answered and a lost reply take the same installation path as Sign-in. `account_keys.rs` creates keys and
seals existing ones for new credentials.

A recovery replaces the master password and both keys. It begins with a code from an email, or on a Server
that sends none with the proof of the Recovery Key, which Core sends by itself. `PrepareRecovery` checks the Recovery Key and answers
with the two new ones, the person saves them, and `RecoverAccount` makes them count. The old ones open
nothing from then on, so one of the two sheets always opens the Account.

Changing the master password, the email, the Secret Key or the Recovery Key runs in
`runtime/credential_change.rs`. A sign-in with the current credentials proves the master password and
delivers the keys to seal again, and the new credentials are signed in with afterwards, so the Account
stays open. A new key is shown before it counts: `PrepareAccountKey` creates it, and only
`ChangeCredentials` sends anything.

Deleting the Account runs in `runtime/account_deletion.rs`: sign in, delete at the Server, remove the
Account from the Device. A request without an answer is noted at the stored Session. The next Quick
unlock or deletion then learns from the Server whether the Account still exists.

Generated Server types are a recursively closed allowlist sourced from the checked-in OpenAPI
document. The generator is deterministic, committed output is compiled into the Core, and `--check`
fails on either OpenAPI drift or generator drift. Expanding the allowlist is an explicit Runtime
network-contract change; unrelated Server schemas never enter this package automatically.

The local store is `replica/` in Core. An Account is one head and four kinds of rows: `vault`, `item`,
`operation` and `deviceNotes`. `Replica::update` is the only way to change it: a change runs on a copy of the Account,
and what differs afterwards is stored in one transaction. When another tab was faster, the change runs
again on what is there now, so every check belongs into the change itself. The head also remembers
which key this Device trusts for each Vault (`known_keys`), because that has to outlive the row of the
Vault. SQLite and IndexedDB compare one mark and write rows; they never look into a row. All adapters
run the cases in `replica-adapter-cases.json`. A database of another version is refused, and the person
resets their local data.

`runtime/changes.rs` adds what every change of an Account needs: it was not locked or replaced meanwhile,
and what is stored is shown. A refresh (`runtime/sync.rs`) collects every page first and replaces the
Vaults and Items at once, together with the Travel policy and the proof of a new Vault key
(`runtime/confirmed_keys.rs`). Whatever seals or shares under a Vault key takes it from
`vault_key::sealing_key`, which refuses one that is not confirmed. Reading uses `unwrap_vault_key`.

A new Vault can be used before the Server has it, because everything about it was made here. `new_vaults` has those
that still wait. They come from their `CreateVault` whenever an Account is read or changed, so `vaults` stays what the
Server has confirmed. Whatever goes into such a Vault is sent after it. If the Server refuses the Vault, everything
for it ends with it: both are among the changes that were not saved, the content with the reason `vault_not_created`.
Travel mode hides neither, because the Vault has no other home. The Server takes every Vault along that is created
during a journey, so turning it on sends the new ones first, and is refused with `VAULT_NOT_CREATED` as long as one is
missing there or something of a refused one is undecided.

The Sync cursor names the last event that this Device has read, with its own ID. A Server that was restored from
a backup, in whichever way, does not have that event and says so. If something is missing after a refresh, Core
asks what happened since the cursor, or reads the whole log if the Server was restored. A missing Item that has
not ended there since it was written stays here as a change that was not saved, with the reason
`server_is_older`. So does one of which the Server has a lower version, because no honest change lowers one.
Saving all of them again keeps each ID and each Vault. If somebody has changed an Item since the restore, it
becomes a question about two versions. Only two times of the Server say that. A change of this Device has the
time of its own clock, so it is a question whenever the Item is there.

A Device may have changed something itself and not read of it in the log yet. If the backup is from in between, the
Server still has the event of the cursor and says that there is nothing new. So `unread` names what the log has to
name, and Core fetches everything again once if it does not.

On a Device that never had anything of an Account, no list of Items comes before the first load is over. If the Server
cannot give it, `offline` in the state of the Account says that nothing is here yet (`runtime/freshness.rs`).

`runtime/worker.rs` is the only background work. It runs one loop per Account: send what waits, in
order, then fetch what changed, then wait for a hint of the Server, a local write or a timer. No lock is
held while a request runs. What came back is checked again in the store change that uses it. When the
next attempt is due lives in memory; the work itself is durable, and a new start tries at once. In a
browser the tab that has the turn (`other_tabs.rs`) does this for all of them. Hosts report a returned
network with `NetworkReturned`. Online pages and commands, such as the Team page, go through
`runtime/foreground_server.rs` and wait for neither the worker nor a lock.

Every request ends: after 30 seconds, later for a large upload, and a silent event stream after 45
(`device_timer.rs`). `auth_http/failure.rs` names what a request brought back instead of an answer. Only
JSON of Bittery's own Server counts as a refusal, so a captive portal decides nothing.
`runtime/failure.rs` is the one function that says what follows: try again, fetch again, reject this one
change, or wait for a sign-in. A refresh never asks for another refresh. An Item that does not open is
named in the `Items` observation (`unreadable`) and stops nothing.

`runtime/renewal.rs` renews the Session when half of its time is over. The Server accepts the replaced
token for one more minute, so a lost reply costs nobody the Session. Only a 401 for the newest token
asks for the master password, and everything local goes on until then.

The Server raises the version of an Item by one with every change. So a change can be accepted on top of
one that is still waiting: it names the version that the one before it will reach, and both are sent in
order. If one is refused, the later ones of the same Item go with it, and the last content stays as one
"Not saved" entry (`runtime/unsaved_changes.rs`). It is part of the `Items` observation until the person
saves it as a new Item or discards it.

Decrypted Items exist only at the external Runtime seam and in the unlocked projection in memory. Every
row holds ciphertext, names of Vaults and what the Server needs to route a request.

The `Items` observation carries the Vaults its Items live in, each with the Account's role in the
Server's own closed `VaultRole` spelling and with everybody who can open it. A host derives "may I write
an Item here" from the role rather than being handed a second boolean, and the same projection names the
Vault and the people a list row, a sidebar entry or a Vault header renders. That is deliberate reuse of
one observation: a separate one would publish a second revision line a host would have to reconcile
against the Items it just received. The Members are kept in the row of their Vault, so they are here
without a connection and go when the Vault goes. An Item says who changed it last by the name in that
list; somebody who is not in it any more is a former Member.

The first frame is complete. Every later one names only what is different (`ItemsUpdate`), and the
registry in `src/client/` puts both together: with many Vaults and people the Vaults are larger than what
somebody edits, and a copied password changes no Item at all. A Lock takes back what no host has read,
and the frame after it is complete again.

The list never holds the key of one-time codes. An Item says `hasTotp`, `ItemTotp` answers with the code of
the moment, and only the form that shows or replaces the key asks for it (`ItemTotpKey`). An edit that says
nothing about the key keeps it, and an empty one takes it away (`runtime/item_totp.rs`).

A Favorite belongs to the person and not to the Item. Starring is accepted work like any other, but it
names no version and raises none, so the edits before and after it do not notice it.

`runtime/passkeys.rs` finds, creates and uses passkeys. A host says where a request comes from, which it takes from
the browser or the system, and shows the choice. Core decides which relying party that origin speaks for,
writes the client data itself and signs. The private key is opened there and stays there. The counter is
always 0. A website hears "user verified" only when the master password came along with the request, and
Core checks it on the Device.

`runtime/logins.rs` answers which Logins belong to a page. The rules are pure functions in `websites.rs`, with
one table of examples. A page gets the Logins for exactly its address, or if there is none those of the same
domain. Only if nothing fits, Core says whether the address looks like a saved one. `websites.rs` knows where a domain ends, from the Public Suffix List that comes
with each release (`scripts/update-public-suffix-list.mjs`).

The Extension has one Runtime for the whole browser, in an offscreen document (`apps/extension/src/runtime`).
It is the host of the Web without tabs: `offscreen.ts` owns the Worker, `service-worker.ts` only opens the
document, and whoever asks connects to the document itself. So no answer passes the service worker, and
its restart interrupts nobody. `callers.ts` is the one place that decides who may ask what. It believes
only what the browser says about a sender. When the document is gone, everything is locked.

A website gets only what a person has chosen for it. In the small window: the window
names the Login and the tab to `fill-desk.ts`, `fill-content.ts` in the page opens a Port, and Core looks at the
origin of that Port before it hands out a value. The list at a field works in the same way
(`list-desk.ts`). It stands in a frame of the Extension, which the page cannot read, and so does the question whether to
save (`save-desk.ts`). The keys and the right mouse button come from the browser, and `shortcut-desk.ts` decides
whether they fill in at once. For a passkey, `passkey-page.iife.ts` stands before `navigator.credentials`,
`passkey-content.iife.ts` opens a Port, and `passkey-desk.ts` holds the one open question until the person
decides in the window at the icon. The origin is the one of the Port. Without a click, in an embedded page
or with nothing to choose the browser asks as always.

`runtime/device_notes.rs` keeps what only this Device knows: when this person used an Item or a Vault, which
passwords are in a data leak, and which ones they ticked off after somebody lost access. Each Vault has one
row of its own, sealed under the master unlock key. So the notes go with their Vault, also while the Account
is locked, and new credentials start again without them. Nothing of it is ever sent.

A form sends what somebody wrote, and `item_form.rs` brings it into the shape that is stored. A line that
cannot be right is refused by its name, and `CheckItemDraft` says so before a host changes the files of the
Item. What nobody touched stays as it was, however an import wrote it. A line that nobody filled in is none,
and one that somebody emptied stays empty. No form can name passkeys or the Password history. An edit whose
Item, Vault or right to write is gone is sealed under a key of its own and waits as not saved.

What somebody is writing outlives a Lock (`runtime/form_drafts.rs`). The host hands it over a moment after a pause, and
Core keeps the last one of each Account in memory, sealed so that only the keys of the Account open it. Files are not
part of it.
