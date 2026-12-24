# The Server is trusted for the keys of other people

Whoever shares a Vault encrypts its key for the public key of the other person, and that public key
comes from the Server. Bittery uses it without asking anybody to compare it. Nobody reads out a
fingerprint, a code or words, and there is no page for it.

Two things stay, and neither needs an explanation in the product:

- **A person gives access, never the app by itself.** The Server says who joined and which Vaults an
  Invitation asked for. Somebody who manages those Vaults sees the name, the address and the Vaults, and
  confirms with one click. A Server cannot make a client hand out a Vault in the background.
- **The first key counts.** The key pair of a User is made with the Account and never changes. Core
  remembers on the Device which key it saw first for a User and refuses every other one, also when it
  replaces a Vault key.

**Rejected.** Comparing fingerprints before the first Vault, as it was until now, and eight words read
out on the phone: everybody who shares would do it once for each person, and people skip what they do
not understand. A secret in the Invitation link: it proves nothing once the Server sends the mail, and
whoever holds the link gets in. A signed directory of keys is the only one of these that would work
without anybody noticing. It is a protocol of its own and can come later without changing this one.

**Consequences.** Somebody who controls the Server while a Vault is shared for the first time can put
their own key in place of the real one and read that Vault. A stolen database still opens nothing, and
Vaults that nobody shares are not affected. `SECURITY.md`, the README and the documentation say this
openly and do not promise that whoever runs the Server can never read a shared Vault. Keeping strangers
away from the Server therefore matters more, see ticket 157.
