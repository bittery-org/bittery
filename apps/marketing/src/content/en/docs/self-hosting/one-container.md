---
title: Set up with one container
description: Start Bittery on a home server or NAS with one command, reach it from all your devices, and back it up.
order: 2
---

One container has everything: the server, the web app, the database, and your files. All of it is in one volume. This is the simplest way for a home server, a NAS, or a Raspberry Pi with a 64-bit system. For a public server with a domain of its own, [Docker Compose](/docs/self-hosting/docker-compose) also gets the HTTPS certificate for you.

## What you need

- A computer that stays on, with an Intel, AMD, or 64-bit ARM processor.
- [Docker](https://docs.docker.com/engine/install/).
- The server’s private IP address or a name your devices can reach. Choose **one** of the two ways to start below.

## Start Bittery

### Connect Desktop and phones directly

The one-container installer ships with the next release after 0.6.0. Version 0.6.0 still installs Docker Compose.

On a **new Linux server**, run this in a trusted terminal. You need Bash, curl, iproute2 and local Docker. Keep port 3000 private and reserve the server’s address on your router. Your phone must be able to reach it over Wi-Fi. A cloud server’s private address may only work inside the provider’s network. For a public domain, use [Docker Compose with `--domain`](/docs/self-hosting/docker-compose).

```bash
curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash
```

The installer selects a single private IPv4 address and publishes HTTPS on that address alone. It starts the latest stable release without questions. The container and the local volume at `/data` are both named `bittery`. If either name is taken, it stops. For an existing installation, see [Update](#update).

If the installer can’t pick a network, check `ip -4 addr` on the server. Replace the example with the private address your devices can reach. To pick an exact release, add `--release X.Y.Z` after the address.

```bash
curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash -s -- --host 192.168.1.20
```

Once the server is healthy, the installer checks its HTTPS key and shows the full address and QR code. It omits both from redirected output. The command `docker exec bittery bittery address` displays them again without checking the network connection.

If Docker created the volume but `docker ps -a` shows no `bittery` container, keep the volume. Use the command starting with `if marker=` under [Update](#update). Replace the image ending in `:latest` with the exact image printed by the failed installer. Skip the stop and removal steps. Only reuse a volume you know belongs to this installation.

If setup stops after Docker starts the container, the server may still be running. Keep the volume. In a trusted terminal, repeat the health and HTTPS key checks for that installation with the command below. Add `--host 192.168.1.20` with your original address if needed. This leaves the container and data unchanged. If verification fails, check the address and port before pairing.

```bash
curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash -s -- --check
```

1. **In Desktop**, choose **I have an address** and paste the entire link from the terminal. [Create your account](/docs/getting-started/create-account) and keep your Emergency Kit. The first account becomes the Owner.
2. **On Android or iOS**, scan the QR code in Bittery or paste the link. Sign in with your account, including your Secret Key and master password.
3. **Keep the code private.** Get it from your own terminal or an administrator you trust. It contains the secret part of the server address and the public key fingerprint. Bittery checks the key before sending anything private. You need no public domain, VPN account, reverse proxy or certificate installation.

The server uses HTTPS on the one port you published. A browser still needs a certificate it trusts. For Web or browser share links, choose the setup below. Never click through a certificate warning.

#### Manual start for direct HTTPS

For a manual install or a restored volume on a new computer, replace `192.168.1.20` in both places. You can replace `latest` with an exact release. If you still have the original volume made by the installer, follow [Update](#update).

```bash
docker run -d --name bittery --restart unless-stopped --log-driver local \
  -p 192.168.1.20:3000:3000 -v bittery:/data \
  -e BITTERY_HTTPS_URL=https://192.168.1.20:3000 \
  ghcr.io/bittery-org/bittery:latest
docker exec bittery bittery address
```

### Start for Web or a reverse proxy

Use this command on its own. [Your reverse proxy](#with-a-reverse-proxy) or optionally [Tailscale](#with-tailscale) handles HTTPS. The default address works only on the server computer.

1. **Run this command.** Docker downloads the image and starts it. Bittery makes its database and its secrets by itself.

   ```bash
   docker run -d --name bittery --restart unless-stopped \
     -p 127.0.0.1:3000:3000 -v bittery:/data \
     ghcr.io/bittery-org/bittery:latest
   ```

2. **Show the full address.** The first start takes a moment, and the command waits for it. The part after the `#` is secret. [Only people who have it](/docs/self-hosting/address) can reach the sign-in page.

   ```bash
   docker exec bittery bittery address
   ```

3. **Give Bittery an HTTPS address.** Follow one of the next two sections. You can skip this if you only want to try Bittery on this computer: Open the address in Chrome or Firefox. Safari needs HTTPS here too.
4. **[Create your account](/docs/getting-started/create-account).** The first account gets the **Owner** role and can manage the server.

> **Important:** Keep `-v bittery:/data` in every command. Your passwords are in this volume. Bittery doesn’t start without a place for them.

## With Tailscale

[Tailscale](https://tailscale.com) connects your devices in a private network. Outsiders can’t reach your server at all. Everyone who uses Bittery needs Tailscale on their devices, and share links stay inside this network unless you enable [links for people outside](/docs/self-hosting/share-links).

1. **Install Tailscale** on the server and on your devices, and sign in.
2. **Turn on HTTPS for Bittery.** The command shows your address, such as `https://nas.tail1234.ts.net`. If it shows a link first, open it, allow HTTPS, and run the command again.

   ```bash
   tailscale serve --bg 3000
   ```

3. **Tell Bittery its address.** Replace the example with yours. The data stays in the volume when you remove the container.

   ```bash
   docker stop bittery && docker rm bittery
   docker run -d --name bittery --restart unless-stopped \
     -p 127.0.0.1:3000:3000 -v bittery:/data \
     -e WEB_APP_URL=https://nas.tail1234.ts.net \
     -e TRUST_PROXY_MODE=forwarded \
     ghcr.io/bittery-org/bittery:latest
   ```

4. **Open the full address** on any of your devices.

   ```bash
   docker exec bittery bittery address
   ```

## With a reverse proxy

### TLS passthrough

The installer’s `--check` verifies the original private address on port 3000. Verify a custom TLS passthrough address separately.

Use the direct setup above. For example, if the proxy listens on `vault.example.com:443` and forwards TCP to the Docker host at `192.168.1.20:3000`, keep `-p 192.168.1.20:3000:3000` and set `BITTERY_HTTPS_URL=https://vault.example.com`. Allow only the proxy to reach that port. Bittery presents its own certificate. Pair using the terminal link or QR code.

### TLS termination

If the proxy ends TLS, leave `BITTERY_HTTPS_URL` unset and set `WEB_APP_URL` to the HTTPS address people open on the proxy. For a private company certificate, give Bittery the fingerprint of the **proxy’s leaf public key**. Use a trusted copy of its certificate on the proxy.

```bash
openssl x509 -in proxy.pem -noout -pubkey | openssl pkey -pubin -outform DER | openssl dgst -sha256
```

Set `BITTERY_TLS_SPKI_SHA256` to the 64 hexadecimal digits after `=` alongside `WEB_APP_URL` in the command below. Never take the fingerprint from an unverified connection. Run `docker exec bittery bittery address` to pair. Without a fingerprint, the apps use normal system trust on first setup. Web always uses browser trust.

Your proxy handles HTTPS and sends every request for one domain or subdomain to Bittery. You don’t need rules for single paths.

1. **Add Bittery to your proxy.** With Caddy, these lines are enough.

   ```text
   bittery.example.com {
       reverse_proxy 127.0.0.1:3000
   }
   ```

   With nginx, add this to the `server` block of your domain. The first line allows large attachments.

   ```text
   client_max_body_size 200m;
   location / {
       proxy_pass http://127.0.0.1:3000;
       proxy_set_header X-Forwarded-For $remote_addr;
       proxy_read_timeout 90s;
   }
   ```

   In Nginx Proxy Manager, add a **Proxy Host** with the scheme `http`, the IP address of your server, and port `3000`. Then request a certificate under **SSL**.

2. **Tell Bittery its address.** Use your own domain.

   ```bash
   docker stop bittery && docker rm bittery
   docker run -d --name bittery --restart unless-stopped \
     -p 127.0.0.1:3000:3000 -v bittery:/data \
     -e WEB_APP_URL=https://bittery.example.com \
     -e TRUST_PROXY_MODE=forwarded \
     ghcr.io/bittery-org/bittery:latest
   ```

3. **Open the full address.** Show it with `docker exec bittery bittery address`.

If your proxy runs on another computer or in a container of its own, it can’t reach `127.0.0.1`. Use `-p 3000:3000` instead and allow port 3000 only for the proxy in your firewall. Two containers can also share a Docker network. Then you don’t need `-p`, and the proxy finds Bittery at `http://bittery:3000`.

> **Important:** Set `TRUST_PROXY_MODE=forwarded` only if everyone has to go through the proxy. The proxy then tells Bittery who is asking, and the [limits for sign-in attempts](/docs/self-hosting/configuration#rate-limits) count for each visitor. Read what else matters for [your own proxy](/docs/self-hosting/address#your-proxy).

## More settings

Add each setting with `-e`, such as `-e SMTP_HOST=smtp.example.com` for [email](/docs/self-hosting/configuration#email). Bittery works without email too, but then the Emergency Kit alone is enough to recover an account. All of the [server settings](/docs/self-hosting/configuration) work here. None of them is required, because Bittery makes its own database, `JWT_SECRET`, and `BITTERY_DOOR_KEY`.
### Your own database or S3 storage

You can use your own PostgreSQL, your own S3 storage, or both. Set `DATABASE_URL` for the [database](/docs/self-hosting/configuration#required) and the `BITTERY_STORAGE_` values for the [files](/docs/self-hosting/configuration#file-storage). Decide this before your first account, because Bittery doesn’t move anything that’s already there.

| What you set | Database | Files | What `bittery backup` saves |
|---|---|---|---|
| Nothing | In the volume | In the volume | Database and files |
| S3 storage | In the volume | Your S3 storage | Database only. Back up files with your provider. |
| `DATABASE_URL` | Your database | In the volume | Nothing. Back up your database and the volume together. |
| Both | Your database | Your S3 storage | Nothing. Back up your database and your S3 storage together. |

With `DATABASE_URL`, Bittery also makes no backup before an update. Make one yourself first. Keep the volume as long as anything is in it: the database, your files, or the secrets that Bittery made. You can omit the volume only if you use your own database, S3 storage, `JWT_SECRET` and `BITTERY_DOOR_KEY` together and leave direct HTTPS disabled.

### A folder instead of a volume

To see the data as normal files, use a folder and run Bittery as its owner. `id -u` and `id -g` are your own numbers.

```bash
mkdir -p ~/bittery
docker run -d --name bittery --restart unless-stopped \
  -p 127.0.0.1:3000:3000 -v ~/bittery:/data --user "$(id -u):$(id -g)" \
  ghcr.io/bittery-org/bittery:latest
```

If you’re signed in as `root`, as on some NAS systems, leave out `--user` and run `chown 10001:10001` on the folder instead. The database doesn’t run as root.

Use the same `-v` and `--user` in every other command on this page that has `-v bittery:/data`.

The folder has to be on a disk of this computer. A database on a network share can break.

## Backups

**On this computer** in Desktop, open **Settings → Server backups → Choose folder**. Choose an existing folder on another disk, a USB stick or a synced drive. If you keep the only copy on the laptop, losing it costs you both copies.

**In one container**, add a writable mount such as `-v /mnt/usb/bittery:/backup` alongside `-v bittery:/data` in your start command. Recreate an existing container with the same data volume and settings to add the mount. Give the container user write access to the folder. Run this in a private terminal without recording the session.

```bash
docker exec -it bittery bittery backup setup /backup
```

Write the entire **backup key** on paper and enter it again. Keep it offline, separately from the drive. The Server cannot show it again. Keep the Emergency Kit and master password that go with each backup too. Changing the folder or key starts a new set. Old files still need their old key.

Bittery verifies the first file right away. While the Server runs, it checks daily and writes a new encrypted `.bittery` file after changes. It keeps the last three verified automatic copies. Only a final move includes the Server secrets and direct HTTPS key. **Back up now** or `docker exec bittery bittery backup` saves an extra copy that you remove yourself. Check the last backup and any warning in Desktop or Administration. Keep the hidden marker in the folder. Reconnect a missing drive and retry. A `.part` file is unfinished.

Leave room on the Server disk for the database dump, a temporary archive and its encrypted copy. Each copy includes the dump and local files. The destination needs room for the new backup before an older one can be removed.

On Linux, Bittery creates private files (`0600`). For a transfer between Desktop and a container, give the receiving user ownership of the file and its dedicated transfer folder. The container runs as UID `10001` unless you set `--user`. Keep access private. A move needs permission to rename the file. Eject a removable drive safely before unplugging it.

Only changes that reached the Server are included. Back up external databases, S3 files, proxy keys and environment settings separately. The private update folders under `/data/backups` are unencrypted. Never sync the data volume itself.

### On a new computer

Restore before the first start. After a loss, use a trusted backup. For a planned move, follow [Move a trusted Server](#move-a-trusted-server) to keep the verified identity.

If you used the installer, use [Manual start for direct HTTPS](#manual-start-for-direct-https) after restoring. Use the same volume or folder and user as in the restore command. A new volume has no installer label, so keep the manual command for updates. For S3, supply the original `BITTERY_STORAGE_` settings or a private `--env-file` with the intended bucket. The backup excludes those objects. Open an attachment to check access.

### Restore after loss or suspected compromise

**Already using Desktop?** Restore appears when there are no local Accounts. To recover an older version without replacing your current data, quit Bittery and restore in a separate operating system user account or on another computer. Keep the original profile intact. If you trust the original Server, sync and resolve pending changes first. Never remove an Account with unsynced work. After a suspected compromise, keep the original offline and use a trusted computer.

On a new computer, choose **Restore a Server backup** in Desktop. Leave planned move off, choose the file and enter the paper key in the system dialog. The same file works in one container. Replace the filename and volume name as needed.

```bash
docker run --rm -it -v recovered:/data -v /mnt/usb/bittery:/backup:ro \
  ghcr.io/bittery-org/bittery:latest restore /backup/FILE.bittery
```

Start the container with `-v recovered:/data`. To replace a running Server instead, use `docker exec -it bittery bittery restore /backup/FILE.bittery`. This replaces its data. Later changes on the Server are lost. A wrong key, incomplete file or damaged archive stops the restore. If the database import fails after verification, the Server stays stopped. Correct the problem, for example by making space, and restart the container or choose Restore again in Desktop. The verified file is already staged. Use a known good file from before a compromise. Remove `JWT_SECRET` and `BITTERY_DOOR_KEY` overrides first. Keep external storage settings consistent with the backup.

If recovery keeps failing, keep that installation offline and preserve its entire data folder. Restore an older good backup in a **new, empty volume** or use Desktop in a different operating system user account. Never delete a staged move or reuse its file. Finish that move on its original destination.

Bittery replaces the direct HTTPS key and Server secrets, signs out every device and ends share links, pending invitations and verification codes. Replace a compromised proxy key at the proxy. Recheck members, older credentials and recovery keys before allowing access. Verify a fresh code from `docker exec bittery bittery address`, pair every device explicitly and sign in again. Stop using old addresses and set up automatic backups again with a new paper key.

### Move a trusted Server

**Before you stop the old Server**, check how your devices connect. If a proxy handles HTTPS, keep the same public address and preserve the proxy’s key if devices have its fingerprint saved. Point the proxy at the new Server after the move. Accounts without a saved fingerprint cannot add another address, including on devices that were offline.

1. Sync every device and resolve pending and unsaved changes. Turn off Travel mode for every local Account before moving. Before retiring the Server, make a fresh ordinary backup and keep a copy on a different drive from the move file. Have the paper key ready. Choose **Move Server** in Desktop and enter the key in the system dialog. For one container with its own database, storage and secrets, stop the original and run the same image with its data and backup mounts.

   ```bash
   docker stop bittery
   docker run --rm -it -v bittery:/data -v /mnt/usb/bittery:/backup \
     ghcr.io/bittery-org/bittery:latest move
   ```

2. Keep the old Server off. Transfer the final `bittery-move-….bittery` file once. **Keep the original filename.** Bittery checks the digest in the name against the file and uses it to find the receipt. On the new computer, choose **Planned move** when restoring, or use a new empty volume and a writable backup mount. Replace `FILE.bittery` below with the full original filename.

   ```bash
   docker run --rm -it -v new-server:/data -v /mnt/usb/bittery:/backup \
     ghcr.io/bittery-org/bittery:latest restore /backup/FILE.bittery --move
   ```

3. For a container, start with the restored volume `-v new-server:/data`. When moving from Desktop, follow [Manual start for direct HTTPS](#manual-start-for-direct-https). Replace `-v bittery:/data` in the example with `-v new-server:/data` and use the new computer’s reachable IP address in both the port mapping and `BITTERY_HTTPS_URL`. The final file keeps the direct HTTPS key, door secret, Sessions and Sync history. The original Server refuses to restart. Its local Accounts stay locked, including in the browser Extension. Keep the saved data while you verify the new address. The move file is marked `.used`. If a synced folder brings the original file back, keep the receipt and finish the move on the first destination. Don’t duplicate it. No offline file can prevent an owner from running a copy elsewhere. After checking the new Server, remove any recreated copies securely before removing the receipt.
4. For a container, run `docker exec bittery bittery address` in a trusted terminal on the new Server. For Desktop, sign in on the new computer and turn on **Access for other devices** in Settings. Keep the pairing code private. Set up backups again on the new computer.
5. Unlock each existing Account, including on devices that missed the move. If the address stayed the same, just check Sync. If it changed and **Settings → Server addresses** is available, scan the new code or paste the link there and choose **Verify and add**. If the setting is missing, keep using the original address. Stop if the Server key differs. Never approve a replacement key to finish a planned move. Check that Sync finishes and your latest changes appear.
6. On the laptop that hosted the old Server, keep the locked copy. Choose **Other account → Add account** and paste the verified link. Sign in with your existing email, Secret Key and master password. Approve the Extension again for that Account.

**If the export stops before it succeeds**, reconnect the drive and repeat the move command or reopen Desktop. If the source has retired and the drive is unavailable or full, choose a replacement folder in Desktop or mount another directory as `/backup` and use `move --to /backup`. First make sure no other Server received the file. Keep the original even if no success message appeared. Use it if it is complete. If an import has started, finish it on that computer. Remove duplicates only after verifying the new Server.

**If the file is lost after a successful export and before import**, the source cannot issue it again. Keep the old Server off and [recover from an ordinary backup](#restore-after-loss-or-suspected-compromise) without `--move`. Changes since that backup may be lost. Verify the new identity and pair each device again.

## Update

Before removing the container, find your original start command and settings. If you added your own database, S3, or other settings, keep the same `DATABASE_URL`, `BITTERY_STORAGE_` values, secrets, mounts, and network options. If you used `--env-file`, keep that private file safe. A successful HTTPS check verifies the server key and health. It cannot tell which database you opened.

Download the new image before you stop and remove the container. Keep the volume.

```bash
docker pull ghcr.io/bittery-org/bittery:latest &&
  docker stop bittery && docker rm bittery
```

For a manual installation, repeat your original start command with the new image. **The following Bash command is for the default installer settings.** If you customized the container, add all your original options before the image name, for example `--env-file "$HOME/bittery.env"` if you used that file. Replace all three occurrences of `192.168.1.20` with your original address. The volume holds the installation label and the server key. The new container keeps both, so you can repeat the pairing check.

```bash
if marker=$(docker volume inspect --format '{{index .Labels "org.bittery.install"}}' bittery) &&
  [[ "$marker" =~ ^[0-9a-f]{32}$ ]]; then
  docker run -d --name bittery --restart unless-stopped --log-driver local \
    --label "org.bittery.install=$marker" \
    -p 192.168.1.20:3000:3000 -v bittery:/data \
    -e BITTERY_HTTPS_URL=https://192.168.1.20:3000 \
    ghcr.io/bittery-org/bittery:latest &&
  curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash -s -- --check --host 192.168.1.20
else
  echo 'No installer label. Check the volume. For a restored volume, use the manual start command.' >&2
fi
```

If the new release changes the database, Bittery makes a backup first, unless you use [your own database](#your-own-database-or-s3-storage). The newest three stay in `/data/backups`. Each one is a folder whose name starts with `update-` and shows both releases, such as `update-0.7.0-to-0.8.0-2027-01-31-030000`. Your files are in it too, except those in your own S3 storage. On most disks they don’t take up space twice. A file you delete for good stays in these backups until three newer ones have replaced them.

### Go back to an earlier release

An older release can’t read a database that a newer one has changed. So it needs the backup from before the update. Changes since then will be lost on the server. The second command lists the backups, even if the new release doesn’t start. Use the release that comes first in the name of the backup.

```bash
docker stop bittery && docker rm bittery
docker run --rm -v bittery:/data --entrypoint ls \
  ghcr.io/bittery-org/bittery:0.7.0 /data/backups
docker run --rm -v bittery:/data ghcr.io/bittery-org/bittery:0.7.0 \
  restore /data/backups/update-0.7.0-to-0.8.0-2027-01-31-030000 --yes
```

Start Bittery with your manual command or, for the original installer volume, the command starting with `if marker=` under [Update](#update). Keep your custom settings and replace `:latest` with `:0.7.0`. A rollback keeps the current Server secrets, signs out every device and ends active share links, pending invitations and verification codes.

## If something doesn’t work

```bash
docker logs --tail 50 bittery
```

| What you see | What helps |
|---|---|
| The browser says the server is closed | Open the full address, with the part after the `#`. |
| The page says it needs HTTPS | Set up [Tailscale](#with-tailscale) or a [reverse proxy](#with-a-reverse-proxy). |
| `Bittery may not write into /data` | Run it as the owner of [your folder](#a-folder-instead-of-a-volume), or use a volume. |
| `Another Bittery already uses /data` | A second container has the same volume. Stop one of them. |
| Attachments don’t upload | `WEB_APP_URL` has to be the address in your browser. With nginx, check `client_max_body_size`. |
