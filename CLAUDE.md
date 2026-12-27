# Bittery

Zero-knowledge password manager: a Rust Server that people host themselves, with Web, Desktop, Extension
and native Android and iOS apps.
Client behaviour lives once, in the shared Rust Runtime `packages/client-runtime`. The clients are its
hosts.

- `CONTEXT.md`: product vocabulary for code, UI copy and docs.
- `docs/adr/`: settled decisions. If a change conflicts with one, say so and amend the ADR first.
- `planning/evolutionary-rust-runtime/map.md`: the Runtime migration. Read it before changing
  authentication, storage, Sync or which module owns client state. Tickets: `docs/agents/issue-tracker.md`.
- `DESIGN.md` for UI: building blocks in `packages/ui`, the pages of Web and Desktop in `packages/app`.
- `RELEASING.md` for versions, `packages/crypto/core/DEVELOPMENT.md` for crypto.

## Rules

- Build the simplest design that serves a person using the product today. Prefer deleting code to
  generalising it, and test behaviour at public interfaces rather than internals.
- Bittery has no users yet: no upgrade paths, compatibility layers or old protocol versions on clients.
- Cryptographic algorithms and persisted formats stay as they are.
- Runtime policy exists once, in Core. A host supplies platform primitives and never receives Session
  credentials or private keys, not even through a generic authenticated proxy.
- A bug fix includes a test that failed before it.

## Checks

- Types: `pnpm exec turbo -F <pkg> check-types`, with `-F '...<pkg>'` for dependents. Server:
  `pnpm check:server`.
- One test: `pnpm --filter <pkg> exec bun test <file>`,
  `cargo test --manifest-path <Cargo.toml> <name>`, or
  `pnpm --filter web exec playwright test <spec>` (slow: rebuilds the Server).
- Android, in `apps/android`: `./gradlew -Pabis=arm64-v8a :app:testDebugUnitTest :app:lintDebug`. iOS:
  `apps/ios/prepare.sh` before the first build and after a change of Core, then the scheme `Bittery` in
  Xcode. `.github/workflows/ci.yml` has both in full.
- All browser tests for a pushed branch: `gh workflow run e2e.yml --ref <branch>`. Not `ci.yml`, which would
  repeat everything that the pull request checks.
- Format: `pnpm exec biome check --write <files>`.
- Before a ticket is done: `pnpm check:ci`, and `pnpm check:ci:rust` if Rust changed.

## Gotchas

- Web and Extension tests need one `bun test` process per file because module mocks leak between
  files. Web `.tsx` tests also need the DOM preload from `packages/config/run-tests.mjs`.
- Server and end-to-end tests need Postgres: `pnpm db:start`.
- Missing `paraglide` modules mean `pnpm i18n:generate` has not run. New text goes into both
  `en.json` and `de.json` in `packages/i18n/messages`.
- Types defined in Rust are generated for other languages (ADR 0012). Change the Rust type and rerun
  its `generate:*` script.
- A new Server route needs the `write-openapi` binary, `pnpm --filter @bittery/api-contract generate`
  and the new counts in `apps/server/src/http/openapi.rs`. `pnpm contracts:check` shows what is stale.
- Changed Core or crypto code, a new Rust version or a changed lockfile changes the WASM bindings. Run
  `pnpm build:crypto-wasm` and commit the result. The WASM itself is not in Git. So run it after a merge or a
  checkout that brings another Core as well, or browser tests use the old one and do not say so.
- Create migrations with `pnpm run db:create -- <name>`. A merged migration is frozen.
