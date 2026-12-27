# Bittery in the browser

Use Chrome, Edge or Brave based on Chromium 127 or newer. Install Desktop on each computer and
sign in to your existing Server there. Run the Server only on the computer chosen to host it.
Desktop handles the connection and trust in the Server. You can use Web over trusted HTTPS if you
cannot install Desktop.

1. Open the installed desktop app and unlock the Accounts you want to use.
2. Click Bittery in the browser toolbar. Choose **Connect to the desktop app**.
3. Check the browser and the Accounts in Desktop. Approve with your master password or biometrics.
   Say no to a request you didn't start. Open Desktop settings to allow another attempt after a refusal.
4. Choose a matching Login at the toolbar icon or press Ctrl+Shift+L (⌘⇧L on Mac) to open the
   chooser. Use the same window for one-time codes, saving or updating a Login, and Passkeys.

Keep Desktop running. Both lock together. Quit Desktop to end the connection, or turn off
**Connect to the browser** in Desktop settings to forget approvals. Each browser profile needs
approval once. If the browser cannot find Desktop, open the installed application, check that
setting and retry. A disk image or an AppImage cannot register a permanent host.

## Working on it

The service worker in `src/runtime` checks the caller and the active document, owns the native
Port, and discards every pending action when the connection changes. Only the toolbar popup in
`src/window` can choose an action. Core in Desktop handles the requests in
`protocol/desktop_app.rs`. See [ADR 0004](../../docs/adr/0004-reachable-desktop-app-owns-lock-state.md)
and [the security notes](../../SECURITY.md#the-browser-extension).

Run `pnpm --filter extension build:release`, then enable developer mode in `chrome://extensions`
and load `apps/extension/dist` unpacked. The release manifest blocks network connections from
Extension pages. The content scripts need access to websites to recognise and fill fields.

Run `pnpm --filter extension test` for unit tests and `pnpm --filter extension test:e2e` for
Chromium with a real native host, headless Desktop and Server. The latter builds both Rust
applications and needs PostgreSQL. It creates a temporary profile and Desktop home. Set
`BITTERY_BROWSER_TEST_DATABASE` to an isolated, disposable `bittery_e2e_*` database to run
alongside other browser tests. Otherwise it resets the usual empty E2E database.
