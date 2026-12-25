#!/bin/sh
# The smoke test of the published build on the emulator or phone that is connected, in English.
#
# Needs an Account on a Server that the phone reaches, for example with `adb reverse`:
#   BITTERY_SERVER=http://localhost:3000/open#... BITTERY_EMAIL=... BITTERY_PASSWORD=... BITTERY_SECRET_KEY=... \
#     apps/android/scripts/smoke-test.sh
# Only for an Account that was made for testing: Gradle sees these values.
set -eu
cd "$(dirname "$0")/.."

# Without a key for releases, the one of the developer is good enough here.
if [ -z "${BITTERY_ANDROID_KEYSTORE:-}" ]; then
	export BITTERY_ANDROID_KEYSTORE="$HOME/.android/debug.keystore" BITTERY_ANDROID_KEYSTORE_PASSWORD=android
	export BITTERY_ANDROID_KEY_ALIAS=androiddebugkey BITTERY_ANDROID_KEY_PASSWORD=android
fi
argument=-Pandroid.testInstrumentationRunnerArguments
exec ./gradlew :app:connectedReleaseAndroidTest -PtestBuildType=release "-Pabis=${BITTERY_ABI:-arm64-v8a}" \
	"$argument.class=com.bittery.mobile.SmokeTest" "$argument.server=$BITTERY_SERVER" "$argument.email=$BITTERY_EMAIL" \
	"$argument.password=$BITTERY_PASSWORD" "$argument.secretKey=$BITTERY_SECRET_KEY"
