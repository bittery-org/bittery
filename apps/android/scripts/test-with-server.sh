#!/bin/sh
# Plays through a whole Account with the real Core and a real Server that nobody has signed up to. The unit tests skip that.
# Needs Postgres (`pnpm db:start`). Arguments go to Gradle.
set -eu
cd "$(dirname "$0")/../../.."

address=http://127.0.0.1:3040
door=devd-evde-vdev-devd-evde
log=$(mktemp)
HOST=127.0.0.1 PORT=3040 WEB_APP_URL="$address" TRUST_PROXY_MODE=none JWT_SECRET=only-for-tests BITTERY_DOOR_KEY="$door" \
	DATABASE_URL=postgres://postgres:password@localhost:5436/bittery_e2e_android BITTERY_DEV_MAIL_OUTBOX="$log.mail" \
	SQLX_OFFLINE=true node apps/web/tests/e2e-launch.mjs >"$log" 2>&1 &
server=$!
finish() {
	code=$?
	kill "$server" 2>/dev/null
	[ "$code" -eq 0 ] || tail -50 "$log"
	rm -f "$log" "$log.mail"
	exit "$code"
}
trap finish EXIT
until curl --silent --fail --output /dev/null "$address/healthz"; do
	kill -0 "$server" 2>/dev/null || exit 1
	sleep 1
done

cd apps/android
BITTERY_TEST_SERVER="$address/open#$door" ./gradlew "$@" :app:testDebugUnitTest --tests '*RealCoreTest'
