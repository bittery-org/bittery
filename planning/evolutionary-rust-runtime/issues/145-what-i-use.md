# 145 — Favorites and "last used" belong to each person

Status: ready-for-agent
Blocked by: 124 (steps 10 and 11)
Server: done. `item_favorite` holds the stars of each User, and `setItemFavorite` names no version. The event
`item_favorite_updated` goes to the devices of this User only.
Core: done. A page calls `noteItemUsed` and `noteVaultOpened`; Items and Vaults have `lastUsedAt`. A Vault counts as used
when it was opened or an Item in it was used, whichever is later.

With 60 Vaults the last customer is the most useful thing on the first page, and at a website the login from yesterday
comes first. Nothing records this today. A Favorite is stored at the Item, so in a shared Vault one person's star is
everybody's.

- **Last used:** Core notes the time when somebody copies a secret, fills an Item in, signs in with it or opens its
  website, and when they open a Vault. Showing an Item does not count.
- It stays **on this device**, as one record of the Account, sealed under the master unlock key with the format Core
  already uses. It never waits to be sent. Sign out, Remove and Wipe delete it, and Travel mode deletes the lines of
  hidden Vaults. If it does not open after new credentials, it starts empty.
- The `Items` observation carries the time for each Item and Vault. A copy must not send the whole list again.
- **Favorites** move from the Item to the User. The Server stores which Items a User starred, as it does today for all
  together, and tells only this User's devices. Starring changes neither the version nor the date of an Item. A Member
  who may only read can star as well.

The Server learns nothing about use. Proton Pass sends the time of each use to its server and gets one order on all
devices; Bitwarden keeps it on the device. Bittery does the second.

**What is lost:** phone and laptop each have their own order, the Extension has its own too, and a new device starts
without one.

## Done when

A Core test copies a password, locks, unlocks and still has the time, and the fake Server saw no request. A browser test
with two people shows that one does not see the other's star.
