# 109 — Move Runtime presentation into client-runtime

Type: task
Status: ready-for-agent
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
- Add a type-only `@bittery/shared` dependency to `client-runtime`.
- Delete `@bittery/ui/runtime-presentation` and its `package.json` export. Update all 23 importing
  files; leave no re-export shim.

Behaviour is unchanged. No new Runtime request, protocol change or Server change.

## Acceptance

Existing unit tests move with their modules and pass, and `deriveDashboardStats` gets unit tests
for empty, deleted-Item and multi-Vault cases. `rg runtime-presentation` finds no remaining import.
Run `pnpm exec turbo -F @bittery/client-runtime check-types -F '...@bittery/client-runtime'`, the
affected package tests, `pnpm exec biome check --write` on changed files, the existing
`items-crud`, `items-organize` and `vaults` browser suites, then `pnpm check:ci`.
