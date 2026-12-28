---
title: Who gets in?
description: Find your full server address, check access, and change the secret part if you need to.
order: 5
---

Someone who knows only your domain can’t reach the sign-in page. They need the full address, including the secret part after the `#`. Here’s an example.

```text
https://bittery.example.com/open#k7qm-x2pd-9rtw-h4vz-c3nb
```

In a browser that trusts your server, open the full address once. The browser remembers it with a cookie. For [direct connections](/docs/self-hosting/one-container), start in Desktop or the mobile app. The pairing code includes a public key fingerprint after `?pin=`. Get it from the server terminal or reveal the address under **Administration → Who gets in?** in a trusted browser. A code from a stranger could direct you to their server. The code contains no account Secret Key, session or private key.

To use the browser extension, connect it to Desktop on the same computer and approve the connection there. Desktop checks the server key. The extension works even when your browser doesn’t trust the server’s certificate.

## Find and share the address

If Desktop runs your server, open **Settings → Access for other devices** there. [Choose your private network](/docs/self-hosting/desktop) and use the link or QR code shown there. The local address on your Emergency Kit only works on the first computer.

On a separate server, an invitation from **Team** includes the whole address. You can also find it in these places.

- On your **Emergency Kit**.
- Under **Settings → Access → Devices → Another device**, where you can also scan a code with your phone.
- Under **Administration → Who gets in?** if you’re an Owner or Admin.
- With one container, run `docker exec bittery bittery address`.
- With Docker Compose, run `./bittery address` in the install directory.
- On Railway, look for `BITTERY_ADDRESS` under **Server → Variables**.

> **Note:** Some programs cut off the link at the `#`. If Bittery says the server is closed, copy the full address and paste it into that page.

## What it protects

Without the secret part, no one can try passwords on the sign-in page. The server only responds to health checks, requests for basic server information, and requests needed to open share links. The information it makes public includes its version and whether it sends email.

**Share links** leave out the secret part of the server address. You can share an item without giving someone access to sign-in. To close links for everyone, including people who know your full address, go to **Administration → Who gets in?** and turn off **Share links**.

### Where protection ends

- Anyone with the full address can reach sign-in. They still need their own credentials to access an account.
- Everyone on the server uses the same address. Removing someone from the team ends their sessions and their access to shared vaults. They still know the address.
- Your browser keeps the full address in its history.
- Outsiders can tell the machine runs Bittery. The address can’t prevent overload or protect the machine from a takeover.

## Check access

As an Owner or Admin, open **Administration → Who gets in?** to see how the server responds to a request from this device without the secret part.

| Result | What it means |
|---|---|
| **Closed from here** | The server refused the request. |
| **Open** | The server let the request through. Check whether a proxy is adding the secret part and remove that rule. |
| **Unclear** | A different service answered, or nothing did. Check your connection and your proxy. |

With Docker Compose, you can run `./bittery check` in the install directory. The command stops Bittery if it can reach sign-in without the secret part.

## Change the secret

Change the address if it falls into the wrong hands. Everyone will need to open the new address once in their browser and sign in again with it in the apps. Accounts, vaults, and unsent changes stay on each device.

> **Important:** Lost a device or had someone leave the team? First [sign out the device](/docs/account/manage-devices) or remove the person from the team. Wait for the device to come back online so the server can tell it to delete its data. Once the address changes, the device can’t reach the server at the old address. Bittery can’t tell you whether it’s been online since you signed it out. A device that stays offline keeps its encrypted copy.

### Change it with Docker Compose

1. **Generate a new secret.** Switch to your install directory. This example uses `~/bittery`.

   ```bash
   cd ~/bittery
   head -c 4096 /dev/urandom | LC_ALL=C tr -dc 23456789abcdefghjkmnpqrstuvwxyz | head -c 20; echo
   ```

2. **Replace `BITTERY_DOOR_KEY` in `.env`** with the 20 characters from the output. Start the services with the new setting and check access.

   ```bash
   docker compose up -d
   ./bittery check
   ```

3. **Give the new address to everyone who needs it.** Run this command to see it.

   ```bash
   ./bittery address
   ```

### Change it with one container

Generate 20 characters as in the first step above. Remove the container and start it again with your usual command, plus `-e BITTERY_DOOR_KEY=` and the new characters. Keep this setting from then on.

Existing Emergency Kits still show the old address. The keys on them remain valid.

## Your proxy

- Pass the `Bittery-Door` header and cookies through unchanged. The proxy must never add the header itself.
- Keep request headers and cookies out of your logs. The bundled Caddy configuration filters out the secret header and the key in image URLs. Caddy omits cookies by default.
- With `TRUST_PROXY_MODE=forwarded`, the proxy must write the visitor’s address into `X-Forwarded-For` on every request, either on its own or at the end. If there are several in it, the last one counts. Only the proxy should be able to reach the server directly. See [Rate limits](/docs/self-hosting/configuration#rate-limits).

You don’t need proxy rules to allow or block individual paths. The server decides which requests to allow. A proxy may interpret the same path differently.

## Limit access to a private network

With a private network like [Tailscale](https://tailscale.com) or WireGuard, outsiders can’t reach your server at all. Everyone needs to set up one more app on each device. You still need the secret part of the address. Share links work inside the network unless you configure [links for people outside](/docs/self-hosting/share-links).
