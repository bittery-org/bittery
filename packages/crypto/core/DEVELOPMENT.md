# Crypto development workflow

`bittery-crypto-core` is the only implementation of Bittery's cryptographic algorithms and
persisted formats. `bittery-crypto-api` is the UniFFI surface of the generated WASM
bindings. Do not implement cryptographic behavior in an adapter or generated file.

## Internal algorithm changes

Change code and tests under `crates/bittery-crypto-core`. The server links this crate directly;
clients reach it through the Runtime, which links it as well.

From `packages/crypto/core`, run:

```bash
cargo fmt --all
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

If a change could affect encryption, wrapping, SRP, recovery, passkey, or another persisted or
cross-client format, add a vector to `crates/bittery-crypto-api/tests/format_vectors.rs`. Do not
change an existing vector merely to accept accidental drift. An intentional format change needs
an explicit migration and architectural decision.

Rebuild the WASM for local client testing:

```bash
pnpm run build:crypto-wasm
```

An implementation-only change should not normally alter generated source, although it will
produce a new ignored binary.

## Labels of the key derivation

Every value that HKDF-SHA256 derives has a label (`info`) of its own. A new one never takes a label from
this list. What each value is for is in `SECURITY.md`.

| Label | From | Gives |
| --- | --- | --- |
| `bittery-auth-key` | master key, salt: email | what SRP proves |
| `bittery-unlock-key` | master key, salt: email | the master unlock key |
| `bittery-recovery-key-proof-v1` | Recovery Key, no salt | what a recovery proves to the Server |
| `bittery-account-handover-v1` | P-256 secret, no salt | the key between Desktop and Extension at the first start |
| `bittery-unlock-handover-v1` | P-256 secret and Secret Key, no salt | the key between Desktop and Extension |

## Exported API changes

Add the primitive to `bittery-crypto-core`, then expose it from
`crates/bittery-crypto-api/src/lib.rs` using UniFFI records, errors, objects, and asynchronous
exports.

Regenerate all bindings after changing the exported surface:

```bash
pnpm run build:crypto-wasm
```

Never edit generated bindings manually. Change the Rust API or the generator configuration,
regenerate, and review the resulting diff.

## Binding and generator changes

WASM generator configuration lives in `ubrn.config.yaml`. Generator and runtime versions are
pinned in the workspace manifests; update them together to avoid UniFFI metadata version skew.
`build-wasm.sh` replaces the generated package entrypoint with `wasm-index.combined.ts`, which loads
the WASM file through a standard asset URL because Vite does not support raw WASM ES module imports.

Regenerate after changing generator configuration, pins, or scaffolding.

## Generated files

Commit generated source and scaffolding, including TypeScript declarations, generated Rust crate sources, and generated lockfiles. This keeps clean checkouts
type-checkable and makes binding changes reviewable.

Do not commit reproducible build products or caches:

- `packages/crypto/wasm/crate/target/`;
- the generated `.wasm` binary;
- `node_modules`, Turbo logs, or other tool caches.

The package-local `.gitignore` files enforce this boundary. Check `git status --ignored` if a
new generator version introduces another output directory.

## Verification before merging

Run the repository checks after regenerating:

```bash
pnpm check-types
pnpm test
pnpm test:server
```

Run Biome only on changed handwritten JavaScript and TypeScript files:

```bash
pnpm biome check --write <changed-files>
```

Do not format generated sources by hand. CI independently tests the Rust workspace and format
vectors, and lints and builds WASM. Web E2E runs on release pull requests, every Monday and by hand.

For any persisted-format change, also prove old-build/new-build compatibility in both directions
for item encryption, rotated vault keys, and share links. Platform changes additionally require
the relevant desktop flows, including biometric paths.
