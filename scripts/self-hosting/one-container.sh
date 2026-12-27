#!/usr/bin/env bash
set -euo pipefail

# Tries the image that brings everything along, as somebody uses it at home: the first start, a crash, a backup, an
# update and a restore. Everything has names and a port of its own, and nothing is left at the end.
#
#     scripts/self-hosting/one-container.sh IMAGE

image="$1"
repository="$(cd "$(dirname "$0")/../.." && pwd)"
name="bittery-one-$$"
port=18090
place="$(mktemp -d "${TMPDIR:-/tmp}/bittery-one-XXXXXX")"
step="the start"

leave() {
  local status=$?
  set +e
  [[ $status -eq 0 ]] || docker logs --tail 40 "$name" >&2
  docker ps -aq --filter "name=$name" | xargs docker rm -fv &>/dev/null
  docker volume ls -q --filter "name=$name" | xargs docker volume rm &>/dev/null
  rm -rf "$place"
  [[ $status -eq 0 ]] && echo "Everything works." || echo "Failed: $step" >&2
  exit "$status"
}
trap leave EXIT

same() { [[ "$1" == "$2" ]] || { echo "expected: $2"; echo "got:      $1"; exit 1; }; }
has() { [[ "$1" == *"$2"* ]] || { echo "\"$2\" is missing in: $1"; exit 1; }; }
refused() { if "$@" > "$place/said" 2>&1; then echo "this should not work: $*"; exit 1; fi; }
ask() { curl -sS --max-time 5 "http://127.0.0.1:$port$1" "${@:2}"; }
bittery() { docker exec "$name" bittery "$@"; }
sql() { docker exec "$name" sh -c 'psql -h /tmp/bittery-* -U bittery -d postgres -v ON_ERROR_STOP=1 -qtAc "$1"' sh "$1"; }
start() { docker run -d --name "$name" -p "127.0.0.1:$port:3000" "$@" "$image" > /dev/null; ready; }
ready() {
  for _ in $(seq 1 240); do
    if ask /healthz &> /dev/null; then return; fi
    [[ "$(docker inspect -f '{{.State.Running}}' "$name")" == true ]] || break
    sleep 0.25
  done
  echo "It does not answer"
  exit 1
}
files() { docker exec "$name" sh -c 'cd /data/files && find . -type f | sort | xargs cat'; }
write_file() { docker exec "$name" sh -c 'mkdir -p "/data/files/$(dirname "$1")" && echo "$2" > "/data/files/$1"' sh "$1" "$2"; }

step="a start without a place for the data"
refused docker run --rm --name "$name-lost" "$image"
has "$(cat "$place/said")" "-v bittery:/data"

step="the start"
# No setting at all, and as closed as Docker allows.
closed=(--read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges)
start "${closed[@]}" -v "$name:/data"
address="$(bittery address)"
[[ "$address" =~ ^http://localhost:3000/open#([2-9a-z]{4}-){4}[2-9a-z]{4}$ ]]
has "$(docker logs "$name" 2>&1)" "$address"
same "$(docker exec "$name" id -u)" 10001

step="the web app and the door"
question=/api/v1/auth/registration-status
has "$(ask "$question")" SERVER_CLOSED
has "$(ask "$question" -H "Bittery-Door: ${address#*#}")" '"allowPublicSignup":true'
has "$(ask /)" "<html"
script="$(ask / | grep -oE '/assets/[^"]+\.js' | head -n 1)"
headers="$(ask "$script" -D - -o /dev/null -H "Accept-Encoding: gzip")"
for expected in "200 OK" "content-encoding: gzip" "immutable" "script-src 'self' 'wasm-unsafe-eval' 'sha256-" "same-origin"; do
  has "$headers" "$expected"
done
# Every script inside the page has its hash in the policy.
policy="$(ask / -D - -o /dev/null)"
while read -r hash; do has "$policy" "'sha256-$hash'"; done < <(ask / | python3 -c '
import base64, hashlib, re, sys
for text in re.findall(r"<script(?![^>]*\bsrc=)[^>]*>(.+?)</script>", sys.stdin.read(), re.S):
    print(base64.b64encode(hashlib.sha256(text.encode()).digest()).decode())')

step="a secret of one's own is not in the log"
docker run -d --name "$name-own" -v "$name-own:/data" -e BITTERY_DOOR_KEY=test-test-test-test-test "$image" > /dev/null
for _ in $(seq 1 100); do docker logs "$name-own" 2>&1 | grep -q "server listening" && break; sleep 0.2; done
has "$(docker logs "$name-own" 2>&1)" "server listening"
[[ "$(docker logs "$name-own" 2>&1)" != *"/open#"* ]]
same "$(docker exec "$name-own" bittery address)" "http://localhost:3000/open#test-test-test-test-test"
docker rm -f "$name-own" > /dev/null

step="nobody else in the same folder"
refused docker run --rm --name "$name-second" -v "$name:/data" "$image"
has "$(cat "$place/said")" "Another Bittery already uses /data"
ask /healthz > /dev/null

step="a crash"
sql "CREATE TABLE person (name text)"
sql "INSERT INTO person VALUES ('Lena')"
docker kill -s KILL "$name" > /dev/null
docker start "$name" > /dev/null
ready
same "$(sql "SELECT name FROM person")" Lena
same "$(bittery address)" "$address"

step="the database ends by itself"
docker exec "$name" sh -c 'kill -9 "$(head -n 1 /data/postgres/postmaster.pid)"'
for _ in $(seq 1 60); do [[ "$(docker inspect -f '{{.State.Running}}' "$name")" == true ]] || break; sleep 0.25; done
same "$(docker inspect -f '{{.State.ExitCode}}' "$name")" 1
docker start "$name" > /dev/null
ready

step="an orderly end"
began="$(date +%s)"
docker stop "$name" > /dev/null
[[ $(($(date +%s) - began)) -lt 9 ]]
same "$(docker inspect -f '{{.State.ExitCode}}' "$name")" 0
has "$(docker logs --tail 3 "$name" 2>&1)" "database system is shut down"
docker start "$name" > /dev/null
ready

step="a backup"
write_file vaults/one "a file of Lena"
before="$(sql "SELECT id FROM sync_history")"
bittery backup | tee "$place/said"
backup="$(grep -oE '/data/backups/[^ ]+\.tar' "$place/said")"
docker cp "$name:$backup" "$place/backup.tar" > /dev/null
same "$(docker exec "$name" stat -c %a "$backup")" 600
sql "INSERT INTO person VALUES ('Tom')"
write_file vaults/two "a file of Tom"

step="a backup that is damaged changes nothing"
head -c 60000 "$place/backup.tar" > "$place/half.tar"
mkdir "$place/parts"
tar -xf "$place/backup.tar" -C "$place/parts"
sed -i.before '1,/^CREATE TABLE/s/^CREATE TABLE.*/SELECT nothing FROM nowhere;/' "$place/parts/database.sql"
rm "$place/parts/database.sql.before"
tar -cf "$place/wrong.tar" -C "$place/parts" about.json database.sql secrets.env files
for damaged in half wrong; do
  docker exec -i "$name" sh -c 'cat > /data/given.tar' < "$place/$damaged.tar"
  refused bittery restore /data/given.tar --yes
  ready
  same "$(sql "SELECT string_agg(name, ' ' ORDER BY name) FROM person")" "Lena Tom"
  same "$(files)" $'a file of Lena\na file of Tom'
  same "$(sql "SELECT id FROM sync_history")" "$before"
done
refused bittery restore "$backup"
has "$(cat "$place/said")" "Nothing was changed"

step="a restore"
bittery restore "$backup" --yes > "$place/said"
ready
has "$(cat "$place/said")" "People that you have removed since the backup are back"
same "$(sql "SELECT string_agg(name, ' ') FROM person")" Lena
same "$(files)" "a file of Lena"
[[ "$(sql "SELECT id FROM sync_history")" != "$before" ]]
same "$(bittery address)" "$address"

step="a new computer"
docker rm -f "$name" > /dev/null
mkdir "$place/data"
cp "$place/backup.tar" "$place/data/"
chmod 777 "$place/data"
# In a folder of somebody whom the image does not know.
docker run --rm -v "$place/data:/data" --user 0 --entrypoint chown "$image" -R 4321:4321 /data
docker run --rm -v "$place/data:/data" --user 4321:4321 "$image" restore /data/backup.tar --yes
start -v "$place/data:/data" --user 4321:4321 "${closed[@]}" -e WEB_APP_URL=https://bittery.example.com
same "$(docker exec "$name" id -u)" 4321
same "$(sql "SELECT string_agg(name, ' ') FROM person")" Lena
same "$(files)" "a file of Lena"
same "$(bittery address)" "https://bittery.example.com/open#${address#*#}"
bittery backup > /dev/null

step="an update that changes the database"
first="$(find "$repository/apps/server/migrations" -name '*.sql' | sort | head -n 1)"
version="$(basename "$first" | cut -d _ -f 1)"
checksum="$(python3 -c 'import hashlib, sys; print(hashlib.sha384(open(sys.argv[1], "rb").read()).hexdigest())' "$first")"
{
  echo "SET client_min_messages = warning; DROP SCHEMA public CASCADE; CREATE SCHEMA public;"
  cat "$first"
  echo "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), success BOOLEAN NOT NULL, checksum BYTEA NOT NULL, execution_time BIGINT NOT NULL);"
  echo "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES ($version, 'first', true, '\\x$checksum', 1);"
} | docker exec -i "$name" sh -c 'psql -h /tmp/bittery-* -U bittery -d postgres -v ON_ERROR_STOP=1 -q --single-transaction'
docker exec "$name" sh -c 'echo 0.5.9 > /data/release'
docker restart "$name" > /dev/null
ready
same "$(docker exec "$name" sh -c 'ls /data/backups | grep -c "^update-0.5.9-to-"')" 1
has "$(sql "SELECT count(*) > 1 FROM _sqlx_migrations")" t
# Back to it, as somebody does whose new release does not work. The folder stands still meanwhile.
docker stop "$name" > /dev/null
docker run --rm -v "$place/data:/data" --user 4321:4321 --entrypoint sh "$image" -c 'bittery restore /data/backups/update-* --yes' > "$place/said"
has "$(cat "$place/said")" "The backup from Bittery 0.5.9 lies ready"
docker start "$name" > /dev/null
ready
has "$(sql "SELECT count(*) > 1 FROM _sqlx_migrations")" t
# This image is the newer one, so the database was changed and saved once more.
same "$(docker exec "$name" sh -c 'ls /data/backups | grep -c "^update-0.5.9-to-"')" 2

step="a folder that belongs to somebody else"
mkdir "$place/of-root"
docker run --rm -v "$place/of-root:/data" --user 0 --entrypoint sh "$image" -c 'chown 0:0 /data && chmod 755 /data'
if [[ "$(docker run --rm -v "$place/of-root:/data" --entrypoint stat "$image" -c %u /data)" == 0 ]]; then
  refused docker run --rm --name "$name-third" -v "$place/of-root:/data" "$image"
  has "$(cat "$place/said")" "may not write into /data. Give the folder to it"
  has "$(cat "$place/said")" 10001
fi

# Whoever runs this may not delete what belongs to others.
docker rm -f "$name" > /dev/null
docker run --rm -v "$place:/place" --user 0 --entrypoint sh "$image" -c 'rm -rf /place/data /place/of-root'
