---
title: Set up with Docker Compose
description: Install Bittery on a Linux server, set up HTTPS, and back up your data.
order: 3
---

Once Bittery is running, you can create your first account at your own domain. Caddy gets your HTTPS certificate from Let’s Encrypt and renews it automatically.

## What you need

- A Linux server with Docker, Docker Compose v2, Bash, curl, and OpenSSL. Install Python 3 before updating so you can restore the previous release if needed. Ports 80 and 443 must be free and reachable so Caddy can use them.
- A domain. Create a DNS A record pointing to your server’s public IPv4 address. Once the record takes effect, Caddy can get the certificate.
- The examples use `bittery.example.com` and version `0.6.0`. Substitute your own domain and release.

## Run the installer

1. **Replace the domain and run this command on your server.** The `--domain` option selects Compose. Without it, the new installer sets up [one container](/docs/self-hosting/one-container) on a private network.

   ```bash
   curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash -s -- --domain bittery.example.com
   ```

2. **Let the installer finish.** It creates a new directory at `~/bittery`, generates secrets and starts the latest stable release with PostgreSQL. It asks no questions.
3. **Check the output.** The installer checks the server, database, and web app. It stops Bittery if anyone can reach sign-in without the secret part of the address.
4. **Open the full address.** Copy it from the output, including the part after the `#`. [Create your account](/docs/getting-started/create-account) before you invite anyone. The first account gets the **Owner** role and can manage the server.

> **Important:** Only give the full address to people who should be able to reach sign-in. See [Who gets in?](/docs/self-hosting/address) to find or change the address.

If a check fails, read the message. If Caddy isn’t responding, check your DNS record and ports 80 and 443. Then start Bittery and check again from the install directory.

```bash
cd ~/bittery
docker compose up -d && ./bittery check
```

### Set options in advance

You can also download the script and specify the domain, release, and directory.

```bash
curl -fsSLO https://github.com/bittery-org/bittery/releases/latest/download/install.sh
bash install.sh --domain bittery.example.com --release 0.6.0 --install-dir /opt/bittery
```

Choose a new directory or an empty one you own. Each installation on the same Docker host needs a distinct Compose project. Compose normally uses the last part of the path, lowercases it and removes characters such as dots. For example, `Tenant.One` and `tenantone` use the same project. An exported `COMPOSE_PROJECT_NAME` overrides the directory name. Unset it before you begin.

To use your own PostgreSQL database, add `--database-url` followed by the connection string. Command arguments can appear in shell history and process lists. For credentials, use the manual setup below and enter the connection string in the private `.env` file. If you redirect installer output, run `./bittery address` in the install directory to see the full address privately.

## Install manually

These steps replace the installer. Use a new directory so you don’t overwrite an existing `.env` file. Stay in the same terminal for all three steps.

1. **Download the files for one release.** These commands pick the latest release.

   ```bash
   mkdir -p ~/bittery && cd ~/bittery
   RELEASE=$(curl -fsSLI -o /dev/null -w '%{url_effective}' https://github.com/bittery-org/bittery/releases/latest)
   RELEASE=${RELEASE##*/v}
   for file in docker-compose.yml Caddyfile bittery; do
     curl -fsSLO "https://raw.githubusercontent.com/bittery-org/bittery/v$RELEASE/deploy/docker/$file"
   done
   chmod +x bittery
   ```

2. **Create `.env`.** Enter your domain on the first line. The commands generate a database password, a key for short-lived tokens, and the secret part of the address.

   ```bash
   DOMAIN=bittery.example.com
   umask 077
   cat > .env << EOF
   DOMAIN=$DOMAIN
   BITTERY_RELEASE=$RELEASE
   JWT_SECRET=$(openssl rand -hex 32)
   DB_PASSWORD=$(openssl rand -hex 16)
   BITTERY_DOOR_KEY=$(head -c 4096 /dev/urandom | LC_ALL=C tr -dc 23456789abcdefghjkmnpqrstuvwxyz | head -c 20)
   COMPOSE_PROFILES=builtin-db
   EOF
   ```

   For an external database, replace the `DB_PASSWORD` line with `DATABASE_URL='postgresql://user:pass@host:5432/bittery?sslmode=verify-full'` using your connection details. `sslmode=verify-full` encrypts the connection and checks that it leads to your database. Without it, the server warns you when it starts. Single quotes preserve any `$` in the password. Leave the value of `COMPOSE_PROFILES=` empty.

3. **Start the services and check access.** Once the check confirms that sign-in is closed without the secret part, open the full address and [create your account](/docs/getting-started/create-account).

   ```bash
   docker compose up -d
   ./bittery check
   ./bittery address
   ```

## File storage

Attachments and images need S3-compatible storage. Run it on the same server or use an external provider.

### Turn on built-in storage

The `storage` profile starts [Silo](https://github.com/pgsty/silo), a fork of MinIO. Silo keeps files in the `storage_data` volume. Caddy serves them at `https://your-domain.com/bittery-storage/`.

1. **Open `.env`.** If you used the installer, remove the `#` and space at the start of these five lines. Keep the secret key the installer generated. For a manual install, add the lines yourself. Use your own domain and replace `your-secure-password` with the output of `openssl rand -hex 32`.

   ```bash
   BITTERY_STORAGE_ENDPOINT=https://bittery.example.com
   BITTERY_STORAGE_BUCKET=bittery-storage
   BITTERY_STORAGE_ACCESS_KEY_ID=bittery
   BITTERY_STORAGE_SECRET_ACCESS_KEY=your-secure-password
   BITTERY_STORAGE_CDN_URL=https://bittery.example.com/cdn
   ```

2. **Keep the name `bittery-storage`.** Both the Caddy path and the directory in the volume need to match the bucket name.
3. **Add `storage` to `COMPOSE_PROFILES`.** With the built-in database, the line now reads `COMPOSE_PROFILES=builtin-db,storage`. Run `docker compose up -d`.

### Use an external S3 service

1. **Create a bucket with your provider.** In its CORS rules, allow `GET` and `PUT` from any origin with the headers `Content-Type`, `If-None-Match` and `x-amz-checksum-sha256`. The provider needs to support `If-None-Match` for uploads, as Amazon S3 and Cloudflare R2 do.
2. **Enter your provider’s settings.** Use the same variables in `.env` and add `BITTERY_STORAGE_REGION` if needed. If the bucket name is a subdomain, set `BITTERY_STORAGE_URL_STYLE=virtual`. Leave the `storage` profile off.
3. **Allow the web app to connect.** Add the storage address to the web app’s content security policy. Edit the last `handle` block in the `Caddyfile` and replace `https://s3.example.com` with your storage address.

   ```text
   handle {
       reverse_proxy web:8080 {
           header_down Content-Security-Policy "connect-src 'self'" "connect-src 'self' https://s3.example.com"
       }
   }
   ```

4. **Apply the changes.** Run `docker compose up -d`, then `docker compose restart caddy` so Caddy reads the updated file.

## Email

Bittery works without email. With it, recovering an account also needs a code from the inbox, and you can restrict share links to specific addresses. [Read what changes](/docs/self-hosting/configuration#email). Add your provider’s SMTP settings to `.env`. Single quotes preserve any `$` in the password.

```bash
SMTP_HOST=smtp.example.com
SMTP_USERNAME=bittery@example.com
SMTP_PASSWORD='your-smtp-password'
MAIL_FROM="Bittery <bittery@example.com>"
```

Run `docker compose up -d`. See [Email](/docs/self-hosting/configuration#email) for all settings and how to send a test email.

## Rate limits

Bittery counts requests in PostgreSQL. You can set limits for sign-in attempts and incorrect codes in `.env`. See [Rate limits](/docs/self-hosting/configuration#rate-limits) for the variables and their defaults.

## Reverse proxy

Caddy accepts requests for your domain and routes them by path.

| Path | Destination |
|---|---|
| `/api/v1/sync/events` | Real-time sync notifications, sent without buffering (SSE) |
| `/api/*` | API and protocol version information |
| `/cdn/*` | Images served by the server |
| `/bittery-storage/*` | Built-in file storage. Your own proxy needs the same headers as the [`Caddyfile`](https://github.com/bittery-org/bittery/blob/main/deploy/docker/Caddyfile) |
| `/favicon/*` | Website icons |
| `/healthz` | Server health check |
| All other paths | Web app |

> **Important:** Docker Compose sets `TRUST_PROXY_MODE=forwarded`. The bundled Caddy configuration overwrites `X-Forwarded-For` on every request. If you run [your own proxy](/docs/self-hosting/address#your-proxy), it must write the visitor’s address there too, either on its own or at the end. Otherwise, people can bypass sign-in limits.

Public services need HTTPS. Caddy, the server, and storage can use HTTP to talk to each other on the private Docker network.

Using HTTP beyond `localhost` is an insecure exception for private networks you protect separately. You must enable it on the server and confirm it for each affected account in each app. The server setting alone isn’t enough. The web app still needs HTTPS because browsers block features it needs on pages loaded over HTTP from another machine.

## Switch releases

`BITTERY_RELEASE` in `.env` keeps the server and web app on the same release. To [switch releases](/docs/self-hosting/updating), run `./bittery update 0.6.0` with the version you want. Never use `latest`.

## Backups

Run this command from the install directory.

```bash
./bittery backup
```

Bittery pauses while it saves the database, settings, and files from the `storage` profile in one archive under `backups`. The update script makes the same backup automatically. Back up files at an external S3 provider separately. If you interrupt a backup, Bittery starts again. After a power outage, you may have to start it yourself with `docker compose up -d`.

> **Important:** The archive contains the secrets from `.env`. Store a copy on another computer or drive where only you can read it. Items stay encrypted. Keep the Emergency Kits that go with your backups.

For a daily backup at 3 AM, run `crontab -e` and add this line. Adjust the path if needed. After each new backup, it deletes the ones in this folder that are more than 30 days old. If a backup fails, it deletes nothing.

```text
0 3 * * * cd $HOME/bittery && ./bittery backup && find backups -name 'bittery-*.tar' -mtime +30 -delete
```

You can also back up the database another way, such as with `pg_dump` or a disk snapshot. Keep a copy of `.env` with it. Only `./bittery restore` signs out every device, though. With any other method, devices that someone signed out after the backup are signed in again. Sign them out once more.

### Restore a backup

Check the destination before confirming. In an existing installation, `docker compose config --volumes` lists the configured volumes and `docker compose ps -a` shows the containers. Keep database and storage settings in `.env`. Remove exported overrides such as `DATABASE_URL` from the shell first. Older backups may contain a helper without these checks.

The database tools use the default Compose network. On a fresh restore, keep the Server and bundled PostgreSQL on that network alone. For a custom network, check that the Server and tools reach the same database before restoring into a matching installation.

After `docker compose down`, volumes and host folders can remain without a container that identifies their installation. Check the displayed names and paths against your original project. If they belong to it, run the restore without `--yes` and type them exactly as shown. If you are unsure, stop and leave the data intact.

If you moved or renamed the installation directory, existing containers may still name the old path. Use the original directory for the restore if possible. Otherwise, verify that the containers and volumes belong to this installation before recreating the containers from the new location. Keep the same Compose project name. Restore the original external database and object storage settings before retrying.

A fresh directory needs an unused Compose project. For a new installation, changed settings or an override file, the helper uses Python 3 to check the resolved database, writable mounts and default network. Keep HTTPS reachable on port 443 on the server computer for the final check. If a first restore fails, keep the directory and its hidden files. The helper records the Docker resources it left in `.bittery-restore` so you can retry in the same directory.

**After a power loss or a forced stop**, that record may be missing. If Docker resources remain and the helper refuses a retry, leave them intact. Check which database and storage the restore reached before trying again. An external database may already have been restored. Start again in a new directory with an unused project only after verifying the intended destinations. Never reuse an external database or bucket for a test restore.

**External database or storage.** The backup brings back its original connection settings. Changing the directory or project does not change an external database or bucket. Restoring can replace the original database. Use an isolated host and separate external resources for a test restore.

> **Important:** Restoring a backup replaces the data on your server and brings back the release that made the backup. Later changes on the server will be lost. Back up the current state first if you need to keep it.

Choose a file from `backups`. Replace the example filename. Check the prompt before you type `yes` to confirm.

```bash
ls backups
./bittery restore backups/bittery-0.6.0-2027-01-31-030000.tar
```

- **Sign-in.** Every device asks for the master password once. Use the master password and Secret Key from the time of the backup. The Recovery Key from that time also works again. Keep old Emergency Kits as long as you keep backups from their time.
- **New vaults.** If someone changed their keys after the backup and then created a vault, nothing can open that vault anymore. Bittery tells you how many items are gone.
- **Newer items.** Your devices may show newer changes under **Not saved**. One click saves them again. If someone has changed the same item since then, Bittery asks which version to keep. Devices can’t restore later changes to vault names or favorites, moves to another vault, or the contents of files you added after the backup.
- **Your own changes to Compose.** A `docker-compose.override.yml` is part of the backup. If the backup has none but there’s one in the folder, the restore stops before it changes anything.

> **Important:** The backup doesn’t know what you’ve ended since. People you removed are back in their vaults, and so are share links that had ended. Remove those people and end those links again. If Bittery asks about a vault’s key, someone replaced it after the backup. Say yes if you know that, then remove the person once more. The vault gets a new key.

### On a new server

Install Docker, Docker Compose and Python 3. Point your domain to the new server and copy the archive to your home directory. You don’t need the installer. Use only a backup you trust.

**Custom storage.** If the installation used a fixed volume name or a host folder for the database, prepare a matching, empty installation first. On an isolated replacement host, put the original `.env`, Compose files and Caddyfile in the installation directory. Check every writable path, volume, network and external service before running the restore. Make sure none points at the old installation. Keep the default Compose network named `<project>_default` so the database tools can join it. The helper compares the settings with the archive. It cannot tell whether an external service is safe to replace.

These commands extract the program from the archive and start the restore. Replace the filename in both lines.

```bash
mkdir -p ~/bittery && cd ~/bittery
tar -xf ~/bittery-0.6.0-2027-01-31-030000.tar --strip-components=1 bittery/bittery
./bittery restore ~/bittery-0.6.0-2027-01-31-030000.tar
```
