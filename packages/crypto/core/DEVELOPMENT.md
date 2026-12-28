# Crypto development workflow

`bittery-crypto-core` is the only implementation of Bittery's cryptographic algorithms and
persisted formats. Do not implement cryptographic behavior anywhere else.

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
cross-client format, add a vector to `crates/bittery-crypto-core/src/format_vectors.rs`. Do not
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
| `bittery-srp-private-key-v1` | auth key, salt: that of the verifier | the private key `x` of SRP |
| `bittery-attachment-content-v1` | Attachment key, salt: random for each upload | what seals the content of a file, see ADR 0022 |
| `bittery-recovery-key-proof-v1` | Recovery Key, no salt | what a recovery proves to the Server |

## Generated files

Commit the generated JavaScript and its declarations. This keeps clean checkouts
type-checkable and makes binding changes reviewable.

Do not commit reproducible build products or caches:

- the generated `.wasm` binary;
- `node_modules`, Turbo logs, or other tool caches.

The package-local `.gitignore` files enforce this boundary.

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
