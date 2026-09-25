# Working in Bittery

Read `CONTEXT.md`, `docs/adr/README.md`, and `planning/evolutionary-rust-runtime/map.md` before
changing authentication, storage, Sync, client architecture, or application ownership.

For product vocabulary or ADRs, read `docs/agents/domain.md`. For UI work, read `DESIGN.md`; for
versions, `RELEASING.md`; for crypto-core work, `packages/crypto/core/DEVELOPMENT.md`.

## Planning

For Wayfinder maps, decision tickets, specs, implementation tickets, or tracker status, read
`docs/agents/issue-tracker.md`. Before specifying or implementing a new architectural slice, resolve its
frontier through Wayfinder/grilling and record the answer.

Start a slice only when its ticket is `ready-for-agent` and its dependencies are complete. Make the
smallest end-to-end path pass before widening its variants.

Prefer test-first implementation. A bug fix includes a reproducing test. Explicit throwaway binding
spikes are exempt and must record the question and verdict before their code is removed.

## Checks

Use `pnpm exec turbo -F <pkg> check-types` while working; add `-F '...<pkg>'` for dependents. The
package-filter form skips Paraglide and can report false missing-module errors. Use `pnpm check:server`
for Rust server work. Run `pnpm check:ci` before a phase completes and `pnpm check:ci:rust` when Rust
changed. Documentation-only changes require valid links and `git diff --check`.

The client Runtime Chromium suites (`pnpm --filter @bittery/client-runtime run test:chromium`, the
last step of `pnpm check:ci`) run on macOS and Linux without a display server. Every launch goes
through `packages/client-runtime/tests/support/chromium.ts`, which forces Chromium's new headless
mode; never launch Playwright directly or headed there. The Web Playwright suites are headless.

The Desktop `cargo test` steps of `pnpm check:ci:rust` compile and run on macOS and Linux. Test
builds give the shared keychain vault a mock credential off Linux, so they never read the macOS
Keychain. Every `#[ignore]`d actual-OS-keychain acceptance is Linux-only and refuses to start
elsewhere through `keychain::require_linux_os_keychain_acceptance`: on Linux `keyring` is headless
kernel keyutils, while elsewhere it is the user's real, prompting credential store (or the test-build
mock, which proves nothing). That covers `runtime_host/profile_source_tests.rs`,
`storage_keychain_tests.rs`, `native_legacy_acceptance.rs`, `native_cross_account_move_acceptance.rs`
and the two real-keychain acceptances in `native.rs`. `real_native_binary_source_ports` in
`native_source_process_tests.rs` is Linux-only as well, because it isolates the IPC socket with
`XDG_RUNTIME_DIR`, which only Linux honours.

Run Extension test files in separate Bun processes. Server tests require the development database.
End-to-end tests rebuild the Server and boot Vite, so reserve them for acceptance paths.
Run `pnpm exec biome check --write <changed files>` on changed
TypeScript. A new Server route also regenerates OpenAPI and `@bittery/api-contract` and updates route
count assertions. Generate Rust-defined cross-language types under ADR 0012. Create migrations with
`pnpm run db:create -- <name>`; merged migrations are frozen.
