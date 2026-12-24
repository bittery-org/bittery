# 143 — Give access to many Vaults, also before somebody is here

Status: ready-for-agent
Blocked by: 142, and the word lists of 150
Server: done. An Invitation names Vaults and carries no keys, and `listTeamMembers` has the public key of each person.
Core: done. `createTeamInvitation` and `setTeamInvitationVaults` take the Vaults. Who waits for what is
`waitingVaults` of each Member in `useRuntimeTeamAdmin`, `useRuntimeGiveAccess` gives people Vaults and answers for each pair, `useRuntimeDismissWaitingVault` lets
one go, `useRuntimeKeyWords` shows eight words, and `useRuntimeUpdateTeamMemberRole` changes the Team role.

A new colleague gets twelve Vaults, a new customer gets three people. Today each of them is a dialog of its own, an
Invitation to a new address cannot name a Vault, and nobody can become an admin of the Team later.

- **Nobody has to compare a key any more**, see [ADR 0017](../../../docs/adr/0017-the-server-is-trusted-for-the-keys-of-other-people.md).
  Delete the step everywhere: requests, answers and errors in Core, the provider and the dialogs, their texts and tests. Core remembers the first key of a User on the Device without
  saying so, in the document it already has, and refuses a different one with one plain sentence. Replacing a Vault key
  follows the same rule.
- **Eight words for those who want to be sure**, as simple as in Bitwarden: they are only shown. They stand small below the
  Vaults where somebody gives access, and on the page of a person, for the key that this Device uses. The own settings show
  the own words, made from the private key. Core makes them from the same fingerprint as today, read
  as a number and divided by 7,776 again and again, with the word lists of [150](150-new-items.md), and shows them in
  German or English, because both apps can be set to different languages. Showing them remembers the key, so the compared
  key is the one that is used. There is nothing to confirm and nothing is stored about it. One sentence says what to do if
  they differ: share nothing with this person and tell whoever runs the Server.
- **One request in Core** takes people, Vaults and one role. It makes a personal Vault a shared one first if needed, asks
  the Server for one Vault after the other and says for each pair whether it worked. What failed can be repeated.
- **An Invitation names Vaults and roles.** The Server keeps this as a wish, without keys, only for Vaults the inviter
  manages, and it can be changed until somebody accepts. Afterwards the Vaults wait like those in `vault_access_skipped`
  do: everybody who manages one sees "Karla is here. 3 Vaults are waiting" with name, address and Vaults, and gives them
  all with one click. Core never does that by itself.
- **One way for everybody.** Somebody who has an Account already gets the Vaults the same way. The keys that travel with
  an Invitation (`pendingVaultKeys`), the second request for them and the answer whether an address has an Account go.
- **Team role:** an owner or admin makes a Member an admin and back. The owner stays, and nobody changes their own role.
- **What we promise fits again:** `SECURITY.md` (Shared Vaults, Key Rotation and the first pages), `README.md`, and in
  `apps/marketing` the pages `security/zero-knowledge`, `self-hosting/overview` and the words "verified recipients".

The Server learns which Vaults an invited address is meant to get. It would learn that a little later anyway.

**Different from the prototype**

- The group "Jemand Neues" keeps only the card "Karla ist da", what Karla sees while the Vaults wait, and the message that
  they have arrived. The conversation in which one taps word after word is left out. "Deine acht Wörter" in the settings
  stays. The step that gives access and the page of a person show the words of that person, small and quiet.
- It promises that an invited person sees the Vaults right after accepting. They see them after that one click.
- Adding somebody has no "undo". They have the key from that moment, so taking it back is "remove", with a new key.
- The page behind an Invitation shows who invites and which Team. It shows neither other members nor names of Vaults,
  because everybody with the link can open it.

## Done when

A browser test invites a new address with two Vaults, accepts, gives access with one click and opens both. A Core test
gives twelve Vaults to a person, one is refused, and the answer says which. A Core test refuses a second key for a User,
when sharing and when a Vault key is replaced, and shows both sides the same eight words. A Server test refuses every change of a Team role that is not allowed.
