# 76 — The Extension runs on the Runtime

Status: ready-for-agent
Blocked by: none

Move autofill, capture, TOTP, popup, content scripts and the Desktop connection to the Runtime in one
switch and delete the old background. Connected to Desktop, the Extension follows its lock state and
keeps its own pending work.

Desktop does not tell the Extension which Server an Account belongs to. The old background fills in its own
address, or none, so an Extension without an Account of its own cannot reach the Server. The new connection has to
carry the address with each Account.

Ticket 66 took the old connection out: the app opens no endpoint and registers nothing in browsers, and the native host
refuses everything. What it protected with is in Git in the commit before "Desktop runs on the Runtime",
`eaec8fca2`: `ipc_security.rs` (a private directory, the user and the executable of the peer on all three systems),
`native_messaging_installer.rs` (the origin list and the manifests of the browsers) and the endpoint in `lib.rs`. The frames
with their limit are still in `desktop_ipc.rs`. No browser starts the host before somebody installs its manifest again.

The new look and the ways through it are in the prototype `docs/design-explorations/extension-2027/extension.html`, which
Git ignores. The end of its `RUNDEN.md` lists what has to be built. First come
the Runtime and these parts: filling in over several steps, recognising fields, the suggested Vault, and Basic Auth.

What is new in the Extension has its own tickets, 152 to 156. This one moves what it can do today. The parts mentioned
above follow there.

Maintainer decisions, 2026-12-23:

- An address that somebody adds to an entry after the warning about a similar one counts for everybody who sees it.
- The fields that a person showed once, and signing in without a question, stay in this browser for now.
- After somebody typed a login into the browser's own window for Basic Auth, Bittery offers to save it. Found on
  2026-12-24: Chrome does not show that login to an extension. [155](155-extension-basic-auth.md) asks in Bittery's own
  window first; the maintainer agreed.

Passkeys are ready in `apps/extension/src/runtime`: `passkey-page.iife.ts` and `passkey-content.iife.ts` replace the two old
scripts at `document_start`, only for the page itself, and the window shows `PasskeyQuestionPage` before anything else when
`openQuestion` has one. `tests/browser` shows how they fit together, and its manifest goes away here.

The new small window is in `apps/extension/src/window`: first start, locked, the Logins for the page below, search and an
open entry. It fills in the page below, makes and changes logins, and makes passwords. Still missing there: several
Accounts (`OtherAccounts` and `LogOutQuestion` of Desktop fit), the settings and the keys for copying. If
somebody chooses "never" for Auto-lock, a sentence says that the browser can still lock.

The old rule that asks for a click in the small window after five minutes without use goes. It wants no password, so it
only gets in the way; Auto-lock and the visible list of [152](152-extension-fills-in.md) do its work.

The design is final: `snapshots/final.html` and `UEBERGABE.md` in the folder of the prototype.

Background: `../desktop-extension/extension-cutover.md`, which lists every existing route.

## Done when

The release package works in Chrome 127 and current Chrome, alone and connected to the migrated
Desktop: sign in, autofill for logins, cards and identities, capture, passkeys, offline write, lock.
