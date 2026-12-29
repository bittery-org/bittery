# One Rust implementation of account and vault cryptography

The [crypto core](../../packages/crypto/core/crates/bittery-crypto-core/src) defines the
cryptographic formats shared by Bittery clients. It implements key derivation, SRP, encryption,
vault key wrapping and the other primitives those formats require. The server uses the same
crate for its part of the protocol.

A second implementation per platform could silently produce data another device cannot open.
We accept a Rust toolchain for each target and a WebAssembly build for the web app. Fixed
[format vectors](../../packages/crypto/core/crates/bittery-crypto-core/src/format_vectors.rs)
check that existing data stays readable.

The [client runtime](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md) calls
the crate natively on Desktop, Android and iOS, and in a WebAssembly worker on Web. The
[extension](0004-reachable-desktop-app-owns-lock-state.md) asks Desktop to perform browser actions.

This decision concerns account and vault formats. Platform key stores, transport security,
[one-time code display](../../packages/shared/src/totp.ts) and
[server backup encryption](0020-one-container-brings-its-own-postgres.md) have distinct jobs.
