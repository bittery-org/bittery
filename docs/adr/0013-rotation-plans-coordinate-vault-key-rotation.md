# Rotation plans coordinate Vault key rotation

Amended 2026-12-23: losing access and replacing the key are two steps. Core seals and shares only under a key that is confirmed.

**Losing access is immediate.** Leaving a Team, being removed from a Team or Vault, and deleting an Account are each one Server transaction. It deletes the wrapped Vault keys of that User, hands Vaults over to the remaining Member with the highest role, revokes Sessions where the Team membership ends, writes audit and Sync events, one audit entry for each handover, and marks every Vault that other Members still use as due for a new key. Nothing about encryption can delay or block it, and neither can a missing paid plan: only giving access needs one.

**Replacing the key follows, and only an owner or admin of the Vault does it.** After a removal the client of the person who removed the Member does it right away for the Vaults they manage. Every other Vault shows its owners and admins that a new key is due. The person who lost access takes no part, so they never see the new key. Until the new key is there, the Server already refuses them everything; the new key protects against a copy of the old one.

There is one rotation command, "replace the key of this Vault", and it is online. It creates a short-lived, server-recorded Rotation plan, which fixes the initiating User, the expected key version, the Member set, the Item versions and the Attachment envelopes. The client fetches its input and uploads the encrypted results in bounded pages, and finalization checks everything again and applies the plan in one transaction. A User has at most one open plan for each Vault, taken from one consistent snapshot. Plans expire after 30 minutes of inactivity, never live longer than 24 hours, are single-use, and do not lock ordinary writes. A stale plan starts over; if the app closes midway, the Vault stays due. Core refuses a plan that still names the person who was just removed. Finalizing a completed plan again returns its stored result.

Rotation replaces keys, not content: it raises the Vault's key version but no Item or envelope version. Everything sealed or wrapped with a Vault key names the Vault and the key version, and the Server compares both in the transaction that writes. An Item, Import or Move under an older key gets the retained rejection `vault_key_superseded`; an online request answers `409 VAULT_KEY_SUPERSEDED` and changes nothing. Core then refreshes and repeats the online request once. A file that is already uploaded is not sent again, because only its key is wrapped for the Vault. Somebody who accepts an Invitation whose key was replaced since then joins without that Vault, and the people who manage the Vault see that.

**Work accepted offline survives a new key.** Core keeps the Vault key that accepted work is sealed under with that work, wrapped for the Account's own public key in the format of a Member. After the refusal it refreshes, opens the content with that key and seals it again under the current one, as a new Operation. It never guesses whether the first request arrived, because only the refusal starts this. While the Account is locked, the work waits. Pending work therefore does not hold up a rotation. A new Vault that waits to be created keeps its key in the same way: every sign-in wraps it again when the master unlock key has changed, unless the Server already has that Vault.

**Core seals or shares something under a Vault key only if it is the first key this Device got for that Vault, or a replacement that is confirmed.** This holds for new, edited, moved and imported Items, for files, for work that is sealed again, for Invitations, for adding a Member and for replacing the key once more. `vault_key::sealing_key` is the one place that decides it.

A replacement is confirmed in one of three ways:

- It is wrapped under the person's own master unlock key, and its version is not lower than that of the trusted key. Nobody else can make such a wrapped key.
- A Member's wrapped key comes from the Server as it is. So the new key has to open Items that this Device had, to the same content. At least two have to agree, and at least half of the most Items the Vault had here since the last confirmed key. One that differs is a refusal. Items that were deleted or edited say nothing, and leaving them out first does not lower the number.
- The person confirms it after asking whoever manages the Vault. The request names the key they were shown.

A Vault that was created here starts with the key that was made here, not with what the Server lists. Which key is trusted stays on the Device when a Vault disappears, as its version, a SHA-256 of the wrapped key and the number of Items. So a Vault that comes back is compared with what it was. A Vault that was hidden by Travel mode comes back without a question unless its key changed. Somebody who was removed and added again gets a newly wrapped key and confirms it once.

While a replacement is not confirmed, the Vault can be read. New work is refused with `VAULT_KEY_UNCONFIRMED`, and accepted work waits and goes on after the confirmation. An honest replacement has to be confirmed by hand where there is too little to compare: a Vault with fewer than two Items, or one of which more than half was edited or deleted while the Device was away.

The Items for the comparison are those the Device had before the refresh, so the refresh compares them in the same step that replaces them. An Item under a newer key changes nothing here before that. While the Account is locked nothing can be compared, and a Vault with another key keeps its old key and Items until the next unlock.

An Item that does not open with the keys on the Device means that these keys are outdated. Core refreshes, and it never treats the Account as broken for that.

The client never carries content over that it cannot open without saying so. After a removal such a Vault stays due. An owner or admin who replaces the key by hand is told how many entries do not open and decides whether to leave them behind, because another Member may still be able to open them.

Attachments use per-Attachment keys wrapped by the Vault key. Rotation rewraps those keys instead of downloading and rewriting the stored files.

Before this amendment the departing Member's own client rotated every shared Vault, and all plans were finalized together with the departure in one transaction. That let any stale Vault block a departure and needed six kinds of retained Operations.
