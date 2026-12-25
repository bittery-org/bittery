# Building Bittery Crypto

The cryptographic implementation lives in `crates/bittery-crypto-core`. The build for the browser puts the
Runtime (`packages/client-runtime`) and the bindings of the `bittery-crypto-api` UniFFI crate into one WASM file.

## Prerequisites

- Rust through [rustup](https://rustup.rs). `rust-toolchain.toml` names the version and the WASM
  target, and `rustup toolchain install` in the repository root installs both.
- Node.js 26 and the repository's pinned pnpm version.
- The repository dependencies installed with `pnpm install`.

The WASM script checks for `wasm-bindgen-cli` 0.2.130 and installs that exact version with
Cargo when it is missing or a different version is active. The ubrn generator, its
JavaScript runtime, Prettier, and Binaryen 132.0.0 are exact dependencies of
`packages/crypto/wasm`. Binaryen runs `wasm-opt -Oz` after binding generation.

```bash
rustup toolchain install
pnpm install
```

## Web and extension WASM

From the repository root:

```bash
pnpm run build:crypto-wasm
```

The same build can be invoked directly:

```bash
packages/crypto/core/build-wasm.sh
```

The script runs the pinned ubrn web flow from `packages/crypto/wasm`, using
`packages/crypto/core/ubrn.config.yaml`. Its generated source and scaffolding are tracked so a
fresh checkout can typecheck and resolve bindings; only the WASM binary is ignored:

- `packages/crypto/wasm/crate/`: the generated wasm-bindgen Rust crate and lockfile;
- `packages/crypto/wasm/generated/bittery_crypto_api*.ts`: the UniFFI TypeScript bindings;
- `packages/crypto/wasm/generated/wasm-bindgen/`: the JavaScript and `.d.ts` emitted by
  wasm-bindgen; and
- `packages/crypto/wasm/index.ts`: the generated initialization entrypoint. Web and the extension load
  `runtime.ts` beside it, which is written by hand and leaves the crypto bindings out.

`packages/crypto/wasm/package.json` is intentionally tracked. A fresh worktree therefore
has a resolvable workspace package before generation, so `pnpm install` can install ubrn;
`scripts/setup-worktree.sh` builds the generated files afterward when the WASM binary is
absent.

### Migration size checkpoint

Release artifacts measured during the UniFFI migration:

- previous hand-written wasm-bindgen binary: 1,199,470 bytes;
- generated ubrn binary after `wasm-opt -Oz`: 790,712 bytes (34.1% smaller).

## Rust checks

Run the full native workspace suite:

```bash
cd packages/crypto/core
cargo test --workspace
```

Compile the exported API with its browser randomness backend enabled:

```bash
cargo clippy --manifest-path packages/crypto/core/Cargo.toml \
  -p bittery-crypto-api --target wasm32-unknown-unknown --lib -- -D warnings
```

After changing the Rust API, rebuild the WASM package, then run the repository typecheck and tests.
