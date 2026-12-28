---
title: Server settings
description: Find the environment variables for your server, database, email, and file storage.
order: 6
---

The web app connects to the server at the address it loaded from, so it needs no variables of its own. Set most values on the `server` service. Docker Compose reads `.env` and uses `docker-compose.yml` to decide which values each service gets.

## Required

[One container](/docs/self-hosting/one-container) needs none of these. It makes them itself, and you only add `WEB_APP_URL` to reach Bittery from other devices.

| Variable | What to enter |
|---|---|
| `DOMAIN` | In Docker Compose, enter your domain without `https://`. Caddy uses it to get a TLS certificate. |
| `BITTERY_RELEASE` | In Docker Compose, pin both images to an exact release, such as `0.6.0`. |
| `DATABASE_URL` | PostgreSQL connection string. For the built-in database, Compose uses `postgresql://bittery:${DB_PASSWORD}@postgres:5432/bittery`. If the database runs somewhere else, add `?sslmode=verify-full`. Every other mode accepts an unencrypted connection or an unchecked certificate, and the server warns about it when it starts. If the provider has its own certificate authority, also add `&sslrootcert=/path/to/ca.pem`. |
| `JWT_SECRET` | Secret for short-lived tokens and codes, including those for account recovery and uploads. It needs at least 32 characters. Generate it with `openssl rand -hex 32`. |
| `BITTERY_DOOR_KEY` | [Secret part of the server address](/docs/self-hosting/address). Use 20 characters from `23456789abcdefghjkmnpqrstuvwxyz`. Hyphens separate groups of characters for readability. |
| `WEB_APP_URL` | Public address of the web app. Share links point here unless you configure [a separate address](/docs/self-hosting/share-links). Compose sets it to `https://${DOMAIN}`. Leave out the secret part. |
| `BITTERY_HTTPS_URL` | For [direct connections](/docs/self-hosting/one-container), the reachable HTTPS origin, e.g. `https://192.168.1.20:3000`. Replaces `WEB_APP_URL`, enables TLS on the existing port and requires persistent storage. Leave `TRUST_PROXY_MODE` unset. |
| `BITTERY_TLS_SPKI_SHA256` | Only when a proxy ends HTTPS. SHA-256 of the DER SubjectPublicKeyInfo of its leaf certificate, in 64 hexadecimal digits. Adds the fingerprint to device codes. The backend still uses HTTP. |

> **Important:** Generate a separate `JWT_SECRET` for each server and keep it out of version control. Changing it interrupts account recoveries and uploads in progress, and codes already sent by email stop working. Existing sessions stay valid.

Production servers also need `DATABASE_MAX_CONNECTIONS`. The Compose file and Railway template both set it to `5`.

## HTTPS

Use HTTPS for public server and storage addresses. For local development, you can use HTTP over a loopback address such as `127.0.0.1`.

Only consider HTTP between machines on a private network that already protects data in transit from being read or altered. You must enable HTTP on the server. Before an app sends credentials, you must also confirm the setting for each affected account in that app. One setting for all accounts won’t work. The web app still needs HTTPS.

## Server

| Variable | Default | What it controls |
|---|---|---|
| `BITTERY_ALLOW_INSECURE_HTTP` | `false` | Tells apps whether the server allows unencrypted HTTP between machines. |
| `CORS_ORIGIN` | `https://${DOMAIN}` in Compose | Allowed origins for API requests, and further addresses of this server. People can only sign in at `WEB_APP_URL` and at the addresses listed here. Separate multiple origins with commas and leave out paths. |
| `REQUEST_TIMEOUT_SECONDS` | `30` | Time limit in seconds for regular HTTP requests. It doesn’t apply to the persistent sync event stream. |
| `DATABASE_MAX_CONNECTIONS` | `5` in Compose | Maximum PostgreSQL connections per server. Required when `NODE_ENV=production`. |
| `DATABASE_ACQUIRE_TIMEOUT_SECONDS` | `5` | Seconds a request can wait for a free database connection before it fails. |
| `TRUST_PROXY_MODE` | `none`, or `forwarded` in Compose | Where the server gets the IP address for [rate limits](/docs/self-hosting/configuration#rate-limits). Also accepts `cloudflare`. |

Docker Compose sets `WEB_APP_URL` to `https://${DOMAIN}`. The same default applies to `CORS_ORIGIN`, which you can override in `.env`. To change `WEB_APP_URL`, edit the environment of the `server` service in `docker-compose.yml`.

### Plan database connections

Use this formula to find the upper limit per server with a provider such as Railway Postgres.

`floor((connection limit - reserved/admin connections) / maximum server replicas)`

1. **Check your provider’s limit.** Subtract reserved connections and leave several free for administration and migrations.
2. **Divide by the maximum number of servers you’ll run at once.** Round down. That’s the upper limit for `DATABASE_MAX_CONNECTIONS` on each server.
3. **Check actual usage.** Choose a lower value if a server can use fewer connections at once. All servers combined must stay below your provider’s limit.

## Email

Bittery emails verification codes for account recovery and for share links restricted to specific email addresses. When you change your email, it sends a code to the new address and a notice to the old one.

Without SMTP settings, Bittery sends no email. You still enter an email address when you create an account. You sign in with it, but nothing is ever sent to it. You can change it without a code. You can’t restrict a share link to specific addresses.

> **Important:** Without email, the Recovery Key alone is enough to recover an account. Anyone who finds an Emergency Kit and can reach your server can get into that account. With email, they’d also need access to the inbox.

If you add SMTP settings later, make sure every account has an address that can receive email first. From then on, a recovery needs a code as well.

### Set up and test email

1. **Copy your provider’s SMTP settings.** With Docker Compose, put them in `.env`. If your password contains a `$`, enclose it in single quotes.

   ```bash
   SMTP_HOST=smtp.example.com
   SMTP_PORT=587
   SMTP_USERNAME=bittery@example.com
   SMTP_PASSWORD='your-smtp-password'
   MAIL_FROM="Bittery <bittery@example.com>"
   ```

2. **Restart the server with the new settings.** With Docker Compose, run `docker compose up -d`. Incomplete settings prevent the server from starting. To turn email off, remove all `SMTP_` settings and `MAIL_FROM`.
3. **Open Administration in the web app.** Select **Send a test email**. It goes to your own address. If it fails, Bittery explains what went wrong.

| Variable | Default | What it controls |
|---|---|---|
| `SMTP_HOST` | Required for email | Mail server name |
| `SMTP_PORT` | `587` | Port `465` uses TLS from the start. On any other port, the mail server must switch to TLS before sending (STARTTLS). |
| `SMTP_USERNAME` | Unset | Username. If the mail server recognizes your server by its address, you can omit both username and password. |
| `SMTP_PASSWORD` | Unset | Password for this username. Many providers require an app password or API key. |
| `MAIL_FROM` | Required for email | Sender, either an email address or `Name <address>`. Your provider must allow this sender. |
| `SMTP_TLS` | Unset | Leave unset for TLS. The only explicit value allowed is `none`. |

> **Important:** `SMTP_TLS=none` sends everything unencrypted, including your password and verification codes. Use it only with a mail server on the same private network.

## Rate limits

For limits per IP address, `TRUST_PROXY_MODE` tells the server which address to use.

| Value | Source of the IP address |
|---|---|
| `none` | The other end of the TCP connection. Behind a proxy, this is the proxy’s address, so everyone shares one limit. |
| `forwarded` | The last address in the `X-Forwarded-For` header. `X-Real-IP` counts only if the request has no `X-Forwarded-For`. The bundled Compose file uses this setting for Caddy. |
| `cloudflare` | The `CF-Connecting-IP` header |

The server ignores a port after the address. If the header contains something other than an IP address, the other end of the TCP connection counts.

> **Important:** Only use `forwarded` or `cloudflare` if the proxy is the only way to reach the server and it writes the visitor’s address into the header on every request. In `X-Forwarded-For`, it can replace what the visitor sent or add the address at the end. It must replace the other headers. Otherwise, someone can supply their own IP address and bypass the limits.

| Variable | Default | What it controls |
|---|---|---|
| `SHARE_LINK_DAILY_LIMIT` | `50` | New share links per person in a fixed 24-hour window |

Bittery stores counters in PostgreSQL. For IPv6, the entire `/64` network counts as one address. There’s also a fixed limit of 100 rejected sign-ins per hour for a single email address across all IP addresses. It doesn’t apply to devices that are still signed in.

### Limits by action

You can adjust the number of attempts and both lockout periods. The other time windows are fixed.

| Variable | Default | What it controls |
|---|---|---|
| `RATE_LIMIT_LOGIN_IP` | `20` | Rejected sign-ins per IP address in 15 minutes. Up to ten times as many sign-ins can start in that period. |
| `RATE_LIMIT_LOGIN_EMAIL` | `10` | Rejected sign-ins for one email address from one IP address in 15 minutes |
| `RATE_LIMIT_SIGNUP_IP` | `10` | Sign-ups per IP address per hour |
| `RATE_LIMIT_SIGNUP_EMAIL` | `5` | Sign-ups per email address per hour |
| `RATE_LIMIT_RECOVERY_REQUEST` | `5` | Recovery requests per hour, counted separately by email address and IP address |
| `RATE_LIMIT_RECOVERY_VERIFY_MAX` | `5` | Incorrect codes before a lockout during account recovery or an email change. Without email, incorrect Recovery Keys |
| `RATE_LIMIT_RECOVERY_LOCK_MINUTES` | `15` | Minutes before you can try a code again for that action |
| `RATE_LIMIT_SHARE_EMAIL_VERIFY_MAX` | `5` | Incorrect email codes before a lockout on a share link |
| `RATE_LIMIT_SHARE_EMAIL_VERIFY_LOCK_MINUTES` | `15` | Minutes before you can try another code for the share link |
| `RATE_LIMIT_AUTH_IP` | `30` | Other authentication requests per IP address in 15 minutes |
| `RATE_LIMIT_ACCOUNT_MUTATION` | `5` | Attempts per person per action per hour. This covers changes to your name, email, master password, and Secret Key and deleting your account. |
| `RATE_LIMIT_KEY_ROTATION` | `100` | Vault key rotations started per person per hour |
| `RATE_LIMIT_DEVICE_REVOKE` | `10` | Sign-outs per signed-in device in 15 minutes |
| `RATE_LIMIT_DEVICE_RENAME` | `30` | Device renames per signed-in device in 15 minutes |

`RATE_LIMIT_RECOVERY_REQUEST` also limits requests for codes sent to a new email address. In this case, the server counts requests separately for each account and each new address.

When you remove a member, a separate key rotation starts for each affected vault you manage. Each rotation counts toward `RATE_LIMIT_KEY_ROTATION`.

> **Note:** With Docker Compose, set these values in `.env` and run `docker compose up -d`.

## File storage

[One container](/docs/self-hosting/one-container) keeps attachments and images in its volume and needs none of this. With Docker Compose and on Railway, they need S3-compatible storage. Browsers and apps upload and download files directly, so use an address they can reach. An address inside the Docker network won’t work on its own. See [File storage](/docs/self-hosting/docker-compose#file-storage) for both setups.

Set the first four variables together or leave them all unset.

| Variable | What it controls |
|---|---|
| `BITTERY_STORAGE_ENDPOINT` | S3 address your devices can reach. For built-in storage, use `https://<your domain>` with your own domain. |
| `BITTERY_STORAGE_BUCKET` | Bucket name. Built-in storage requires `bittery-storage`. |
| `BITTERY_STORAGE_ACCESS_KEY_ID` | S3 access key ID |
| `BITTERY_STORAGE_SECRET_ACCESS_KEY` | S3 secret access key |
| `BITTERY_STORAGE_REGION` | S3 region. Defaults to `auto`. |
| `BITTERY_STORAGE_URL_STYLE` | Defaults to `path`. Use `virtual` if the bucket name is a subdomain, as in `bucket.s3.example.com`. |
| `BITTERY_STORAGE_CDN_URL` | Public base URL for team and vault images. Without it, Bittery serves them itself at `https://<your domain>/cdn`. The web app shows images only from your own domain. |
| `FILE_LIMIT_PER_USER_MB` | Total space for one person’s files, in megabytes. Defaults to `5120`, which is 5 GB. |

A single file can be up to 100 MB. It counts toward the limit of the person who uploaded it, even in a shared vault or while its item is in the trash. After you delete a file for good, it can take 15 minutes to free up the space. For files uploaded less than two hours ago, it can take longer.

The limit uses the size of a file before encryption. In storage, it takes up hardly more. Pictures of vaults and the team count toward the same limit.

## Fixed limits

These limits keep one person from filling the disk for everyone. They are far above what people need and cannot be changed.

| What | Limit |
|---|---|
| Items in one vault, including the trash | 20,000 items and 200 MB |
| Items in all vaults that one person owns | 50,000 items and 1 GB |
| Vaults that one person owns | 1,000 |
| Changes by one person in the last hour, where each imported item counts as one, before the next change has to wait | 20,000 |

Anything that doesn’t fit stays on the device under “Not saved”. After too many changes in an hour, the app waits and then continues by itself.

## Built-in PostgreSQL

With the `builtin-db` profile, these settings apply to the `postgres` service.

| Variable | What it controls |
|---|---|
| `DB_PASSWORD` | The password in `.env` that PostgreSQL uses on first startup. You don’t need it for an external database. |
