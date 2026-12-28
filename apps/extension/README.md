# Bittery in the browser

Use Chrome, Edge or Brave based on Chromium 127 or newer. Install Desktop on each computer
where you want autofill. The extension uses the accounts you approve in Desktop.

Choose **On this computer** to start a private server inside Desktop. To use the same vaults
on another computer, [allow access on your home Wi-Fi](https://bittery.com/docs/self-hosting/desktop)
and choose **I have an address** on the second computer. If you already run a separate server,
use its whole address on both computers.

1. Open the installed desktop app and unlock the Accounts you want to use.
2. Click Bittery in the browser toolbar. Choose **Connect to the desktop app**.
3. Check the browser and the Accounts in Desktop. Approve with your master password or biometrics.
   Say no to a request you didn't start. Open Desktop settings to allow another attempt after a refusal.
4. Choose a Login at the field or in the toolbar window. Ctrl+Shift+L (⌘⇧L on Mac) fills a
   clear match or opens the choices. Search across Vaults in the popup, copy individual values,
   generate a password or create and edit a Login. You can also choose a card or identity at
   checkout. After signing in, use the inline question to save, update or choose **Never for this page**.
5. For a Passkey, choose the Login or Vault in the toolbar window. If the site needs verification,
   confirm in Desktop. To add an Account later, open it in Desktop and choose **Add account** in
   the Extension's Account menu.

You can close the Desktop window when there is a tray or menu bar. Approved Accounts stay
available until you lock, the inactivity timeout expires or you quit. Both apps lock together. Quit Desktop to end the connection, or turn off
**Connect to the browser** in Desktop settings to forget approvals. Each browser profile needs
approval once. If the browser cannot find Desktop, open the installed application, check that
setting and retry. A disk image or an AppImage cannot register a permanent host.

## Working on it

The service worker in `src/runtime` checks the caller and the active document, owns the native
Port, and discards pending actions when the connection changes. The toolbar popup in
`src/window` is the only surface that can ask Desktop to connect or unlock. The offscreen document
coordinates inline choices and clears the clipboard. It never opens a Session. Desktop Core handles
the specific actions in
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
