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

[Tailscale](https://tailscale.com) connects your devices in a private network. Outsiders can’t reach your server at all. Everyone who uses Bittery needs Tailscale on their devices, and share links only work inside this network.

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
| Nothing | In the volume | In the volume | Everything |
| S3 storage | In the volume | Your S3 storage | Everything except the files. Back those up with your provider. |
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

With direct HTTPS, also protect `/data/tls-key.der`. Keep a separate encrypted copy or back up the entire volume while the container is stopped. The `bittery backup` archive omits this private key. Restore it with the same owner and permissions (`0600`) before starting on another machine. Anyone with the key could impersonate your server.

Renewing a certificate with the same key needs no new code. A new key stops paired connections. Verify the change independently, update the fingerprint if a proxy changed keys, then get a fresh code from the trusted terminal. Scan or paste it, confirm the change and sign in again on each device. If a key has leaked, replace it instead of restoring it.

This command writes the database, your files, and the secrets into one file. Bittery keeps running. With [your own database or S3 storage](#your-own-database-or-s3-storage), you back those up yourself.

```bash
docker exec bittery bittery backup
```

The output shows the name of the file. Copy it out of the volume, then to another computer or drive.

```bash
docker cp bittery:/data/backups/bittery-0.7.0-2027-01-31-030000.tar .
```

> **Important:** The file contains the secrets of your server. Store it where only you can read it. Items stay encrypted. What you set with `-e` isn’t in it, such as a `BITTERY_DOOR_KEY` of your own. So keep your start command as well. Keep the Emergency Kits that go with your backups.

For a daily backup at 3 AM, run `crontab -e` and add this line. After each new backup, it deletes your own ones that are more than 30 days old.

```text
0 3 * * * docker exec bittery sh -c "bittery backup && find /data/backups -name 'bittery-*.tar' -mtime +30 -delete"
```

### Restore a backup

> **Important:** Restoring a backup replaces the data on your server. Later changes on the server will be lost. Back up the current state first if you need to keep it.

```bash
docker exec bittery ls /data/backups
docker exec -it bittery bittery restore /data/backups/bittery-0.7.0-2027-01-31-030000.tar
```

Bittery asks before it starts, and comes back after a few seconds. If the backup is damaged or incomplete, nothing changes. Every device then asks for the master password once. Read [what else a restore changes](/docs/self-hosting/docker-compose#restore-a-backup), such as for people you have removed since the backup.

### On a new computer

Copy the file to the new computer and restore it before the first start. Use only a backup you trust. If you keep the data in [a folder](#a-folder-instead-of-a-volume), use its `-v` and `--user` here too.

```bash
docker run --rm -i -v bittery:/data --entrypoint sh \
  ghcr.io/bittery-org/bittery:latest -c 'cat > /data/backup.tar' < bittery-0.7.0-2027-01-31-030000.tar
docker run --rm -v bittery:/data \
  ghcr.io/bittery-org/bittery:latest restore /data/backup.tar --yes
```

Start Bittery with your original Docker command. If you used the installer, follow [Manual start for direct HTTPS](#manual-start-for-direct-https) on the new computer. In either case, keep your custom options. For S3, supply the original `BITTERY_STORAGE_` settings or private `--env-file` before the image name. The backup doesn’t include the objects in the bucket. Open an attachment to check access.

The restored volume has no installer label. Keep using the manual command for updates. The secret part of the address stays the same. If you could not safely restore the original HTTPS key, the new computer creates one. Verify the change in the trusted terminal and pair again.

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

Start Bittery with your manual command or, for the original installer volume, the command starting with `if marker=` under [Update](#update). Keep your custom settings and replace `:latest` with `:0.7.0`.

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
