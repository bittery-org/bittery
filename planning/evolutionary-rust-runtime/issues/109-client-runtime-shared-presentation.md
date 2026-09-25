# 109 — Move Runtime presentation into client-runtime

Type: task
Status: claimed
Blocked by: 108
Spec: ../web-residual-runtime.md

## Contract

Move `packages/ui/src/runtime-presentation/` (`items.ts`, `session.ts`, `account-departure.ts`,
`use-account-presentation-state.ts`, `use-runtime-mutation.ts`) into `@bittery/client-runtime`, as
decided in the spec's decision 1:

- Pure derivations go to a new `@bittery/client-runtime/presentation` export with no React import.
- Composed hooks go to `@bittery/client-runtime/react`. Add `useRuntimeItemsView()`, the current
  composition in `apps/web/src/hooks/use-runtime-items.ts`, and delete that Web file.
- Add a pure `deriveDashboardStats(itemsView)` returning Vault and non-deleted Item counts. Ticket
  111 consumes it.
- Move `VaultOption` from `packages/ui/src/components/vault/types.ts` to `client-runtime`; `ui`
  imports it from there.
- Move the item-payload types into `@bittery/types` (re-exported by `@bittery/shared`); `client-runtime`
  does not depend on `@bittery/shared` (amended 2026-09-25, see Comments).
- Delete `@bittery/ui/runtime-presentation` and its `package.json` export. Update all 23 importing
  files; leave no re-export shim.

Behaviour is unchanged. No new Runtime request, protocol change or Server change.

## Acceptance

Existing unit tests move with their modules and pass, and `deriveDashboardStats` gets unit tests
for empty, deleted-Item and multi-Vault cases. `rg runtime-presentation` finds no remaining import.
Run `pnpm exec turbo -F @bittery/client-runtime check-types -F '...@bittery/client-runtime'`, the
affected package tests, `pnpm exec biome check --write` on changed files, the existing
`items-crud`, `items-organize` and `vaults` browser suites, then `pnpm check:ci`.

## Comments

2026-09-25 decision amendment (maintainer): the specified type-only `client-runtime` →
`@bittery/shared` edge closes the existing cycle `shared` → `crypto-port` → `client-runtime`
(`crypto-port` imports `@bittery/client-runtime/worker`; `packages/client-runtime/CONTEXT.md`
records that turbo rejects it). The maintainer chose to move the item-payload type family into the
leaf `@bittery/types`, re-exported unchanged by `@bittery/shared`, so `client-runtime` depends only
on `@bittery/types` and `@bittery/api-contract`. The spec's decision 1 is amended accordingly.


2026-09-25 implementation integrated on `web-residual/integration` after independent static review
(two rounds: a blocking accidental truncation of four `ui` item-form modules was fixed, the
`src/react/` no-effect invariant now walks subdirectories and exempts only `presentation/`, and the
cycle amendment above was verified). No check has been run yet: at the maintainer's request (disk
space) every build, install, test and CI gate runs once on the integrated `pivot/rust-client-core`
after 114. Status stays `claimed` until those checks pass.
