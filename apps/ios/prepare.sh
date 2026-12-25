#!/bin/sh
# Writes everything that the Xcode project takes from the rest of the repository into Generated/. Run it
# before the first build, and again after a change of Core, of a text, of a colour, or when a Swift file
# names a new sign.
#
#     apps/ios/prepare.sh             Core for the simulator, unoptimized
#     apps/ios/prepare.sh --release   Core for the device and the simulator, optimized
#     apps/ios/prepare.sh --resources only texts, colours, signs and fonts
set -eu

app=$(cd "$(dirname "$0")" && pwd)
repository=$(cd "$app/../.." && pwd)
generated="$app/Generated"
mkdir -p "$generated"

node "$repository/scripts/generate-ios-resources.mjs" "$generated/Resources" "$app/Bittery" "$app/Shared" "$app/BitteryAutoFill"
[ "${1:-}" = "--resources" ] && exit

case "${1:-}" in
	--release)
		targets="aarch64-apple-ios aarch64-apple-ios-sim" profile=mobile folder=mobile
		# Rust writes the place of each source file into the library, and whoever gets the app would read the name of
		# whoever built it.
		export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=home --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$repository=bittery"
		;;
	*) targets="aarch64-apple-ios-sim" profile=dev folder=debug ;;
esac

cd "$repository/packages/client-runtime"
# The same as in Config/Project.xcconfig, or the linker warns about each object of Core.
export IPHONEOS_DEPLOYMENT_TARGET=18.0
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
library=libbittery_client_native.a
set --
for target in $targets; do
	cargo rustc --package bittery-client-native --lib --crate-type staticlib --features mobile \
		--target "$target" --profile "$profile"
	set -- "$@" -library "target/$target/$folder/$library" -headers "$work/headers"
	built="target/$target/$folder/$library"
done

cargo run --quiet --package bittery-client-native --features bindgen --bin uniffi-bindgen -- \
	generate "$built" --language swift --no-format --out-dir "$work/bindings"
# Clang looks for this name, and the folder keeps it apart from the modules of others.
mkdir -p "$work/headers/BitteryCoreFFI"
mv "$work/bindings/BitteryCoreFFI.h" "$work/headers/BitteryCoreFFI/"
mv "$work/bindings/BitteryCoreFFI.modulemap" "$work/headers/BitteryCoreFFI/module.modulemap"

rm -rf "$generated/Core" "$generated/BitteryCore.xcframework"
mkdir -p "$generated/Core"
mv "$work/bindings/BitteryCore.swift" "$generated/Core/"
xcodebuild -create-xcframework "$@" -output "$generated/BitteryCore.xcframework" >/dev/null
