# 76 — The Extension runs on the Runtime

Status: ready-for-agent
Blocked by: 66, 74, 75

Move autofill, capture, TOTP, popup, content scripts and the Desktop connection to the Runtime in one
switch and delete the old background. Connected to Desktop, the Extension follows its lock state and
keeps its own pending work.

Desktop does not tell the Extension which Server an Account belongs to. The old background fills in its own
address, or none, so an Extension without an Account of its own cannot reach the Server. The new connection has to
carry the address with each Account.

The new look and the ways through it are in the prototype `docs/design-explorations/extension-2027/extension.html`, which
Git ignores. The end of its `RUNDEN.md` lists what has to be built. First come
the Runtime and these parts: filling in over several steps, recognising fields, the suggested Vault, and Basic Auth.

HTTP Basic Auth is new and common at the maintainer's work: answer the request with `webRequest.onAuthRequired` before the
browser shows its own window. Only for the page itself, never for an embedded foreign address, and never twice with a
login that was refused.

Maintainer decisions, 2026-12-23:

- An address that somebody adds to an entry after the warning about a similar one counts for everybody who sees it.
- The fields that a person showed once, and signing in without a question, stay in this browser for now.
- After somebody typed a login into the browser's own window for Basic Auth, Bittery reads it from the request and offers
  to save it. Only `Basic`, only the page itself, only after the Server accepted it. It stays in memory and is gone when
  the person says no or the tab closes.

Background: `../desktop-extension/extension-cutover.md`, which lists every existing route.

## Done when

The release package works in Chrome 116 and current Chrome, alone and connected to the migrated
Desktop: sign in, autofill for logins, cards and identities, capture, passkeys, offline write, lock.
