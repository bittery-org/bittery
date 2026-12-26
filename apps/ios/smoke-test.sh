#!/bin/sh
# The smoke test of the published build, on a simulator where nobody is signed in to it.
#
# Needs an Account on a Server that the simulator reaches:
#   BITTERY_SERVER=http://localhost:3000/open#... BITTERY_EMAIL=... BITTERY_PASSWORD=... BITTERY_SECRET_KEY=... \
#     apps/ios/smoke-test.sh [-destination 'platform=iOS Simulator,name=iPhone 17']
# Only for an Account that was made for testing: Xcode writes what the test types into its results.
set -eu
cd "$(dirname "$0")"

./prepare.sh --release
# Xcode hands on what begins with TEST_RUNNER_.
export TEST_RUNNER_BITTERY_SERVER="$BITTERY_SERVER" TEST_RUNNER_BITTERY_EMAIL="$BITTERY_EMAIL"
export TEST_RUNNER_BITTERY_PASSWORD="$BITTERY_PASSWORD" TEST_RUNNER_BITTERY_SECRET_KEY="$BITTERY_SECRET_KEY"
[ $# -gt 0 ] || set -- -destination 'platform=iOS Simulator,name=iPhone 17'
exec xcodebuild test -project Bittery.xcodeproj -scheme Smoke -derivedDataPath Derived -quiet "$@"
