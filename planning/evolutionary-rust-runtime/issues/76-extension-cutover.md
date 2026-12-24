# 76 — The Extension runs on the Runtime

Status: ready-for-agent
Blocked by: none

Done: the Extension runs on the Runtime alone. The old background, content scripts and pages are gone, and the release
package works in Chrome 127 and 160 without Desktop. What is left is the connection to Desktop.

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

The design is final: `snapshots/final.html` and `UEBERGABE.md` in `docs/design-explorations/extension-2027`, which Git
ignores.

## Done when

The release package works in Chrome 127 and current Chrome connected to the migrated Desktop: open, lock from both sides, and
the end of the connection.
