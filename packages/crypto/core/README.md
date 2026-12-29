# Bittery Crypto

The Rust core is the only implementation of Bittery's crypto formats and primitives. The server and the
Runtime link the core crate directly, and every client uses it through the Runtime.

## Features

- **Key Derivation**: Argon2id (48 MiB, 6 iterations) + HKDF for deriving auth and master unlock keys
- **AES-256-GCM (`AES-GCM-AAD-V1`)**: Symmetric encryption with random IVs and entity context binding support
- **HPKE with X25519 and ML-KEM-768 (X-Wing)**: Wraps vault keys for people, see [ADR 0019](../../../docs/adr/0019-vault-keys-for-people-use-x25519-and-ml-kem.md)
- **Secret Key Generation**: 1Password-style A3-XXXXXX format
- **SRP-6a Protocol**: Zero-knowledge password authentication (RFC 5054)
- **KDF Policy Validation**: Baseline validation + pinned-parameter downgrade detection for login challenges

## Building

### Prerequisites

- Rust through rustup; `rust-toolchain.toml` names the version and the WASM target
- Node.js 26 and the repository's pinned pnpm version

### Core Library

```bash
cargo build --release
cargo test
```

### WebAssembly for the web app

```bash
pnpm run build:crypto-wasm
```

## Crate Structure

```
crates/
└── bittery-crypto-core/    # Core crypto primitives (no platform deps), and the format vectors
```

## API Usage

### Rust (Native)

```rust
use bittery_crypto_core::{
    current_kdf_profile, derive_keys, encrypt, decrypt, generate_secret_key,
    SrpClient,
};

// Key derivation
let profile = current_kdf_profile();
let keys = derive_keys("password", "A3-XXXXXX-...", "user@example.com", &profile)?;

// Encryption
let encrypted = encrypt("secret", &keys.master_unlock_key)?;
let plaintext = decrypt(&encrypted, &keys.master_unlock_key)?;

// SRP-6a
let client = SrpClient::default();
let salt = client.generate_salt();
let private_key = client.derive_safe_private_key(&salt, "password", None)?;
let verifier = client.derive_verifier(&private_key)?;
```

## Security

The cryptographic operations come from these crates:

- `aes-gcm` - AES-256-GCM authenticated encryption
- `argon2` - Argon2id key derivation
- `pbkdf2` - PBKDF2-HMAC-SHA256 for the Recovery Key and for imports
- `hkdf` - HKDF-SHA256 key expansion
- `hpke`, with `x-wing`, `ml-kem` and `x25519-dalek` - Wrapping keys for people. Nobody has audited the first three independently
- `sha2` - SHA-256/384/512 hashing
- `num-bigint` - BigInteger for SRP modular arithmetic

## Testing

Run the full test suite:

```bash
cargo test
```

The workspace includes persisted-format vectors. WASM linting and binding generation are
covered by CI; browser smoke checks remain required after binding changes.

## License

GPL-3.0-only. See [LICENSE](./LICENSE).

GPLv3 rather than AGPLv3 so this crate links cleanly into both the AGPLv3 server (via AGPLv3 §13) and the GPLv3 clients.
