# KDF deployment policy

Bittery supports one persisted password-derivation profile before launch:
PBKDF2-SHA256 with schema version 1 and 600,000 iterations.

Clients accept canonical server profiles from 600,000 through 1,200,000
iterations so a controlled future increase can be processed without accepting
unbounded work factors. Verifier-producing server operations still require the
exact current 600,000-iteration profile.

Known and unknown login responses deliberately expose the same current profile.
Introducing another stored profile requires deterministic decoy profiles or a
different enumeration-resistant negotiation design before deployment.

## How the keys are derived

1. The master password is brought into Unicode NFKC and written as UTF-8. The Secret Key is taken as it is.
2. The input is the length of the password as four bytes, big-endian, the password, the length of the Secret Key in the same
   way, and the Secret Key.
3. The email address without the space around it, in lower case and in NFKC, is the salt of PBKDF2-SHA256, which gives 32 bytes.
4. HKDF-SHA256 with those 32 bytes and the same salt gives the auth key (`bittery-auth-key`) and the master unlock key
   (`bittery-unlock-key`).

`derive_master_key` in the crypto core does this for every client, and nothing else brings a password into another form. The check for
data leaks asks for a password exactly as it was typed, because a leak contains those bytes.

## One spelling for the master password

An "ü" is one character on some keyboards and two on others. NFKC makes them the same, so both open the same Account. It
also joins characters that only look different, such as "１" and "1", or a space that does not break and an ordinary one. Upper
and lower case count, and nothing is cut off, also no space at the ends.

**Characters that the tables do not know.** Our tables are those of Unicode 18.0. A character that came later, such as a new emoji, is
kept as it is, and what stands before and after it is spelled on its own. Unicode promises that the spelling of
characters that a version knows never changes. It cannot promise that for the others: once a later version knows one, it may spell it
differently, and whoever has it in their password could not get in any more.

So the version of the tables is part of the key derivation, and a test in `identity.rs` fails when an update of
`unicode-normalization` brings newer ones. Then:

1. List the characters that are new since 18.0 and that NFKC changes, or that have a combining class other than 0. A new version of Unicode
   has few of them.
2. Let `normalize_password` go on treating them as unknown: keep each as it is, and spell the parts before and after it on their own.
   Do the same for the email address, which is the salt.
3. Test one of them against its old result, and only then change the version in the test.

Refusing unknown characters would be simpler, but it would refuse the new emoji of a phone for as long as our tables are older.
