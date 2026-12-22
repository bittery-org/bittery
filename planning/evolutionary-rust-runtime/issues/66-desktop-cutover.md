# 66 — Desktop runs on the Runtime

Status: ready-for-agent
Blocked by: 114, 124

`runtime_host` is built and tested but nothing starts it. Switch startup, every renderer caller and
the native messaging source in one change. There is no profile to carry over.

- Host: open the Runtime in `lib.rs::run()`, shut it down on exit, keep a client identity, connect
  biometrics and grant files through the dialog plugin.
- Core: one `ItemTotp` request, so the renderer never sees a TOTP secret.
- Renderer: use the Web hooks from `client-runtime/react`; move shared ones there first.
- Delete the old providers, storage, crypto, Sync, key and cache handlers in the same ticket.

The released Extension loses its Desktop connection until 76. Do not release in between.

Background: `../desktop-extension/desktop-cutover.md`.

## Done when

In the real app: sign in, restart locked, unlock, create an Item offline, reconnect, exactly one
Server effect. No legacy owner is reachable, and every action the app had still works.
