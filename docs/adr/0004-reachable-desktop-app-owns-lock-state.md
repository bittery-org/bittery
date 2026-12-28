# The browser extension uses Desktop’s runtime

A second runtime in the extension would duplicate the session, replica, sync and server trust
decisions. Instead, Desktop owns the accounts. The extension requires Desktop on the same
computer, whether the server runs there or elsewhere.

## Connection and approval

The [service worker](../../apps/extension/src/runtime/service-worker.ts) can connect and reconnect
automatically. Chrome starts a [native messaging host](../../apps/desktop/src-tauri/src/native_host.rs)
that relays bounded messages to the running app. The [local connection](../../apps/desktop/src-tauri/src/browsers)
checks the user and peer programs. A connection alone grants no account access.

Only the extension popup can ask to open the Desktop window, approve a profile or unlock.
Desktop shows the accounts involved and asks for a master password or biometrics. After
approval, the browser profile stores a random local credential. Core stores its digest with
the approved account installation. Signing out or removing an account ends its grant.
Disabling the browser connection in Desktop revokes approvals.

## What crosses the connection

[Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/desktop_app.rs)
accepts specific browser actions. It searches, matches sites, computes one-time codes, performs
WebAuthn and saves changes through the same local write path as Desktop. The extension can
receive display rows, vault metadata, requested values or one login for viewing or editing.
It has no full replica, session credentials, account keys or general-purpose request proxy.

The worker associates choices with the active document, origin and connection. Navigation
cancels outstanding choices. A multi-step sign-in can use the chosen login for remaining fields
in the same tab and origin for up to three minutes. Each step is a fresh request.
A save offer after a redirect identifies the original site.

Desktop owns auto-lock. Locking from the extension locks Desktop too. On systems with a tray
or menu bar, closing the window can leave approved accounts unlocked. Quitting ends the
connection. The trusted components and limits of approval are described in the
[security model](../../SECURITY.md#the-browser-extension).

[Browser integration tests](../../apps/extension/tests/browser/desktop.spec.ts)
