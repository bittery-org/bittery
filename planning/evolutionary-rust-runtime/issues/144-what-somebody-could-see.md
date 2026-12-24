# 144 — What somebody could see before they lost access

Status: ready-for-agent
Blocked by: none
Server: done. In `bootstrapSync` each Vault carries `formerMembers` (User, name at that time, `accessEndedAt`; empty for
those who do not manage it) and each Item `inVaultSince`, also in `getItemAuthority`. "Hide" is `hideFormerVaultMember`
(`DELETE /vaults/{vaultId}/former-members/{userId}`). An entry stays until somebody hides it; that of a deleted Account
goes a year after the access ended.
Core: done. The `Items` observation has `formerMembers`, the one who left last first: name, the Vaults with the time,
`passwords` with `itemId` and `sameAs`, and `handled`, the number that is done. `useRuntimeItemsView()` gives the Items
themselves. `notePasswordHandled` ticks a password off here, or takes that back; `hideFormerMember` ends the note in all
Vaults. The page and its browser test are missing. An Item that is moved to another Vault afterwards leaves the list,
because nothing says any more that it was in the first one.

After Paula leaves, the passwords she could read are still valid. Bittery says which ones they are, the important ones
first, and the list gets shorter with every password that is changed. Other password managers advise the same: change
what somebody had access to, not only what they opened.

- **The Server** notes for each Vault that other people still use: this User, this name, access ended then. It writes
  this where it ends the access, so it also covers leaving, removal from one Vault, and a deleted Account. Owners and
  admins of the Vault get it with the Vault. Whoever joins the Vault again is taken off.
- **The Server** also keeps since when an Item is in its Vault, because a Move brings in passwords that the person never
  saw.
- **Core** makes the list: every Login that was in the Vault then and whose password is not newer. The date of a password
  is the newest entry of its Password history, otherwise the day the Item was made. Logins elsewhere with the same
  password are listed with the reason. So the list is right on every device and nothing else has to be stored.
- **Before removing** somebody the question shows the same number, from the members of the Vault.
- "Done" at a single entry is remembered on this device only. "Hide" ends the note for everybody who manages the Vault.

The Server learns nothing new: it ends the access itself and moves the Item.

**What it cannot know:** whether Paula looked at a password, what she copied, and what left the Vault before she did. So
the page says "could see", not "knew". Notes, cards and files are not listed.

## Done when

A Core test removes somebody, changes one password, moves in an older Login and restarts: the list has the right entries,
also for a second admin. A browser test works through the list until it says that everything is done.
