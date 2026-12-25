#!/usr/bin/env bash
set -euo pipefail
umask 077

# Starts the images of a release that are on this computer, as somebody does at home, and asks the Server a
# question from outside.
#
#     scripts/self-hosting/start.sh 0.0.0

# shellcheck source=scripts/self-hosting/place.sh
source "$(dirname "$0")/place.sh"
prepare "$1"

if ! docker compose up -d --wait; then
  docker compose ps --all
  docker compose logs --tail 50
  exit 1
fi
./bittery check-new

ask() { curl -fsSk --resolve "bittery.localhost:443:127.0.0.1" "https://bittery.localhost$1" "${@:2}"; }
step="a question with the secret part of the address"
answer="$(ask /api/v1/auth/registration-status -H "Bittery-Door: test-test-test-test-test")"
echo "$answer"
[[ "$answer" == *'"allowPublicSignup"'* ]]
step="the page of the web app"
[[ "$(ask /)" == *"<html"* ]]
