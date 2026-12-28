# The container and Desktop can run their own PostgreSQL

Bittery can run on a single computer without a separately managed database. The
[container](../../deploy/container/Dockerfile) and [Desktop](../../apps/desktop/src-tauri/src/local_server.rs)
use the same Rust server and a separate PostgreSQL 18 process. This preserves the connection
pool, transactions, locks and SQL used in deployments with an external database.

SQLite would require a second implementation of queries, types and triggers. A single-session
embedded database could not run the concurrent workloads in the server tests. Bundling the
real database means shipping binaries, managing process lifetimes and planning major upgrades.
See [PostgreSQL in Desktop](../../RELEASING.md#postgresql-in-desktop).

## One owner for the data folder

The [server](../../apps/server/src/data_folder/mod.rs) locks the folder on a local disk.
Containers can have independent process namespaces, so a PostgreSQL process ID alone cannot
protect a shared volume. The server starts the database, waits for it and holds the lock
until shutdown. [Desktop](../../apps/server/src/data_folder/postgres/desktop.rs) checks for
surviving processes after a crash. PostgreSQL decides whether its process file is stale.

- The container uses a persistent `/data` volume for the database, files, generated secrets,
  update backups and release state. `DATABASE_URL` and S3 can replace the database and file
  store independently. Back up external data and configuration separately. An upload address takes
  one file and never replaces it, in the folder and with S3.
- Desktop uses its own folder and [bundled programs](../../apps/desktop/scripts/prepare-postgres.mjs).
  Environment settings for another server do not apply. [PostgreSQL](../../apps/server/src/data_folder/postgres.rs)
  uses a private Unix socket on macOS and Linux. On Windows it listens on loopback with
  a random password and SCRAM authentication.

## HTTPS for paired devices

The container serves Web and the API. `BITTERY_HTTPS_URL` enables direct HTTPS on the existing
listener. The [server](../../apps/server/src/data_folder/https.rs) keeps its private key in
`tls-key.der` and reuses it across certificate renewals. With TLS termination at a proxy,
`WEB_APP_URL` identifies the public origin and `BITTERY_TLS_SPKI_SHA256` can pin the proxy key.
The operator supplies that pin through a trusted channel. See [pairing](0018-the-address-opens-the-server.md).

## Desktop alone

Choosing **On this computer** runs the server inside Desktop. The runtime calls its router
directly, including for sync and file transfers. `http://127.0.0.1:0` is a stable local
identifier. No server port opens by default. An existing remote account needs no local server.

## Private access from other Devices

An explicit choice in Desktop opens [private HTTPS](../../apps/server/src/app/private_access.rs)
on a selected adapter and private IPv4 address. A Wi-Fi grant is tied to the current access
point. Serving stops when its identity is uncertain and resumes only after a positive match.
A tunnel grant lasts for that live connection and ends if monitoring is interrupted.
An adapter or subnet alone could identify two different networks.

Locking the app leaves access running. Switching it off or quitting ends the grant. Local
discovery can suggest an address, but the paired device checks the server key. Publishing
[share links](0018-the-address-opens-the-server.md#links-for-people-outside) is a separate
choice. See [private access on a laptop](../../SECURITY.md#private-access-on-a-laptop).

## Saving the Server and moving it

Recovery assumes the original computer may be lost. A planned move assumes both machines
are trusted. Preserving identity on ordinary recovery could leave two servers accepting
writes under the same identity.

| How the data returns | Server identity | Sessions, grants and sync |
| --- | --- | --- |
| Roll back a local update | Keep current secrets and direct HTTPS key | End sessions, revoke outstanding grants and start a new sync history |
| Recover from an encrypted backup | Replace the address secret, file signing secret and direct HTTPS key | Same reset as rollback. Pair and sign in again |
| Complete a planned move | Transfer server secrets and the direct HTTPS key if present | Preserve sessions, grants and history. Verify a changed address separately |

[Update backups](../../apps/server/src/data_folder/backup.rs) stay inside the private data
folder. Before changing an existing bundled database, the server saves a dump and hard links
to local files so later deletions cannot break rollback. It keeps the three newest copies.
Updates, backups and restores run one at a time.

[Portable files](../../apps/server/src/data_folder/backup/protection.rs) use age encryption
and a separate authentication key. Whoever knows the public recipient can encrypt a file,
so restore must also authenticate its origin before importing SQL. The operator keeps the
paper Backup key. The server verifies the completed archive before publication. Restore
checks authentication, the manifest and file hashes. An interrupted restore stays staged
and blocks service until it finishes.

A [move](../../apps/server/src/data_folder/backup/transfer.rs) requires fully local data and an
empty destination. Desktop blocks a move during travel mode. After sync the source stops,
records the verified file digest and retires before publication. The destination checks the
digest in the original filename and records a receipt to reject repeat imports there.
An offline file can still be copied. Transfer it once and keep the source offline.
See [backup and recovery procedures](../../SECURITY.md#server-backups-and-recovery) for
interrupted transfers, external storage and lost files.
