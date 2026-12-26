# Vault keys for people are wrapped with X25519 and ML-KEM together

A Vault key for another person was encrypted with RSA-4096-OAEP. Whoever copies a database or a backup today can keep it
until a quantum computer breaks RSA, and then open every shared Vault in it. Nothing tied such a wrapped key to its Vault
either, so a Server could hand out the key of one Vault as the key of another.

Bittery has no users yet, so RSA goes completely and nothing is converted.

## The construction

**HPKE ([RFC 9180](https://www.rfc-editor.org/rfc/rfc9180)), one message in base mode, with this suite:**

| Part | Choice | ID |
| --- | --- | --- |
| KEM | MLKEM768-X25519, also called X-Wing | `0x647a` |
| KDF | HKDF-SHA256 | `0x0001` |
| AEAD | ChaCha20-Poly1305 | `0x0003` |

The plaintext is the 32 bytes of the Vault key. It stays secret as long as X25519 or ML-KEM-768 holds.
[draft-ietf-hpke-pq-05](https://datatracker.ietf.org/doc/html/draft-ietf-hpke-pq-05), appendix A.5, has test vectors for
exactly this suite, and
[draft-connolly-cfrg-xwing-kem-11](https://datatracker.ietf.org/doc/html/draft-connolly-cfrg-xwing-kem-11) has them for
the KEM. Our tests run both, and fixed vectors of our own formats.

**The crate is `hpke`**, with `x-wing`, `ml-kem` and `x25519-dalek` below it. They are written in Rust, build for WASM and
all our targets, share the RustCrypto traits that Core already uses, are licensed under MIT, Apache-2.0 or BSD-3-Clause,
and have no open advisory (26 December 2026). A trial with them in WASM took 0.3 ms to make a key pair, 0.3 ms to wrap and
0.5 ms to open.

**An X25519 result of zero is refused.** The drafts do not say yet what happens then, and the CFRG has asked for one answer.
RFC 9180 refuses it for its own X25519 KEM, and so do we. An honest sender never makes one, so the wrapped keys that we store
stay valid whatever the RFC says. A public key whose X25519 part leads to zero is refused as well. Without that, a key of
nothing but zeros would pass the check of ML-KEM, and anybody could open what is wrapped for it.

## What a wrapped key is bound to

HPKE takes an `info` that both sides have to know. Ours has four parts, each after its length as four bytes, big-endian:

1. the label `bittery-vault-key-wrap-v1`
2. the ID of the Vault
3. the ID of the User it is for
4. the version of the Vault key, as eight bytes, big-endian

`aad` stays empty, as RFC 9180, section 8.1, advises for single messages. The public key of the recipient is part of the
KEM itself. Whoever wraps has all of this at hand when they give access or replace a key, and whoever opens has it from the
Vault that they open. These are the facts to which a person's own wrapped key is bound already.

So a wrapped key opens only for this Vault, this User and this version. A Server cannot pass the key of one Vault off as that of
another, or an old key as a new one.

**It does not say who wrapped it.** HPKE has no sender here, and anybody can wrap a key for a public key. What a Device does
with a key from somebody else stays as in [ADR 0013](0013-rotation-plans-coordinate-vault-key-rotation.md) and
[ADR 0017](0017-the-server-is-trusted-for-the-keys-of-other-people.md).

Work that waits on a Device keeps its key in the same format, bound to the Vault of that work. A key that belongs to no Vault, such
as that of a draft, has version 0, because Vaults count from one.

## The formats

| | Text | Bytes | Characters |
| --- | --- | --- | --- |
| Public key | `BPK1-` and Base64 | 1,216: ML-KEM-768 key, then X25519 key | 1,629 |
| Private key | `BSK1-` and Base64 | 32: the seed that X-Wing makes both keys from | 49 |
| Wrapped key | `BWK1-` and Base64 | 1,168: encapsulated key (1,120), sealed key (32), tag (16) | 1,565 |

- **Each has one valid length and one spelling.** Base64 is the standard alphabet with padding, and unused bits are zero. Whoever
  reads one refuses everything else, spaces and line breaks included.
- **The number belongs to all of the above.** Another suite or another `info` gets the next one. If an RFC should differ from the
  drafts one day, `1` still means what is written here.
- **A public key is checked** as FIPS 203, section 7.2, demands. Its X25519 part has to be the reduced number and must not lead to
  zero, see above.
- **The private key is stored as before,** in an `AES-GCM-AAD-V1` envelope under the master unlock key. The public key is always
  made from it. No expanded form is stored or sent.
- **The fingerprint** is `BVK2-` and the SHA-256 of `bittery-recipient-key-v2`, a zero byte and the 1,216 bytes of the public key,
  in hexadecimal. The eight words are made from this number as before.

The Server reads public and wrapped keys with the same code from the crypto core. It takes a public key only in this form, a
key for another person only as `BWK1-`, and a person's own key only as the envelope under their master unlock key.

## What speaks against it

- **X-Wing and its use in HPKE are drafts.** FIPS 203, RFC 7748 and RFC 9180 are final, and IANA lists the number of the KEM. The
  open question is the one about zero.
- **Nobody has audited these crates independently.** Cloudflare looked at `hpke` 0.8 itself. `ml-kem` got new arithmetic in
  December 2026, and fixes for its timing on small processors in the same weeks. A mistake in `ml-kem` leaves X25519 standing. One in `hpke`
  or `x-wing` could hit both halves, and the official vectors are what we have against that. `hpke` takes reports of security
  problems only in public.
- **Core gets a second AEAD** besides AES-256-GCM, for this one purpose.
- **It is larger.** A wrapped key grows from 684 to 1,565 characters and a public key from 800 to 1,629.
- **There is no forward secrecy,** as with RSA. Whoever gets a private key opens everything that was ever wrapped for it.

## Rejected

- **X-Wing, then HKDF and our AES-GCM.** Less code, but a construction of our own without vectors, for what HPKE already
  specifies.
- **HPKE with AES-256-GCM.** Core has it already, and the download would be 3 KB smaller. No official vector covers it together
  with this KEM.
- **`libcrux-ml-kem` with `hpke-rs`.** Large parts of its ML-KEM are formally verified, which is the best argument against our choice.
  The code that it uses on the ARM processors of phones and Macs is not. Its versions still begin with 0.0, and in 2026 there were
  advisories for a reused nonce in `hpke-rs` and for wrong results in the SHA-3 below it. We can change to it later without
  touching a format, and the vectors would show whether it does the same.
- **AWS-LC, mlkem-native and liboqs.** C code, which would need a second toolchain for WASM and the phones.
- **ML-KEM-1024 with P-384.** Meant for rules that demand it. It is larger, and ML-KEM-768 is what TLS uses.
- **ML-KEM alone.** It is young. If it falls, nothing is left.

## What it does not do

This protects the keys of shared Vaults against somebody who records today and computes later. It does not make all of Bittery safe
from a quantum computer. These stay as they are:

- **Signing in** with SRP-6a. It encrypts nothing. Whoever has the database and a quantum computer could sign in as somebody and would
  still get only what is encrypted.
- **The connection.** Whether TLS uses `X25519MLKEM768` is up to the browser, the system and the proxy.
- **The handover from the desktop app to the extension,** which uses P-256 on one and the same computer. That of the unlocked state also
  needs the Secret Key. That of a whole Account at the first start does not, so somebody who records it there could open it later.
- **Passkeys,** whose algorithm the websites choose.
- **The RSA key in the Android Keystore.** It wraps what only this phone stores, never leaves the phone, and is no part of any format that
  somebody else reads.
- **Someone who has a quantum computer now** and controls the Server. The Server is still trusted for the first key of a person.

AES-256-GCM, HKDF and PBKDF2 are symmetric, and no quantum computer that is foreseeable breaks them. A person's own Vaults never
depended on RSA.
