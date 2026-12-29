# Trust the first public key for a recipient on each device

When you give someone a vault, the server supplies their public key. If someone controls the
running server at that moment, they could substitute their own key and read that shared vault.
A database copy alone does not give that access.

## What Core remembers

For each local account, Core remembers the fingerprint of the first public key it accepts for
each user ID. Showing someone’s eight words can establish that first key before sharing.
[Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/known_keys.rs)
refuses a different key for that user when granting access or rotating a vault key. Signing out
keeps this record. Removing the account or using a new device starts a new trust decision. If the
server says that the account was deleted, the device keeps the fingerprints and IDs without a name.
They count when the person can still sign in.

Core also remembers who belongs in a vault: whoever got access on this device, and whoever the
person confirmed in the member list. That list comes from the server, so it could name someone
nobody invited, also in a vault that isn't shared. A new vault key goes to nobody else. The app shows
unconfirmed members first and asks once for each vault and device.

The recipient’s device derives their own words from their private key. Before sharing, the
two people can [compare all eight words](../../SECURITY.md#shared-vaults-teams) in the same
language over the phone or in person. If they differ, stop. The app cannot tell whether the
comparison happened.

## Who grants access

An invitation can request vaults. Joining leaves those requests waiting. A vault owner or admin
must [grant access](../../packages/client-runtime/crates/bittery-client-core/src/runtime/give_access.rs)
to named users and vaults. [Rotation](0013-rotation-plans-coordinate-vault-key-rotation.md)
also stops if the plan includes a recipient the initiator hasn't confirmed.

## Why comparison is optional

A compulsory confirmation button cannot prove two people spoke. A server setting would let
the same server disable the check. A signed key directory would require a separate protocol.
We chose a visible comparison and a local record of the first key, accepting the first-use
trust described above.

[Tests for grants, key changes and word comparisons](../../packages/client-runtime/crates/bittery-client-core/src/runtime/give_access_tests.rs)
