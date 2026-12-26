# All cryptography lives in one Rust core, compiled per platform

Every primitive — PBKDF2/HKDF derivation, `AES-GCM-AAD-V1`, SRP-6a, Secret Key generation, and what
wraps a Vault key for a person ([ADR 0019](0019-vault-keys-for-people-use-x25519-and-ml-kem.md)) — is implemented once in `packages/crypto/core/crates/bittery-crypto-core`.
Every client reaches it through the Runtime ([ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)):
web and the extension as WASM in a worker, desktop, Android and iOS as native code. The Rust server uses a direct
crate dependency. No JavaScript
implementation of any of it exists, not even as a fallback: a divergence between two
implementations of the same format is unrecoverable once ciphertext is at rest, and
per-platform crypto is where that divergence would appear first. (WebCrypto is used only
where nothing of ours is encrypted — the TOTP HMAC in `packages/shared/src/totp.ts`, and
checksums of files.)

The cost is paid up front and knowingly — a Rust toolchain and platform build steps for
every client (`packages/crypto/core/BUILD.md`), and a WASM payload in the browser and the
extension. See `SECURITY.md` § "All Crypto in
Rust" for the binding table and the formats themselves.
