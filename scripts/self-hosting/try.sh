#!/usr/bin/env bash
set -euo pipefail

# Tries backup, update and restore of deploy/docker/bittery with a real PostgreSQL, Caddy and file storage.
# Only the Server and the web app are stand-ins. Everything has names and ports of its own, and nothing is
# left at the end.
#
#     scripts/self-hosting/try.sh

# shellcheck source=scripts/self-hosting/place.sh
source "$(dirname "$0")/place.sh"
for release in 1 2; do
  for service in server web; do IMAGES+=("ghcr.io/bittery-org/bittery-${service}:90.0.${release}"); done
done

step="the images of the stand-ins"
for release in 1 2; do
  docker build -q --build-arg "RELEASE=${release}" -t "ghcr.io/bittery-org/bittery-server:90.0.${release}" \
    -t "ghcr.io/bittery-org/bittery-web:90.0.${release}" "$here" >/dev/null
done

prepare 90.0.1
# While Postgres makes a new database, it already answers inside its container, and then ends once more. On a
# small computer that takes a while, and nobody may take it for ready.
mkdir slow
echo 'SELECT pg_sleep(12);' > slow/slow.sql
chmod -R a+rX slow
cat >> docker-compose.override.yml <<'OVERRIDE'
  postgres:
    volumes: ["./slow:/docker-entrypoint-initdb.d:ro"]
OVERRIDE

sql() { docker compose exec -T postgres psql -U bittery -d bittery -qtAc "$1"; }
history() { sql "SELECT id FROM sync_history"; }
files() { docker compose exec -T storage sh -c 'cd /data/bittery-storage && cat *.txt'; }
same() { [[ "$1" == "$2" ]] || { echo "expected: $2"; echo "got:      $1"; exit 1; }; }
refused() { if "$@" > "$place/said" 2>&1; then echo "this should not work: $*"; exit 1; fi; }

step="the start"
docker compose up -d --quiet-pull 2> "$place/said" || { cat "$place/said"; docker compose logs --tail 5 server; exit 1; }
./bittery check-new
sql "INSERT INTO person VALUES ('Lena')"
sql "INSERT INTO session VALUES ('of a phone')"
docker compose exec -T storage sh -c 'echo "a file of Lena" > /data/bittery-storage/one.txt'
before="$(history)"

step="a backup"
./bittery backup
backup="$(ls backups/*.tar)"
same "$(history)" "$before"
sql "INSERT INTO person VALUES ('Tom')"
docker compose exec -T storage sh -c 'echo "a file of Tom" > /data/bittery-storage/two.txt'

step="an update whose images are not there changes nothing"
settings="$(cat .env)"
NO_PULL=yes refused ./bittery update 90.0.2
grep -q "nothing has changed" "$place/said"
same "$(cat .env)" "$settings"
./bittery check

step="an update"
./bittery update 90.0.2
same "$(sql "SELECT number FROM release")" 2
same "$(history)" "$before"
same "$(ls backups/*.tar | wc -l | tr -d ' ')" 2
refused ./bittery update 90.0.1

step="a backup that cannot be read changes nothing"
damaged="$place/damaged.tar"
mkdir "$place/parts"
tar -xf "$backup" -C "$place/parts"
echo "SELECT nothing FROM nowhere;" | cat - "$place/parts/bittery/database.sql" > "$place/sql"
mv "$place/sql" "$place/parts/bittery/database.sql"
tar -cf "$damaged" -C "$place/parts" bittery data
refused ./bittery restore "$damaged" --yes
grep -q "nothing has changed" "$place/said"
same "$(sql "SELECT string_agg(name, ' ' ORDER BY name) FROM person")" "Lena Tom"
same "$(files)" $'a file of Lena\na file of Tom'
same "$(history)" "$before"
head -c 40000 "$backup" > "$place/half.tar"
refused ./bittery restore "$place/half.tar" --yes
./bittery check

# With $1, at the call of Docker that has $2 in it. It has a group of processes of its own, as in a terminal.
broken_off() {
  step="broken off with $1 at $2: ${*:3}"
  rm -rf "$place/broken"
  refused env BREAK_WITH="$1" BREAK_AT="$2" BROKEN="$place/broken" \
    perl -e 'setpgrp; $ENV{SCRIPT} = $$; exec @ARGV' ./bittery "${@:3}"
  [[ -d "$place/broken" ]]
  ./bittery check-new
  same "$(sql "SELECT string_agg(name, ' ' ORDER BY name) FROM person")" "Lena Tom"
  same "$(files)" $'a file of Lena\na file of Tom'
  same "$(sed -n 's/^BITTERY_RELEASE=//p' .env)" 90.0.2
}
# interrupted.mjs does this at every step, with a stand-in for Docker.
broken_off INT pg_dump backup
broken_off TERM "tar -cf" backup
broken_off HUP pg_dump update 90.0.2
broken_off INT /data/.restored restore "$backup" --yes
broken_off HALF "--file -" restore "$backup" --yes

step="a connection without a terminal that is lost"
./bittery backup 2>&1 | head -n 1 || true
./bittery check-new

step="going back to the release before"
./bittery restore "$backup" --yes | tee "$place/said"
same "$(sql "SELECT number FROM release")" 1
same "$(sql "SELECT string_agg(name, ' ') FROM person")" "Lena"
same "$(files)" "a file of Lena"
same "$(sed -n 's/^BITTERY_RELEASE=//p' .env)" 90.0.1
[[ "$(history)" != "$before" ]]
same "$(sql "SELECT count(*) FROM session")" 0
grep -q "People that you have removed since the backup are back" "$place/said"

step="one at a time"
backups() { find backups -name '*.tar' | wc -l | tr -d ' '; }
count="$(backups)"
( exec 9< .; if command -v flock >/dev/null; then flock -n 9; else perl -MFcntl=:flock -e 'open(my $here, "<&=", 9); flock($here, LOCK_EX)'; fi
  for work in "backup" "update 90.0.2" "restore $backup --yes"; do
    # shellcheck disable=SC2086 # Two of them are several words.
    if ./bittery $work > "$place/said" 2>&1; then echo "this should not work now: $work"; exit 1; fi
    grep -q "Another ./bittery is at work here" "$place/said"
  done
  ./bittery check )
same "$(backups)" "$count"
./bittery backup
same "$(backups)" "$((count + 1))"

step="a new computer"
# Leave the original project's volumes and containers in place. Interrupted
# operations can leave a volume in use even after a successful Compose down.
docker compose stop --timeout 1 &>/dev/null
cp "$backup" "$place/backup.tar"
mkdir "$place/$replacement"
cd "$place/$replacement"
tar -xf "$place/backup.tar" --strip-components=1 bittery/bittery
# A failed transaction leaves the new PostgreSQL container here. A retry
# must recognize its own project even though .env is not installed yet.
refused ./bittery restore "$damaged" --yes
grep -q 'nowhere' "$place/said"
[[ ! -f .env && -s .bittery-restore ]]
./bittery restore "$place/backup.tar" --yes
same "$(sql "SELECT string_agg(name, ' ') FROM person")" "Lena"
same "$(files)" "a file of Lena"

step="a new computer where the installer has been"
docker compose down --volumes --timeout 1 &>/dev/null
sed -i.before 's/^DB_PASSWORD=.*/DB_PASSWORD=of-the-installer/' .env && rm .env.before
docker compose up -d 2>/dev/null
./bittery check-new
refused ./bittery restore "$damaged" --yes
# It starts with the settings that were there before, and needs a moment.
./bittery check-new
./bittery restore "$place/backup.tar" --yes
same "$(sql "SELECT string_agg(name, ' ') FROM person")" "Lena"
same "$(sed -n 's/^DB_PASSWORD=//p' .env)" invented

step="a database that does not answer"
docker compose stop postgres &>/dev/null
refused ./bittery check
grep -q "The database does not answer" "$place/said"
same "$(find . -maxdepth 1 -name '.bittery-*')" ""
