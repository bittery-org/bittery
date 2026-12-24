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

- [0010 — Desktop renderer crypto runs in a WASM worker](0010-desktop-renderer-crypto-runs-in-a-wasm-worker.md)
- [0011 — Axum REST and OpenAPI replace Qubit JSON-RPC](0011-axum-rest-openapi-replaces-qubit.md)
- [0012 — One generated definition per cross-language type](0012-one-generated-definition-per-cross-language-type.md)
- [0013 — Rotation plans coordinate Vault key rotation](0013-rotation-plans-coordinate-vault-key-rotation.md)
- [0014 — Evolve the existing product around a shared Rust runtime](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)
- [0015 — Keep biometric unlock local](0015-keep-biometric-unlock-local.md)
- [0016 — Bittery is only self-hosted](0016-bittery-is-only-self-hosted.md)
- [0017 — The Server is trusted for the keys of other people](0017-the-server-is-trusted-for-the-keys-of-other-people.md)
- [0018 — The address opens the Server](0018-the-address-opens-the-server.md)
