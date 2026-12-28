#!/usr/bin/env bash
set -euo pipefail

# Tries the image that brings everything along, as somebody uses it at home: the first start, a crash, a backup, a
# restore and an update, and with a database and a file storage somewhere else. Everything has names and a port of its own, and nothing is left at the end.
#
#     scripts/self-hosting/one-container.sh IMAGE

image="$1"
repository="$(cd "$(dirname "$0")/../.." && pwd)"
name="bittery-one-$$-$RANDOM"
port="${BITTERY_TEST_PORT:-18090}"
place="$(mktemp -d "${TMPDIR:-/tmp}/bittery-one-XXXXXX")"
step="the start"

leave() {
  local status=$?
  set +e
  [[ $status -eq 0 ]] || docker logs --tail 40 "$name" >&2
  docker ps -aq --filter "name=$name" | xargs docker rm -fv &>/dev/null
  docker volume ls -q --filter "name=$name" | xargs docker volume rm &>/dev/null
  docker network rm "$name" &>/dev/null
  # Whoever runs this may not delete what belongs to others.
  docker run --rm -v "$place:/place" --user 0 --entrypoint sh "$image" -c 'rm -rf /place/of-root' &>/dev/null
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
# Somebody with a Team, a Vault and a picture of it.
person() {
  sql "INSERT INTO \"user\" (id, name, email, srp_salt, srp_verifier, kdf_algorithm, kdf_iterations, kdf_schema_version, public_key, encrypted_private_key) VALUES ('user_$1', '$1', '$1@example.com', 'x', 'x', 'pbkdf2-sha256', 600000, 1, 'x', 'x')"
  sql "INSERT INTO team (id, name, owner_id) VALUES ('team_$1', '$1', 'user_$1')"
  sql "INSERT INTO vault (id, name, team_id, created_by_id, image_key) VALUES ('vault_$1', 'of $1', 'team_$1', 'user_$1', 'vaults/vault_$1/picture')"
  write_file "vaults/vault_$1/picture" "a picture of $1"
}
people() { sql "SELECT string_agg(name || ' ' || image_key, ', ' ORDER BY name) FROM vault"; }
only_lena() {
  same "$(people)" "of Lena vaults/vault_Lena/picture"
  same "$(files)" "a picture of Lena"
}
both() {
  same "$(people)" "of Lena vaults/vault_Lena/picture, of Tom vaults/vault_Tom/picture"
  same "$(files)" $'a picture of Lena\na picture of Tom'
}

# No setting at all, and as closed as Docker allows.
closed=(--read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges)
start "${closed[@]}" -v "$name:/data" -p "127.0.0.1:18091:3031"
refused curl -sS --max-time 3 http://127.0.0.1:18091/api/meta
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
hashes="$(ask / | python3 -c '
import base64, hashlib, re, sys
for text in re.findall(r"<script(?![^>]*\bsrc=)[^>]*>(.+?)</script>", sys.stdin.read(), re.S):
    print(base64.b64encode(hashlib.sha256(text.encode()).digest()).decode())')"
[[ -n "$hashes" ]]
while read -r hash; do has "$policy" "'sha256-$hash'"; done <<< "$hashes"

step="a secret of one's own is not in the log"
docker run -d --name "$name-own" -v "$name-own:/data" -e BITTERY_DOOR_KEY=test-test-test-test-test \
  -e SHARE_LINK_URL=https://share.example.test -p 127.0.0.1:18092:3031 "$image" > /dev/null
for _ in $(seq 1 100); do [[ "$(docker logs "$name-own" 2>&1)" != *"server listening"* ]] || break; sleep 0.2; done
has "$(docker logs "$name-own" 2>&1)" "server listening"
[[ "$(docker logs "$name-own" 2>&1)" != *"/open#"* ]]

step="the packaged recipient page on its own port"
recipient=http://127.0.0.1:18092
has "$(curl -fsS "$recipient/share/abcdefghijklmnopqrstuvwxyzABCDEF")" '/recipient/recipient.js'
for file in recipient.js recipient.css index_bg.wasm InterVariable.woff2 GeistMono-Latin.woff2 GeistMono-LatinExt.woff2; do
  curl -fsS "$recipient/recipient/$file" -o "$place/asset"
  [[ -s "$place/asset" ]]
done
same "$(curl -sS -o /dev/null -w '%{http_code}' -H 'Bittery-Door: test-test-test-test-test' "$recipient/api/meta")" 404
same "$(docker exec "$name-own" bittery address)" "http://localhost:3000/open#test-test-test-test-test"
docker rm -f "$name-own" > /dev/null

step="an end in the middle of the first start"
docker run -d --name "$name-early" -v "$name-early:/data" "$image" > /dev/null
for _ in $(seq 1 200); do docker exec "$name-early" test -e /data/postgres/postmaster.pid 2> /dev/null && break; done
docker stop "$name-early" > /dev/null
same "$(docker inspect -f '{{.State.ExitCode}}' "$name-early")" 0
docker start "$name-early" > /dev/null
[[ "$(docker exec "$name-early" bittery address)" == http://localhost:3000/open#* ]]
docker rm -f "$name-early" > /dev/null

step="nobody else in the same folder"
refused docker run --rm --name "$name-second" -v "$name:/data" "$image"
has "$(cat "$place/said")" "Another Bittery already uses /data"
ask /healthz > /dev/null

step="a crash"
person Lena
docker kill -s KILL "$name" > /dev/null
docker start "$name" > /dev/null
ready
only_lena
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

# Public age test vector, never used for real data. Only stdin carries the test key.
test_key() { printf '%s\n' 'AGE-SECRET-KEY-PQ-1XX76JRALNLXDMEW0CRK45QMCCH4X06SE84UN3VPM33W6HWDX0H3SK3ZQFR'; }
protected() { test_key | docker exec -i "$name" bittery "$@" --key-stdin; }

step="a backup"
before="$(sql "SELECT id FROM sync_history")"
docker exec "$name" mkdir /tmp/backups
protected backup setup /tmp/backups > "$place/said"
backup="$(grep -oE '/tmp/backups/[^ ]+\.bittery' "$place/said")"
docker exec "$name" cat "$backup" > "$place/backup.bittery"
same "$(docker exec "$name" stat -c %a "$backup")" 600
[[ "$(bittery backup)" != *"$backup"* ]]
person Tom

step="a backup that is damaged changes nothing"
head -c "$(($(wc -c < "$place/backup.bittery") - 1))" "$place/backup.bittery" |
  docker exec -i "$name" sh -c 'cat > /data/given.bittery'
refused protected restore /data/given.bittery --yes
has "$(cat "$place/said")" "damaged backup"
ready
both
same "$(sql "SELECT id FROM sync_history")" "$before"
refused bittery restore "$backup"
has "$(cat "$place/said")" "Nothing was changed"

step="a valid private update snapshot whose SQL cannot be restored"
bad=/data/backups/update-invalid
docker exec "$name" mkdir "$bad"
docker exec "$name" sh -c 'printf "SELECT nothing FROM nowhere;" > "$1/database.sql"' sh "$bad"
checksum="$(docker exec "$name" sha256sum "$bad/database.sql" | cut -d ' ' -f1)"
printf '{"purpose":"Update","release":"0.6.0","database":20261226000000,"has_files":true,"contents":{"database.sql":"%s"}}' "$checksum" |
  docker exec -i "$name" sh -c 'cat > "$1/about.json"' sh "$bad"
refused bittery restore "$bad" --yes
has "$(cat "$place/said")" "could not be restored"
ready
both
same "$(sql "SELECT id FROM sync_history")" "$before"

step="a restore"
protected restore "$backup" --yes > "$place/said"
ready
only_lena
[[ "$(sql "SELECT id FROM sync_history")" != "$before" ]]
[[ "$(bittery address)" != "$address" ]]

step="a restore that ended right after the database"
person Tom
sql "COMMENT ON SCHEMA public IS 'of-this-one'"
docker exec "$name" sh -c '
  cp -R "$1" /data/unfinished/ready && cd /data/unfinished/ready
  mkdir -p files/vaults/vault_Lena
  echo "a picture of Lena" > files/vaults/vault_Lena/picture
  printf of-this-one > id
  mv /data/unfinished/ready /data/restore' sh "$bad"
for _ in $(seq 1 60); do docker exec "$name" test -e /data/restore || break; sleep 0.25; done
ready
same "$(files)" "a picture of Lena"
has "$(people)" "of Tom"
protected restore "$backup" --yes > /dev/null
ready
only_lena

step="a new computer"
docker rm -f "$name" > /dev/null
# Restore as a user unknown to the image. Keep the database on a local Docker
# volume even on hosts where a bind mount would cross a network filesystem.
docker run --rm -i -v "$name-recovery:/data" --user 0 --entrypoint sh "$image" \
  -c 'cat > /data/backup.bittery && chown -R 4321:4321 /data' < "$place/backup.bittery"
own=(-v "$name-recovery:/data" --user 4321:4321)
test_key | docker run --rm -i "${own[@]}" "$image" restore /data/backup.bittery --yes --key-stdin > /dev/null
start "${own[@]}" "${closed[@]}" -e WEB_APP_URL=https://bittery.example.com
same "$(docker exec "$name" id -u)" 4321
only_lena
[[ "$(bittery address)" == https://bittery.example.com/open#* && "$(bittery address)" != "https://bittery.example.com/open#${address#*#}" ]]

step="an update that changes the database"
first="$(find "$repository/apps/server/migrations" -name '*.sql' | sort | head -n 1)"
checksum="$(python3 -c 'import hashlib, sys; print(hashlib.sha384(open(sys.argv[1], "rb").read()).hexdigest())' "$first")"
# As an earlier release had it: only the first step is done. An index of the next one is there already, so that fails.
{
  echo "SET client_min_messages = warning; DROP SCHEMA public CASCADE; CREATE SCHEMA public;"
  cat "$first"
  echo "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), success BOOLEAN NOT NULL, checksum BYTEA NOT NULL, execution_time BIGINT NOT NULL);"
  echo "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES ($(basename "$first" | cut -d _ -f 1), 'first', true, '\\x$checksum', 1);"
  echo "CREATE INDEX item_attachment_uploaded_by_idx ON item_attachment (uploaded_by);"
} | docker exec -i "$name" sh -c 'psql -h /tmp/bittery-* -U bittery -d postgres -v ON_ERROR_STOP=1 -q --single-transaction'
person Lena
docker exec "$name" sh -c 'echo 0.5.9 > /data/release'
docker stop "$name" > /dev/null
without_index() {
  docker run --rm "${own[@]}" --entrypoint sh "$image" -c '
    pg_ctl start --silent --wait --pgdata /data/postgres --log /tmp/log --options "-c listen_addresses= -c unix_socket_directories=/tmp"
    psql -h /tmp -U bittery -d postgres -qc "DROP INDEX item_attachment_uploaded_by_idx"
    pg_ctl stop --silent --wait --pgdata /data/postgres'
}
automatic() { docker run --rm "${own[@]}" --entrypoint sh "$image" -c 'cd /data/backups && ls -d update-0.5.9-to-*'; }
for _ in 1 2 3 4; do docker start -a "$name" > "$place/said" 2>&1 || true; done
has "$(cat "$place/said")" "item_attachment_uploaded_by_idx"
kept="$(automatic)"
same "$(wc -l <<< "$kept" | tr -d ' ')" 1
# Somebody finds the reason, and the update goes on.
without_index
docker start "$name" > /dev/null
ready
has "$(sql "SELECT count(*) > 1 FROM _sqlx_migrations")" t
same "$(automatic)" "$kept"
only_lena

step="the way back to the release before"
# Since the update there is another picture, and the old one is deleted.
write_file vaults/vault_Lena/new "a new picture"
sql "UPDATE vault SET image_key = 'vaults/vault_Lena/new'"
docker exec "$name" rm /data/files/vaults/vault_Lena/picture
docker stop "$name" > /dev/null
docker run --rm "${own[@]}" "$image" restore "/data/backups/$kept" --yes > "$place/said"
has "$(cat "$place/said")" "The backup from Bittery 0.5.9 lies ready"
# This image is the newer one, so it restores the backup and then begins the update once more, with a backup of its own.
docker start -a "$name" > "$place/said" 2>&1 || true
has "$(cat "$place/said")" "The backup is restored"
without_index
docker start "$name" > /dev/null
ready
only_lena
same "$(automatic | wc -l | tr -d ' ')" 2

step="a folder that belongs to somebody else"
mkdir "$place/of-root"
docker run --rm -v "$place/of-root:/data" --user 0 --entrypoint sh "$image" -c 'chown 0:0 /data && chmod 755 /data'
if [[ "$(docker run --rm -v "$place/of-root:/data" --entrypoint stat "$image" -c %u /data)" == 0 ]]; then
  refused docker run --rm --name "$name-third" -v "$place/of-root:/data" "$image"
  has "$(cat "$place/said")" "may not write into /data. Give the folder to it"
  has "$(cat "$place/said")" 10001
fi

step="a storage service and the database of the container"
docker rm -f "$name" > /dev/null
s3=(-e BITTERY_STORAGE_ENDPOINT=https://s3.example.com -e BITTERY_STORAGE_BUCKET=bittery -e BITTERY_STORAGE_ACCESS_KEY_ID=x -e BITTERY_STORAGE_SECRET_ACCESS_KEY=x)
start "${closed[@]}" -v "$name-s3:/data" "${s3[@]}"
has "$(ask / -D - -o /dev/null)" "connect-src 'self' https://s3.example.com"
sql "INSERT INTO \"user\" (id, name, email, srp_salt, srp_verifier, kdf_algorithm, kdf_iterations, kdf_schema_version, public_key, encrypted_private_key) VALUES ('user_Lena', 'Lena', 'lena@example.com', 'x', 'x', 'pbkdf2-sha256', 600000, 1, 'x', 'x')"
docker exec "$name" mkdir /tmp/backups
protected backup setup /tmp/backups > "$place/said"
has "$(cat "$place/said")" "Attachments and pictures lie with your storage service"
docker exec "$name" cat "$(grep -oE '/tmp/backups/[^ ]+\.bittery' "$place/said")" > "$place/s3.bittery"

# A backup with files in it does not fit here, and this one does not fit to a Bittery with a folder.
docker exec -i "$name" sh -c 'cat > /data/given.bittery' < "$place/backup.bittery"
refused protected restore /data/given.bittery --yes
has "$(cat "$place/said")" "This backup has its files in it"
same "$(sql 'SELECT name FROM "user"')" Lena
docker rm -f "$name" > /dev/null
start "${own[@]}"
docker exec -i "$name" sh -c 'cat > /data/given.bittery' < "$place/s3.bittery"
refused protected restore /data/given.bittery --yes
has "$(cat "$place/said")" "lie with a storage service"
only_lena
# Laid ready by somebody else, it stops the start and waits for the right settings.
docker stop "$name" > /dev/null
test_key | docker run --rm -i "${own[@]}" "$image" restore /data/given.bittery --yes --key-stdin > /dev/null
docker start -a "$name" > "$place/said" 2>&1 || true
has "$(cat "$place/said")" "Start Bittery with the BITTERY_STORAGE_ settings"
docker rm -f "$name" > /dev/null

step="a database of one's own"
docker network create "$name" > /dev/null
docker run -d --name "$name-database" --network "$name" -e POSTGRES_USER=bittery -e POSTGRES_PASSWORD=invented postgres:18-alpine > /dev/null
for _ in $(seq 1 120); do docker exec "$name-database" pg_isready -q -h 127.0.0.1 -U bittery && break; sleep 0.5; done
database=(--network "$name" -e "DATABASE_URL=postgres://bittery:invented@$name-database/bittery")
# The files and the secrets are still here.
refused docker run --rm --name "$name-lost" "${database[@]}" "$image"
has "$(cat "$place/said")" "-v bittery:/data"
refused docker run --rm --name "$name-lost" -e DATABASE_URL=$'\xc2\xa0' "${s3[@]}" -e JWT_SECRET=x -e BITTERY_DOOR_KEY=x "$image"
has "$(cat "$place/said")" "-v bittery:/data"
refused docker run --rm --name "$name-lost" -v "$name-lost:/data" -e BITTERY_DATA_DIR=/tmp/other "$image"
has "$(cat "$place/said")" "always in /data"
start "${closed[@]}" -v "$name-database:/data" "${database[@]}"
address="$(bittery address)"
same "$(docker exec "$name" sh -c 'ls -d /data/postgres 2> /dev/null || echo none')" none
refused bittery backup
has "$(cat "$place/said")" "DATABASE_URL names a database of your own"
docker restart "$name" > /dev/null
ready
same "$(bittery address)" "$address"
docker rm -f "$name" > /dev/null

step="nothing in the container"
key=test-test-test-test-test
start "${closed[@]}" "${database[@]}" "${s3[@]}" -e JWT_SECRET=invented-for-this-test-and-long-enough -e BITTERY_DOOR_KEY=$key
same "$(bittery address)" "http://localhost:3000/open#$key"
has "$(ask "$question" -H "Bittery-Door: $key")" '"allowPublicSignup":true'
has "$(ask / -D - -o /dev/null)" "connect-src 'self' https://s3.example.com"
same "$(docker exec "$name" ls /data)" ""

step="pairing from a terminal on a private network"
docker rm -f "$name" > /dev/null
# Keep the address of the database and storage private. Only this test process reaches the new Server.
origin="https://home.test:$port"
for attempt in first restart; do
  docker run -d --name "$name" -p "127.0.0.1:$port:3000" "${closed[@]}" \
    -v "$name-https:/data" -e BITTERY_HTTPS_URL="$origin" "$image" > /dev/null
  for _ in $(seq 1 90); do
    [[ "$(docker inspect -f '{{.State.Health.Status}}' "$name")" == healthy ]] && break
    sleep 1
  done
  same "$(docker inspect -f '{{.State.Health.Status}}' "$name")" healthy
  [[ "$(docker logs "$name" 2>&1)" != *"/open#"* ]]
  code="$(bittery address 2> "$place/qr")"
  grep -q 'Scan in Bittery' "$place/qr"
  [[ "$code" == "$origin/open#"* && "$code" =~ \?pin=[0-9a-f]{64}$ ]]
  if [[ "$attempt" == first ]]; then first_code="$code"; else [[ "$code" == "$first_code" ]]; fi
  same "$(docker exec "$name" stat -c %a /data/tls-key.der)" 600

  # Check the leaf key against the trusted terminal before sending even the door header.
  openssl s_client -connect "127.0.0.1:$port" -servername home.test </dev/null 2>/dev/null \
    | openssl x509 -out "$place/server.pem"
  digest="$(openssl x509 -in "$place/server.pem" -pubkey -noout | openssl pkey -pubin -outform DER | openssl dgst -sha256)"
  same "${digest##* }" "${code##*=}"
  door="${code#*#}"
  printf 'Bittery-Door: %s\n' "${door%%\?*}" > "$place/header"
  curl -fsS --noproxy '*' --cacert "$place/server.pem" --resolve "home.test:$port:127.0.0.1" \
    -H "@$place/header" "$origin$question" | grep -q '"allowPublicSignup":true'
  docker stop "$name" > /dev/null
  docker rm "$name" > /dev/null
done

step="a terminating company proxy keeps its HTTP backend"
fingerprint="$(printf 'ab%.0s' {1..32})"
start "${closed[@]}" -v "$name-proxy:/data" -e WEB_APP_URL=https://office.test -e BITTERY_TLS_SPKI_SHA256="$fingerprint"
code="$(bittery address 2> "$place/qr")"
[[ "$code" == "https://office.test/open#"*"?pin=$fingerprint" ]]
grep -q 'Scan in Bittery' "$place/qr"
docker exec "$name" test ! -e /data/tls-key.der
has "$(ask "$question")" SERVER_CLOSED
