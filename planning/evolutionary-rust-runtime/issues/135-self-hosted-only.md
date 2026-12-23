# 135 — Switch off the hosted service

Status: ready-for-human
Blocked by: none

Bittery is only self-hosted ([ADR 0016](../../../docs/adr/0016-bittery-is-only-self-hosted.md)). The code, the
documentation and the tests no longer know a hosted service. The service itself is still running, and only the
maintainer can end it, or somebody after a separate go.

Know this before the branch reaches `main`:

- A deployment that follows `main` runs the migration `self_hosted_only`. It drops the Stripe columns and tables
  and `beta_waitlist` for good. The hosted database has no users and its content does not matter, so no backup is
  needed.
- The Server does not start without `WEB_APP_URL`, and the Railway template does not set it.

Then:

1. End the Stripe products.
2. Take down the deployment, `api.bittery.com`, `app.bittery.com` and the status page, with the database and the
   storage.
3. Redirect the old address.
4. Delete `deploy/railway`, `docs/railway.md` and their job in `ci.yml`. Decide then whether the self-hosting guide
   keeps its page about Railway; the link to the template there is still a placeholder.

## Done when

`app.bittery.com` leads to the website and nothing hosted is left.
