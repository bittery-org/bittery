# Bittery in the browser

The Chrome extension (Manifest V3, Chrome 127 or newer). Everything it knows and decides comes from the shared Rust
Runtime, which runs in a Worker of an offscreen document. What is open is gone with that document.

| Folder | What is in it |
| --- | --- |
| `src/runtime` | The document of the Runtime, who may ask it (`callers.ts`), and the scripts in websites (`*.iife.ts`) |
| `src/window` | The small window at the sign of Bittery |
| `src/list` | The list at a field, one-time codes from a QR code, and the question after signing in, in a frame on the website |
| `src/look` | Colours, sizes and the pieces that window and list share |
| `src/lib/field-detection` | What a field on a page is for |

A website and the scripts in it get answers only for their own address, which the browser names, and only the values that a
person chose for them.

The keys (`commands` in `manifest.config.js`) and the right mouse button come from the browser. `src/runtime/shortcut-desk.ts`
decides whether they fill in at once or open the list.

With the desktop app on the same computer both lock and open together
([ADR 0004](../../docs/adr/0004-reachable-desktop-app-owns-lock-state.md)). `src/runtime/app-link.ts` carries the messages,
the service worker passes them on, and Core decides.

## Working on it

```bash
pnpm --filter extension dev            # builds into dist and keeps up with changes
pnpm --filter extension build:release  # what is released
pnpm --filter extension test           # without a browser
pnpm --filter extension test:e2e       # in Chrome with a Server, needs pnpm db:start
pnpm --filter extension test:e2e:desktop  # the same with the desktop app, which it builds
```

In `chrome://extensions`, switch on "Developer mode" and load `apps/extension/dist` with "Load unpacked".

| Permission | What for |
| --- | --- |
| `offscreen` | The document of the Runtime |
| `contextMenus` | The entries at the right mouse button in a field: the login, one value of it, or a strong password |
| `nativeMessaging` | The connection to the desktop app |
| `clipboardWrite` | Copying, and clearing a password after 30 seconds |
| `unlimitedStorage` | The browser must not throw away changes that wait for the Server |
| `webRequest`, `webRequestAuthProvider` | Servers that ask for a login before they show a page |
| all websites | Filling in, saving, passkeys, a picture of the page to read a QR code, and the address of the page below the window |
