# Bittery for the desktop

A window around the pages of `packages/app`, and the shared Rust Runtime (`packages/client-runtime`) behind it.

| | |
|---|---|
| `src/main.tsx` | Attaches the page to the Runtime of the Tauri process and starts the pages. |
| `src/routes` | One small file for each page. The pages themselves are in `packages/app`. |
| `src/lib/native.ts` | Every command the page may call. `src-tauri/capabilities/default.json` allows them. |
| `src-tauri/src/runtime_host` | What only this app hands to the Runtime: the page, the key of the system's password store, Touch ID. The rest is in `bittery-client-native`. |
| `src-tauri/src/browsers` | The connection to the browser extension ([ADR 0004](../../docs/adr/0004-reachable-desktop-app-owns-lock-state.md)): the entries in the browsers, the place where both meet, and who is at the other end. |
| `src-tauri/src/native_host.rs` | The program that a browser starts for the extension. It passes messages on and reads none. |

## Working on it

```bash
pnpm dev:desktop      # with Vite and hot reload
pnpm build:desktop    # the packages for this system, in src-tauri/target/release/bundle
```

The sign-in page asks for the address of the Server. For development, `VITE_SERVER_URL` in a `.env` file fills it in.

The data and the entry in the keychain carry the identifier of the app. A build with another one, for example
`tauri build --config '{"identifier":"com.bittery.desktop.test"}'`, never touches those of an installed Bittery.
On Linux, a Secret Service has to run, such as GNOME Keyring or KWallet. An
unsigned build has a new signature each time, so macOS asks before it opens the entry of the build before it.

After a change in `src-tauri/src/tauri_api.rs`, run `pnpm --filter desktop generate:bindings`.

## Using the browser extension

Install Desktop on each computer where you use the [Extension](../extension/README.md).
Sign in to the existing Server here. Confirm only a connection you just requested from the Bittery
toolbar button. Disable **Connect to the browser** in settings to forget all profiles.
Web works separately over trusted HTTPS.
