# 135 — Switch off the hosted service

Status: ready-for-human
Blocked by: none

Code, documentation and tests no longer know a hosted service. The service itself still runs, and only the maintainer
can end it: the Stripe products, the deployment with its database and storage, `api.bittery.com`, `app.bittery.com` and
the status page. `app.bittery.com` then leads to the website.

Before the branch reaches `main`: a deployment that follows `main` drops the Stripe data and `beta_waitlist` for good, and
its Server does not start, because it has no `WEB_APP_URL`. The database has no users, so it needs no backup.
