# Revoke access first, then rotate each vault key

A departure must succeed even if someone edited an item, a file is unreadable or the departing
device is offline. Requiring that device to rotate every shared vault in the departure transaction
made any one of those vaults a blocker.

## Revocation

The [server](../../apps/server/src/domains/vaults/departure.rs) removes the departing member’s
wrapped keys, ends their share links for affected items, records the change and marks each vault
that others still use for rotation. If the owner leaves, the highest-ranking remaining member
takes over. A [team departure](../../apps/server/src/domains/teams/departure.rs) also ends the
user’s sessions. Vaults only that user could open go with them as personal vaults.

This transaction ends server access. It cannot recall a copy someone already made. A new key
protects subsequent writes. After a removal, the remover’s client attempts rotation for the
affected vaults they manage. A failed or interrupted rotation stays due for a vault owner or admin.

## One online plan per vault and initiator

1. The [server](../../apps/server/src/domains/vaults/rotation.rs) snapshots the key version,
   members, roles, keys, item versions and attachment envelopes. A new plan replaces that user’s
   open plan for the vault. Normal writes can continue.
2. [Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/rotation.rs)
   reads and uploads bounded pages. It checks recipients against the membership shown when the
   action began, including the initiator and any member just removed. It re-encrypts readable
   items and rewraps attachment keys. File contents stay in place. Automatic rotation stops on
   unreadable content. A manual rotation requires explicit consent to carry it over unchanged.
3. Finalization checks the initiator’s authority, snapshot and staged outputs again. One transaction
   changes the key version, preserves item and envelope versions and clears the rotation flag.
   A stale snapshot requires a new plan. Repeating a completed finalization returns the same
   result while the plan remains available.

## Which keys can receive new data?

[Reading and writing use different checks](../../packages/client-runtime/crates/bittery-client-core/src/runtime/vault_key.rs).
Core can display readable items while it waits for confirmation. New writes and grants require
a confirmed key. A device remembers the key it created or first accepted. When the user owns
the vault, a key wrapped for their public key needs additional confirmation even on first use.

[Core checks replacements](../../packages/client-runtime/crates/bittery-client-core/src/runtime/confirmed_keys.rs)
before replacing the local items. It can verify a non-older wrapper under the user’s master
unlock key, recognize the same key in a new wrapper, or compare unchanged items under a newer
key. The comparison needs at least two matches covering at least half the remembered item count.
A mismatch fails the comparison. Otherwise the person can confirm the specific key shown.
A locked account defers comparison until unlock.

Pending edits can survive rotation. A retained `vault_key_superseded` rejection lets Core
re-seal the work under the confirmed replacement as a new operation when the original key is
available. A lost response alone never justifies sending a different operation.

See [server tests](../../apps/server/src/domains/vaults/http/rotation_tests.rs),
[confirmation tests](../../packages/client-runtime/crates/bittery-client-core/src/runtime/confirmed_keys_tests.rs)
and [recipient keys](0017-the-server-is-trusted-for-the-keys-of-other-people.md).
