#!/usr/bin/env bash
# Run the release installer against the image built in docker-start. Only the download, resource
# names and LAN are stand-ins. Docker, the private terminal, HTTPS and the pairing code are real.
set +x
set -euo pipefail
umask 077
cd "$(dirname "$0")/../.."
place=$(mktemp -d "${TMPDIR:-/tmp}/bittery-install-XXXXXXXX")
export TEST_NAME="${place##*/}" TEST_IMAGE="$1" REAL_DOCKER REAL_CURL
REAL_DOCKER=$(command -v docker)
REAL_CURL=$(command -v curl)

cleanup() {
  "$REAL_DOCKER" rm -f "$TEST_NAME" &>/dev/null || true
  "$REAL_DOCKER" volume rm "$TEST_NAME" &>/dev/null || true
  rm -rf "$place"
}
containers=$(docker container ls -aq --filter "name=^/$TEST_NAME$")
volumes=$(docker volume ls -q --filter "name=^$TEST_NAME$")
[[ -z "$containers$volumes" ]]
trap cleanup EXIT

cat > "$place/ip" <<'STUB'
#!/bin/sh
echo "2: eth0 inet 192.168.1.20/24 scope global eth0"
STUB
cat > "$place/docker" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
if [[ "$1" == pull ]]; then
  [[ "$2" == ghcr.io/bittery-org/bittery:0.7.1 ]]
  exec "$REAL_DOCKER" image inspect --format '{{.Id}}' "$TEST_IMAGE"
fi
args=()
for arg in "$@"; do
  case "$arg" in
    'name=^/bittery$') arg="name=^/$TEST_NAME$" ;;
    'name=^bittery$') arg="name=^$TEST_NAME$" ;;
    volume=bittery) arg="volume=$TEST_NAME" ;;
    bittery) arg="$TEST_NAME" ;;
    bittery:/data) arg="$TEST_NAME:/data" ;;
    192.168.1.20:3000:3000) arg=127.0.0.1:57235:3000 ;;
    ghcr.io/bittery-org/bittery:0.7.1) arg="$TEST_IMAGE" ;;
  esac
  args+=("$arg")
done
if [[ "$1" == run ]]; then
  [[ " ${args[*]} " == *" --publish 127.0.0.1:57235:3000 "* ]]
fi
exec "$REAL_DOCKER" "${args[@]}"
STUB
cat > "$place/curl" <<'STUB'
#!/usr/bin/env bash
case "${!#}" in
  https://github.com/bittery-org/bittery/releases/latest)
    echo https://github.com/bittery-org/bittery/releases/tag/v0.7.1 ;;
  https://192.168.1.20:3000/healthz)
    exec "$REAL_CURL" -q --connect-to 192.168.1.20:3000:127.0.0.1:57235 "$@" ;;
  *) exit 1 ;;
esac
STUB
chmod +x "$place"/{ip,docker,curl}

# The terminal recording includes the door secret. Never send it to the job log.
terminal=$(PATH="$place:$PATH" timeout 420 script --quiet --return \
  --command 'cat deploy/install.sh | bash' /dev/null </dev/null | tr -d '\r')
[[ "$(docker inspect --format '{{.State.Health.Status}}' "$TEST_NAME")" == healthy ]]
[[ "$(docker inspect --format '{{range .Mounts}}{{.Name}}:{{.Destination}}{{end}}' "$TEST_NAME")" == "$TEST_NAME:/data" ]]
expected=$(docker exec "$TEST_NAME" sh -c 'exec bittery address 2>&1')
[[ "$expected" == *'Scan in Bittery.'* && "$terminal" == *"$expected"* ]]
[[ "$(docker logs "$TEST_NAME" 2>&1)" != *'/open#'* ]]
id=$(docker container inspect --format '{{.Id}}' "$TEST_NAME")
checked=$(PATH="$place:$PATH" timeout 60 script --quiet --return \
  --command 'cat deploy/install.sh | bash -s -- --check' /dev/null </dev/null | tr -d '\r')
[[ "$checked" == *"$expected"* && "$(docker container inspect --format '{{.Id}}' "$TEST_NAME")" == "$id" ]]
# Recreate the container as in the update guide, keeping only the volume.
marker=$(docker volume inspect --format '{{index .Labels "org.bittery.install"}}' "$TEST_NAME")
[[ "$marker" =~ ^[0-9a-f]{32}$ ]]
docker stop "$id" >/dev/null
docker rm "$id" >/dev/null
docker run -d --name "$TEST_NAME" --label "org.bittery.install=$marker" \
  -p 127.0.0.1:57235:3000 -v "$TEST_NAME:/data" \
  -e BITTERY_HTTPS_URL=https://192.168.1.20:3000 "$TEST_IMAGE" >/dev/null
updated=$(PATH="$place:$PATH" timeout 420 script --quiet --return \
  --command 'cat deploy/install.sh | bash -s -- --check --host 192.168.1.20' /dev/null </dev/null | tr -d '\r')
[[ "$updated" == *"$expected"* ]]
address="${expected##*$'\n'}"
[[ "$address" == https://192.168.1.20:3000/open#* && "$address" =~ \?pin=[0-9a-f]{64}$ ]]
[[ "$(docker logs "$TEST_NAME" 2>&1)" != *'/open#'* ]]
echo "The installer showed the Server's pairing link and QR code in the terminal."
