# The Server is trusted for the keys of other people

Amended 2026-12-28: until then a new Vault key went to everybody in the list of Members. A Server could put somebody
into the list of a Vault that nobody shares, and the next removal of any Member handed them its key.

Whoever shares a Vault encrypts its key for the public key of the other person, and that public key
comes from the Server. Bittery uses it without asking anybody to compare it first.

Three things stay:

- **A person gives access, never the app by itself.** The Server says who joined and which Vaults an
  Invitation asked for. Somebody who manages those Vaults sees the name, the address and the Vaults, and
  confirms with one click. A Server cannot make a client hand out a Vault in the background. Core
  remembers on the Device who belongs in a Vault: whoever got access here, and whoever the person confirmed
  in the list of Members. A new Vault key goes to nobody else, because that list comes from the Server. Whoever
  is not confirmed is shown first. The person confirms them once for each Vault and Device.
- **The first key counts.** The key pair of a User is made with the Account and never changes. It stays
  known as long as the Account is on the Device, also after signing out and in again. If the Server says
  that the Account was deleted, the Device keeps the fingerprints and IDs without a name, and they count when the
  person can still sign in. Core
  remembers on the Device which key it saw first for a User and refuses every other one, also when it
  replaces a Vault key.
- **Whoever wants to be sure can compare.** Eight words for the key that this Device uses stand where
  somebody gives access and on the page of a person. That person finds the same words in their own
  settings, made from their private key. Bittery only shows them: nothing to type, tap or confirm, and
  nothing is blocked. Bitwarden shows its fingerprint phrase in the same place.

**Rejected.** Demanding the comparison before the first Vault, as it was until now: everybody who shares
would do it once for each person, and people skip what they do not understand. A Team setting that
demands it: the Server would keep that setting, so whoever controls the Server could switch it off. A
secret in the Invitation link: it proves nothing once the Server sends the mail, and whoever holds the
link gets in. A signed directory of keys is the only one of these that would work without anybody
noticing. It is a protocol of its own and can come later without changing this one.

**Consequences.** Somebody who controls the Server while a Vault is shared for the first time can put
their own key in place of the real one and read that Vault, unless somebody compares the words. A stolen
database still opens nothing, and Vaults that nobody shares are not affected: Core takes no key for them
that somebody else has wrapped, unless the person says yes to it ([ADR 0013](0013-rotation-plans-coordinate-vault-key-rotation.md)). `SECURITY.md`, the README
and the documentation say this openly and do not promise that whoever runs the Server can never read a
shared Vault. Keeping strangers away from the Server therefore matters more, see [ADR 0018](0018-the-address-opens-the-server.md).
