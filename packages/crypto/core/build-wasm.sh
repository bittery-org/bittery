#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if (( $# > 1 )); then
	echo "usage: $0 [wasm-bindgen-output-directory]" >&2
	exit 2
fi
if (( $# == 1 )); then
	mkdir -p -- "$1"
	WASM_BINDINGS_OUTPUT="$(cd "$1" && pwd)"
fi
cd "$SCRIPT_DIR/../wasm"
WASM_BINDINGS_OUTPUT="${WASM_BINDINGS_OUTPUT:-$PWD/generated/wasm-bindgen}"

WASM_BINDGEN_VERSION="0.2.130"
if ! command -v wasm-bindgen >/dev/null 2>&1 ||
	[[ "$(wasm-bindgen --version)" != "wasm-bindgen ${WASM_BINDGEN_VERSION}" ]]; then
	cargo install wasm-bindgen-cli --version "$WASM_BINDGEN_VERSION" --locked
fi

# In CI and in the images the lockfiles hold. On the computer of a developer this script brings them up to date.
locked=()
if [[ -n "${CI:-}" ]]; then
	locked=(--locked)
	cargo metadata --locked --format-version 1 --manifest-path ../core/Cargo.toml >/dev/null
fi

CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="$("$SCRIPT_DIR/plain-paths.sh")"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS

pnpm exec ubrn build web --config ../core/ubrn.config.yaml --release --no-wasm-pack

GENERATED_ENTRYPOINT="$SCRIPT_DIR/../wasm/crate/src/lib.rs"
EXPECTED_ENTRYPOINT="$SCRIPT_DIR/wasm-entrypoint.generated.rs"
COMBINED_ENTRYPOINT="$SCRIPT_DIR/wasm-entrypoint.combined.rs"
GENERATED_PACKAGE_ENTRYPOINT="$SCRIPT_DIR/../wasm/index.ts"
EXPECTED_PACKAGE_ENTRYPOINT="$SCRIPT_DIR/wasm-index.generated.ts"
COMBINED_PACKAGE_ENTRYPOINT="$SCRIPT_DIR/wasm-index.combined.ts"
if [[ "$(cat "$EXPECTED_ENTRYPOINT")" != "$(cat "$GENERATED_ENTRYPOINT")" ]]; then
	echo "error: UBRN's generated WASM entrypoint changed; refusing to compose it." >&2
	diff -u "$EXPECTED_ENTRYPOINT" "$GENERATED_ENTRYPOINT" >&2 || true
	exit 1
fi
if [[ "$(cat "$EXPECTED_PACKAGE_ENTRYPOINT")" != "$(cat "$GENERATED_PACKAGE_ENTRYPOINT")" ]]; then
	echo "error: UBRN's generated package entrypoint changed; refusing to compose it." >&2
	diff -u "$EXPECTED_PACKAGE_ENTRYPOINT" "$GENERATED_PACKAGE_ENTRYPOINT" >&2 || true
	exit 1
fi
cp "$COMBINED_ENTRYPOINT" "$GENERATED_ENTRYPOINT"
cp "$COMBINED_PACKAGE_ENTRYPOINT" "$GENERATED_PACKAGE_ENTRYPOINT"

cargo_features=()
if [[ "${BITTERY_BINDING_TEST_HARNESS:-0}" == "1" ]]; then
	cargo_features=(--features binding-test-harness)
fi
# Size matters more than speed in the browser. The generator writes `opt-level = 3` into the crate and
# cannot merge the string "z" over that number, so the level is set here.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=z
# macOS ships bash 3.2, where `set -u` rejects expanding an empty array.
cargo build --manifest-path crate/Cargo.toml --release --target wasm32-unknown-unknown \
	${locked[@]+"${locked[@]}"} ${cargo_features[@]+"${cargo_features[@]}"}
WASM_TARGET_ROOT="${CARGO_TARGET_DIR:-$PWD/crate/target}"
wasm-bindgen --target web --omit-default-module-path --out-name index \
	--out-dir "$WASM_BINDINGS_OUTPUT" \
	"$WASM_TARGET_ROOT/wasm32-unknown-unknown/release/bittery_crypto_wasm.wasm"
# This number stands only in comments, and it is another one in every folder that somebody builds in. The file is
# in Git, and CI compares it.
sed -i.numbered -E 's/shim_idx: [0-9]+/shim_idx: _/' "$WASM_BINDINGS_OUTPUT/index.js"
rm "$WASM_BINDINGS_OUTPUT/index.js.numbered"
pnpm exec prettier --write \
	"$WASM_BINDINGS_OUTPUT"/*.js \
	"$WASM_BINDINGS_OUTPUT"/*.d.ts >/dev/null

WASM_FILE="$WASM_BINDINGS_OUTPUT/index_bg.wasm"

# `std::time::SystemTime::now()` compiles for wasm32-unknown-unknown and then
# traps at runtime, taking the whole instance down. The panic message is the
# only trace it leaves, so fail the build if anything reintroduces it.
if grep -qa "time not implemented on this platform" "$WASM_FILE"; then
	echo "error: the wasm build calls std::time::SystemTime::now(), which traps in browsers." >&2
	echo "       Read the clock through js_sys::Date::now() instead (see totp.rs)." >&2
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
