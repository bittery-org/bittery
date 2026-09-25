# 108 — Finish Web: residual authenticated callers through the Runtime

Type: grilling
Status: resolved
Blocked by: 105
Spec: ../web-residual-runtime.md

## Decision

2026-09-25: the maintainer resolved how Web callers still on the legacy
`createSessionRefreshingApiClient` work after Runtime Sign-in, which no longer populates the legacy
token store (d9e82992). Every such caller receives 401 today, so Dashboard, Settings, Devices,
Billing, Admin and the sidebar fail to load. The [specification](../web-residual-runtime.md)
records the full decisions:

- Shared presentation moves into `@bittery/client-runtime` (`/presentation` for pure derivations,
  `/react` for composed hooks); apps render and route only.
- Dashboard Vaults/stats and identity come from local Runtime data and work offline.
- Server reads are per-resource closed Runtime reads; server-only data is online-only with an
  explicit offline-unavailable state. Entitlement caching is deferred to offline support.
- Billing checkout/portal return a typed `https` URL; the host navigates.
- Simple mutations are online-only closed commands; Core refuses revoking the current Session.
- Key-material ceremonies ([115](115-runtime-key-material-ceremonies.md)) and Signup/Recovery
  ([116](116-runtime-owned-signup-and-recovery.md)) are separate slices. No credential export,
  generic authenticated proxy or legacy credential mirror.

This is the next Web delivery priority. Delivery order: 109, then 110–112 in parallel, then 113,
then 114. 115 and 116 follow after their own specifications.

## Comments

2026-09-25 opened after a local run showed Dashboard, Settings and Devices returning 401 after a
successful Runtime Sign-in while the 105 Team-page reads returned 200. Resolved the same day through
a grilling session. Signup and Recovery were found to still call `storeLoginSessionOwned`, which
writes the token, master unlock key and Vault keys into the legacy store; no earlier ticket covered
them, so 116 was opened.
