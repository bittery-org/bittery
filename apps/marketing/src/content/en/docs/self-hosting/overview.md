---
title: Host Bittery yourself
description: Compare a single container, Docker Compose and running Bittery on your own computer.
order: 1
---

You choose where your vaults live and which devices connect to your server. Bittery is open source and includes every feature without a subscription.

## Where will you run Bittery?

- **On a home server or NAS.** [One container](/docs/self-hosting/one-container) keeps your devices in sync while your laptop sleeps. It stores everything in one volume.
- **On your own domain.** [Docker Compose](/docs/self-hosting/docker-compose) sets up the web app and HTTPS on a Linux server. You can send invitation links to your team.
- **On your computer.** Choose **On this computer** in Desktop to start a [private server](/docs/self-hosting/desktop) with its own database. You can do this offline without Docker. Connect other devices over Wi-Fi when you’re ready. Quitting the app stops the server.

Already have a server? Choose **I have an address** in Desktop and paste the whole link, including the secret part after the `#`.

## What you need for a separate server

- At least 1 vCPU and 1 GB of RAM. We recommend 2 vCPUs and 2 GB.
- For Desktop and phones on a private network, a reachable IP address is enough. For a public website, point a domain at your server.
- PostgreSQL 15 or later, either bundled or external. The one container brings its own.
- Docker for the one container. Only the multi-container setup needs Docker Compose v2.

For custom deployments, see [Server settings](/docs/self-hosting/configuration). The [Railway template](/docs/self-hosting/railway) is in preparation.

## What Docker Compose starts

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

[Create your account](/docs/getting-started/create-account) and save your Emergency Kit. The first account gets the **Owner** role. If you use the web app, open the [whole server address](/docs/self-hosting/address). Invite other people from **Team**.

## What to protect

Bittery encrypts items on your device. A copy of the database alone won’t open a vault. Bittery needs both your master password and your Secret Key to derive your keys.

When you share a vault, your app asks the server for the other person’s public key. Someone who controls the server could substitute their own key the first time you share and read that vault. You can [compare eight words](/docs/security/zero-knowledge#before-you-share) first.

> **Important:** Always use HTTPS for public addresses. On a private network you secure yourself, you can make an exception for HTTP between machines. It’s off by default. Even if you turn it on, you must also confirm it in the app for each account that uses it. The web app still needs HTTPS.

Pin the server and web app to the same release. [Update them together](/docs/self-hosting/updating).
