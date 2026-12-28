# One container brings its own Postgres

Somebody with a home server starts Bittery with one container and one folder. The Server needs a database for that, and
the Desktop app will need the same one when a laptop serves other devices (#220). So the Server starts a normal
PostgreSQL 18 itself, as a second process beside it, and keeps everything in one data folder.

    /data/postgres      the database
    /data/files         attachments and pictures
    /data/secrets.env   what the first start has made: JWT_SECRET and BITTERY_DOOR_KEY
    /data/backups       private pre-update folders
    /data/backup.json   chosen destination, recipient, authentication key and verified history
    /data/release       the release that worked with it last

- **The Server owns this Postgres.** It makes the database, starts it, waits for it and ends it. If one of the two ends,
  the other one does as well. Nothing reaches it over a network, only over a socket that belongs to the same user.
- **The Server locks the folder.** Two containers with the same one would destroy the database, and Postgres cannot see
  that by itself because each container counts its processes anew.
- **The environment wins.** With `DATABASE_URL` or an S3 storage the Server uses those, each alone or both, so the same
  image fits Railway. What lies elsewhere is saved elsewhere. As long as anything is in the folder, it has to be a volume.
  Docker Compose with its separate images stays for teams and larger servers.
- **The Server also serves the Web app,** with the headers of the nginx image. Both read them from one source.
- **Files in the folder have signed addresses,** as with S3. The Server signs method, name and end, and for an
  upload also type and size. An upload address takes one file and never replaces it, here and with S3 (amended
  2026-12-28). ADR 0018 treats such an address like the ones of the bundled object storage. Pictures of
  Teams and Vaults still come from `/cdn`.
- **A backup is one file, and it proves that it is whole.** Its last entry is a list of everything in it with its hash.
  The Server makes one by itself before a new release changes the database, and the newest three of those stay. They are
  folders, so that the stored files can be in there under a second name without taking their room twice. They have to be
  in there: after the update somebody may delete a file that the older database still names.
- **A restore can end anywhere and goes on.** It lies ready in the folder until it is done. The database notes in the
  same transaction which restore it is from, and it is asked only after that transaction has come to its end. Backups,
  restores and updates wait for each other.
- **The container speaks HTTP behind a proxy or HTTPS directly.** The operator publishes the port.

## HTTPS for paired devices

Setting `BITTERY_HTTPS_URL` names the reachable origin and enables HTTPS on the existing listener.
A container cannot infer the host's LAN address. The Server opens no extra port and needs no hosted
DNS, VPN, relay or provider account. The trusted terminal prints the first code with `bittery address`.
The in-process Desktop Server starts without a listener.

The Server creates a private key under the data folder lock, writes it atomically as `tls-key.der`
(owner only on Unix), and refuses a damaged key. It issues a fresh certificate at startup and renews
it with the same key after 180 days. A changed hostname gets a new certificate for that name.
Only a planned move carries this key to another machine. Loss requires re-pairing as in ADR 0018.

TLS passthrough keeps the Server's key. When a reverse proxy ends TLS, `WEB_APP_URL` names the public
HTTPS origin of the proxy. Leaving `BITTERY_HTTPS_URL` unset keeps the Server listener on HTTP.
The operator can supply `BITTERY_TLS_SPKI_SHA256` from the proxy certificate to pin that endpoint.
We never probe the network to learn a key. Web requires browser trust independently.

## Saving the Server and moving it

The private update folders above stay inside the locked data directory. Every portable file uses
age authenticated streaming encryption. Setup generates an independent hybrid age identity using
the library's current default recipient type (ML-KEM-768 and X25519), asks the
person to confirm the paper copy and keeps the public recipient and a separate HMAC authentication key in the Server folder.
Neither can decrypt the file. The MAC prevents someone who knows only the public recipient from supplying SQL.
Like direct HTTPS, the portable archive format lives in the Rust Server shared by both hosts.
No client implements it or changes how an Account or Vault is encrypted.
Neither a web administrator nor a cloud folder gets to choose a recipient or a Server path.
The operator chooses an existing directory at the terminal or in the native Desktop picker.
The Server checks a completed file before publication. Before pruning it verifies the saved
checksums of the three newer scheduled copies. Changes of storage coverage require a new copy.
Desktop takes the paper key only through a native secure input. Setup and the final move verify the
file with that key. Daily runs check the saved protection settings against the proof from setup.
The chosen drive is held open during a write. The last running Server records whether it used
external data or secrets, so an offline command cannot accidentally claim coverage by omitting settings.
Only a final move includes the Server secrets and direct HTTPS key. A private rollback keeps
the current Server identity and secrets and revokes the same grants as recovery.
A daily check ignores changes
to transient authentication rows when comparing dumps. The archived database stays complete.

Normal recovery assumes the computer may be lost. It replaces the door, file signing secret and
direct HTTPS key, ends Sessions and outstanding grants, and requires explicit pairing and sign-in.
No backup contains a proxy key. Environment secrets and external storage remain the operator's work.

A planned move is different. After Sync the old Server stops. Holding both folder locks, Bittery
makes a final snapshot with the direct HTTPS key, saves its verified digest and retires the source
before releasing the file. A retired Desktop keeps its local Accounts and blocks access to them
until an explicitly verified address change or deliberate recovery. No address is trusted by a move.
Core blocks moving while any local Account is in Travel mode, without revealing whether hidden
changes exist. A move requires an empty destination and preserves Sync history. Recovery and
rollback start a new history. The destination requires the original filename with the digest
of the authenticated file. Its receipt uses the same digest, so it blocks another import if
a synced folder brings the file back. On retry the source syncs its retirement directory
before publication and the drive directory before accepting a previous delivery.
An interrupted or failed portable restore stays staged and prevents service until it succeeds.
If an ordinary recovery cannot finish, keep that installation offline and restore an older good
file into a separate empty volume or Desktop profile. Never discard a staged move.
Only an unfinished export can be redirected with `move --to DIR`, after ruling out an earlier
transfer. Keep the original file until a successful import. Use a complete original in
preference to a retry, even if the source never displayed a success message.
Success removes the pending file. If the handoff is then lost before import, it
cannot be reissued. Keep the source off and recover from an ordinary backup with a new identity.
Changes since that backup may be lost.
Only explicit move mode accepts this handoff. Its recipient must keep the old Server off and transfer
once. An offline file cannot prevent its owner from copying it. The new address still needs a trusted
channel and the existing verification in ADR 0018.

## Measurements and trade-offs

**What was measured** (27 December 2026, arm64). With PostgreSQL 18.7 all 573 tests of the Server pass. Five times all
processes were killed while four connections wrote, and none of 8,000 confirmed writes was lost. One image is a download
of 101 MB and needs 36 MB of memory while nothing happens, against 241 MB and 72 MB for the four of Docker Compose.

**Rejected.** *PGlite and its relatives for Rust:* they have one session. With a pool of one connection 46 of 573 tests
fail. Its version with several connections is a draft. *Oliphaunt:* passes all tests, but its server mode starts a second
process as well, with an older PostgreSQL, and one person maintains it. *`postgresql_embedded`:* downloads and starts the
same PostgreSQL. The image gets it from the packages of PostgreSQL, where security updates arrive first. Its archives may
serve the Desktop app. *SQLite:* a second dialect for about 300 queries, 16 types, 7 triggers and the locks.
*PostgreSQL 19:* passes all tests too, but it was five weeks old and had no bug-fix release yet.

**Consequences.** PostgreSQL 18 gets updates until November 2030. The move to a later one was tried with this schema: an
image with both versions and `pg_upgrade` took four seconds, and a dump into the new one worked as well. It is built when
it is needed. The folder has to be on a disk of the same computer, because a database on a network share is not safe. A
backup from Docker Compose does not fit into the one container, because its files are in the format of the object storage.
A container ends everything together and has no other users. The Desktop app has neither. If its Server is killed, a
Postgres can outlive it. The next start ends one that still answers, but the app has to look for other processes of it as
well before `postmaster.pid` goes, and to make sure that the folder with the socket is its own.
Power loss was not tried. PostgreSQL waits for the disk with every write, and that is as good as the disk is honest.

## Desktop alone

With "On this computer" the same Server runs inside Desktop. Core sends requests straight to the
Server's router, including Sync and file transfers. By default no port opens. The optional share listener is separate (ADR 0018). The address
`http://127.0.0.1:0` identifies it across starts and never goes over the network. The secret part and
the normal checks of the Server stay in place. Desktop uses only its own data folder and the programs
it ships, regardless of the environment variables for a separately installed Server.

On macOS and Linux the database has only a private socket. On Windows the database driver needs TCP.
There PostgreSQL listens only on 127.0.0.1 and requires a random password with SCRAM. On every system
the Server holds the folder lock until PostgreSQL stops. After a crash it checks for the old database
before starting another one and leaves PostgreSQL to decide when its own process file is stale.

## Private access from other Devices

Only a choice in Desktop opens private HTTPS. The person sees the firewall implications and names
each adapter and its current private IPv4 address. On Wi-Fi the choice is for the current access
point on that adapter until Desktop quits or the person switches access off. Stop serving whenever
its identity is missing or different. After sleep or a change of address, resume only on a fresh
positive match. On a private tunnel the choice is for that live connection only. A gap in monitoring
ends it. An adapter, an address or a subnet alone cannot distinguish home from a café. Fail closed
if the system cannot identify or isolate the connection. Off cancels pending choices, suspended
grants, discovery, handshakes and Sync streams. Locking a Vault does not end a grant.

The private listener uses the same Server, folder lock, PostgreSQL, Sync notifications and
`tls-key.der`. It serves the API and signed files at its own HTTPS address. Desktop still uses the
in-process router. On the approved Wi-Fi Desktop can answer a link-local multicast DNS question
about its current address. The name is derived from the public key. The answer has no authority
over Server identity and contains no Account data or secret. There is no port forwarding or
public sharing in this choice.

A person who changes networks can see the new address in Desktop. On an already paired Device they
can add it or another direct address, including one over their own VPN. Core keeps the original
Account, first address, trusted key and Replica. An additional address is only a way to reach that
same key. Public links and moving to another computer are separate decisions.
