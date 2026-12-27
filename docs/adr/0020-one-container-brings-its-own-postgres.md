# One container brings its own Postgres

Somebody with a home server starts Bittery with one container and one folder. The Server needs a database for that, and
the Desktop app will need the same one when a laptop serves other devices (#220). So the Server starts a normal
PostgreSQL 18 itself, as a second process beside it, and keeps everything in one data folder.

    /data/postgres      the database
    /data/files         attachments and pictures
    /data/secrets.env   what the first start has made: JWT_SECRET and BITTERY_DOOR_KEY
    /data/backups       one file for each backup
    /data/release       the release that worked with it last

- **The Server owns this Postgres.** It makes the database, starts it, waits for it and ends it. If one of the two ends,
  the other one does as well. Nothing reaches it over a network, only over a socket that belongs to the same user.
- **The Server locks the folder.** Two containers with the same one would destroy the database, and Postgres cannot see
  that by itself because each container counts its processes anew.
- **The environment wins.** With `DATABASE_URL` or an S3 storage the Server uses those, so the same image fits Railway.
  Docker Compose with its separate images stays for teams and larger servers.
- **The Server also serves the Web app,** with the headers of the nginx image. Both read them from one source.
- **Files in the folder have signed addresses,** as with S3. The Server signs method, name, type, size and end, and ADR
  0018 treats such an address like the ones of the bundled object storage.
- **A backup is one file, and the Server makes one by itself** before a new release changes the database. The newest three
  of those stay.
- **The container speaks HTTP.** HTTPS belongs to a reverse proxy or to Tailscale, and the guide shows both.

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
A container ends everything together and has no other users. The Desktop app has neither: a Postgres can outlive its
Server, and the next start ends it first, but the app still has to make sure that the folder with the socket is its own.
Power loss was not tried. PostgreSQL waits for the disk with every write, and that is as good as the disk is honest.
