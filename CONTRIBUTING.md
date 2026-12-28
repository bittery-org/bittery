# Contributing to Bittery

Thanks for helping improve Bittery. See the [license overview](README.md#license) for the terms that apply to each component.

## Contributor License Agreement

**Before we can merge your first pull request, you must sign our [Contributor License Agreement](https://gist.github.com/bittery-bot/a75c287eccaaaa188b02c3cac1c8472b).** The CLA Assistant bot will comment on your PR with a link; signing takes one click and covers all your future contributions.

The CLA grants us the right to relicense your contribution. We need it for one specific reason: GPLv3 conflicts with Apple's App Store terms, so without it we could not ship our mobile clients. The [CLA](https://gist.github.com/bittery-bot/a75c287eccaaaa188b02c3cac1c8472b) explains this in full, and includes our commitment that every accepted contribution stays published under the AGPLv3/GPLv3.

Please don't send substantial work before signing — we'd hate to have to turn away a good patch.

## Before You Start

- Search existing issues and discussions before opening a new one.
- For security issues, do not open a public issue. Email `developer@qrawall.com` and see [SECURITY.md](SECURITY.md).
- Use the [product glossary](CONTEXT.md) and [design guide](DESIGN.md) for user-facing changes. Check the [architecture decisions](docs/adr) before changing an existing design.
- Keep authentication, keys, storage and sync in the [Rust client runtime](packages/client-runtime/CONTEXT.md). Apps supply platform services. Session credentials and private keys stay in the runtime.

## Local Setup

Install Node.js 26, pnpm 12, [Bun](https://bun.sh/), [Rust via rustup](https://rustup.rs/) and Docker with Compose. The repository pins the Rust toolchain and WebAssembly target in [rust-toolchain.toml](rust-toolchain.toml).

From the repository root, copy [`.env.example`](.env.example) to `.env`. Run `openssl rand -hex 32` and paste the output into the empty `JWT_SECRET` setting. The other defaults work for local development.

```bash
pnpm install
pnpm run build:crypto-wasm
pnpm run db:start
pnpm run db:migrate
```

Start the API and web app in separate terminals.

```bash
pnpm run dev:server:once
pnpm run dev:web
```

Open [the local web app with its whole address](http://localhost:3001/open#devd-evde-vdev-devd-evde) once in Chrome or Firefox. The part after `#` matches `BITTERY_DOOR_KEY` in the example file. Safari needs HTTPS to keep the cookie. After that first visit, use [localhost:3001](http://localhost:3001). The API listens on [localhost:3000](http://localhost:3000).

For automatic server restarts, install `cargo-watch` with `cargo install cargo-watch` and use `pnpm run dev:server`. Rebuild the WebAssembly bindings with `pnpm run build:crypto-wasm` after changing the Rust Runtime or crypto core.

| To work on | Run |
| --- | --- |
| [Desktop](apps/desktop/README.md) | `pnpm run dev:desktop` |
| [Browser extension](apps/extension/README.md) | `pnpm run dev:extension` |
| [Website and docs](http://localhost:3003) | `pnpm run dev:marketing` |

## Database Migrations

Server migrations live in `apps/server/migrations`. Once a migration has merged, make further changes in a new migration.

```bash
pnpm run db:create -- descriptive_migration_name
pnpm run db:migrate
```

## Checks

Use focused checks for the area you changed:

```bash
pnpm --filter server test
pnpm --filter web check-types
pnpm i18n:check
```

Run `pnpm check:ci` before opening a pull request. If you changed Rust, also run `pnpm check:ci:rust`. For platform-specific checks, see the [CI workflow](.github/workflows/ci.yml).

If you change translation files in `packages/i18n/messages/*.json`, run:

```bash
pnpm i18n:generate
```

## Pull Requests

- Explain the user-facing change and why it is needed.
- For bug fixes, include a regression test that fails before the fix.
- Keep user-facing text in the i18n message files for every supported language.
- Do not commit secrets, local database files, or build outputs. Generated bindings and contracts are the exception: they belong into the commit that changes them.
