# Building Bittery Crypto

The cryptographic implementation lives in `crates/bittery-crypto-core`. The Server and the Runtime
(`packages/client-runtime`) link it in Rust. For the browser, the Runtime is built into one WASM file with the
crypto core in it.

## Prerequisites

- Rust through [rustup](https://rustup.rs). `rust-toolchain.toml` names the version and the WASM
  target, and `rustup toolchain install` in the repository root installs both.
- Node.js 26 and the repository's pinned pnpm version.
- The repository dependencies installed with `pnpm install`. Prettier and Binaryen, whose `wasm-opt -Oz` makes the
  file smaller, are exact dependencies of `packages/crypto/wasm`.

The WASM script checks for `wasm-bindgen-cli` 0.2.130 and installs that exact version with
Cargo when it is missing or a different version is active.

## WebAssembly for the web app

From the repository root:

```bash
pnpm run build:crypto-wasm
```

That runs `packages/crypto/core/build-wasm.sh`. It builds `bittery-client-bindings` from
`packages/client-runtime` and writes into `packages/crypto/wasm/generated/wasm-bindgen/`: the JavaScript, its
declarations and the WASM. Git has all of it except the WASM, so a fresh checkout can check its types, and
`scripts/setup-worktree.sh` builds the WASM when it is absent. Web loads it through
`packages/crypto/wasm/runtime.ts`. Desktop bundles the web page for share links, but its own window
and the browser extension use the native Rust runtime in Desktop.

`same-names.mjs` gives the bindings the same names on every computer, so CI can compare them with the ones in
Git. `plain-paths.sh` keeps the folders of whoever builds it out of the file.

## Rust checks

```bash
cd packages/crypto/core
cargo test --workspace
```

The same for the browser:

```bash
cargo clippy --manifest-path packages/client-runtime/Cargo.toml \
  -p bittery-client-bindings --lib --target wasm32-unknown-unknown -- -D warnings
```
