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
compose_override=""
for name in COMPOSE_PROJECT_NAME COMPOSE_FILE COMPOSE_ENV_FILES COMPOSE_DISABLE_ENV_FILE COMPOSE_PROFILES \
  DOMAIN BITTERY_RELEASE DATABASE_URL DB_PASSWORD JWT_SECRET BITTERY_DOOR_KEY BITTERY_TLS_SPKI_SHA256 \
  BITTERY_ALLOW_INSECURE_HTTP TRUST_PROXY_MODE CORS_ORIGIN SHARE_LINK_DAILY_LIMIT \
  "${!RATE_LIMIT_@}" "${!BITTERY_STORAGE_@}" "${!SMTP_@}" MAIL_FROM; do
  if [[ -n "${!name+x}" ]]; then compose_override="$name"; break; fi
done
unset DOMAIN DATABASE_URL BITTERY_RELEASE INSTALL_DIR JWT_SECRET DB_PASSWORD STORAGE_SECRET DOOR_KEY
unset BITTERY_DOOR_KEY BITTERY_TLS_SPKI_SHA256 output address
DOMAIN=""
DATABASE_URL=""
INSTALL_DIR=""
BITTERY_RELEASE=""
LAN_IP=""
CHECK_ONLY=false

usage() {
  cat <<'HELP'
Usage: install.sh [--host IP] [--release VERSION]
       install.sh --check [--host IP]
       install.sh --domain DOMAIN [--install-dir DIR] [--database-url URL] [--release VERSION]

By default, start one container on this Linux server's private network.
  --host IP            Choose a private IPv4 address on this computer for HTTPS on port 3000
  --release VERSION    An exact release (X.Y.Z), otherwise the newest stable release
  --check              Repeat pairing verification for a running installation without changing it

For a public domain, use Docker Compose and Caddy on ports 80 and 443 instead.
  --domain DOMAIN      Your domain name (e.g. bittery.example.com)
  --install-dir DIR    New or empty directory for Compose (default: ~/bittery)
  --database-url URL   External PostgreSQL connection string instead of the bundled database
HELP
}

options() {
  local seen=""
  while [[ $# -gt 0 ]]; do
    case $1 in
      -h|--help) usage; exit 0 ;;
      --check)
        [[ "$CHECK_ONLY" == false ]] || fail "Specify --check only once."
        CHECK_ONLY=true
        shift
        continue ;;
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
  if [[ "$CHECK_ONLY" == true ]]; then
    [[ -z "$DOMAIN$DATABASE_URL$INSTALL_DIR$BITTERY_RELEASE" ]] || fail "Only --host can accompany --check."
  elif [[ -z "$DOMAIN" ]]; then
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
    [[ -z "$LAN_IP" || "$ip" == "$LAN_IP" ]] || continue
    # A private address beside a public one may be a hosting provider's internal network.
    count=$((count + 1))
    private_ipv4 "$ip" || continue
    if [[ -n "$LAN_IP" || "$interface" =~ ^(eth[0-9]|en|wl)[a-z0-9._-]*$ ]]; then
      candidate="$ip"
    fi
  done <<< "$addresses"
  if [[ $count -ne 1 || -z "$candidate" ]]; then
    fail "Choose this computer's private IPv4 address from 'ip -4 addr'. Add --host 192.168.1.20 (with your address) or pipe to bash -s -- --host 192.168.1.20. For a public domain, use --domain instead."
  fi
  LAN_IP="$candidate"
}

wait_for_health() {
  local state attempt
  for ((attempt=0; attempt<180; attempt++)); do
    state=$(docker inspect --format '{{.State.Status}} {{if .State.Health}}{{.State.Health.Status}}{{end}}' "$1") || return 1
    case "$state" in
      'running healthy') return 0 ;;
      'running starting') sleep 2 ;;
      created\ *|exited\ *) fail "Bittery is stopped. Check port 3000, run docker start $1, then repeat --check." ;;
      *) return 1 ;;
    esac
  done
  return 1
}

check_pairing() {
  local id="$1" origin="$2" output address pin encoded i status
  wait_for_health "$id" || fail "Bittery is not healthy. Check docker logs bittery in a private terminal."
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
  log "Bittery is running! The HTTPS key matches the container."
  if [[ "$CHECK_ONLY" == false ]]; then
    log "Create the first account in Desktop to become the administrator."
  fi
  if [[ -t 1 ]]; then
    printf '%s\n' "$output"
  fi
  log "To see the link and QR code in a trusted terminal, run docker exec bittery bittery address"
}

one_container() {
  local existing image marker owner id
  choose_host
  if [[ "$CHECK_ONLY" == true ]]; then
    # Never run the address command just because a container has the right name.
    marker=$(docker volume inspect --format '{{index .Labels "org.bittery.install"}}' bittery) ||
      fail "Could not find the bittery installer volume on this Docker host."
    [[ "$marker" =~ ^[0-9a-f]{32}$ ]] || fail "The installer did not create this volume."
    id=$(docker container ls --no-trunc --all --filter 'name=^/bittery$' --filter "label=org.bittery.install=$marker" \
      --filter 'volume=bittery' --format '{{.ID}}')
    [[ "$id" =~ ^[0-9a-f]{64}$ ]] || fail "No Bittery container matches this installation."
    check_pairing "$id" "https://$LAN_IP:3000"
    return
  fi
  release
  [[ ! "$BITTERY_RELEASE" =~ ^0\.([0-5]\.|6\.0$) ]] || fail "One container requires a release newer than 0.6.0."
  image="ghcr.io/bittery-org/bittery:$BITTERY_RELEASE"

  existing=$(docker container ls --all --filter 'name=^/bittery$' --format '{{.Names}}') ||
    fail "Could not check existing containers."
  [[ -z "$existing" ]] || fail "A container named bittery already exists. Nothing was changed. If you used this installer, repeat verification with --check."
  existing=$(docker volume ls --filter 'name=^bittery$' --format '{{.Name}}') ||
    fail "Could not check existing volumes."
  [[ -z "$existing" ]] || fail "The bittery volume already exists. Keep it safe and follow the update guide."

  # Reserve no names when an existing service already needs the port.
  local listeners bind
  listeners=$(ss -H -ltn 'sport = :3000') || fail "Install iproute2 to check port 3000."
  while read -r _ _ _ bind _; do
    case "$bind" in
      "$LAN_IP:3000"|0.0.0.0:3000|'*:3000'|'[::]:3000')
        fail "Port 3000 is already in use. Free the port and repeat the same command." ;;
    esac
  done <<< "$listeners"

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
    --label "org.bittery.install=$marker" \
    --publish "$LAN_IP:3000:3000" --volume bittery:/data --env "BITTERY_HTTPS_URL=https://$LAN_IP:3000" \
    --pull=never "$image") || fail "Could not start Bittery. Check port 3000 and docker ps -a. Keep the volume. If Docker created no container, use the restart command in the Update guide with $image. Otherwise repeat verification with --check --host $LAN_IP."
  [[ "$id" =~ ^[0-9a-f]{64}$ ]] || fail "Docker returned no container ID."
  log "If interrupted, repeat verification with --check --host $LAN_IP. Docker keeps the container and its data."
  check_pairing "$id" "https://$LAN_IP:3000"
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
    [[ -d "$INSTALL_DIR" && ! -L "$INSTALL_DIR" && -O "$INSTALL_DIR" && -r "$INSTALL_DIR" && -w "$INSTALL_DIR" ]] ||
      fail "Choose a new directory or an empty directory you own."
    [[ -z "$(ls -A -- "$INSTALL_DIR")" ]] ||
      fail "The directory is not empty, so nothing was changed. For an existing installation, use ./bittery update VERSION or ./bittery address there."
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

setup_files() (
  log "Setting up installation directory: $INSTALL_DIR"
  # A prepared directory may be writable even if its parent is not.
  local stage parent
  if [[ -d "$INSTALL_DIR" ]]; then
    parent="$INSTALL_DIR"
  else
    parent=$(dirname -- "$INSTALL_DIR")
    mkdir -p -- "$parent"
  fi
  stage=$(mktemp -d "$parent/.bittery-XXXXXXXX")
  trap 'rm -rf -- "$stage"' EXIT

  log "Downloading configuration files..."
  local release_source="https://raw.githubusercontent.com/bittery-org/bittery/v${BITTERY_RELEASE}"
  local name
  for name in docker-compose.yml Caddyfile bittery; do
    curl -q -fsSL --proto '=https' "${release_source}/deploy/docker/${name}" -o "$stage/$name" ||
      fail "${name} of release ${BITTERY_RELEASE} could not be downloaded. Nothing was started."
  done
  chmod +x "$stage/bittery"

  COMPOSE_PROFILES=""
  if [[ -z "$DATABASE_URL" ]]; then
    COMPOSE_PROFILES="builtin-db"
  fi

  log "Writing configuration..."
  local settings="$stage/.env"
  cat > "$settings" <<EOF
# Bittery configuration — generated by installer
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
  check_project "$stage"
  # Pull before publishing any files. A retry goes through all checks again.
  log "Pulling Docker images..."
  docker compose --project-directory "$INSTALL_DIR" --env-file "$settings" \
    --file "$stage/docker-compose.yml" pull ||
    fail "The images could not be loaded. Fix the problem and repeat the installer command."
  # A second installation may have claimed this project during the pull.
  check_project "$stage"
  if [[ "$parent" != "$INSTALL_DIR" ]]; then
    mkdir -- "$INSTALL_DIR" || fail "Could not create a new installation directory."
  fi
  # Never replace a file that appeared during the download.
  ln -- "$stage"/{docker-compose.yml,Caddyfile,bittery,.env} "$INSTALL_DIR/"
)

# Compose uses the destination directory on restore. A project name in .env would
# travel with the backup and could direct that restore at the original database.
check_project() {
  local project containers volumes networks
  project=$(docker compose --project-directory "$INSTALL_DIR" --env-file "$1/.env" \
    --file "$1/docker-compose.yml" config | sed -n 's/^name: *//p' | tr -d "\"'")
  [[ "$project" =~ ^[a-z0-9][a-z0-9_-]*$ ]] || fail "Could not determine the Compose project."
  containers=$(docker container ls --all --quiet --filter "label=com.docker.compose.project=$project")
  volumes=$(docker volume ls --quiet --filter "name=^${project}_(postgres_data|storage_data|caddy_data|caddy_config)$")
  networks=$(docker network ls --quiet --filter "name=^${project}_default$")
  [[ -z "$containers$volumes$networks" ]] ||
    fail "Docker already has resources for $project. Choose another directory name with --install-dir."
}

compose() {
  compose_settings
  generate_secrets
  setup_files
  cd -- "$INSTALL_DIR"
  INSTALL_DIR=$(pwd -P)

  log "Starting Bittery..."
  local started=true
  docker compose --file docker-compose.yml --env-file .env up -d || started=false
  # A partial start can still leave a reachable Server.
  ./bittery check-new || fail "Bittery is installed in ${INSTALL_DIR}, but it does not work yet. Once the checks pass, run ./bittery address there in a trusted terminal."
  [[ "$started" == true ]] || fail "Some services did not start in ${INSTALL_DIR}. Check docker compose ps."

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
  # A later ./bittery command would inherit the same overrides from the caller.
  if [[ -n "$DOMAIN" && -n "$compose_override" ]]; then
    fail "Run unset $compose_override before installing and managing this Compose project."
  fi
  command -v docker >/dev/null || fail "Install Docker first."
  command -v curl >/dev/null || fail "Install curl first."
  endpoint=$(docker context inspect --format '{{.Endpoints.docker.Host}}') || fail "Could not check the Docker context."
  [[ "$endpoint" == unix://* && "${DOCKER_HOST:-$endpoint}" == unix://* ]] ||
    fail "Run the installer on the computer running Docker with a local Docker context."
  if [[ -n "$DOMAIN" ]]; then compose; else one_container; fi
}

# With curl … | bash, stdin is the installer itself. Nothing may read ahead or ask a question.
{ main "$@" </dev/null; }
