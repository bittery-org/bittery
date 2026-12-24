# 124 — Make Core as simple as the product needs

Status: ready-for-agent
Blocked by: none

At `75d6137b` Core has 80,785 lines of production Rust and 112,726 lines of tests. Every later host
builds on it, so it is simplified before the Desktop cutover. The expected result is roughly 35,000
and 30,000 lines. The maintainer agreed to the product changes on 2026-12-23; they are in the map.

## Target shape

- **Store:** Vaults, Items, Operations and one head row per Account, changed by one update function.
- **Session:** one object with keys and decrypted data that exists only while unlocked. Lock drops it.
- **Worker:** one loop per Account that sends, pulls and waits. No lock is held during a request.
- **Errors:** retry, refetch the one record, reject the one Operation, or ask to sign in again. One bad
  record or answer never stops an Account or a loop.

## Steps

Each step leaves the tree green and goes through Core, bindings, TypeScript, hosts, Server and tests.

1. Done: dead code and the unused native bindings are gone. They return with 128 in a much smaller form.
2. Done: the Server stores nothing sealed under a replaced Vault key, and Core seals accepted work again.
3. Done: "Reset local data" replaced recovery export and repair.
4. Done: the durable cross-Account Move is gone. Desktop keeps its TypeScript one until step 12 and 66.
5. Done: a Move is one request and keeps the stored files.
6. Done: a Vault or Team picture is one request.
7. Done: share links are created online.
8. Done: replacing a Vault key is one online command.
9. Done: the new store. An Account is one head and three kinds of rows, changed by one function.
10. The worker, the error rule, early Session renewal and request deadlines. A real conflict after sealing
    again becomes "Not saved" instead of dropping the edit. Editing an Item that is not confirmed yet works. `network-failures.spec.ts` has a test that waits for them.
11. The Session object and the new Lock. Signing out also ends the Session at the Server. The Server counts live
    connections per tab, so that closing one tab does not cut off the others.
12. Cross-Account Move as an online copy.
13. Desktop to Extension as one message with the full state. The lock button of the Extension asks Desktop to lock, and
    both lock. Unlocking stays with Desktop. Amend ADR 0004, which refuses both today.
14. Can wait: one contract script instead of ten.

## Tests

One harness drives the real Runtime through `request` and `observe` against a fake Server; about 15
scenarios run against the real one. Tests of internals go when the internals go. These properties always
keep a test: one Server effect after a lost reply, no keys or plaintext after Lock, no accepted work
lost in a crash, and nothing stored under an outdated Vault key.

## Done when

All steps up to 13 are done and both CI commands pass.
