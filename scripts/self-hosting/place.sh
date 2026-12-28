# shellcheck shell=bash
# A place for one installation, for try.sh and start.sh. It has names and ports of its own, and nothing is left
# at the end.

unset CDPATH
for name in COMPOSE_FILE COMPOSE_ENV_FILES COMPOSE_DISABLE_ENV_FILE COMPOSE_PROJECT_NAME COMPOSE_PROFILES; do
  if [[ -n "${!name+x}" ]]; then
    echo "Run unset $name before the isolated Compose test." >&2
    exit 1
  fi
done
unset DOMAIN BITTERY_RELEASE DATABASE_URL DB_PASSWORD JWT_SECRET BITTERY_DOOR_KEY BITTERY_TLS_SPKI_SHA256
unset BITTERY_ALLOW_INSECURE_HTTP TRUST_PROXY_MODE CORS_ORIGIN SHARE_LINK_DAILY_LIMIT
unset "${!RATE_LIMIT_@}" "${!BITTERY_STORAGE_@}" "${!SMTP_@}" MAIL_FROM
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPOSITORY="$(cd "${here}/../.." && pwd)"
export REPOSITORY
place="$(mktemp -d "${TMPDIR:-/tmp}/bittery-try-XXXXXXXXXXXX")"
place="$(cd "$place" && pwd -P)"
project="$(basename "$place" | tr '[:upper:]' '[:lower:]')"
replacement="${project}-replacement"
export HTTP_PORT=18080 HTTPS_PORT=18443 REAL_CURL REAL_DOCKER NO_PULL=""
REAL_CURL="$(command -v curl)"
REAL_DOCKER="$(command -v docker)"
IMAGES=()

leave() {
  local status=$? isolated
  set +e
  for isolated in "$project" "$replacement"; do
    [[ -d "$place/$isolated" && -f "$place/cleanup.env" ]] || continue
    # Broken off between its creation and its start, a container stays and holds the volume.
    "$REAL_DOCKER" ps -aq --filter "volume=${isolated}_storage_data" | xargs "$REAL_DOCKER" rm -fv &>/dev/null
    "$REAL_DOCKER" compose --project-name "$isolated" --project-directory "$place/$isolated" \
      --env-file "$place/cleanup.env" --file "$REPOSITORY/deploy/docker/docker-compose.yml" \
      --profile '*' down --volumes --remove-orphans --timeout 1 &>/dev/null
  done
  [[ ${#IMAGES[@]} -eq 0 ]] || docker image rm "${IMAGES[@]}" &>/dev/null
  rm -rf "$place"
  [[ $status -eq 0 ]] && echo "Everything works." || echo "Failed: ${step:-the start}" >&2
  exit "$status"
}
trap leave EXIT

mkdir "$place/bin" "$place/$project"
# Downloads come from this checkout, and a knock goes to the port of this try.
cat > "$place/bin/curl" <<'STUB'
#!/usr/bin/env bash
url="" out="" args=("$@")
while [[ $# -gt 0 ]]; do case "$1" in -o) out="$2"; shift ;; http*) url="$1" ;; esac; shift; done
if [[ "$url" == *raw.githubusercontent.com* ]]; then cat "$REPOSITORY/deploy/docker/$(basename "$url")" > "$out"; exit; fi
exec "$REAL_CURL" --connect-to "::127.0.0.1:${HTTPS_PORT}" "${args[@]}"
STUB
# The images are only here.
cat > "$place/bin/docker" <<'STUB'
#!/usr/bin/env bash
if [[ " $* " == *" pull "* ]]; then [[ -z "$NO_PULL" ]]; exit; fi
# Breaks ./bittery off once, a moment after this call has begun.
if [[ -n "${BREAK_AT:-}" && "$*" == *"$BREAK_AT"* ]] && mkdir "$BROKEN" 2>/dev/null; then
  if [[ "$BREAK_WITH" == HALF ]]; then head -n 60 | "$REAL_DOCKER" "$@"; exit 137; fi
  whom="$SCRIPT"
  [[ "$BREAK_WITH" == TERM ]] || whom="-$SCRIPT"
  # The signal is for ./bittery and for Docker. This waits for both, so that it always comes during this call.
  trap : INT HUP
  (sleep 0.3; kill -s "$BREAK_WITH" -- "$whom") &>/dev/null &
  "$REAL_DOCKER" "$@"
  code=$?
  # A signal ends the first one early.
  wait $!
  wait $!
  exit "$code"
fi
exec "$REAL_DOCKER" "$@"
STUB
chmod +x "$place"/bin/*
export PATH="$place/bin:$PATH"

# The files as people get them, for the release $1. Only the ports are others.
prepare() {
  cd "$place/$project" || exit 1
  cp "$REPOSITORY"/deploy/docker/{docker-compose.yml,Caddyfile,bittery} .
  cat > docker-compose.override.yml <<OVERRIDE
services:
  caddy:
    ports: !override ["127.0.0.1:${HTTP_PORT}:80", "127.0.0.1:${HTTPS_PORT}:443"]
OVERRIDE
  # A name that Caddy makes a certificate for by itself.
  cat > .env <<SETTINGS
DOMAIN=bittery.localhost
BITTERY_RELEASE=$1
JWT_SECRET=invented-for-this-test-and-long-enough
BITTERY_DOOR_KEY=test-test-test-test-test
COMPOSE_PROFILES=builtin-db,storage
DB_PASSWORD=invented
BITTERY_STORAGE_ENDPOINT=https://bittery.localhost
BITTERY_STORAGE_BUCKET=bittery-storage
BITTERY_STORAGE_ACCESS_KEY_ID=bittery
BITTERY_STORAGE_SECRET_ACCESS_KEY=invented-secret
SETTINGS
  # A failed restore can leave the project directory without its .env or Compose file.
  cp .env "$place/cleanup.env"
}
