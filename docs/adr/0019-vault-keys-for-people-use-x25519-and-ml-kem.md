# Wrap vault keys for recipients with X-Wing and HPKE

Bittery uses a hybrid key encapsulation mechanism for vault keys shared with other users.
The goal is to protect stored copies of shared vaults over time while keeping X25519 alongside
ML-KEM-768. The previous RSA wrapper also lacked a binding to the vault, recipient and key
version. Version 1 of the current format binds all three.

We chose [HPKE](https://www.rfc-editor.org/rfc/rfc9180.html) over a custom composition. The
Rust implementation works across WebAssembly and native clients. AES-256-GCM reuses the
existing authenticated cipher. The trade-off is larger public keys and wrapped keys.

## Version 1 interoperability contract

[Core](../../packages/crypto/core/crates/bittery-crypto-core/src/sharing_key.rs) seals one
32-byte vault key in HPKE base mode. The [suite identifiers](https://www.iana.org/assignments/hpke/hpke.xhtml)
are X-Wing (`0x647A`), HKDF-SHA256 (`0x0001`) and AES-256-GCM (`0x0002`).

[VaultKeyWrapContext](../../packages/crypto/core/crates/bittery-crypto-core/src/key_rotation.rs)
encodes HPKE `info` in this order. Each field starts with its byte length as a big-endian
unsigned 32-bit integer. The separate `aad` is empty.

1. The ASCII label `bittery-vault-key-wrap-v1`
2. Vault ID in UTF-8
3. Recipient user ID in UTF-8
4. Vault key version as a big-endian unsigned 64-bit integer

Grants use the current version. Rotation uses the new version. [Pending work](../../packages/client-runtime/crates/bittery-client-core/src/runtime/vault_key.rs)
can keep a key wrapped for the same account’s public key, with the vault and version used to
seal that work. A standalone local key, for example a draft key, uses an empty vault ID and
version zero.

Each prefix is followed by canonical standard Base64 with padding. Sizes below exclude the prefix
for decoded bytes and include it for text.

| Prefix | Decoded bytes | Text length | Contents |
| --- | ---: | ---: | --- |
| `BPK1-` | 1,216 | 1,629 | ML-KEM-768 public key followed by the X25519 public key |
| `BSK1-` | 32 | 49 | Seed from which both keys are derived |
| `BWK1-` | 1,168 | 1,565 | 1,120-byte encapsulation, 32-byte encrypted vault key and 16-byte tag |

The private seed is stored encrypted under the master unlock key. Core validates public keys
before use and requires a canonical X25519 encoding and a contributing X25519 result. The
fingerprint is `BVK2-` followed by uppercase hexadecimal SHA-256 of the ASCII label
`bittery-recipient-key-v2`, a zero byte and the decoded public key.

The [server](../../apps/server/src/domains/vaults/key.rs) checks the wrapper format. During
rotation the initiator wraps their own copy under their master unlock key and uses `BWK1-`
for the other members. The initiator can be a vault admin. Only the recipient can check that
the wrapped bytes open in the intended context.

## Scope and compatibility

The context binds a wrapper to its intended use. It does not authenticate the sender or prove
that a version is the newest. See [vault key confirmation](0013-rotation-plans-coordinate-vault-key-rotation.md)
and [recipient trust](0017-the-server-is-trusted-for-the-keys-of-other-people.md).
This decision covers stored key wrappers. Sign-in, TLS and passkeys have separate protocols.

Changing the suite or the encoding of `info` requires a new format version. The
[fixed interoperability vector](../../packages/crypto/core/crates/bittery-crypto-core/src/format_vectors.rs)
checks the complete format against an independent Go implementation. Core also runs the
[X-Wing](https://datatracker.ietf.org/doc/html/draft-connolly-cfrg-xwing-kem-11) and
[HPKE](https://datatracker.ietf.org/doc/html/draft-ietf-hpke-pq-05) test vectors.
