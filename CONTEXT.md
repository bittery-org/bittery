# Bittery

Bittery is an open-source password manager with end-to-end encryption and offline access.
People run their own server. Use these terms in the apps, code and documentation.

[Identity](#identity) · [Keys](#keys) · [Vault contents](#vault-contents) ·
[Locking and unlocking](#locking-and-unlocking) · [Sharing and teams](#sharing-and-teams) ·
[Travel mode](#travel-mode) · [Security](#security) · [Sync](#sync) ·
[Import](#import) · [Clients and deployment](#clients-and-deployment)

For implementation details, see the [client runtime](packages/client-runtime/CONTEXT.md),
[architecture decisions](docs/adr/README.md) and [security model](SECURITY.md).

## Identity

One person using the same server on a laptop and a phone has one user ID and two local accounts. Native apps can also hold accounts on other servers.

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Account** | The local record for one user on one device. Use its local `accountId` to select the right keys, settings and data. | profile, local user, login |
| **User** | An identity on one server, identified by `userId`. Team membership and vault access belong to this identity. | person, owner |
| **Email** | The address used to sign in and a label people recognize. It can change. Identify local data by account ID and recipients by user ID. | username, account name |
| **Active account** | The account selected in the interface. It can be locked. | current user, selected account, default account |
| **Session** | A server-issued sign-in that can be revoked. Each Web tab has its own session. Desktop performs approved actions for the extension. | connection, token |
| **Device** | A computer, phone or browser profile where accounts are installed. Signing out a browser from the device list revokes the sessions of all its tabs. | client, installation |
| **Verification code** | A six-digit code sent by email for an email change, recovery or a restricted share link. Without mail, email changes skip this step, recovery requires the Recovery Key alone and restricted links are unavailable. | OTP, 2FA code, confirmation code |

## Keys

The **Secret Key** is used to sign in. The **Recovery Key** helps someone regain access to their account. The **Backup key** belongs to the person running the server.

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Master password** | The password chosen for a Bittery account. The device uses it locally to derive keys and prove the user can sign in. | account password, passphrase, master key |
| **Secret Key** | A random `A3-…` value created on the device. Core combines it with the master password, normalized email and KDF profile to derive the sign-in and master unlock keys. The full Secret Key stays off the server. | account key, device secret |
| **Secret Key hint** | The prefix and first block of the Secret Key, `A3-XXXXXX`. The server stores this hint so people can recognize the right key. | Secret Key |
| **Master unlock key** | Opens the account’s private key and vault keys wrapped directly for the account. The private key opens vault keys shared with the user. Core keeps the live master unlock key in memory. Biometric unlock uses a wrapped copy. | MUK in the UI, master key, unlock key |
| **Vault key** | A symmetric key for the items in one vault. Each member receives a separately wrapped copy of the key. | vault secret, collection key |
| **Attachment key** | A random key that encrypts one attachment’s bytes, filename and content type. The vault key protects the attachment key. | file key, upload key, attachment secret |
| **Device key** | A local, per-account key that protects the wrapped master unlock key for biometric unlock. The platform releases it only after its own prompt, or there is no biometric unlock. Disabling biometric unlock removes both the device key and the wrapped copy. | local key, machine key |
| **Recovery Key** | A separate `R1-…` secret issued at signup. Recovery replaces it. Changing the master password, email or Secret Key invalidates it. An account can have no current Recovery Key. | recovery code, reset code, backup key |
| **Backup key** | The operator’s paper key for opening a [portable server backup or move file](docs/adr/0020-one-container-brings-its-own-postgres.md#saving-the-server-and-moving-it). It cannot reset a password or open a vault. | Recovery Key, Secret Key, Emergency Kit |
| **Emergency Kit** | A document created locally with the email, server address and newly issued keys. It can contain the Secret Key, Recovery Key or both. An address for **On this computer** works only on that computer. | Recovery Kit, backup file |
| **KDF profile** | The password derivation algorithm, its memory and its iteration count. The client remembers the [profile](docs/kdf-policy.md) accepted for an account and checks it on subsequent sign-ins. | KDF params, iteration settings |
| **Key rotation** | Replacing a vault key, re-encrypting readable items and rewrapping attachment keys. File contents stay in place. Rotation protects new writes. It cannot recall copies a former member already has. | re-key, key refresh |
| **Rotation plan** | A short-lived [server snapshot](docs/adr/0013-rotation-plans-coordinate-vault-key-rotation.md) of the initiator, vault, members, key, item versions and attachment envelopes. A stale plan cannot be finalized. | rotation request, rotation draft, pending rotation |

## Vault contents

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Vault** | A container for items with its own key and access rules. A vault can be personal or shared. | collection, folder, group |
| **Shared vault** | A vault owned by a team. Making a personal vault shared transfers it to the team. Access is granted separately to each member. | team vault, group vault |
| **Item** | One encrypted record in a vault. People can search, edit, share or trash an item. | entry, record, credential, secret |
| **Item category** | The shape of an item. Every item is a Login, Secure Note, Credit Card, Identity or Authenticator. | item type, kind, template |
| **Custom field** | A field the user names and adds to an item. It is encrypted with the rest of the item. | extra field, attribute |
| **Password history** | Up to ten distinct previous passwords kept inside an encrypted Login. Core updates the history when the password changes. An import can supply earlier passwords. | revisions, versions |
| **Attachment** | A file stored with an item. Its bytes, filename and content type are encrypted with an attachment key. | file, document, upload |
| **Tag** | A free-text label inside an encrypted item. The server cannot read or index it. | label, folder, category |
| **Favorite** | A personal mark that adds an item to Favorites. Use “star” for the action. The server syncs this choice for the user without changing the item version. | pinned, bookmark, shortcut |
| **Last used** | When someone last copied a secret, filled a form, signed in, opened the item’s website or opened a vault. Each device keeps its own times. | recent, history |
| **Trash** | Where deleted items can be restored or permanently deleted. The server automatically removes items after 90 days in Trash. | archive, bin, soft delete |
| **Passkey** | A WebAuthn credential stored in a Login for signing in to another site. Bittery accounts use the master password and Secret Key. | WebAuthn credential, FIDO key, security key |
| **TOTP** | A time-based one-time password. Bittery generates the current code from the clock and a secret stored in a Login, Identity or Authenticator. | OTP, MFA seed, 2FA secret |

## Locking and unlocking

**Lock** keeps unsent changes. **Sign out** discards them. **Remove** also clears the account from the local list. Only **Delete account** deletes the user on the server.

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Unlocked** | Core holds the account’s live master unlock key in memory. Saved unlock material alone leaves the account locked. | authenticated, open, active |
| **Lock** | Discard live keys and decrypted views. The encrypted replica, pending changes and quick unlock material remain. A lock propagates across Web tabs. Unlocking opens only the requesting tab. | sign out, close vault |
| **Auto-lock** | Each account has an inactivity setting on this device. The last active account sets the deadline for all open accounts. Web tabs share activity. Mobile can also lock when the user leaves the app. | idle timeout, session timeout |
| **Sign out** | Clear the local sign-in, quick unlock, biometric unlock, cached items and unsent changes. Core keeps the account listed and tries to end the server session. A remote sign-out takes effect locally when the device learns of it. | log out, disconnect, lock |
| **Remove** | Erase one installed account, including its keys, data and settings. Core attempts to end its session. Removing the account that approved publication in Desktop also withdraws that approval. | delete account, forget, unlink |
| **Wipe** | Remove every account and the device-wide material associated with them. This clears the client’s local data. | reset, clear data, factory reset |
| **Reset local data** | Replace unreadable local databases. Accounts, Secret Keys and quick unlock remain. Unsent changes are lost. After unlock, sync downloads the server’s copy again. | repair, recovery, clear cache |
| **Delete account** | Confirm the master password, delete the user on the server and remove the local account. | close account, deactivate |
| **Full sign-in** | Sign in with email, master password and Secret Key. Required on a new device, after signing out or when saved unlock material is missing or unusable. | full login, fresh login, re-login |
| **Quick unlock** | Enter the master password for an installed account. The main app uses the saved Secret Key and KDF profile to try a fresh sign-in. When eligible, it can [verify the password locally](docs/adr/0015-keep-biometric-unlock-local.md#password-unlock-without-a-connection). | fast unlock, resume, remember me |
| **Offline** | The app works from the last complete local copy. Edits wait on the device. Local password unlock needs a known travel policy and can work after a timeout or a paired server key mismatch. A key mismatch leaves the warning in place. An explicit sign-in rejection is final. | disconnected, sync error |
| **Biometric unlock** | The operating system authorizes access to a wrapped master unlock key. Core requires an unexpired stored session, a usable travel policy and no overdue password check. This [local unlock](docs/adr/0015-keep-biometric-unlock-local.md) creates no new session. | Face ID, Touch ID, fingerprint login |
| **Master password re-entry** | The periodic requirement to type the master password even when biometric unlock is enabled. | reauth, password check |
| **Session-bound** | Stored for the lifetime of an app session or browser tab. | ephemeral, temporary |
| **Device-bound** | Stored across restarts on this device. Sign-out, removal or a wipe can clear it, depending on the value. | persistent, permanent |

## Sharing and teams

A share link gives someone a snapshot of one item. It excludes passkeys, password history and tags. Sharing a TOTP secret requires an explicit choice. Vault access lets a member see later changes as the vault syncs.

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Share link** | A URL for opening an encrypted snapshot without a Bittery account. The [server stores the token digest](docs/adr/0003-secret-tokens-are-stored-only-as-digests.md#share-links) and receives the token on use. The key stays in the fragment. Copy the link when you create it. | secure link, public link, share URL |
| **Share key** | A fresh key for one snapshot. The recipient never gets the vault key. | link key, share secret |
| **Access mode** | A link can admit anyone with the link or require a code sent to one email address. Restricting access to several addresses requires a separate link for each. | visibility, audience, permission |
| **One-time use** | A link stops working after the first successful access. | single use, burn after reading |
| **Team** | A group of users that can own shared vaults. Every user belongs to one team. A personal team is a distinct kind of team. Joining another team replaces the personal team and keeps its vaults personal. | organization, workspace, company, family |
| **Member** | A user who belongs to a team or has access to a vault. Owners and admins are members too. | collaborator, participant |
| **Role** | A team role is owner, admin or member. A vault role can also be read-only. The roles are independent. Team admins still need vault access. If a vault owner leaves, the highest-ranking remaining vault member takes over. | access level, tier |
| **Invitation** | An offer to join a team. It stays open until accepted, declined, cancelled or expired. It can name requested vaults and contains no vault keys. | invite as a noun, request, join code |
| **Waiting vault** | A requested vault that still needs a grant after someone joins. A vault owner or admin gives the new member access. | pending access, skipped Vault |
| **Eight words** | A representation of a user’s public key. Two people can compare the same eight words in English or German before sharing. Each installed account [remembers the first key](docs/adr/0017-the-server-is-trusted-for-the-keys-of-other-people.md) it accepts for each user ID. | fingerprint, safety number, verification |
| **Member departure** | Leaving or being removed ends server sessions and shared access. Administrative removal also signs devices out when they reconnect. The team owner cannot leave or be removed. Vaults with remaining members need [key rotation](docs/adr/0013-rotation-plans-coordinate-vault-key-rotation.md). Vaults only they could open become their personal vaults. | removal for a voluntary departure, leaving for an administrative removal |
| **Locked account** | When removing a member, a team can block new sign-ins only for a user created through its own invitation. The team can lift the restriction. The account and its data remain. | blocked, disabled, suspended, device lock |
| **Former member** | Someone who lost access to a shared vault. Vault managers can review a local list of passwords the former member could have seen. The list cannot show which ones they read or copied. Ticking off a password applies to this device. | ex-member, leaver |

## Travel mode

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Travel mode** | A server policy that limits which vaults accompany a user. Connected devices apply it even while locked. Offline devices follow the last policy they received. Vaults the user creates during the trip stay available. Ending travel mode requires the master password. | border mode, panic mode, incognito |
| **Hidden vault** | A vault left behind during a trip. Once the device applies the policy, it removes cached items and usable vault keys. Encrypted pending edits and a key reference can survive. The interface reveals neither the vault’s name nor the number left behind. | masked vault, disabled vault |

## Security

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Security** | The page that helps people change weak, reused or leaked passwords in Logins. Analysis runs on the device. Checking for leaks requires an explicit choice on that device. | Sentinel, watchtower, security audit, score |
| **Password to change** | Every weak or leaked password needs changing. For an otherwise strong password used in several Logins, one Login can keep it. | issue, finding, alert, vulnerability |
| **Data leak** | A published collection of exposed passwords. The device checks Have I Been Pwned using a five-character hash prefix. A missing response leaves the password unchecked. | breach, compromised, pwned |
| **Waiting password** | A password generated for a website while the saved Login still holds the old password. Changing the saved password clears the waiting status. The [local history](packages/client-runtime/CONTEXT.md#what-survives-a-lock) survives locks and restarts. Entries disappear from the list after 30 days but can remain encrypted on the device until the next history write or sign-out. | draft, pending password |

## Sync

An edit can be saved on a device before it reaches the server. The [runtime](packages/client-runtime/CONTEXT.md) keeps the pending work separate from what the [server has confirmed](docs/adr/0011-axum-rest-openapi-replaces-qubit.md#writes-and-retries).

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Authority** | The server-confirmed state of a vault, item or attachment. Local edits can change what the app shows before the server confirms them. | source of truth, canonical copy, server state, remote record |
| **Replica** | One account’s durable local data. It holds confirmed records, encrypted contents, pending operations and their local effects, recent outcomes and the sync cursor. Core commits related changes together. | cache, local database, offline store, client state |
| **Operation** | An immutable change with a stable ID. Core saves it with its local effect. Retries reuse the ID across restarts. After a definitive rejection, re-encrypting an edit under a replacement vault key creates a new operation. | mutation, queue entry, command attempt, request |
| **Operation outcome** | The server’s stored success or terminal rejection for an operation. It commits with the effect or confirmed absence of an effect. A timeout or an in-progress response leaves the result unknown. | cached HTTP response, acknowledgement, idempotency record, sync result |
| **Sync cursor** | An opaque server-issued position identifying a history, sequence and event. Core saves it with the corresponding changes to the replica. | timestamp, offset, sequence number, last sync time |
| **Sync event** | A server record of a change that matters to a device, such as a new item, a favorite, membership, a vault key, travel mode or an operation result. | change, update, notification, message |
| **Delta sync** | Use events since a cursor to fetch affected records. Vault changes can require a new list of vaults. Imports, large batches or a different set of visible vaults trigger a fresh snapshot. | incremental sync, partial sync |
| **Catch-up** | Bring a replica up to date from its saved cursor. When the history no longer matches or the position has expired, the runtime fetches a complete snapshot and reconciles local work. | backfill, replay, resync |

## Import

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Import provider** | An adapter for a particular export format from a browser, another password manager or Bittery itself. | importer, converter, migration source |
| **Import preview** | The source vaults, items and omissions found in an export. The user reviews them before anything is saved. | dry run, staging, draft import |
| **Source vault** | A source folder, collection or group that the user can map to a Bittery vault. Items without a group can be mapped together. | source folder, source collection |

## Clients and deployment

A [server address](docs/adr/0018-the-address-opens-the-server.md) identifies where to connect. The secret part lets a device reach sign-in. A pairing code also identifies the server key a native app should expect.

| Term | Meaning | Avoid |
| --- | --- | --- |
| **Server** | The self-hosted service that handles sign-in, permissions, encrypted data and sync. It can run independently or [inside Desktop](docs/adr/0020-one-container-brings-its-own-postgres.md#desktop-alone). The first person to register becomes the administrator. Further users need invitations. | self-hosted server, instance, backend, cloud |
| **Server address** | The origin, such as `https://bittery.example.com`. This identifies the server without the secret part. | account ID, sign-in |
| **Whole address** | The server address with `/open#<secret>`. An invitation adds its token after the secret. Share links use their own token and key. | server URL, magic link |
| **Secret part** | The shared value immediately after `#`, called the door key in code. The server requires it or a door cookie for most API requests. [Public and separately authorized routes](docs/adr/0018-the-address-opens-the-server.md#which-requests-get-through) are limited. | password, token, API key, access code |
| **Pairing code** | A trusted link or QR code containing the whole address and a server key pin. It carries no account credentials. To connect another device to the built-in server, use **Access for other devices** in Desktop. | sign-in code, verification code |
| **Client Runtime** | The [shared Rust implementation](docs/adr/0014-evolve-the-existing-product-around-a-shared-rust-runtime.md) of accounts, sessions, key handling, operations and sync. Web runs one per tab. Desktop and mobile embed Core. iOS AutoFill has a separate, restricted runtime. The UI chooses the active account. | core service, sync engine, worker, backend |
| **Autofill** | Filling a saved login, card or identity into a form through the browser extension or the operating system’s autofill service. | auto-type, form fill, auto-complete |
| **Native messaging host** | The small program the browser starts to relay messages between the extension and the running desktop app. [Desktop approves browser profiles](docs/adr/0004-reachable-desktop-app-owns-lock-state.md) and controls which accounts they can use. In the UI, say “the desktop app”. | companion, bridge, agent, daemon |
