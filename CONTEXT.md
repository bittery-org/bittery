# Bittery

Bittery is a zero-knowledge, end-to-end-encrypted password manager that runs on the web, desktop, mobile and as a browser extension against a shared server. This file fixes the vocabulary those surfaces share, so that one concept has one name everywhere — in code, in UI copy and in conversation.

## Language

How the Runtime stores and protects things is in `packages/client-runtime/CONTEXT.md`. This file names things; that one explains the machinery.

### Identity

**Account**:
One login as it exists on one device, identified by its accountId. Several accounts live side by side on a device, and the same person is a separate account on each of their devices.
_Avoid_: profile, local user, login

**User**:
The server-side identity behind an account, identified by its userId. One user, many accounts.
_Avoid_: person, owner (owner is a role)

**Email**:
A login address and a display label. It is never an identity — resolving one to an account can fail, and using one where an accountId belongs silently targets the wrong account's data.
_Avoid_: username, account name

**Active account**:
The single account whose vaults the UI is currently showing. It is a pointer, not a state: the active account may well be locked.
_Avoid_: current user, selected account, default account

**Session**:
A server-issued login for one account on one device, revocable from any other device. On the Web every tab has its own, so that they do not end each other.
_Avoid_: connection, token

**Device**:
A machine or browser profile holding accounts. In the UI, the device list is really the session list — revoking a device revokes its session, and for a browser the sessions of all its tabs.
_Avoid_: client, installation

**Verification code**:
A short code emailed to prove control of an address, used when a User changes their email, at account recovery, and by a recipient opening an email-restricted share link. A Server that sends no mail changes an email without one, and at account recovery the Recovery Key alone is enough there. Unrelated to TOTP.
_Avoid_: OTP, 2FA code, confirmation code

### Keys

**Master password**:
The password the user chooses at signup. It never leaves the device, not even as a hash.
_Avoid_: account password, passphrase, master key

**Secret Key**:
A high-entropy random string (`A3-…`) generated at signup and shown once, combined with the master password to derive everything else. It is the second secret that makes a stolen server database useless. It is no second factor at sign-in: Bittery has none yet.
_Avoid_: account key, device secret

**Secret Key hint**:
The first segment of a Secret Key, the only part the server holds, kept purely so a user can tell their accounts apart.

**Master unlock key**:
The key derived from master password plus Secret Key that unwraps this account's vault keys and private key. Its plaintext form exists only in memory and is never persisted. In the Runtime a wrapped copy is on the device only while biometric unlock is on for the account. It stays inside Core: no page and no host ever gets it.
_Avoid_: MUK in user-facing copy, master key, unlock key

**Vault key**:
The symmetric key that encrypts every item in one vault, wrapped separately for each person who may open that vault.
_Avoid_: vault secret, collection key

**Attachment key**:
A random key that encrypts one Attachment's bytes, filename and content type. It is wrapped under the Vault key so Key rotation can revoke access by rewrapping the key without rewriting the Attachment blob.
_Avoid_: file key, upload key, attachment secret

**Device key**:
A key that wraps the copy of the master unlock key which biometric unlock releases. The Runtime makes one for each account when biometric unlock is turned on, and deletes it together with that copy. It is stored only as the key of the system behind the biometric prompt has sealed it. It is tied to no credential and never leaves the device.
_Avoid_: local key, machine key

**Recovery key**:
A separately generated key (`R1-…`) holding a second wrapping of the master key, so a forgotten master password can be reset without losing vault data. Optional, and invalidated whenever the password, Secret Key or email changes. It counts once: a recovery gives a new one.
_Avoid_: recovery code, reset code, backup key

**Backup key**:
The independent paper key that opens a Server backup or verifies a planned move. It belongs to the Server operator. It cannot reset a master password or decrypt a Vault.
_Avoid_: Recovery Key, Secret Key, Emergency Kit

**Emergency Kit**:
The client-generated document holding a user's Secret Key and Recovery Key, shown once and never uploaded.
_Avoid_: Recovery Kit, backup file

**KDF profile**:
The password-stretching parameters (algorithm, memory and iteration count) the server declares at login. The client pins them after first use so they can never be silently weakened.
_Avoid_: KDF params, iteration settings

**Key rotation**:
Replacing a vault key and re-encrypting the whole vault under the new one, so someone who lost access cannot read anything written afterwards.
_Avoid_: re-key, key refresh

**Rotation plan**:
A short-lived, server-recorded intention to perform Key rotation. It fixes the initiating User, affected Vault, expected key version and Member set so the completed rotation can be rejected if its security assumptions have gone stale.
_Avoid_: rotation request, rotation draft, pending rotation

### Vault contents

**Vault**:
The container that owns a key and holds items. A vault is either personal or team-owned; membership and role are per vault.
_Avoid_: collection, folder, group

**Shared vault**:
A team-owned vault, as the UI names it. Making a personal vault shared hands it to the team and gives it a member list.
_Avoid_: team vault, group vault

**Item**:
One encrypted secret in a vault. The unit of sharing, syncing, trashing and search.
_Avoid_: entry, record, credential, secret

**Item category**:
Which shape an item has: Login, Secure Note, Credit Card, Identity, or Authenticator. A closed set — an item has exactly one.
_Avoid_: item type, kind, template

**Custom field**:
A user-named extra field on an item, encrypted along with the rest of the item's data.
_Avoid_: extra field, attribute

**Password history**:
The previous passwords an item carried, kept inside its encrypted payload so a change can be undone. Core
keeps it by itself: no form sends it, and only an import brings one along.
_Avoid_: revisions, versions (a version is the item's sync counter)

**Attachment**:
A file bound to an item. Its bytes, filename and content type are encrypted under its Attachment key, which is wrapped under the Vault key.
_Avoid_: file, document, upload

**Tag**:
A free-text label the user puts on an item. Tags live inside the encrypted payload, so the server cannot read or index them.
_Avoid_: label, folder, category

**Favorite**:
A mark that lifts an Item to the top of the lists of one User; the verb for setting it is "star". Nobody else sees it, and it is no change of the Item. Unlike a tag the Server can read it.
_Avoid_: pinned, bookmark, shortcut

**Last used**:
When this person last copied a secret of an Item, filled it in, signed in with it or opened its website, or opened a Vault. Only this Device knows it.
_Avoid_: recent, history

**Trash**:
Where a deleted item waits until it is restored or deleted forever. Deleting an item marks it, it does not remove it.
_Avoid_: archive, bin, soft delete

**Passkey**:
A WebAuthn credential that Bittery stores inside a login item and presents to sites on the user's behalf. It is something the vault holds, not a way to sign in to Bittery itself.
_Avoid_: WebAuthn credential, FIDO key, security key

**TOTP**:
The time-based one-time code stored on a login item, or on its own as an Authenticator item.
_Avoid_: OTP, MFA seed, 2FA secret

### Locking and unlocking

**Unlocked**:
The master unlock key for this account is in memory right now. Not "could be unlocked" — an account with quick-unlock material sitting on disk is locked until something actually restores it.
_Avoid_: authenticated, open, active

**Lock**:
Drop the keys from memory. The account, its encrypted cache and its quick-unlock material all survive, so getting back in needs only a password, or a biometric prompt where biometric unlock is on. Locking one browser tab locks them all; unlocking opens one. New credentials lock the other tabs too, because those hold the replaced keys.
_Avoid_: sign out, close vault

**Auto-lock**:
Locking automatically after a period of inactivity, configured per device. Activity in one browser tab counts for all of them. On a phone somebody can choose instead that leaving the app locks it at once.
_Avoid_: idle timeout, session timeout

**Sign out**:
End the session, turn biometric unlock off, and discard the quick-unlock material, the cached items and every change that was not sent yet. The person hears before how many changes those are. The account stays on the device, but getting back in needs a full sign-in. A device that its owner signs out on another one, or whose person is removed from the team, does the same as soon as it is online, also while it is locked.
_Avoid_: log out, disconnect, lock

**Remove**:
Take an account off this device entirely — its record, its keys and its cached items. Nothing on the server changes.
_Avoid_: delete account, forget, unlink

**Wipe**:
Remove every account on this device, plus the device-scoped material behind them.
_Avoid_: reset, clear data, factory reset

**Reset local data**:
Replace local databases that cannot be read with empty ones and sync everything again after the next unlock. Unlike a Wipe it keeps every account, its Secret Key and its quick unlock; only unsent changes are lost, and the person sees whose.
_Avoid_: repair, recovery, clear cache

**Delete account**:
Destroy the account on the server, which needs the master password, then remove it locally. The only one of these operations that cannot be undone from another device.
_Avoid_: close account, deactivate

**Full sign-in**:
Signing in with email, master password *and* Secret Key. This is what a sign-out, a removal, a Wipe, or missing or corrupt Quick Unlock material forces next time.
_Avoid_: full login, fresh login, re-login

**Quick unlock**:
Getting back into a locked account with the master password alone, using the stored Secret Key and pinned KDF profile to run a fresh complete online sign-in ceremony. It needs no stored copy of the master unlock key, so it also works with a password that was changed on another device. Only while the server does not answer does the password open what the device already has, without a new Server Session. It has no time-based expiry. It remains available until Sign out, Remove, or Wipe deletes its Device-bound material.
_Avoid_: fast unlock, resume, remember me

**Offline**:
The server does not answer. The person sees what was complete at a time that the app names, and their changes wait on the device.
_Avoid_: disconnected, sync error

**Biometric unlock**:
A separate local unlock in which the operating system's biometric prompt releases a wrapped copy of the master unlock key. Turning it on needs an unlocked account and stores that copy; turning it off, Sign out, Remove and Wipe delete it. It never creates a fresh Server Session; without a usable Session, the account still needs Quick unlock or Full sign-in for Server work.
_Avoid_: Face ID, Touch ID, fingerprint login

**Master password re-entry**:
The periodic requirement to type the master password even where biometric unlock is enabled.
_Avoid_: reauth, password check

**Session-bound**:
A stored value that dies when the app session does. Contrast device-bound, which survives a restart.
_Avoid_: ephemeral, temporary

**Device-bound**:
A stored value that survives an app or browser restart and lives until the account is removed or the device wiped.
_Avoid_: persistent, permanent

### Sharing and teams

**Share link**:
A URL that hands a single item to someone who need not have a Bittery account. The decryption key rides in the URL fragment and never reaches the server, so a link that is not copied at creation time is unrecoverable.
_Avoid_: secure link, public link, share URL

**Share key**:
The one-off key the shared item's snapshot is encrypted under. Distinct from the vault key, which the recipient never sees.
_Avoid_: link key, share secret

**Access mode**:
Who a share link lets in: anyone holding the link, or only one email address, which must be verified by emailed code. Several people get a link each.
_Avoid_: visibility, audience, permission

**One-time use**:
A share link that stops working after its first successful access.
_Avoid_: single use, burn after reading

**Team**:
The group that owns shared vaults and members. Every user has one — a solo user's team is just a team of one — so "has a team" never means "shares with somebody". Accepting an Invitation replaces a team of one; its vaults stay with the user as personal vaults.
_Avoid_: organization, workspace, company, family

**Member**:
A user who belongs to a team, or a user granted access to a particular vault. Always qualified by a role, and always distinct from the vault's owner.
_Avoid_: collaborator, participant, user

**Member departure**:
A Member ceasing to belong to a Team, either by leaving voluntarily or by being removed by an authorised Member. Access ends at once; the Vaults they shared are then due for Key rotation.
_Avoid_: removal (when the departure is voluntary), leave (when the departure is administrative), membership change

**Locked account**:
An Account that gets no Session any more, because the Team that invited the User locked it when it removed them. Nothing is deleted, and the Team can unlock it.
_Avoid_: blocked, disabled, deactivated or suspended account; lock (without Account: that is what a Device does)

**Former member**:
Somebody who lost access to a shared vault. Whoever manages it sees which passwords they could see and that still count, until each is changed or ticked off. "Could see", never "knew": nobody learns what they looked at or copied.
_Avoid_: ex-member, leaver

**Role**:
The permission level a member holds. A team role is owner, admin or member; a vault role adds read-only. The two are separate — a team admin is not automatically in a vault. Every vault has exactly one owner. When the owner leaves the team, the remaining member with the highest role takes the vault over, and a vault nobody else is in leaves with its owner as a personal vault.
_Avoid_: permission, access level, tier

**Invitation**:
A pending offer to join a team, delivered as an invite link, that stays open until it is accepted, declined, cancelled or expires.
_Avoid_: invite as a noun, request, join code

**Waiting Vault**:
A Vault that somebody who has joined shall get, because their Invitation named it. It waits until a person who manages it gives access. The Server has no key for it.
_Avoid_: pending access, skipped Vault

**Eight words**:
What two people compare who want to be sure that a Vault goes to the right person. They stand for the public key that this Device uses for somebody, or for the own one. They are only shown, in German and English.
_Avoid_: fingerprint, safety number, verification

### Travel mode

**Travel mode**:
A server-held policy that names the vaults that stay with a person during a journey. Everything else is erased from every device and left out of everything the server sends, also of a new sign-in and of what somebody shares later. A vault that the person creates on the way stays. Only the master password ends it.
_Avoid_: border mode, panic mode, incognito

**Hidden vault**:
A vault that does not stay during a journey. Its keys and cached items are erased from the device, not merely filtered out of the UI. The app says neither which vaults those are nor how many; only the setting itself says that travel mode is on.
_Avoid_: masked vault, disabled vault

### Security

**Security**:
The page that says which passwords somebody should change, and leads through changing each of them. It reads what is already decrypted on the device. Only the check for data leaks asks somebody else, and only after the person has turned it on for this device.
_Avoid_: Sentinel, watchtower, security audit, score

**Password to change**:
A password that is in a data leak, that is easy to guess, or that several Items share. Of those that share one, all but one have to change.
_Avoid_: issue, finding, alert, vulnerability

**Data leak**:
A published list of passwords from a broken-into service. A device finds out whether a password is in one by asking Have I Been Pwned with five characters of a hash. A password without an answer is not checked, never safe.
_Avoid_: breach, compromised, pwned

**Waiting password**:
A new password that somebody has copied for a website but not saved yet. The page keeps it until they do, or until the app locks.
_Avoid_: draft, pending password

### Sync

**Authority**:
The Server's confirmed record of an Item, in the shape the Server answers with. A Replica installs
authority instead of trusting its own accepted work, so a client can prove what actually landed
rather than assume it.
_Avoid_: source of truth, canonical copy, server state, remote record

**Replica**:
The durable Account-scoped local state owned by the Client Runtime: encrypted authoritative entities,
accepted Operations and their optimistic effects, retained Operation outcomes already observed, and
the Sync cursor that makes those values one coherent commit history. A Replica is not merely a
disposable Item cache, and its invariants do not belong to a UI or platform adapter.
_Avoid_: cache, local database, offline store, client state

**Operation**:
One immutable Account-scoped request accepted durably by the Client Runtime under a stable Operation
ID. Acceptance commits the request and its optimistic Replica effect together. Losing a caller,
restarting, or exhausting a number of transport attempts does not end it.
_Avoid_: mutation, queue entry, command attempt, request

**Operation outcome**:
The Server's durable semantic result for one Operation: success or a proved terminal non-success. It
commits with the Domain effect or proved non-effect and lets every retry learn what happened after a
lost response. Transport errors and an in-progress response are not outcomes.
_Avoid_: cached HTTP response, acknowledgement, idempotency record, sync result

**Sync cursor**:
An opaque Server-minted position proving which visible Sync events a Replica has applied. It is
committed atomically with the resulting Replica changes and is neither a timestamp nor a Device-local
counter.
_Avoid_: timestamp, offset, sequence number, last sync time

**Sync event**:
A server record that one entity changed — an item, a vault, a membership, a key, or the travel-mode policy. Clients react to events instead of re-reading everything.
_Avoid_: change, update, notification, message

**Delta sync**:
Fetching only the entities that sync events named, rather than the whole vault.
_Avoid_: incremental sync, partial sync

**Catch-up**:
Replaying the sync events a client missed while it was offline, starting from the last one it saw. If the server can no longer supply them, the client refetches everything instead.
_Avoid_: backfill, replay, resync

### Import

**Import provider**:
An adapter for one other password manager's export format. Supporting a new competitor means adding a provider, never a special case elsewhere.
_Avoid_: importer, converter, migration source

**Import preview**:
The parsed but not-yet-saved result of reading an export file — its source vaults, items and what does not come along — shown to the user before anything is written.
_Avoid_: dry run, staging, draft import

**Source vault**:
A folder, collection or group from the product being imported from, presented so the user can map it onto a Bittery vault.
_Avoid_: source folder, source collection

### Clients and deployment

**Whole address**:
The address of a Server together with the secret part behind its `#`: `https://bittery.example.com/open#…`.
It stands in every Invitation, on the Emergency Kit and under "Devices", and never in a share link.
_Avoid_: server URL (that is only the first half), access link, magic link

**Secret part**:
What stands behind the `#` of the whole address. A Server has one, and answers without it only what a
share link needs. In code it is the door key, because it opens a first door and nothing behind it. It is
no part of an Account.
_Avoid_: password, token, API key, access code

**Client Runtime**:
The one process-wide Rust module that owns the Device's Account catalog and each Account's isolated
authentication, live keys, Replica, Operations, Sync, and failure state. Web, Compose, SwiftUI,
and Desktop hosts send typed requests and observe projections; they do not reimplement
Runtime policy. The Extension asks Desktop for browser actions. Active account remains UI state outside this ownership rule.
_Avoid_: core service, sync engine, worker, backend

**Autofill**:
Filling a saved login, card or identity into a form outside Bittery — the browser extension on a web page, or the operating system's autofill service on mobile.
_Avoid_: auto-type, form fill, auto-complete

**Native messaging host**:
The small binary the browser launches so the extension can reach the running desktop app. It passes messages on and reads none. While the two are connected, the desktop app decides about the Accounts it has: the extension opens and locks with it, and a lock in the extension locks the app too. In user-facing copy, call the far end "the desktop app".
_Avoid_: companion, bridge, agent, daemon

**Server**:
The Bittery server that a client talks to. People run it themselves, and there is no other kind. The first person who signs up becomes its administrator; everybody else needs an Invitation.
_Avoid_: self-hosted server, instance, backend, cloud
