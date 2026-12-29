# Attachments are sealed in pieces

Decided on 2026-12-28, after an audit and before the first people use Bittery.

An Attachment was one AES-256-GCM message over the Base64 of the file, and that in Base64 again inside JSON. Core opened it as a stream
with code of its own and learned only at the end whether it was authentic. Two things followed:

- **Core stopped at the first sign that is no Base64.** Whoever stores the file could change a byte, watch where the download stops, and
  learn something about the content each time.
- **Bytes reached a file on the phone before anybody had checked them.**

## The format

```text
"BITFILE1" | salt (32) | piece | piece | … | last piece
```

- Each piece is AES-256-GCM over 64 KiB of the file, with its own tag of 16 bytes. The last one has what is left, and an empty file has one
  empty piece.
- The key is HKDF-SHA256 out of the Attachment key and the salt. Its `info` has four parts, each after its length as four bytes, big-endian: the label
  `bittery-attachment-content-v1`, the Vault of the upload, the Attachment and the User who uploaded it.
- The nonce is three zero bytes, the number of the piece as eight bytes, big-endian, and 1 for the last piece or 0. The key is new for every upload,
  so no nonce comes twice.

This is how [age](https://age-encryption.org/v1) seals files, with AES-256-GCM, which Core has already, in place of ChaCha20-Poly1305.

**What follows.** Nothing leaves a piece before its tag was checked, so a change says nothing about the content. Pieces cannot be exchanged, left out
or added. A file that was cut off is found out only at the end, so hosts still keep it to themselves until then. Core reads a file once and not twice,
and what is stored is as long as the file and not 1.8 times that. The code of our own for GCM, Base64 and JSON is gone.

The wrapped Attachment key, the name and the type stay as they were.

**Rejected.** Reading the old format twice, and comparing pieces of the second pass with the first: it closes the hole and keeps everything else.
The crate `age`: the Server uses it for backups, but its header with recipients has no use here, and it would bring a second cipher into every client.
