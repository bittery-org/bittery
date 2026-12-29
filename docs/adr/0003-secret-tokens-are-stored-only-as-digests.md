# Store digests of bearer tokens and verification codes

The [database](../../apps/server/migrations/20261226000000_first.sql) stores SHA-256 digests
of session tokens, invitation tokens and share link tokens. The server
[hashes a presented value](../../apps/server/src/db/events.rs) to look it up or compare it.
A database copy therefore contains no directly usable bearer tokens from those fields.

Random bearer tokens support indexed lookup by digest. Six-digit
[verification codes](../../apps/server/src/domains/auth/verification_code.rs) have too few
values for that, because anybody finds one from its SHA-256. The server stores HMAC-SHA256 of
the code with its own secret (`JWT_SECRET`). The input also names the purpose, the user or share
link and the email address, so the digest of one person is worth nothing in the row of another.
The server also checks the expiry and the attempt limits.

The secret `b` of a running [SRP sign-in](../../apps/server/src/domains/auth/login.rs) is not
stored. The server derives it from the ID of the attempt with the same secret and another label.

## Share links

[Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/create_share.rs)
generates the token and a separate encryption key. Creation sends the token digest and an
encrypted snapshot. The server cannot reconstruct the link for later display.

When a recipient opens the link, the [recipient API](../../apps/server/src/domains/shares/http.rs)
receives the token in the request path. The decryption key stays in the URL fragment. Treat
the path as sensitive when configuring logs.

The [secret part of the server address](0018-the-address-opens-the-server.md) is a separate
configuration value. The server needs to display it again for pairing.
