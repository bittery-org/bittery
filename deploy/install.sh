#!/usr/bin/env bash
set -euo pipefail
# The files here hold secrets, so they are for their owner alone.
umask 077

# Bittery Self-Hosted Installer
# Usage:
#   Interactive:  curl -fsSL https://raw.githubusercontent.com/bittery-org/bittery/main/deploy/install.sh | bash
#   Non-interactive: bash install.sh --domain bittery.example.com --release 0.5.0 --install-dir /opt/bittery

REPO_BASE_URL="https://raw.githubusercontent.com/bittery-org/bittery"
DEFAULT_INSTALL_DIR="$HOME/bittery"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

log()   { echo -e "${GREEN}[bittery]${NC} $1"; }
warn()  { echo -e "${YELLOW}[bittery]${NC} $1"; }
error() { echo -e "${RED}[bittery]${NC} $1" >&2; }

# Parse arguments
DOMAIN=""
DATABASE_URL=""
INSTALL_DIR=""
BITTERY_RELEASE=""
USE_BUILTIN_DB=true

while [[ $# -gt 0 ]]; do
  case $1 in
    --domain)       DOMAIN="$2"; shift 2 ;;
    --database-url) DATABASE_URL="$2"; USE_BUILTIN_DB=false; shift 2 ;;
    --install-dir)  INSTALL_DIR="$2"; shift 2 ;;
    --release)      BITTERY_RELEASE="${2#v}"; shift 2 ;;
    -h|--help)
      echo "Bittery Self-Hosted Installer"
      echo ""
      echo "Usage: install.sh [OPTIONS]"
      echo ""
      echo "Options:"
      echo "  --domain DOMAIN        Your domain name (e.g. bittery.example.com)"
      echo "  --database-url URL     External PostgreSQL connection string"
      echo "  --install-dir DIR      Installation directory (default: ~/bittery)"
      echo "  --release VERSION      Exact Bittery release shared by server and web"
      echo "  -h, --help             Show this help"
      exit 0
      ;;
    *) error "Unknown option: $1"; exit 1 ;;
  esac
done

# ── Prerequisites ──────────────────────────────────────────

check_prerequisites() {
  log "Checking prerequisites..."

  if ! command -v docker &>/dev/null; then
    error "Docker is not installed. Please install Docker first:"
    error "  https://docs.docker.com/engine/install/"
    exit 1
  fi

  if ! docker compose version &>/dev/null; then
    error "Docker Compose v2 is not installed."
    error "It should be included with Docker Desktop, or install the plugin:"
    error "  https://docs.docker.com/compose/install/"
    exit 1
  fi

  if ! command -v openssl &>/dev/null; then
    error "openssl is not installed. Please install it first."
    exit 1
  fi

  # Check if ports 80/443 are available
  for port in 80 443; do
    if ss -tlnp 2>/dev/null | grep -q ":${port} " || \
       lsof -nP -iTCP:"${port}" -sTCP:LISTEN &>/dev/null; then
      warn "Port ${port} appears to be in use. Caddy needs ports 80 and 443."
    fi
  done

  log "Prerequisites OK"
}

# ── Interactive prompts ────────────────────────────────────

prompt_config() {
  echo ""
  echo -e "${BLUE}╔══════════════════════════════════════╗${NC}"
  echo -e "${BLUE}║     Bittery Self-Hosted Installer    ║${NC}"
  echo -e "${BLUE}╚══════════════════════════════════════╝${NC}"
  echo ""

  # Domain
  if [[ -z "$DOMAIN" ]]; then
    read -rp "Enter your domain (e.g. bittery.example.com): " DOMAIN
    if [[ -z "$DOMAIN" ]]; then
      error "Domain is required"
      exit 1
    fi
  fi
  log "Domain: $DOMAIN"

  if [[ -z "$BITTERY_RELEASE" ]]; then
    read -rp "Enter the Bittery release to install (for example, 0.5.0): " BITTERY_RELEASE
    BITTERY_RELEASE="${BITTERY_RELEASE#v}"
  fi
  if [[ ! "$BITTERY_RELEASE" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    error "An exact stable release in X.Y.Z form is required"
    exit 1
  fi

  # Database
  if [[ -z "$DATABASE_URL" ]]; then
    echo ""
    echo "Database options:"
    echo "  1) Built-in PostgreSQL (recommended for most setups)"
    echo "  2) External PostgreSQL (bring your own)"
    read -rp "Choose [1]: " db_choice || true
    db_choice=${db_choice:-1}

    if [[ "$db_choice" == "2" ]]; then
      read -rp "Enter PostgreSQL connection string: " DATABASE_URL
      if [[ -z "$DATABASE_URL" ]]; then
        error "Database URL is required for external database"
        exit 1
      fi
      USE_BUILTIN_DB=false
    fi
  fi

  # Install directory
  if [[ -z "$INSTALL_DIR" ]]; then
    read -rp "Install directory [${DEFAULT_INSTALL_DIR}]: " INSTALL_DIR
    INSTALL_DIR=${INSTALL_DIR:-$DEFAULT_INSTALL_DIR}
  fi

  # New secrets would no longer fit the database that is there.
  if [[ -e "${INSTALL_DIR}/.env" ]]; then
    error "Bittery is already installed in ${INSTALL_DIR}, so nothing was changed."
    error "Go there and use ./bittery update VERSION for another release, or ./bittery address for your address."
    exit 1
  fi
}

# ── Generate secrets ───────────────────────────────────────

generate_secrets() {
  JWT_SECRET=$(openssl rand -hex 32)
  DB_PASSWORD=$(openssl rand -hex 16)
  STORAGE_SECRET=$(openssl rand -hex 32)
  # Twenty characters that nobody confuses, about 99 bits. The input has an end, because `tr` would read
  # on for ever where a broken pipe is ignored.
  DOOR_KEY=$(head -c 4096 /dev/urandom | LC_ALL=C tr -dc '23456789abcdefghjkmnpqrstuvwxyz' | head -c 20 || true)
  if [[ ${#DOOR_KEY} -ne 20 ]]; then
    error "The secret part of the address could not be made"
    exit 1
  fi
  DOOR_KEY=$(sed 's/..../&-/g; s/-$//' <<< "$DOOR_KEY")
  log "Generated secrets"
}

# ── Download and configure ─────────────────────────────────

setup_files() {
  log "Setting up installation directory: $INSTALL_DIR"
  mkdir -p "$INSTALL_DIR"

  log "Downloading configuration files..."
  local release_source="${REPO_BASE_URL}/v${BITTERY_RELEASE}"
  curl -fsSL "${release_source}/deploy/docker/docker-compose.yml" -o "${INSTALL_DIR}/docker-compose.yml"
  curl -fsSL "${release_source}/deploy/docker/Caddyfile" -o "${INSTALL_DIR}/Caddyfile"
  curl -fsSL "${release_source}/deploy/docker/bittery" -o "${INSTALL_DIR}/bittery"
  chmod +x "${INSTALL_DIR}/bittery"

  COMPOSE_PROFILES="cache"
  if [[ "$USE_BUILTIN_DB" == true ]]; then
    COMPOSE_PROFILES="cache,builtin-db"
  fi

  # Write .env
  log "Writing configuration..."
  touch "${INSTALL_DIR}/.env"
  chmod 600 "${INSTALL_DIR}/.env"
  cat > "${INSTALL_DIR}/.env" <<EOF
# Bittery configuration — generated by installer
DOMAIN=${DOMAIN}
BITTERY_RELEASE=${BITTERY_RELEASE}
REDIS_URL=redis://valkey:6379
JWT_SECRET=${JWT_SECRET}
# The secret part of the address. Show the whole address with: ./bittery address
BITTERY_DOOR_KEY=${DOOR_KEY}
# Which optional services run. Add ",storage" for file storage.
COMPOSE_PROFILES=${COMPOSE_PROFILES}
DB_PASSWORD=${DB_PASSWORD}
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
    echo "DATABASE_URL=${DATABASE_URL}" >> "${INSTALL_DIR}/.env"
  fi
}

# ── Start services ─────────────────────────────────────────

start_services() {
  cd "$INSTALL_DIR"

  log "Pulling Docker images..."
  docker compose pull

  log "Starting Bittery..."
  docker compose up -d

  # Wait for health
  log "Waiting for services to become healthy..."
  local retries=30
  while [[ $retries -gt 0 ]]; do
    if docker compose ps --format json 2>/dev/null | grep -q '"Health":"healthy"' || \
       docker compose ps 2>/dev/null | grep -q "(healthy)"; then
      break
    fi
    sleep 2
    retries=$((retries - 1))
  done

  if [[ $retries -eq 0 ]]; then
    warn "Services may still be starting. Check with: docker compose ps"
  fi

  log "Knocking like a stranger..."
  ./bittery check-new
}

# ── Summary ────────────────────────────────────────────────

print_summary() {
  echo ""
  echo -e "${GREEN}╔══════════════════════════════════════╗${NC}"
  echo -e "${GREEN}║       Bittery is running! 🎉        ║${NC}"
  echo -e "${GREEN}╚══════════════════════════════════════╝${NC}"
  echo ""
  echo "  Your address. The last part is secret:"
  echo -e "    ${BLUE}$("${INSTALL_DIR}/bittery" address)${NC}"
  echo ""
  echo "  Open it now. The first person becomes the administrator."
  echo ""
  echo "  Install dir: ${INSTALL_DIR}"
  echo ""
  echo "  DNS: Make sure ${DOMAIN} points to this server's IP address."
  echo "  Caddy will automatically provision a TLS certificate."
  echo ""
  echo "  Useful commands:"
  echo "    cd ${INSTALL_DIR}"
  echo "    ./bittery address          # Show the whole address again"
  echo "    ./bittery check            # See whether strangers stay outside"
  echo "    ./bittery update VERSION   # Change server and web to another release"
  echo "    docker compose ps          # Check service status"
  echo "    docker compose logs -f     # View logs"
  echo "    docker compose down        # Stop services"
  echo "    To store files, enable the BITTERY_STORAGE_* lines in .env and add \",storage\" to COMPOSE_PROFILES."
  echo ""
}

# ── Main ───────────────────────────────────────────────────

main() {
  check_prerequisites
  prompt_config
  generate_secrets
  setup_files
  start_services
  print_summary
}

# With `curl … | bash` the input is this script, so the answers have to come from the terminal.
if [[ ! -t 0 ]] && { : </dev/tty; } 2>/dev/null; then
  main </dev/tty
else
  main
fi
