#!/usr/bin/env bash
# curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash
set +ax
set -euo pipefail
umask 077
export LC_ALL=C
unset CDPATH

log() { printf '[bittery] %s\n' "$1"; }
fail() { log "$1" >&2; exit 1; }

# Environment settings for another installation must not select a release or a database here.
unset DOMAIN DATABASE_URL BITTERY_RELEASE INSTALL_DIR JWT_SECRET DB_PASSWORD STORAGE_SECRET DOOR_KEY
unset BITTERY_DOOR_KEY BITTERY_TLS_SPKI_SHA256 output address
unset COMPOSE_FILE COMPOSE_ENV_FILES COMPOSE_DISABLE_ENV_FILE COMPOSE_PROJECT_NAME COMPOSE_PROFILES
DOMAIN=""
DATABASE_URL=""
INSTALL_DIR=""
BITTERY_RELEASE=""
LAN_IP=""

usage() {
  cat <<'HELP'
Usage: install.sh [--host IP] [--release VERSION]
       install.sh --domain DOMAIN [--install-dir DIR] [--database-url URL] [--release VERSION]

By default, start one container on this Linux server's private network.
  --host IP            Choose a private IPv4 address on this computer for HTTPS on port 3000
  --release VERSION    An exact release (X.Y.Z), otherwise the newest stable release

For a public domain, use Docker Compose and Caddy on ports 80 and 443 instead.
  --domain DOMAIN      Your domain name (e.g. bittery.example.com)
  --install-dir DIR    New directory for Compose (default: ~/bittery)
  --database-url URL   External PostgreSQL connection string instead of the bundled database
HELP
}

options() {
  local seen=""
  while [[ $# -gt 0 ]]; do
    case $1 in
      -h|--help) usage; exit 0 ;;
      --domain|--database-url|--install-dir|--release|--host)
        [[ -n "${2:-}" && "$2" != --* && ! "$2" =~ [[:cntrl:]] ]] || fail "Supply a value for $1."
        [[ "$seen" != *" $1 "* ]] || fail "Specify $1 only once."
        seen+=" $1 "
        ;;
      *) fail "Unknown option. See --help." ;;
    esac
    case $1 in
      --domain) DOMAIN="$2" ;;
      --database-url) DATABASE_URL="$2" ;;
      --install-dir) INSTALL_DIR="$2" ;;
      --release) BITTERY_RELEASE="$2" ;;
      --host) LAN_IP="$2" ;;
    esac
    shift 2
  done
  if [[ -z "$DOMAIN" ]]; then
    [[ -z "$DATABASE_URL$INSTALL_DIR" ]] || fail "--database-url and --install-dir require --domain."
  else
    [[ -z "$LAN_IP" ]] || fail "Choose either --host or --domain."
  fi
}

release() {
  local latest="https://github.com/bittery-org/bittery/releases" tag
  if [[ -z "$BITTERY_RELEASE" ]]; then
    tag=$(curl -q -fsSLI --proto '=https' -o /dev/null -w '%{url_effective}' "$latest/latest") ||
      fail "Could not look up the newest release. Specify --release X.Y.Z."
    [[ "$tag" == "$latest/tag/v"* ]] || fail "No stable release found. Specify --release X.Y.Z."
    BITTERY_RELEASE="${tag#"$latest/tag/"}"
  fi
  BITTERY_RELEASE="${BITTERY_RELEASE#v}"
  [[ "$BITTERY_RELEASE" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] ||
    fail "Name an exact release with --release X.Y.Z."
  log "Release: $BITTERY_RELEASE"
}

private_ipv4() {
  local octet='(0|[1-9][0-9]?|1[0-9]{2}|2[0-4][0-9]|25[0-5])'
  local private="^(10\.$octet|172\.(1[6-9]|2[0-9]|3[01])|192\.168)\.$octet\.$octet$"
  [[ "$1" =~ $private ]]
}

choose_host() {
  local addresses interface family cidr ip candidate="" count=0
  addresses=$(ip -o -4 addr show up scope global) ||
    fail "Install iproute2 and run this command on the Linux computer that runs Docker."
  while read -r _ interface family cidr _; do
    [[ "$family" == inet ]] || continue
    case "$interface" in lo|docker*|veth*|podman*|cni*|virbr*) continue ;; esac
    [[ ! "$interface" =~ ^br-[0-9a-f]{12}$ ]] || continue
    ip="${cidr%/*}"
    private_ipv4 "$ip" || continue
    [[ -z "$LAN_IP" || "$ip" == "$LAN_IP" ]] || continue
    # Count other networks too, but never guess that a tunnel or an unfamiliar interface is the LAN.
    count=$((count + 1))
    if [[ -n "$LAN_IP" || "$interface" =~ ^(eth[0-9]|en|wl)[a-z0-9._-]*$ ]]; then
      candidate="$ip"
    fi
  done <<< "$addresses"
  if [[ $count -ne 1 || -z "$candidate" ]]; then
    fail "Choose this computer's private IPv4 address from 'ip -4 addr'. Add --host 192.168.1.20 (with your address) or pipe to bash -s -- --host 192.168.1.20."
  fi
  LAN_IP="$candidate"
}

wait_for_health() {
  local state attempt
  for ((attempt=0; attempt<180; attempt++)); do
    state=$(docker inspect --format '{{.State.Status}} {{.State.Health.Status}}' "$1") || return 1
    case "$state" in
      'running healthy') return 0 ;;
      'running starting') sleep 2 ;;
      *) return 1 ;;
    esac
  done
  return 1
}

show_pairing() {
  local id="$1" origin="$2" output address pin encoded i status
  # The QR goes to stderr, the link to stdout. Keep them together and private until both are ready.
  output=$(docker exec "$id" sh -c 'exec bittery address 2>&1' 2>/dev/null) ||
    fail "Could not read the pairing code from Bittery."
  address="${output##*$'\n'}"
  [[ "$output" == *$'\033[30;47m'* && "$address" == "$origin/open#"* &&
     "${address#*#}" =~ ^([2-9a-hjkmnp-z]{4}-){4}[2-9a-hjkmnp-z]{4}\?pin=[0-9a-f]{64}$ ]] ||
    fail "Bittery did not return a pairing code for $origin."
  # Trust the key from the container, never a key learned from the network. Send no secret to the probe.
  pin="${address##*=}"
  encoded=$(for ((i=0; i<64; i+=2)); do printf '%b' "\\x${pin:i:2}"; done | base64)
  status=$(curl -q --noproxy '*' --insecure --pinnedpubkey "sha256//$encoded" --max-time 10 \
    -fsS -o /dev/null -w '%{http_code}' "$origin/healthz") && [[ "$status" == 200 ]] ||
    fail "Could not verify the Server key and health at $origin."
  log "Bittery is running! Create the first account in Desktop to become the administrator."
  if [[ -t 1 ]]; then
    printf '%s\n' "$output"
  fi
  log "To see the link and QR code in a trusted terminal, run docker exec bittery bittery address"
}

one_container() {
  local existing image marker owner id
  choose_host
  release
  [[ ! "$BITTERY_RELEASE" =~ ^0\.([0-5]\.|6\.0$) ]] || fail "One container requires a release newer than 0.6.0."
  image="ghcr.io/bittery-org/bittery:$BITTERY_RELEASE"

  existing=$(docker container ls --all --filter 'name=^/bittery$' --format '{{.Names}}') ||
    fail "Could not check existing containers."
  [[ -z "$existing" ]] || fail "A container named bittery already exists. Nothing was changed."
  existing=$(docker volume ls --filter 'name=^bittery$' --format '{{.Name}}') ||
    fail "Could not check existing volumes."
  [[ -z "$existing" ]] || fail "The bittery volume already exists. Keep it safe and follow the update guide."

  log "Publishing HTTPS on $LAN_IP:3000. Keep this port on your private network."
  docker pull "$image" || fail "Could not load $image. Check the release and your Docker setup."
  # Docker silently reuses a volume created between the check and creation. Only mount our own.
  marker=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
  [[ "$marker" =~ ^[0-9a-f]{32}$ ]] || fail "Could not make a volume label."
  docker volume create --driver local --label "org.bittery.install=$marker" bittery >/dev/null ||
    fail "Could not create the bittery volume."
  owner=$(docker volume inspect --format '{{index .Labels "org.bittery.install"}}' bittery) ||
    fail "Could not check the new volume."
  [[ "$owner" == "$marker" ]] || fail "Another installation owns the bittery volume."

  log "Starting Bittery..."
  id=$(docker run --detach --name bittery --restart unless-stopped --log-driver local \
    --publish "$LAN_IP:3000:3000" --volume bittery:/data --env "BITTERY_HTTPS_URL=https://$LAN_IP:3000" \
    --pull=never "$image") || fail "Could not start Bittery. Check port 3000 and docker ps -a. The bittery volume was kept."
  [[ "$id" =~ ^[0-9a-f]{64}$ ]] || fail "Docker returned no container ID."
  wait_for_health "$id" || fail "Bittery is not healthy. Check docker logs bittery in a private terminal."
  show_pairing "$id" "https://$LAN_IP:3000"
}

# Docker Compose is an explicit choice for a domain and browser-trusted HTTPS.
compose_settings() {
  command -v openssl >/dev/null || fail "Docker Compose setup needs OpenSSL."
  docker compose version &>/dev/null || fail "Install Docker Compose v2 first."
  # A domain pasted from the browser may have a scheme and a path.
  read -r DOMAIN <<< "$(tr '[:upper:]' '[:lower:]' <<< "$DOMAIN")"
  DOMAIN="${DOMAIN#https://}"
  DOMAIN="${DOMAIN#http://}"
  DOMAIN="${DOMAIN%%/*}"
  local label='[a-z0-9]([a-z0-9-]*[a-z0-9])?'
  local domain_pattern="^($label\\.)+[a-z][a-z0-9-]*[a-z0-9]$"
  [[ "$DOMAIN" =~ $domain_pattern && "$DOMAIN" != *.localhost ]] ||
    fail "That is no domain. Use bittery.example.com, without a port."
  [[ "$DATABASE_URL" != *"'"* && "$DATABASE_URL" != *\\* ]] || fail "URL-encode quotes and backslashes in --database-url."
  INSTALL_DIR="${INSTALL_DIR:-$HOME/bittery}"
  if [[ -e "$INSTALL_DIR" || -L "$INSTALL_DIR" ]]; then
    fail "The directory already exists, so nothing was changed. Use a new directory. For an existing installation, use ./bittery update VERSION or ./bittery address there."
  fi
  release
}

generate_secrets() {
  JWT_SECRET=$(openssl rand -hex 32)
  DB_PASSWORD=$(openssl rand -hex 16)
  STORAGE_SECRET=$(openssl rand -hex 32)
  # Twenty characters that nobody confuses, about 99 bits. The input has an end, because `tr` would read
  # on for ever where a broken pipe is ignored.
  DOOR_KEY=$(head -c 4096 /dev/urandom | LC_ALL=C tr -dc '23456789abcdefghjkmnpqrstuvwxyz' | head -c 20 || true)
  if [[ ${#DOOR_KEY} -ne 20 ]]; then
    fail "The secret part of the address could not be made"
  fi
  DOOR_KEY=$(sed 's/..../&-/g; s/-$//' <<< "$DOOR_KEY")
  log "Generated secrets"
}

# ── Download and configure ─────────────────────────────────

setup_files() {
  log "Setting up installation directory: $INSTALL_DIR"
  mkdir -- "$INSTALL_DIR" || fail "Could not create a new installation directory."
  cd -- "$INSTALL_DIR"
  INSTALL_DIR=$(pwd -P)

  log "Downloading configuration files..."
  local release_source="https://raw.githubusercontent.com/bittery-org/bittery/v${BITTERY_RELEASE}"
  local name project
  # The same directory name elsewhere must not attach to this project's containers or volumes.
  project=$(openssl rand -hex 12)
  for name in docker-compose.yml Caddyfile bittery; do
    curl -q -fsSL --proto '=https' "${release_source}/deploy/docker/${name}" -o "${INSTALL_DIR}/${name}" ||
      fail "${name} of release ${BITTERY_RELEASE} could not be downloaded. Nothing was started."
  done
  chmod +x "${INSTALL_DIR}/bittery"

  COMPOSE_PROFILES=""
  if [[ -z "$DATABASE_URL" ]]; then
    COMPOSE_PROFILES="builtin-db"
  fi

  # Only a complete .env gets its name, because it says that Bittery is installed here.
  log "Writing configuration..."
  local settings="${INSTALL_DIR}/.env.new"
  cat > "$settings" <<EOF
# Bittery configuration — generated by installer
COMPOSE_PROJECT_NAME=bittery-${project}
DOMAIN=${DOMAIN}
BITTERY_RELEASE=${BITTERY_RELEASE}
JWT_SECRET=${JWT_SECRET}
# The secret part of the address. Show the whole address with: ./bittery address
BITTERY_DOOR_KEY=${DOOR_KEY}
# Which optional services run. Add ",storage" for file storage.
COMPOSE_PROFILES=${COMPOSE_PROFILES}
# Optional hardening
# CORS_ORIGIN must be a comma-separated list of bare origins.
# TRUST_PROXY_MODE is forwarded, which fits the included Caddy. It can also be none or cloudflare.
# BITTERY_ALLOW_INSECURE_HTTP defaults to false; enabling it still requires confirmation per client account.
# Optional file storage. Remove the "# " in front of the variables, add ",storage" to COMPOSE_PROFILES,
# then start it with: docker compose up -d
# BITTERY_STORAGE_ENDPOINT=https://${DOMAIN}
# BITTERY_STORAGE_BUCKET=bittery-storage
# BITTERY_STORAGE_ACCESS_KEY_ID=bittery
# BITTERY_STORAGE_SECRET_ACCESS_KEY=${STORAGE_SECRET}
# BITTERY_STORAGE_CDN_URL=https://${DOMAIN}/cdn
# Optional email, with the SMTP values of any provider. Recovering an account with a code needs it.
# SMTP_HOST=smtp.example.com
# SMTP_USERNAME=
# SMTP_PASSWORD=''
# MAIL_FROM="Bittery <bittery@example.com>"
EOF

  if [[ -n "$DATABASE_URL" ]]; then
    # The quotes keep a $ in the password.
    printf "DATABASE_URL='%s'\n" "$DATABASE_URL" >> "$settings"
  else
    echo "DB_PASSWORD=${DB_PASSWORD}" >> "$settings"
  fi
  mv "$settings" "${INSTALL_DIR}/.env"
}

compose() {
  compose_settings
  generate_secrets
  setup_files

  log "Pulling Docker images..."
  docker compose pull || fail "The images could not be loaded. Once the cause is gone:
  cd $(printf '%q' "$INSTALL_DIR")
  docker compose up -d && ./bittery check"
  log "Starting Bittery..."
  docker compose up -d || fail "Could not start Bittery in ${INSTALL_DIR}. Check docker compose ps."
  ./bittery check-new || fail "Bittery is installed in ${INSTALL_DIR}, but it does not work yet. See above what is missing."

  log "Bittery is running! The first person becomes the administrator."
  if [[ -t 1 ]]; then
    log "Open the whole address. Keep the last part secret."
    ./bittery address
  fi
  log "Install dir: ${INSTALL_DIR}"
  log "Run ./bittery address there to see the address in a trusted terminal."
  log "Use ./bittery check, ./bittery backup or ./bittery update VERSION to manage this installation."
}

main() {
  local endpoint
  options "$@"
  command -v docker >/dev/null || fail "Install Docker first."
  command -v curl >/dev/null || fail "Install curl first."
  endpoint=$(docker context inspect --format '{{.Endpoints.docker.Host}}') || fail "Could not check the Docker context."
  [[ "$endpoint" == unix://* && "${DOCKER_HOST:-$endpoint}" == unix://* ]] ||
    fail "Run the installer on the computer running Docker with a local Docker context."
  if [[ -n "$DOMAIN" ]]; then compose; else one_container; fi
}

# With curl … | bash, stdin is the installer itself. Nothing may read ahead or ask a question.
{ main "$@" </dev/null; }
