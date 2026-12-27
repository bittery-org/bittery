# Bittery for the desktop

A window around the pages of `packages/app`, and the shared Rust Runtime (`packages/client-runtime`) behind it.

On first use, choose **On this computer** and enter your name, email address and master password.
Save the Emergency Kit. Your email address is the login on the kit. The local Server sends no email
and needs no internet connection. If the operating system offers biometric unlock, Desktop asks
whether to use it.

Closing the window keeps unlocked Accounts that you approved for a browser available until you lock
or the inactivity timeout expires. It locks other Accounts. **Show Bittery** in the menu bar or tray
opens a fresh window.
**Quit Bittery** ends the app, its Server and PostgreSQL. On Linux desktops without a tray, closing the
last window quits the app. By default the Server has no network listener. [Private access](../marketing/src/content/en/docs/self-hosting/desktop.md)
is an explicit choice on the computer running Desktop. Its database, files and secrets live together in `server` under the app's local data
directory, separate from the encrypted copy in `runtime`. Keep that folder on a local disk. The Emergency
Kit holds keys and cannot replace a lost database.

Choose **I have an address** for an existing Server. Paste its whole address, including the part after
`#`. An existing Account keeps using its own Server. You can also choose **On this computer**
when adding an Account. Going back before you finish that setup stops the temporary Server.

| | |
|---|---|
| `src/main.tsx` | Attaches the page to the Runtime of the Tauri process and starts the pages. |
| `src/routes` | One small file for each page. The pages themselves are in `packages/app`. |
| `src/lib/native.ts` | Every command the page may call. `src-tauri/capabilities/default.json` allows them. |
| `src-tauri/src/runtime_host` | What only this app hands to the Runtime: the page, the key of the system's password store, Touch ID. The rest is in `bittery-client-native`. |
| `src-tauri/src/local_server.rs` | Starts the Server in the background when Core has a local Account and stops it after Core closes. The app calls its router in the same process ([ADR 0020](../../docs/adr/0020-one-container-brings-its-own-postgres.md)). |
| `src-tauri/src/browsers` | The connection to the browser extension ([ADR 0004](../../docs/adr/0004-reachable-desktop-app-owns-lock-state.md)): the entries in the browsers, the place where both meet, and who is at the other end. |
| `src-tauri/src/native_host.rs` | The program that a browser starts for the extension. It passes messages on and reads none. |

## Working on it

```bash
pnpm dev:desktop      # with Vite and hot reload
pnpm build:desktop    # the packages for this system, in src-tauri/target/release/bundle
```

For development, `VITE_SERVER_URL` in a `.env` file fills in the address of an existing Server.
Both commands above prepare the bundled PostgreSQL 18 programs. The build downloads and verifies the
archive once per target and keeps it in `src-tauri/target/archives`. The current targets are Apple silicon
with macOS 15 or later, Windows x64 and Linux x64. See [Releasing](../../RELEASING.md#postgresql-in-desktop).

The data and the entry in the keychain carry the identifier of the app. A build with another one, for example
`tauri build --config '{"identifier":"com.bittery.desktop.test"}'`, never touches those of an installed Bittery.
On Linux, a Secret Service has to run, such as GNOME Keyring or KWallet. An
unsigned build has a new signature each time, so macOS asks before it opens the entry of the build before it.

After a change in `src-tauri/src/tauri_api.rs`, run `pnpm --filter desktop generate:bindings`.

## Using the browser extension

Install Desktop on each computer where you use the [Extension](../extension/README.md).
Choose **On this computer** or sign in to an existing Server here. Confirm only a connection you just requested from the Bittery
toolbar button. Disable **Connect to the browser** in settings to forget all profiles.
Web works separately over trusted HTTPS.

## Checking a clean installation

From the repository root, the following tests use private temporary directories and the programs in the
bundle. The first uses a test keychain. It saves a Login, locks, quits during another save and checks both
after a restart and again from an empty Replica. Finally it runs the test Server separately on a temporary
loopback port and signs in from a fresh Desktop profile using its address. The second test leaves an
orphan, then kills the database during a write. Neither needs a running Server or an installed database.

```bash
node apps/desktop/scripts/prepare-postgres.mjs
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --lib local_first_password -- --ignored --nocapture
BITTERY_POSTGRES_BIN="$PWD/apps/desktop/src-tauri/target/bundle-resources/postgresql/bin" \
  cargo test --locked --manifest-path apps/server/Cargo.toml --lib desktop_restarts_after_an_orphan_and_a_database_crash -- --ignored
```

In the release workflow, `BITTERY_MEASURE_IMPORT=1` also measures the time to accept 5,000 Logins
and to confirm them all, in 25 batches of 200. Startup times include opening Core and PostgreSQL.
They exclude the window and the system keychain. The test reports idle resident bytes for the native
process and PostgreSQL separately. The sum for database workers can count shared pages more than once.
The installer sizes come from the finished bundles.

On Apple silicon with PostgreSQL 18.7 (27 December 2026), the unsigned DMG was 42.97 MiB.
Across three release-mode runs the median first start was 5.02 s and the second 0.41 s. The native
process used 39.3 MiB idle and the database processes together reported 83.8 MiB. Core accepted
the import in 0.14 s and the Server confirmed it in 0.49 s from the start. First starts ranged
from 4.32 to 7.27 s.

### Debug measurements on CI

The [Linux run](https://github.com/bittery-org/bittery/actions/runs/52179115736/job/161352076591)
and [Windows run](https://github.com/bittery-org/bittery/actions/runs/52179115736/job/161352076642)
each measured one debug run of `local_first_password` with the bundled PostgreSQL. These times
include the 5,000-Login import described above. The release measurements on Apple silicon use a
different build profile.

| Runner | First start | Second start | Native idle (bytes) | Database idle (bytes) | Accepted | Confirmed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Linux | 1.970 s | 0.399 s | 47,550,464 | 184,602,624 | 3.268 s | 5.486 s |
| Windows | 0.757 s | 0.188 s | 86,020,096 | 177,250,304 | 1.583 s | 5.175 s |
