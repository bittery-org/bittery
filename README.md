# Bittery — Zero-Knowledge Password Manager

[![Website](https://img.shields.io/badge/website-bittery.com-2563eb)](https://bittery.com)
[![License](https://img.shields.io/badge/license-AGPL--3.0--only-f97316)](LICENSE)
[![Docs](https://img.shields.io/badge/docs-bittery.com%2Fdocs-64748b)](https://bittery.com/docs)

**Bittery is an open source password manager with zero-knowledge, end-to-end encryption.** Your passwords, notes, cards, and TOTP secrets are encrypted on your device before they ever reach a server — so a stolen copy of the server's data opens nothing. The one thing you trust the server with is the key of a person you share a vault with, and [eight words](SECURITY.md#shared-vaults-teams) let you check even that.

> Your passwords are encrypted on your device, before anything leaves it.

---

## Why Bittery?

- **True zero-knowledge** — Your master password and Secret Key never leave your device. The server only stores encrypted data.
- **Two-key protection** — Your master password plus a unique Secret Key. Guessing one isn't enough.
- **Everywhere you are** — Web, desktop (macOS, Windows, Linux), and a browser extension, with native Android and iOS apps to follow. Syncs across every device in seconds.
- **Share safely** — Encrypted vault sharing for families and teams, plus expiring secure links.
- **Your own server** — [Host it yourself](https://bittery.com/docs/self-hosting/overview) with Docker. Every feature is included, without a subscription.
- **Transparent by design** — Source code is public. Anyone can verify how encryption works — or run their own instance.

## Get started

1. [**Set up your server**](https://bittery.com/docs/self-hosting/overview) and open its whole address in the browser. The first person who signs up becomes the administrator.
2. Invite everybody else from the Team page.
3. [**Download the apps**](https://bittery.com/download) for desktop and browser, and enter the address of your server.

New to Bittery? Read the [getting started guide](https://bittery.com/docs/getting-started/create-account) or [import from another password manager](https://bittery.com/docs/getting-started/import-passwords) (1Password, Bitwarden, KeePassXC, Chrome, and Firefox).

## Security

Bittery is built around a zero-knowledge architecture:

- **Client-side encryption** with AES-256-GCM before data is stored or synced
- **SRP authentication** — your password is never sent to the server, not even as a hash
- **Vault sharing** with RSA-4096 key pairs
- **Strong key derivation** (PBKDF2 + HKDF) from your master password

For the full security model, see the [security documentation](https://bittery.com/docs/security).

Found a vulnerability? Please report it privately — see [SECURITY.md](SECURITY.md).

## Contributing

We welcome bug reports, feature ideas, and pull requests. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup instructions and PR guidelines.

<details>
<summary><strong>Development setup</strong> (for contributors)</summary>

### Prerequisites

- [Node.js](https://nodejs.org/) 24+
- [pnpm](https://pnpm.io/) 10+
- [Rust](https://www.rust-lang.org/tools/install)
- [Docker](https://www.docker.com/) (for PostgreSQL)

### Quick start

```bash
pnpm install
pnpm run db:start
pnpm run db:migrate
pnpm run dev
```

Open [localhost:3001/open#devd-evde-vdev-devd-evde](http://localhost:3001/open#devd-evde-vdev-devd-evde) once in your browser, because a server is closed without the secret part of its address. Use Chrome or Firefox, or HTTPS: Safari keeps no such cookie for `http://localhost`.

Local URLs: web app at [localhost:3001](http://localhost:3001), API at [localhost:3000](http://localhost:3000), marketing site at [localhost:3003](http://localhost:3003).

For Rust API auto-restart, install `cargo-watch` once: `cargo install cargo-watch`.

</details>

<details>
<summary><strong>Tech stack & project structure</strong></summary>

### Platforms

| App | Stack |
|-----|-------|
| Web | React, TanStack Router, Vite |
| Server | Rust, Axum |
| Desktop | Tauri 2 |
| Extension | Chrome Manifest V3 |

### Monorepo layout

```text
bittery/
├── apps/
│   ├── web/              # Web app
│   ├── marketing/        # Website & docs
│   ├── server/           # API server
│   ├── desktop/          # Desktop app
│   └── extension/        # Browser extension
├── packages/             # Shared libraries (core, ui, sync, crypto, i18n, …)
└── deploy/docker/        # Docker Compose for a server
```

</details>

<details>
<summary><strong>Environment variables</strong></summary>

Create `.env` in the repository root:

```env
DATABASE_URL=postgresql://postgres:postgres@localhost:5432/bittery
JWT_SECRET=<random-secret>
CORS_ORIGIN=http://localhost:3000,http://localhost:3001
WEB_APP_URL=http://localhost:3001
BITTERY_DOOR_KEY=devd-evde-vdev-devd-evde
TRUST_PROXY_MODE=none
BITTERY_ALLOW_INSECURE_HTTP=false
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [self-hosting docs](https://bittery.com/docs/self-hosting/overview) for the full list including optional storage, production Redis, and rate limiting settings.

</details>

## License

Copyright (C) 2025-2026 Bittery.

Bittery is free software, licensed under the GNU AGPLv3 and GPLv3. The split follows the component:

| Component | License |
| --- | --- |
| `apps/server` | [AGPL-3.0-only](LICENSE) |
| `apps/web`, `apps/extension`, `apps/desktop`, `apps/marketing` | [GPL-3.0-only](LICENSE-GPL) |
| `packages/*` (including `packages/crypto/*`) | [GPL-3.0-only](LICENSE-GPL) |

Each app and package carries its own `LICENSE` file, so the boundary is unambiguous in any subtree you vendor or redistribute.

The crypto core is GPLv3 rather than AGPLv3 so that it links cleanly into both the AGPL server (via AGPLv3 §13 cross-compatibility) and the GPL clients.

The word lists for passwords come from others: the English one from the [EFF](https://www.eff.org/deeplinks/2016/07/new-wordlists-random-passphrases) (CC BY 4.0), the German one from [dys2p](https://github.com/dys2p/wordlists-de) (CC0). Details are [next to them](packages/client-runtime/crates/bittery-client-core/src/words/README.md).

The license covers the code, not the name: Bittery™ is our unregistered trademark, so please rename your fork if you distribute a modified version. See [TRADEMARK.md](TRADEMARK.md) — it's short and friendlier than it sounds.

Contributions require signing our [Contributor License Agreement](https://gist.github.com/bittery-bot/a75c287eccaaaa188b02c3cac1c8472b). See [CONTRIBUTING.md](CONTRIBUTING.md).
