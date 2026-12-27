---
title: Update Bittery
description: Update the server and web app together, then check that both are running.
order: 7
---

Read the [release notes](https://github.com/bittery-org/bittery/releases) first. Check for new settings. Use the same version number for the server and web app. The examples update from `0.6.0` to `0.7.0`.

> **Important:** You can’t update `0.5.2` or earlier. Version `0.6.0` starts with a new database. The server leaves an old one unchanged and won’t start with it. Export your items in the old version, [install Bittery](/docs/self-hosting/docker-compose) again with an empty database, and import them there.

## Docker Compose

Install Python 3 before updating. The restore command uses it to check the destination if you need to roll back. The helper shipped with 0.6.0 does not check for it before the update.

1. **Run the update from your install directory.** Substitute your own path and release number.

   ```bash
   cd ~/bittery
   ./bittery update 0.7.0
   ```

2. **Check the output.** The script downloads the files and images for the new release. It pauses Bittery to make a [backup](/docs/self-hosting/docker-compose#backups), then switches releases and starts the services. The server updates the database on startup. The script checks the services and access to sign-in.
3. **Compare any files you’ve customized.** If you edited `docker-compose.yml` or `Caddyfile`, the script keeps your copy. It saves the new one alongside it with the version number in its name. Apply any changes you need.

## One container

Download the new image and start the container again. Bittery saves the database by itself before a new release changes it. See [Update](/docs/self-hosting/one-container#update).

## Railway

Back up the database and the files in the bucket. Set **Server** and **Web** to the same release and deploy both together. See [Railway updates](/docs/self-hosting/railway#updates).

## Go back to an earlier release

> **Important:** An older release can’t read a database that a newer release has changed. The update script rejects older versions. Use a backup from before the update. You’ll lose any later changes on the server.

With one container, [start the older image with this backup](/docs/self-hosting/one-container#go-back-to-an-earlier-release).

With Docker Compose, restore the data and the matching release together. Check the filename and replace the example. Read [what a restore changes](/docs/self-hosting/docker-compose#restore-a-backup) first.

```bash
ls backups
./bittery restore backups/bittery-0.6.0-2027-01-31-120000.tar
```

## Check status

Run the check from your install directory. It checks the database too and stops Bittery if sign-in is reachable without the secret part of the address. The `/healthz` endpoint only tells you whether the server itself responds. Press `Ctrl+C` to stop following the logs.

```bash
./bittery check
docker compose logs -f server
```
