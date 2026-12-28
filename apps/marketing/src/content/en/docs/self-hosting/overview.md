---
title: Host Bittery yourself
description: See what you need to run Bittery in one container, with Docker Compose, or on Railway.
order: 1
---

Create the first account on your server, then invite your team. Everyone can share vaults, send share links, and save attachments. Bittery is open source. You get all the features without a license file or subscription.

## Where will you run Bittery?

- **On your laptop.** [Use Desktop as your server](/docs/self-hosting/desktop) and pair other devices over your home Wi-Fi.
- **At home, on a NAS or a small server.** [Set up with one container](/docs/self-hosting/one-container) starts everything with one command and keeps it in one volume.
- **On a Linux server with a domain.** [Set up with Docker Compose](/docs/self-hosting/docker-compose) takes you from a single install command to your first account.
- **With a hosting provider.** The [Railway template](/docs/self-hosting/railway) is in preparation. If you find a one-click listing on a service such as PikaPods, check who maintains it, which image and version it runs, and how to export your data. For one container, you need persistent local storage at `/data`, HTTPS and a private way to run `bittery address`. You choose and pay the provider yourself. Bittery doesn’t provision hosting or manage DNS.
- **In your own containers.** Run the images in Kubernetes, Nomad, or another system you manage. See [Server settings](/docs/self-hosting/configuration) for the environment variables.

## What you need

- At least 1 vCPU and 1 GB of RAM. We recommend 2 vCPUs and 2 GB.
- For Desktop and phones on a private network, a reachable IP address is enough. For a public website, point a domain at your server.
- PostgreSQL 15 or later, either bundled or external. The one container brings its own.
- Docker for the one container. Only the multi-container setup needs Docker Compose v2.

## What runs on your server

One container can provide HTTPS directly to Desktop and phones. For Web you can put your own reverse proxy in front. With Docker Compose, each part has its own container.

| Service | What it does |
|---|---|
| Server | The Rust API handles sign-ins, syncs changes, and stores encrypted items. |
| Web | nginx serves the web app you use to open your vaults in a browser. |
| Caddy | This reverse proxy routes requests to the web app and the server. With Docker Compose, it also sets up HTTPS through Let’s Encrypt. |

Docker Compose can run two more services on the same machine. Choose the profiles you want in `COMPOSE_PROFILES` in `.env`. You can also use an external provider for either service.

| Service | Profile | What it does |
|---|---|---|
| PostgreSQL | `builtin-db` | Stores accounts, vaults, and encrypted items. |
| Silo | `storage` | Provides S3-compatible storage for attachments and images. |

## Your first account

1. **Open the full server address.** Include the secret part after the `#`. Without it, outsiders can’t reach the sign-in page. They can still open share links if you allow it.
2. **[Create your account](/docs/getting-started/create-account).** The first account gets the **Owner** role, which includes all Admin permissions.
3. **Open Team.** Everyone else needs an invitation link. It includes the full server address. See [Who gets in?](/docs/self-hosting/address) to check access.

## What to protect

Bittery encrypts items on your device. A copy of the database alone won’t open a vault. Bittery needs both your master password and your Secret Key to derive your keys.

When you share a vault, your app asks the server for the other person’s public key. Someone who controls the server could substitute their own key the first time you share and read that vault. You can [compare eight words](/docs/security/zero-knowledge#before-you-share) first.

> **Important:** Always use HTTPS for public addresses. On a private network you secure yourself, you can make an exception for HTTP between machines. It’s off by default. Even if you turn it on, you must also confirm it in the app for each account that uses it. The web app still needs HTTPS.

Pin the server and web app to the same release. [Update them together](/docs/self-hosting/updating).
