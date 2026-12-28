# Architecture decision records

Each file records one decision that has already been made, so nobody has to re-derive it
from the code or re-propose the alternative that was rejected. Files are numbered
sequentially (`0001-slug.md`); numbers are never reused and existing records are amended
rather than deleted.

Add one only when all three are true: the decision is **hard to reverse**, it is
**surprising without context** (a reader would ask "why on earth is it like this?"), and a
**real alternative** was weighed and rejected. Anything else belongs in a code comment.

Deeper design context that is not decision-shaped lives next to the code —
`packages/client-runtime/CONTEXT.md`, `SECURITY.md`, `docs/kdf-policy.md`. ADRs cross-reference
those rather than restating them.

## Records

- [0001 — All cryptography lives in one Rust core](0001-single-rust-crypto-core-for-every-platform.md)
- [0002 — Server domain services own their SQL](0002-server-services-own-their-sql.md)
- [0003 — Every out-of-band secret is stored only as a digest](0003-secret-tokens-are-stored-only-as-digests.md)
- [0004 — The browser uses Desktop’s open Accounts](0004-reachable-desktop-app-owns-lock-state.md)
- [0005 — The extension vault session is a pure reducer](0005-vault-session-is-a-pure-reducer-that-imports-nothing.md): superseded by 0014
- [0006 — Reading the vault session re-evaluates it](0006-reading-the-vault-session-re-evaluates-it.md): superseded by 0014
- [0007 — The session manager stays as a facade](0007-session-manager-stays-as-a-facade.md): superseded by 0014
- [0008 — Every TypeScript client shares `packages/core`](0008-shared-core-with-injected-platform-capabilities.md): superseded by 0014
- [0009 — Key material crosses seams as an opaque `KeyRef`](0009-key-material-crosses-seams-as-an-opaque-keyref.md): superseded by 0014
- [0010 — Desktop renderer crypto runs in a WASM worker](0010-desktop-renderer-crypto-runs-in-a-wasm-worker.md): superseded by 0014
- [0011 — Axum REST and OpenAPI replace Qubit JSON-RPC](0011-axum-rest-openapi-replaces-qubit.md)
- [0012 — One generated definition per cross-language type](0012-one-generated-definition-per-cross-language-type.md)
- [0013 — Rotation plans coordinate Vault key rotation](0013-rotation-plans-coordinate-vault-key-rotation.md)
- [0014 — Evolve the existing product around a shared Rust runtime](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)
- [0015 — Keep biometric unlock local](0015-keep-biometric-unlock-local.md)
- [0016 — Bittery is only self-hosted](0016-bittery-is-only-self-hosted.md)
- [0017 — The Server is trusted for the keys of other people](0017-the-server-is-trusted-for-the-keys-of-other-people.md)
- [0018 — The address opens the Server](0018-the-address-opens-the-server.md)
- [0019 — Vault keys for people are wrapped with X25519 and ML-KEM together](0019-vault-keys-for-people-use-x25519-and-ml-kem.md)
- [0020 — One container brings its own Postgres](0020-one-container-brings-its-own-postgres.md)
- [0021 — Argon2id turns the password into keys, and a sign-in is for one Server](0021-argon2id-and-a-sign-in-for-one-server.md)
- [0022 — Attachments are sealed in pieces](0022-attachments-are-sealed-in-pieces.md)
