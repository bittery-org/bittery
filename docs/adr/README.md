# Architecture decisions

These records explain choices that would be expensive to reverse. For the names used in
code and in the apps, see the [product glossary](../../CONTEXT.md). For implementation
details, see the [client runtime](../../packages/client-runtime/CONTEXT.md) and
[security model](../../SECURITY.md).

## Clients

- [0014 · One Rust runtime for all clients](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)
- [0004 · The browser extension uses Desktop’s runtime](0004-reachable-desktop-app-owns-lock-state.md)
- [0015 · Biometric unlock stays local](0015-keep-biometric-unlock-local.md)
- [0012 · Cross-language types come from one source](0012-one-generated-definition-per-cross-language-type.md)

## Server and deployment

- [0016 · Bittery is self-hosted](0016-bittery-is-only-self-hosted.md)
- [0020 · The container and Desktop can run their own PostgreSQL](0020-one-container-brings-its-own-postgres.md)
- [0018 · Server addresses, pairing and public share links](0018-the-address-opens-the-server.md)
- [0011 · Axum HTTP routes, OpenAPI and sync](0011-axum-rest-openapi-replaces-qubit.md)
- [0002 · Server domains own their SQL](0002-server-services-own-their-sql.md)

## Keys and sharing

- [0001 · One Rust implementation of account and vault cryptography](0001-single-rust-crypto-core-for-every-platform.md)
- [0021 · Argon2id and a sign-in for one server](0021-argon2id-and-a-sign-in-for-one-server.md)
- [0022 · Attachments are sealed in pieces](0022-attachments-are-sealed-in-pieces.md)
- [0003 · Store digests of bearer tokens and verification codes](0003-secret-tokens-are-stored-only-as-digests.md)
- [0017 · Trust the first public key for a recipient on each device](0017-the-server-is-trusted-for-the-keys-of-other-people.md)
- [0019 · Wrap vault keys for recipients with X-Wing and HPKE](0019-vault-keys-for-people-use-x25519-and-ml-kem.md)
- [0013 · Revoke access first, then rotate each vault key](0013-rotation-plans-coordinate-vault-key-rotation.md)

## Superseded decisions

[ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md) replaced these
six decisions about the former TypeScript clients. Their original links remain valid.

- [0005 · Extension session reducer](0005-vault-session-is-a-pure-reducer-that-imports-nothing.md)
- [0006 · Lock checks on reads](0006-reading-the-vault-session-re-evaluates-it.md)
- [0007 · Session manager facade](0007-session-manager-stays-as-a-facade.md)
- [0008 · Shared TypeScript core](0008-shared-core-with-injected-platform-capabilities.md)
- [0009 · Opaque key references](0009-key-material-crosses-seams-as-an-opaque-keyref.md)
- [0010 · WebAssembly worker in Desktop](0010-desktop-renderer-crypto-runs-in-a-wasm-worker.md)

## Maintaining the records

Add a record when a choice is hard to reverse, its rationale would be surprising from the
code alone and there was a real alternative. Explain the trade-off and link to the code
or tests that demonstrate it. Use the next number. Amend a record when details change.
When a new decision replaces it, keep the old number and link to its successor.
