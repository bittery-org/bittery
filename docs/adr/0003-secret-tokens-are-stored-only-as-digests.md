# Every out-of-band secret is stored only as a SHA-256 digest

Amended on 2026-12-24 for share links: the client makes the token itself and sends only its digest, so the Server never
has it, not even in the answer to the request that creates the link.

Sessions already stored only `hash_token()`; `20260730105321_hash_verification_codes_and_invite_tokens.sql`
and `20260730134316_hash_share_link_tokens.sql` extended that to signup/recovery/share
verification codes, team invitation tokens, and share link tokens. The exposure being closed
is plaintext at rest: any database read (backup, replica, log shipping, a compromised
read-only credential) previously handed over live, usable credentials. SHA-256 rather than a
password hash is deliberate — these are high-entropy random tokens, and lookup is by digest
equality on an indexed column.

**Consequences.** Both migrations are one-way; there is no rollback that restores the
plaintext. The verification-code migration could not derive digests for existing rows and
therefore invalidated every live one (short TTLs made that acceptable); the share-link
migration hashed in place, so distributed URLs kept working. Only the device that
made a share link knows its token, because the request that creates the link carries the digest. So the
Server cannot give anybody the address of a link again, and neither can another device.
