# 159 — Bittery on Railway with one click

Status: ready-for-agent
Blocked by: 157

Railway stays as the simple way to host Bittery for people without a machine of their own. The files in `deploy/railway`
come from the time of the hosted service, the guide links to a placeholder, and the template has never been published.

- **The template starts without a question.** It sets everything that the Server demands: `WEB_APP_URL` and `CORS_ORIGIN`
  from the public address of Caddy, `JWT_SECRET`, `REDIS_URL` with a service of its own, the database, the bucket, and the
  secret of [157](157-server-away-from-the-internet.md). Only Caddy is public. Server and Web have the same release.
- **Limits count for each address.** On Railway another proxy stands before Caddy. Find out in Railway's documentation which
  header holds the real address and whether a visitor can set it, and set `TRUST_PROXY_MODE` and Caddy for that.
- **A template of its own release:** `pnpm` or CI checks that every variable the Server requires is in the template, as
  `scripts/deployment-cutover.test.mjs` does for Compose.
- **Rewrite `docs/railway.md`,** the text of the template page. It still names a cloud, a mobile app and `BITTERY_MODE`.
- **The guide** says what Railway costs roughly and that it is a company in between: it could change the Web app on its way.
  It names what does not work there (mail only from the Pro plan on), how to update both images together and how to get a
  backup. It also says that Bittery gets a share of what Railway charges.
- The Caddy with extra plugins goes if nothing needs it. Then the plain image is enough, without a build of our own.

The maintainer publishes the template in the marketplace of Railway and answers the questions there.

## Done when

A new project from the template is ready after one click, the first person signs up, a file and a share link work, two
people sign in from different addresses and have their own limits, and an update to the next release keeps everything.
