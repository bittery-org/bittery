#!/bin/bash
# Builds the Runtime with the crypto core for the browser: one WASM file and its JavaScript.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if (( $# > 1 )); then
	echo "usage: $0 [output-directory]" >&2
	exit 2
fi
if (( $# == 1 )); then
	mkdir -p -- "$1"
	OUTPUT="$(cd "$1" && pwd)"
fi
cd "$SCRIPT_DIR/../wasm"
OUTPUT="${OUTPUT:-$PWD/generated/wasm-bindgen}"
RUNTIME="$SCRIPT_DIR/../../client-runtime"

WASM_BINDGEN_VERSION="0.2.130"
if ! command -v wasm-bindgen >/dev/null 2>&1 ||
	[[ "$(wasm-bindgen --version)" != "wasm-bindgen ${WASM_BINDGEN_VERSION}" ]]; then
	cargo install wasm-bindgen-cli --version "$WASM_BINDGEN_VERSION" --locked
fi

options=()
# In CI and in the images the lockfiles hold. On the computer of a developer this script brings them up to date.
if [[ -n "${CI:-}" ]]; then
	options+=(--locked)
fi
if [[ "${BITTERY_BINDING_TEST_HARNESS:-0}" == "1" ]]; then
	options+=(--features binding-test-harness)
fi

CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="$("$SCRIPT_DIR/plain-paths.sh")"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS
# macOS ships bash 3.2, where `set -u` rejects expanding an empty array.
cargo build --manifest-path "$RUNTIME/Cargo.toml" --package bittery-client-bindings --lib \
	--release --target wasm32-unknown-unknown ${options[@]+"${options[@]}"}
wasm-bindgen --target web --omit-default-module-path --out-name index --out-dir "$OUTPUT" \
	"${CARGO_TARGET_DIR:-$RUNTIME/target}/wasm32-unknown-unknown/release/bittery_client_bindings.wasm"
node "$SCRIPT_DIR/same-names.mjs" "$OUTPUT"
pnpm exec prettier --write "$OUTPUT"/*.js "$OUTPUT"/*.d.ts >/dev/null

WASM_FILE="$OUTPUT/index_bg.wasm"

# `std::time::SystemTime::now()` compiles for wasm32-unknown-unknown and then
# traps at runtime, taking the whole instance down. The panic message is the
# only trace it leaves, so fail the build if anything reintroduces it.
if grep -qa "time not implemented on this platform" "$WASM_FILE"; then
	echo "error: the wasm build calls std::time::SystemTime::now(), which traps in browsers." >&2
	echo "       Read the clock through js_sys::Date::now() instead." >&2
	exit 1
fi

if grep -qaF "$HOME/" "$WASM_FILE"; then
	echo "error: the wasm build names the folders of whoever built it, see plain-paths.sh." >&2
	exit 1
fi

OPTIMIZED_WASM="$(mktemp "${TMPDIR:-/tmp}/bittery-crypto-wasm.XXXXXX")"
trap 'rm -f "$OPTIMIZED_WASM"' EXIT
pnpm exec wasm-opt -Oz "$WASM_FILE" -o "$OPTIMIZED_WASM"
mv "$OPTIMIZED_WASM" "$WASM_FILE"
trap - EXIT

node ../../../scripts/licenses.mjs wasm wasm32-unknown-unknown > "$OUTPUT/licenses.txt"
