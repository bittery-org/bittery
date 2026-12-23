# Rotation plans coordinate Vault key rotation

Amended 2026-12-23: losing access and replacing the key are two steps.

**Losing access is immediate.** Leaving a Team, being removed from a Team or Vault, and deleting an Account are each one Server transaction. It deletes the wrapped Vault keys of that User, hands Vaults over to the remaining Member with the highest role, revokes Sessions where the Team membership ends, writes audit and Sync events, one audit entry for each handover, and marks every Vault that other Members still use as due for a new key. Nothing about encryption can delay or block it, and neither can a missing paid plan: only giving access needs one.

**Replacing the key follows, and only an owner or admin of the Vault does it.** After a removal the client of the person who removed the Member does it right away for the Vaults they manage. Every other Vault shows its owners and admins that a new key is due. The person who lost access takes no part, so they never see the new key. Until the new key is there, the Server already refuses them everything; the new key protects against a copy of the old one.

There is one rotation command, "replace the key of this Vault", and it is online. It creates a short-lived, server-recorded Rotation plan, which fixes the initiating User, the expected key version, the Member set, the Item versions and the Attachment envelopes. The client fetches its input and uploads the encrypted results in bounded pages, and finalization checks everything again and applies the plan in one transaction. A User has at most one open plan for each Vault, taken from one consistent snapshot. Plans expire after 30 minutes of inactivity, never live longer than 24 hours, are single-use, and do not lock ordinary writes. A stale plan starts over; if the app closes midway, the Vault stays due. Core refuses a plan that still names the person who was just removed. Finalizing a completed plan again returns its stored result.

Rotation replaces keys, not content: it raises the Vault's key version but no Item or envelope version. Everything sealed or wrapped with a Vault key names the Vault and the key version, and the Server compares both in the transaction that writes. An Item, Import or Move under an older key gets the retained rejection `vault_key_superseded`; an online request answers `409 VAULT_KEY_SUPERSEDED` and changes nothing. Somebody who accepts an Invitation whose key was replaced since then joins without that Vault, and the people who manage the Vault see that.

**Work accepted offline survives a new key.** Core keeps the Vault key that accepted work is sealed under with that work, wrapped for the Account's own public key in the format of a Member. After the refusal it refreshes, opens the content with that key and seals it again under the current one, as a new Operation. It never guesses whether the first request arrived, because only the refusal starts this. While the Account is locked, the work waits. Pending work therefore does not hold up a rotation.

Core seals again only under a key that it can confirm. An owner's wrapped key is authenticated and names its version. A Member's comes from the Server as it is, so the new key has to open Items that the Device already had, to the same content, and none may differ. Otherwise the content stays on the Device and is shown as not saved. The Items for this comparison are those of the authority before the refresh, so a refresh must not drop them while such work is waiting.

An Item that does not open with the keys on the Device means that these keys are outdated. Core refreshes, and it never treats the Account as broken for that.

The client never carries content over that it cannot open without saying so. After a removal such a Vault stays due. An owner or admin who replaces the key by hand is told how many entries do not open and decides whether to leave them behind, because another Member may still be able to open them.

Attachments use per-Attachment keys wrapped by the Vault key. Rotation rewraps those keys instead of downloading and rewriting the stored files.

Before this amendment the departing Member's own client rotated every shared Vault, and all plans were finalized together with the departure in one transaction. That let any stale Vault block a departure and needed six kinds of retained Operations.
