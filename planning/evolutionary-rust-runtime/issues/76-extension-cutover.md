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

The order, decided on 2026-12-24: cards and identities, the list at a field in the new form of
[152](152-extension-fills-in.md), the question after signing in in the new form of [154](154-extension-saves.md), the
switch, and then the connection to Desktop with commits of its own. The old list and the old question are not moved. The QR
code comes back with [156](156-extension-small-window.md).

Done and only in the test build so far: cards and identities, the list and the question. In Chrome 127 the address of
`list.html` does not change, so a website can still find out there that Bittery is installed.

The connection to Desktop:

- **What goes over:** only the Master Unlock Key of an Account that the Extension knows already, no Session token and no
  password. It opens the Account in the same way as biometrics do: the key counts once it opens the stored private key, and
  the Extension keeps its own Session.
- **Sealed from Core to Core.** Neither the service worker nor `native_host` can read a key. Core in the Worker makes a new
  key pair for each request and sends the public part, Core on Desktop seals for it. Only P-256, HKDF-SHA256 and
  AES-256-GCM as they are in `bittery-crypto-core`. Bound to it: the id of the Extension, the request, the Account with
  the address of its Server, and the user. It works once, for a short time, and nothing of it is stored. Tests: known
  values, and a changed binding does not open.
- **State:** Desktop always sends all of it in one message: which Accounts, open or locked, their Servers, the colours.
  While Desktop can be reached it decides. Locked there is locked here, without a field for the password. The lock in the
  Extension asks Desktop to lock, and then both do. When the connection ends, the Extension locks at once what Desktop
  had opened, and goes on alone.
- **The channel** is protected as [124](124-simplify-core.md) step 13 says. ADR 0004 changes first, then that step goes.
- **Not now:** the first start with one click. It needs a Session of its own from the Server and comes with 156. Until then
  somebody signs in to the Extension once.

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

The new small window is ready in `apps/extension/src/window`, with everything it needs without websites and Desktop. It
opens each Account on its own: it starts anew every time, so it could not remember which Account has refused the master
password of another one, and each wrong attempt counts at the Server.

The old rule that asks for a click in the small window after five minutes without use goes. It wants no password, so it
only gets in the way; Auto-lock and the visible list of [152](152-extension-fills-in.md) do its work.

The design is final: `snapshots/final.html` and `UEBERGABE.md` in the folder of the prototype.

Background: `../desktop-extension/extension-cutover.md`, which lists every existing route.

## Done when

The release package works in Chrome 127 and current Chrome, alone and connected to the migrated
Desktop: sign in, autofill for logins, cards and identities, capture, passkeys, offline write, lock.
