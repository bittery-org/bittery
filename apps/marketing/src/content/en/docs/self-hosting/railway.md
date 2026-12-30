---
title: Set up on Railway
description: Use the Railway template to set up the services, connect your domain, and create your first account.
order: 4
---

The Railway template sets up Bittery in your own project. It starts four services and adds a bucket for files. The web app and API share one public HTTPS address.

> **Important:** The template isn’t public yet. Until it is, [set up your own server](/docs/self-hosting/docker-compose).

## New project

1. **Open the Bittery template on Railway.** Select **Deploy Now**. The template fills in all required settings.
2. **Choose a domain.** Keep the Railway address or add a custom domain under **Caddy → Settings → Networking**. Do this before you sign up, since the address goes on every Emergency Kit. After every change of the address, select **Redeploy** on the latest deployment of **Server**. Until then, sign-up and sign-in fail with “This server is not known under the address that the client uses.”
3. **Allow uploads from the browser.** Open **Bucket → Settings → Browser access (CORS)** and add a rule for **Any website**. Keep its other settings and deploy the change. Without this rule, the web app can’t upload or open files. The bucket stays private.
4. **Open the full server address.** Find `BITTERY_ADDRESS` under **Server → Variables**. Copy the full value into your browser, including the secret part after the `#`. The domain alone won’t get you to sign-in.
5. **[Create your account](/docs/getting-started/create-account).** As the first person to sign up, you’re the team **Owner** and can manage the server. Invite others from **Team**.

## What it costs

Railway charges for what your services use. See [Railway’s pricing](https://docs.railway.com/pricing/plans), and check **Usage** after a few days. The free trial is fine for a first look, but not for your passwords. When its credit runs out, your server stops.

Bittery gets a share of what Railway charges you, up to 25%. You don’t pay more because of that.

## What the template sets up

| Service | What it does |
|---|---|
| **Caddy** | The only public service. It sends `/api/*`, `/cdn/*`, `/favicon/*`, and `/healthz` to **Server** and everything else to **Web**. |
| **Server** | Checks sign-ins, syncs changes, and stores encrypted items. |
| **Web** | Serves the web app. |
| **Postgres** | Holds the database. |
| **Bucket** | Stores attachments and images. |

Railway handles HTTPS. Caddy uses `SERVER` and `WEB` to reach the apps on the private network. The template sets `WEB_APP_URL` and `CORS_ORIGIN` to Caddy’s public address. It adds the secret from `BITTERY_DOOR_KEY` to make `BITTERY_ADDRESS`. The bucket uses `BITTERY_STORAGE_URL_STYLE=virtual`. Change other [settings](/docs/self-hosting/configuration) on **Server**.

## Who you trust

A database copy can’t open a vault. Someone who controls the running server could change the web app or supply a false key the first time you share a vault. The desktop app comes from a different source. You can [compare eight words](/docs/security/zero-knowledge#before-you-share) before sharing.

## Email

Check whether Railway [allows outbound SMTP](https://docs.railway.com/networking/outbound-networking#email-delivery) for your project. If it does, set the [SMTP variables](/docs/self-hosting/configuration#email) on **Server**. Without email, [the Recovery Key alone recovers an account](/docs/self-hosting/configuration#email), and you can’t restrict share links to specific email addresses.

## Backups

Open **Postgres → Backups**. You can back up the database, set a schedule, and restore a backup there. Railway keeps these backups with your volume. Deleting the volume or project deletes the backups too.

Files in **Bucket** aren’t included. Copy them somewhere else with any S3 program and the bucket’s access details.

After you restore a backup, people you removed since then are back, and so are signed-out devices and share links that had ended. Remove, sign out, and end them again. Old master passwords work again too.

> **Important:** An export from **Settings** isn’t a backup of the server. It contains only the vaults of the person who creates it, and it isn’t encrypted.

## Updates

1. **Back up your database and files.** Read the [release notes](https://github.com/bittery-org/bittery/releases) and check for changes to settings.
2. **Choose the same release for Server and Web.** Update each image tag under **Settings → Source**. Never use `latest`.
3. **Deploy both changes together.** The server updates the database automatically when it starts.
