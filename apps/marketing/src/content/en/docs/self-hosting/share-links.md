---
title: Links for people outside
description: Let someone open a share link in a browser while sign-in, Vaults and Sync stay on your private network.
order: 8
---

By default the [one container](/docs/self-hosting/one-container) uses the private Web address for share links. It opens no second port. To reach someone outside your network, give links a separate HTTPS host, for example `https://share.example.com`. Recipients need only their browser.

**Publish only the share port.** Keep the main server, usually port 3000, private. Never route a public hostname to that port, even with a path filter. The share listener serves only the recipient page, its files and four requests to check a link, open it, send a code or open it with a code. Changing the Host header cannot open sign-in there.

**Before you publish**, review all live links. Even links created earlier will work on both addresses. Revoke any that should stay private before you turn this on.

## One container

1. Choose a separate hostname you control. Point it at your reverse proxy. Serve HTTPS with a certificate the recipient’s browser trusts. A pairing QR code only works with Bittery apps. Never ask someone to dismiss a certificate warning.
2. Keep the existing volume, private address, port mapping and other settings. Add the lines below to your `docker run` command before the image name and recreate the container. This example runs the proxy on the same host. Replace the sample IP with the proxy’s source IP **as seen by the container**. On a Docker bridge this may be the bridge gateway. Verify it on your network.

   ```bash
   -e SHARE_LINK_URL=https://share.example.com \
   -e SHARE_LINK_PROXY_IP=172.17.0.1 \
   -p 127.0.0.1:3031:3031 \
   ```

3. Send this host’s requests to `http://127.0.0.1:3031` unchanged. The connection to this port is plain HTTP. Restrict it to your trusted proxy. Replace incoming `X-Forwarded-For` with the visitor’s IP. Enable compression for the page files to save upload bandwidth. Keep paths, headers and request bodies out of logs, and disable caching. Anyone who controls this proxy can change the code a browser loads.

   For example, with Caddy on the same computer, use this site in your Caddyfile. The default reverse proxy sets the visitor address. Leave access logging off.

   ```caddyfile
   share.example.com {
       encode gzip
       reverse_proxy 127.0.0.1:3031
   }
   ```

4. Try a link to a harmless test item from outside your network. Check that `https://share.example.com/open` and `/api/meta` return 404. If you see the app, remove the public route and check the upstream port.

| Setting | Default | What it does |
| --- | --- | --- |
| `SHARE_LINK_URL` | unset | HTTPS origin for new links. Use a different host from the private server, with no path, credentials, query or fragment. |
| `SHARE_LINK_PORT` | `3031` | HTTP port inside the container. It must differ from the main port and opens only with a share address. |
| `SHARE_LINK_PROXY_IP` | unset | Only this peer may supply the last forwarded address for visitor limits. Otherwise the server counts the peer, so visitors behind a proxy share its limit. This setting is independent of `TRUST_PROXY_MODE`. |

## On this computer in Desktop

Set up the same HTTPS proxy on the laptop, forwarding only to `127.0.0.1:3031`. Desktop listens there only when you enter the HTTPS address in **Settings → Links for people outside** and confirm with the master password of an unlocked local account. The proxy must replace forwarding headers. Keep other local processes you run trustworthy. The switch tells you the local listener is on. Check outside access yourself.

Until then you cannot create links. Keep the computer awake, connected and running Bittery. Locking your Vaults or signing out leaves links available. Quitting stops them until Bittery starts again. Removing or deleting the account that turned links on or wiping the Device ends that approval. To turn links back on after that, confirm again with your master password. Bittery runs no relay and hosts no copy. Links for a specific email address need a mail server. Desktop’s local server sends no mail.

## Turn off access

Remove the public proxy route and the container’s share settings and port mapping, or turn off the Desktop switch. In the container, existing links still work on the private Web address. Desktop alone has no private Web page for recipients. If Desktop cannot save the change, links stop immediately. Remove the saved address before restarting Bittery.

For the one container, administrators can turn off **Administration → Who gets in? → Share links** to stop all links on both addresses, even for someone who knows the whole server address. The local Server in Desktop has no such administration page. Turn off **Links for people outside** there or revoke individual links.

The same expiry, one-time use, revocation and visitor limits apply on both. The share key after `#` stays in the browser. Always send the complete link privately.
