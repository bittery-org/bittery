# 143 — Give access to many Vaults, also before somebody is here

Status: ready-for-agent
Blocked by: 142, and the word lists of 150
Server: done. Core sends `requestedVaults` with `sendTeamInvitation`, changes them with `setTeamInvitationVaults`
(`PUT /teams/{teamId}/invitations/{invitationId}/vaults`) and reads them in `listTeamInvitations`. What waits after
joining is `waitingVaults` in `listTeamMembers`; `addVaultMember` settles it. Team role: `updateTeamMemberRole`
(`PATCH /teams/{teamId}/members/{userId}`).

A new colleague gets twelve Vaults, a new customer gets three people. Today each of them is a dialog of its own, an
Invitation to a new address cannot name a Vault, and nobody can become an admin of the Team later.

- **One request in Core** takes people, Vaults and one role. It makes a personal Vault a shared one first if needed, asks
  the Server for one Vault after the other and says for each pair whether it worked. What failed can be repeated.
- **The key of a person is compared once**, before the first Vault, as the map decides. The dialog asks for it only if
  that has not happened yet. No page leaves this step out.
- **Compared with eight words** instead of 64 characters: the new person reads them aloud, the other one taps each among
  three, or "none of these". Core takes the words from the same fingerprint as today, read as a number and divided by
  7,776 again and again, with the word lists of [150](150-new-items.md). That is 103 bits, about what a messenger compares
  for each person. Core makes the choices with its own random numbers and says only at the end whether all eight are
  right. Both apps can be set to different languages, so the dialog lets people choose the one that is read. The full
  fingerprint stays in Core. An own security review comes before the merge.
- **Compared once means once**, on every device of the person who compared. Today it is stored on one device and for one
  sign-in. Core also seals the list of compared people under the keys of the Account and keeps it at the Server, which
  can neither read nor change it. If the Server withholds it or hands out an older one, Bittery only asks again. A key
  that has changed is always compared again.
- **An Invitation names Vaults and roles** for an address without an Account. The Server keeps this as a wish, without
  keys, only for Vaults the inviter manages, and it can be changed until somebody accepts. Afterwards the Vaults wait
  like those in `vault_access_skipped` do: everybody who manages one sees "Karla is here. 3 Vaults are waiting", compares
  the key once and gives them all.
- **Team role:** an owner or admin makes a Member an admin and back. The owner stays, and nobody changes their own role.

The Server learns which Vaults an invited address is meant to get. It would learn that a little later anyway.

**Different from the prototype**

- It promises that an invited person sees the Vaults right after accepting. They see them once somebody has compared the
  key. Doing without that is [102](102-authenticated-invitations.md) and needs a security review.
- Adding somebody has no "undo". They have the key from that moment, so taking it back is "remove", with a new key.
- The page behind an Invitation shows who invites and which Team. It shows neither other members nor names of Vaults,
  because everybody with the link can open it.

## Done when

A browser test invites a new address with two Vaults, accepts, compares the key once and opens both. A Core test gives
twelve Vaults to a person, one is refused, and the answer says which. A Server test refuses every change of a Team role
that is not allowed.
