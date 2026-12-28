# Argon2id turns the password into keys, and a sign-in is for one Server

Decided on 2026-12-28, after an audit and before the first people use Bittery. Later it would lock everybody out.

## The derivation

The master password went through PBKDF2-SHA256 with 600,000 rounds. That is within the usual advice, but a graphics card
tries many passwords at once, because PBKDF2 needs no memory. The Secret Key makes up for that as long as somebody has only the
database. Whoever copies the profile of a browser has the Secret Key as well, and then the password is all that is left.

**Argon2id with 48 MiB, six passes and one lane** takes its place. `packages/crypto/kdf-policy.json` is the one place that says so,
for the clients and the Server.

- **48 MiB, not more,** because iOS gives the process that fills in other apps about 120 MB for everything. A phone that has no room
  gets an error and no crash.
- **One lane,** because the browser has one thread for this. A second lane would only help whoever tries passwords.
- **Six passes** take about 200 ms in a browser on a laptop. PBKDF2 took longer, because the sign-in ran it twice.
- **The salt is a hash of the email address,** with a label. Argon2 wants at least eight bytes, and `a@b.c` has five.

**SRP gets the auth key as it is.** It was read as text before, which replaced about half of its bytes by the same sign, and then went
through PBKDF2 once more. Now one step of HKDF makes `x` out of all 256 bits and the salt of the Server. The slow work is done by then.

**The Server stores no profile with an Account.** There is exactly one, so no answer can tell an Account by it. A second one needs a
column and an answer for addresses without an Account.

**One address has one spelling.** NFKC comes before lower case and once more after it. Before, some signs of mathematics became capitals
at the end, and one address could have two Accounts.

## The proof names the Server

SRP proves that both sides know the password. It does not say who asked. So a Server that somebody was lured to could pass both messages
on to the real one and get a Session there, although it learns no password and no key.

The identity `I` of [RFC 5054](https://www.rfc-editor.org/rfc/rfc5054) was empty, because the attempt names the User already. Now it is the
Server that the client means:

- `key:` and the SHA-256 of its TLS key, on a Device that was paired with it. So it holds for every address of that Server.
- `origin:` and the origin that the client connects to, for everybody else.

The client sends the name when it begins, and the Server refuses one that is not its own before it looks at anything else
(`SERVER_NAME_UNKNOWN`). It goes by its own TLS key, by `WEB_APP_URL`, and by the addresses in `CORS_ORIGIN`. An address of the same
computer counts only for a Server that is just for that computer, such as the one inside Desktop.

**Consequence.** A Server that people reach under an address that it was not told takes no sign-in there. The message says whose job
that is.

**What this leaves out.** The proof of a Recovery Key names no Server. The Server keeps only its hash, and a name in it would end every
Recovery Key when an address changes. A signature would do it, with one more algorithm in every client and on the Server. Whoever gets
the proof can take an Account away from a person and reads nothing of it, so for now [SECURITY.md](../../SECURITY.md#recovery-key) says where to
enter the key.

## Rejected

- **Keeping PBKDF2.** It is what FIPS allows, and nobody asked for that.
- **64 MiB and more.** It does not fit safely into the process of iOS.
- **OPAQUE instead of SRP.** It is the better protocol today and would bind the Server by itself. There is no audited implementation in Rust
  that builds for the browser and the phones, and with a Secret Key SRP has no weakness that matters here.
- **The door secret as the name of the Server.** Whoever ever had the address knows it.
