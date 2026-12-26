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
| AEAD | AES-256-GCM | `0x0002` |

The plaintext is the 32 bytes of the Vault key. It stays secret as long as X25519 or ML-KEM-768 holds, given that SHA-3, which joins the
two, holds and that the code does what the specification says.

AES-256-GCM is the AEAD that Core has already.
[draft-ietf-hpke-pq-05](https://datatracker.ietf.org/doc/html/draft-ietf-hpke-pq-05), appendix A.5, has an official vector for this KEM
and KDF with ChaCha20-Poly1305. Our tests run it, with that AEAD switched on for tests only, and those of
[draft-connolly-cfrg-xwing-kem-11](https://datatracker.ietf.org/doc/html/draft-connolly-cfrg-xwing-kem-11) for the KEM. That covers
everything up to the AEAD. For our own suite, `info` and formats there is a fixed vector from another implementation, the
standard library of Go.

**The crate is `hpke`**, with `x-wing`, `ml-kem` and `x25519-dalek` below it. They are written in Rust, build for WASM and
all our targets, share the RustCrypto traits that Core already uses, are licensed under MIT, Apache-2.0 or BSD-3-Clause,
and have no open advisory (26 December 2026). In WASM a key pair takes 0.2 ms instead of about a second with RSA, and to open a
wrapped key 0.5 ms instead of 44. The WASM is 90 KB smaller than with RSA, compressed.

**Zero as the result of X25519 is refused, in two places.** Some public points lead to zero with every private key, and X25519 then adds
nothing. These are two rules of their own:

- **A public key is refused when it is read,** so before a Device remembers its fingerprint and before anything is wrapped for it. This is a
  rule of our format, because `hpke` does not check it when it wraps. Without it, a key of nothing but zeros would pass the check of
  ML-KEM, and anybody could open what is wrapped for it.
- **A wrapped key is refused when it is opened,** as RFC 9180 does for its own X25519 KEM. The drafts do not say yet what happens here, and the
  CFRG has asked for one answer. An honest sender never makes such a key, so what we store stays valid whatever the RFC says.

## What a wrapped key is bound to

HPKE takes an `info` that both sides have to know. Ours has four parts, each after its length as four bytes, big-endian:

1. the label `bittery-vault-key-wrap-v1`
2. the ID of the Vault, in UTF-8
3. the ID of the User it is for, in UTF-8
4. the version of the Vault key, as eight bytes, big-endian

`aad` stays empty, as RFC 9180, section 8.1, advises for single messages. The public key of the recipient is part of the
KEM itself. These are the facts to which a person's own wrapped key is bound already, and both sides have them at hand:

| Key | Vault | Version |
| --- | --- | --- |
| For somebody who gets access | the Vault | its current one |
| For the Members when a key is replaced | the Vault | the new one |
| Kept with work that waits on a Device | the Vault of that work, and on moving the one it goes to | the one that the work was sealed under |
| Of its own, for a draft or for work that no key of a Vault is left for | empty | 0, because Vaults count from one |

The last two are wrapped for the person's own public key and stay on the Device.

So a Server cannot pass the key of one Vault off as that of another, or give a wrapped key another number. **That does not
prove that a key is the newest.** A new Device can still be given a complete older state, with the old number. Somebody who
leaves a Vault and comes back while its key is the same gets one that is bound to the same facts as before.

**It does not say who wrapped it.** HPKE has no sender here, and anybody can wrap a key for a public key. Which keys a Device
trusts, and what a person has to confirm, stays as in [ADR 0013](0013-rotation-plans-coordinate-vault-key-rotation.md) and
[ADR 0017](0017-the-server-is-trusted-for-the-keys-of-other-people.md).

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
- **A public key is checked** as FIPS 203, section 7.2, demands. Its X25519 part has to be the reduced number, so that there is one
  spelling, and must not lead to zero.
- **The private key is stored as before,** in an `AES-GCM-AAD-V1` envelope under the master unlock key. The public key is always
  made from it. No expanded form is stored or sent.
- **The fingerprint** is `BVK2-` and the SHA-256 of `bittery-recipient-key-v2`, a zero byte and the 1,216 bytes of the public key,
  in hexadecimal. The eight words are made from this number as before.

The Server reads public and wrapped keys with the same code from the crypto core. It takes a public key only in this form, a
key for another person only as `BWK1-`, and a person's own key only as the envelope under their master unlock key.

## What speaks against it

- **X-Wing and its use in HPKE are drafts.** FIPS 203, RFC 7748 and RFC 9180 are final, and IANA lists the number of the KEM. The
  open question is the one about zero.
- **The new crates have no independent audit.** That is `hpke`, `x-wing` and `ml-kem`. Cloudflare looked at `hpke` 0.8 itself, and Quarkslab
  [audited parts of `curve25519-dalek`](https://blog.quarkslab.com/security-audit-of-dalek-libraries.html) in 2019 and looked briefly at
  `x25519-dalek`. `ml-kem` got new arithmetic in December 2026, and fixes for its timing on small processors in the same weeks. A
  mistake in `ml-kem` leaves X25519 standing. One in `hpke` or `x-wing` could hit both halves, and the vectors are what we have
  against that. `hpke` takes reports of security problems only in public.
- **Constant time is written into the Rust code,** and nobody can prove by reading that the compiler of a browser keeps it.
- **Not every intermediate value is wiped.** Core wipes the seed and the opened key, and `hpke` its secrets. `x-wing` leaves short-lived
  copies on the stack of what it makes from the seed.
- **It is larger.** A wrapped key grows from 684 to 1,565 characters and a public key from 800 to 1,629.
- **There is no forward secrecy,** as with RSA. Whoever gets a private key opens everything that was ever wrapped for it.

## Rejected

- **X-Wing, then HKDF and our AES-GCM.** Less code, but a construction of our own without vectors, for what HPKE already
  specifies.
- **ChaCha20-Poly1305 as the AEAD.** The official vector covers exactly that suite, but Core would have a second AEAD for this one
  purpose.
- **`libcrux-ml-kem` with `hpke-rs`.** Large parts of its ML-KEM are formally verified, which is the best argument against our choice.
  The code that it uses on the ARM processors of phones and Macs is not. Its versions still begin with 0.0, and in 2026 there were
  several advisories for wrong results in the SHA-3 below it. We can change to it later without touching a format, and the vectors would
  show whether it does the same.
- **AWS-LC, mlkem-native and liboqs.** C code, which would need a second toolchain for WASM and the phones.
- **ML-KEM-1024 with P-384.** Meant for rules that demand it. It is larger, and ML-KEM-768 is what TLS uses.
- **ML-KEM alone.** It is young. If it falls, nothing is left.

## What it does not do

This protects the keys of shared Vaults against somebody who records today and computes later. It does not make all of Bittery safe
from a quantum computer. These stay as they are:

- **Signing in** with SRP-6a. It encrypts nothing. Whoever has the database and a quantum computer could sign in as somebody and would
  still get only what is encrypted.
- **The connection.** Whether TLS uses `X25519MLKEM768` is up to the client and the proxy. On 26 December 2026 the Caddy that we ship
  (2.11) agreed on it with Chromium, and the HTTP client of our apps offers it first, all without a setting of ours.
- **The handover from the desktop app to the extension,** which uses P-256 on one and the same computer. That of the unlocked state also
  needs the Secret Key. That of a whole Account at the first start does not, so somebody who records it there could open it later.
- **Passkeys,** whose algorithm the websites choose.
- **The RSA key in the Android Keystore.** It wraps what only this phone stores, never leaves the phone, and is no part of any format that
  somebody else reads.
- **Someone who has a quantum computer now** and controls the Server. The Server is still trusted for the first key of a person.

AES-256-GCM, HKDF and PBKDF2 are symmetric, and no quantum computer that is foreseeable breaks them. They protect the keys of a person's
own Vaults, and the private key itself. Only the copies that a Device keeps with waiting work were wrapped with RSA, also for own Vaults,
and they use the new format now.
