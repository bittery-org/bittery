# Native Android app: design of the first version

Background for [ticket 128](issues/128-android-app.md), written 2026-12-23. **(V)** = verified in this repository, in library source or in official documentation. **(A)** = assumed; the
step that proves it is named. Code blocks are sketches, not compiled.

**Scope.** Sign in, unlock with password or biometrics, browse and search Vaults and Items offline, show and copy fields and one-time codes,
Lock and Auto-lock, Sign out, Remove. The app only reads: it creates no Operations. No sign-up, editing, file download, sharing or autofill
yet.

**In one paragraph.** One Gradle module in Kotlin and Compose. All behaviour stays in the Rust Core, reached through `request`, `observe` and
`shutdown` with JSON. HTTP, SQLite, time and randomness run in Rust. Kotlin supplies one thing Rust cannot do, the Android Keystore with its
biometric prompt, plus a folder and four signals.

## 1. Native interface

New crate `packages/client-runtime/crates/bittery-client-native`. It holds the UniFFI layer and the native adapters (HTTP, SQLite, secret
storage). The HTTP and storage adapters move here from `apps/desktop/src-tauri/src/runtime_host`, so Desktop, Android and iOS share one copy.
UniFFI sits behind the feature `mobile`; Desktop links the crate without it.

```rust
#[derive(uniffi::Record)]
pub struct CoreConfig { pub data_dir: String, pub app_version: String, pub device_name: String }

#[uniffi::export(with_foreign)]
pub trait ProjectionSink: Send + Sync { fn publish(&self, projection_json: String); }

#[uniffi::export]
impl BitteryCore {                                  // uniffi::Object, one per process
    #[uniffi::constructor]
    pub fn open(config: CoreConfig, keys: Arc<dyn DeviceKeys>) -> Arc<Self>;
    pub async fn request(&self, request_json: String) -> String;          // RuntimeOutcome
    pub fn observe(&self, observation_json: String, sink: Arc<dyn ProjectionSink>) -> Arc<Observation>;
    pub async fn shutdown(&self);
}
// Observation: uniffi::Object without methods. Freeing it ends the observation.

#[uniffi::export(with_foreign)]
#[async_trait]
pub trait DeviceKeys: Send + Sync {
    fn seal(&self, plain: Vec<u8>) -> Result<Vec<u8>, KeyError>;
    fn open(&self, sealed: Vec<u8>) -> Result<Vec<u8>, KeyError>;
    fn biometric_status(&self) -> BiometricStatus;                        // Ready, NotEnrolled, Unavailable
    async fn seal_biometric(&self, account_id: String, plain: Vec<u8>, prompt: String) -> Result<Vec<u8>, KeyError>;
    async fn open_biometric(&self, account_id: String, sealed: Vec<u8>, prompt: String) -> Result<Vec<u8>, KeyError>;
    fn delete_biometric(&self, account_id: String) -> Result<(), KeyError>;
}   // KeyError: Cancelled, Failed, LockedOut, Invalidated, Unavailable
```

- **Name.** `close` is called `shutdown` here, because every generated Kotlin class already has `close()` to free its handle (V, the generated
  Kotlin in `packages/client-runtime/generated/native`).
- **Messages.** The existing Runtime protocol (`protocol.rs`): requests tagged by `type`, answers as `RuntimeOutcome` `{type:
  succeeded|failed, value}`, projections as `{type, value}`, 64-bit numbers as decimal strings (V). UniFFI records would copy every type a
  second time.
- **Kotlin types.** ADR 0012 asks for generated types. The contract script gets a Kotlin output `generated/runtime-protocol/Protocol.kt`,
  limited to the requests and projections in a short list (about 30 types). It emits `@Serializable` classes for kotlinx.serialization; both
  tagging styles map to `@JsonClassDiscriminator`. Every `toString()` returns only the class name, so no secret reaches a crash report.
- **Errors.** `request` never throws for a Runtime failure; the outcome carries `RuntimeErrorCode`. One exhaustive `when` in Kotlin maps a
  code to a text; Core's `message` is never shown. An unreadable database does not make `open` fail: `runtimeStatus` reports it and only
  `resetLocalData` is accepted. A Rust panic arrives as a UniFFI exception and shows "Something went wrong" with a restart button.
- **Threads.** The crate owns one Tokio runtime with two workers; key derivation and Keystore calls use `spawn_blocking`. `request` can be
  called from the main thread because it suspends. `publish` runs on a Rust thread while Core holds the Session lock, so it must return at
  once and never call Core. Kotlin only does `trySend` there. JSON is parsed on `Dispatchers.Default`.
- **Cancellation.** Cancelling the coroutine frees the Rust future, which drops it (V, UniFFI 0.31.2 template and `uniffi_core`). A drop guard
  then cancels the `RequestCancellation`, as Desktop does today (`connection.rs:60`). Dropping a Rust future also cancels the Kotlin coroutine
  of a `DeviceKeys` call (V), so Lock can close an open biometric prompt.
- **Lifecycle.** `BitteryApp` opens Core lazily when the first Activity starts and never shuts it down; the process ends instead, and SQLite
  survives that. `shutdown` is for tests.

```kotlin
// interface CoreClient { suspend fun request(RuntimeRequest): RuntimeOutcome; fun observe(ObservationRequest): Flow<RuntimeProjection> }
callbackFlow {
    val handle = core.observe(json.encodeToString<ObservationRequest>(observation), object : ProjectionSink {
        override fun publish(projectionJson: String) { trySend(projectionJson) }
    })
    awaitClose { handle.close() }
}.conflate().map { json.decodeFromString<RuntimeProjection>(it) }.flowOn(Dispatchers.Default).conflate()
// in each ViewModel
.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000, replayExpirationMillis = 0), Loading)
```

Every projection is a full state, so only the newest one matters. `replayExpirationMillis = 0` resets the value to `Loading` once nobody
watches (V); without it a ViewModel would keep decrypted Items after a Lock in the background. Screens use `collectAsStateWithLifecycle`.

Shared with iOS: the whole crate, the protocol and its generator (Swift output), the `DeviceKeys` trait (Keychain and Secure Enclave behind
it), the resource script, all `mobile_` texts. Not shared: screens, navigation.

### What Core must offer that ticket 124 does not plan

| # | Addition | Why |
| --- | --- | --- |
| C1 | A biometric port that seals and opens bytes; Core stores the wrapped master unlock key only in that sealed form | Android can bind the key itself to the fingerprint |
| C2 | `observe itemList {accountId, query}` → `{state: loading/ready/locked, vaults, items}`; an entry has `itemId, vaultId, category, title, subtitle, favorite, trashed, hasTotp, status` | The list needs no passwords. The JVM cannot wipe strings, so they should not arrive. Search covers notes without handing them out |
| C3 | `observe item {accountId, itemId}` → `{state: ready/missing/locked, item}` with today's `ItemProjection` | Only the opened Item crosses |
| C4 | `request totpCode {accountId, itemId}` → `{code, validUntilMs, periodMs}` | Core has the algorithm (`totp.rs`); Kotlin needs no copy |
| C5 | Lock ends each Account stream with `locked`, under the same mutex | The host drops plaintext just by following the stream |
| C6 | `request hostSignal {signal: foreground/background/networkAvailable/wake}` | Core cannot see these on a phone |
| C7 | Auto-lock for the Mobile platform, measured with a clock that counts sleep (`CLOCK_BOOTTIME`) | Today only Desktop arms it (`inactivity.rs`) |
| C8 | `sync {state: syncing/current/offline/signInAgain, lastSyncedAtMs}` per Account in `runtimeStatus` | "Empty", "offline" and "first sync" must look different |
| C9 | Biometric unlock without a usable Session | ADR 0015 says so. Today an expired Session asks for the password (`biometric.rs`), which needs a connection. The Travel policy read at unlock waits 3 s at most, then the stored policy counts |
| C10 | `request parseDeviceSetup {text}` → `{serverUrl, email, secretKey}` | One parser for the QR code on Android and iOS |

## 2. What the host supplies

| Need | Who | Decision |
| --- | --- | --- |
| Storage directory | Host passes a path | `noBackupFilesDir/bittery`. Android excludes this folder from every backup (V) |
| Secret storage | Rust stores, Kotlin seals | Core writes sealed bytes into its own SQLite file. Kotlin only encrypts and decrypts with the Keystore, which has no public NDK interface (A) |
| HTTP | Rust | `reqwest` with rustls, as Desktop. A Kotlin port would need a second HTTP and event-stream client, and a third in Swift |
| Certificates | Rust, small Kotlin part | `rustls-platform-verifier` uses the trust store of Android, including authorities the person installed (V, its source), which self-hosters need. It wants one JNI call `init(context)`, one R8 rule and its AAR in the version of `Cargo.lock` (V), which comes from the project's own Maven repository: allow only its group there and pin the checksum |
| Clock, timers, randomness | Rust | `std`, Tokio, `getrandom`. The boot clock is one `libc` call |
| Temporary files | Rust | Set SQLite `temp_store = MEMORY`; Android has no `/tmp` (A, step 4) |
| Network signal | Host | `ConnectivityManager` default-network callback → `networkAvailable`. It only shortens Core's retry delay |
| Foreground signal | Host | `ProcessLifecycleOwner` → `foreground`, `background`. In the background Core ends the event stream and finishes the running request. There is no background Sync in this version |
| Activity | Host | `Activity.onUserInteraction` → existing `recordActivity`, at most every 10 s |

## 3. Security

- **Storage key.** One AES-256-GCM key in the Keystore, not exportable. It seals the values Core marks as secret: Device key, Quick unlock
  material (with the Secret Key), Session. `setUnlockedDeviceRequired(true)` only from Android 15, because the documentation lists bugs in 12
  to 14 (V). No StrongBox: slower, missing on many phones, and it needs a fallback path. If the key is lost, Core treats the secrets as
  missing and asks for Full sign-in.
- **Biometric key.** One AES-256-GCM key per Account with `setUserAuthenticationRequired(true)`, `setUserAuthenticationParameters(0,
  AUTH_BIOMETRIC_STRONG)` and `setInvalidatedByBiometricEnrollment(true)`. The prompt gets the cipher as `CryptoObject`, so the hardware
  refuses to decrypt without a match. The sealed content is Core's existing wrapped master unlock key; that format does not change. With
  biometrics off, no copy of the master unlock key is on the device. No PIN fallback in the prompt; its second button is "Use password".
- **Local unlock only.** Per ADR 0015 it never creates a Session. The 30-day Master password re-entry stays in Core.
- **Biometrics change.** A new fingerprint, or removing the screen lock, destroys the key (V). The next attempt returns `Invalidated`; Core
  deletes the sealed copy and turns the setting off. The unlock screen explains it, and after the next password unlock the app offers to turn
  it on again. A changed Master password takes the same path.
- **Screenshots and recent apps.** `FLAG_SECURE` on the only window, always, in release builds. Compose dialogs and sheets inherit it (A, step
  15). Debug builds leave it off so tests can take pictures.
- **Other apps on screen.** `setHideOverlayWindows(true)` from Android 12. `importantForAutofill = noExcludeDescendants` so another autofill
  service never sees Bittery's fields. From Android 14 the root view is marked accessibility data sensitive: only declared accessibility tools
  such as TalkBack can read it (V; for Compose content A, step 17).
- **Text fields.** Password and Secret Key use a plain `TextFieldState` in the ViewModel, never `rememberTextFieldState` or
  `rememberSaveable`: those write the text into the saved instance state (V). They are cleared after each attempt.
- **Clipboard.** Passwords, codes, card and identity numbers carry `ClipDescription.EXTRA_IS_SENSITIVE` and are cleared after 30 s, as on Web.
  The process may be frozen by then, so a coroutine is not enough; a `JobService` with `setMinimumLatency(30 s)` does it. Writing the
  clipboard in the background is allowed (V, AOSP source), reading is not (A), so the job clears without comparing. It can remove something
  copied in between; that is the better mistake.
- **Backup and transfer.** `allowBackup="false"` alone does not stop device-to-device transfer on some phones (V), so `dataExtractionRules`
  and `fullBackupContent` also exclude everything. On a new phone the person signs in again.
- **Process death.** Keys exist only in memory, so the app starts locked. The saved state holds the back stack with Item and Vault IDs only.
  After unlocking, the same screen returns.
- **Lock in the background.** The deadline keeps running. On `background` the app schedules the same `JobService` for the timeout; the job
  sends `wake` and Core decides. The job never opens Core: a new process holds no keys. On `foreground` a plain cover hides the content until
  Core has answered. If Android delays the job (Doze), keys stay in frozen memory a little longer, but are never shown again.
- **Root, debug, logging.** No root detection: it is easy to bypass and locks out honest people. The debug build has its own application ID,
  `.debug`, so its data stays apart. No `Log` calls outside debug builds, no JSON in logs or exceptions, no crash or analytics SDK.
- **Network.** Core decides about plain HTTP through `insecureTransportConfirmed` (V). Android's network security config does not cover Rust
  sockets, but `usesCleartextTraffic="false"` stays on for everything else.
- **Local network.** Apps targeting Android 17 need `ACCESS_LOCAL_NETWORK` for a Server on the home network, also from native code, and get a
  timeout without it (V). Before connecting, Kotlin resolves the host; if the address is private or `.local` and the permission is missing, a
  dialog explains it and asks.
- **Components.** Only `MainActivity` is exported. No deep links: any app can claim a scheme, and the setup code carries the Secret Key.
  Permissions: `INTERNET`, `ACCESS_NETWORK_STATE`, `USE_BIOMETRIC`, `HIDE_OVERLAY_WINDOWS`, `ACCESS_LOCAL_NETWORK`, and `CAMERA` from step 18.
  CI compares the exported components of the merged manifest with a fixed list.
- **Favicons.** None yet: a second HTTP client with a disk cache would list every site a person uses.

## 4. Structure

```
apps/android/                    Gradle root: settings, gradle/libs.versions.toml, wrapper, verification-metadata.xml
  app/src/main/kotlin/com/bittery/mobile/
    BitteryApp, MainActivity, AppGraph
    core/ CoreClient, NativeCoreClient, AndroidDeviceKeys, BiometricGate, HostSignals
    platform/ SecretClipboard, HousekeepingJob, LocalNetwork
    ui/ theme components root signin unlock items item vaults accounts settings
```

- **One module, `:app`.** Autofill will live in it too, because it must share the process and Core.
- **State.** One ViewModel per screen with one `StateFlow` of a sealed state. Two values belong to the UI and sit in `SharedPreferences`: the
  active Account ID and "biometrics already offered".
- **Dependencies.** `AppGraph` is a plain class with `core`, `clipboard` and `biometricGate`; ViewModels get them through `viewModelFactory`.
  Three objects do not justify Hilt. `BiometricGate` uses `registerForAuthenticationResult`, which works with a plain `ComponentActivity` (V).
- **Navigation.** Navigation 3: the back stack is a list the app owns, and list and detail side by side on tablets comes from its adaptive
  artifact. The root decides first, from `runtimeStatus`: `Loading → StorageError → SignIn (no Account) → Unlock (active Account locked) →
  Main`. Unlock is a gate, not a destination, so the back stack survives it. Sign out and Remove clear it.
- **Versions**, newest stable on Google Maven, Maven Central, crates.io and gradle.org on 2026-12-23 (V):

| Tool | Version | Library | Version |
| --- | --- | --- | --- |
| Android Gradle Plugin | 9.5.3 | Compose BOM | 2026.12.00 (UI 1.13.1, Material 3 1.5.0) |
| Gradle / JDK | 9.9.4 / 17 | activity-compose / lifecycle | 1.13.1 / 2.11.1 |
| Kotlin, with Compose and serialization plugin | 2.5.0 | navigation3 / adaptive-navigation3 | 1.2.2 / 1.3.0 |
| NDK / cargo-ndk | 28.2.13676358 / 4.1.2 | biometric / jna (aar) | 1.4.0 / 5.19.1 |
| UniFFI | 0.31.2 | serialization-json / coroutines | 1.13.0 / 1.11.0 |

- AGP 9 compiles Kotlin itself; only the Compose and serialization plugins are applied, and Gradle then uses their Kotlin version (V). NDK
  28.2 is the one the old app was built with.
- **SDK levels.** `minSdk 30` (Android 11): `setUserAuthenticationParameters` starts there (V), which keeps version checks few. `compileSdk
  37`, `targetSdk 37`: Play demands 36 today (V) and 37 next summer (A), so starting at 37 saves one migration for the price of the local
  network dialog.
- **Rust build.** A Gradle task runs `cargo ndk -t arm64-v8a -t x86_64 --platform 30 build --profile mobile` and then the UniFFI generator;
  both outputs land in `build/` through `addGeneratedSourceDirectory` (V) and are not committed. 32-bit ARM is left out; one more `-t` adds
  it. The profile `mobile` inherits `release` with `opt-level = 3`: today's release profile is tuned for small WebAssembly (`"z"`), and
  600,000 PBKDF2 rounds need speed.
- **16 KB pages.** Bring back the two linker flags for Android in `.cargo/config.toml` and `scripts/check-android-page-size.mjs` from the tag
  `tauri-mobile-final`. JNA 5.19.1 is already aligned (V, ELF headers).
- **R8** is on for release, with keep rules for JNA, the UniFFI package and `org.rustls.platformverifier`.
- **Shared resources.** One script, `scripts/generate-mobile-resources.mjs`, called by one Gradle task, writes to `build/`:
  - `values/strings.xml` and `values-de/strings.xml` from `packages/i18n/messages`. All 2,206 keys work as resource names (V). `{name}`
    becomes `%1$s` in the order of the English text; R8 removes unused texts. New texts start with `mobile_` and go into both files. Plurals
    use the `_single` and `_plural` keys.
  - `Tokens.kt` from `packages/ui/src/tokens.css` (`:root` and `.dark`, OKLCH converted to sRGB) and the 17 tile gradients from
    `packages/ui/src/lib/favicon-luminance.ts`.
  - Vector drawables for a list of Lucide names, from the icon data in `lucide-react`.
- **Theme.** No dynamic colour, because the elevation ladder is the brand. Mapping: `background` → surface, `sidebar` → surfaceContainerLow,
  `card` → surfaceContainer, `popover` → surfaceContainerHigh, `overlay` → surfaceContainerHighest, `border` → outlineVariant. System font:
  Inter is only here as WOFF2, which Android cannot load, and the system font follows the person's settings. Shapes 6, 8, 10 and 14 dp.
- **Contrast**, computed from the tokens (V): white on dark `primary` is 2.7:1, too low. Filled buttons in dark mode use `primary` with
  `background` as text (7.2:1), in light mode `primary-deep` with `primary-foreground` (6.3:1).

## 5. Screens

Common rules: rows at least 56 dp high, touch targets 48 dp, 16 dp side margin. Text in `sp`; at 200 % rows grow and labels wrap, nothing is
cut. Purple only on primary actions, focus and selection. Icons that act have a label, others are hidden from TalkBack. A thin banner under
the app bar shows `offline` or `signInAgain`; it never blocks reading.

```
 1 Sign in                     2 Unlock                      3 Items
┌───────────────────────────┐ ┌───────────────────────────┐ ┌───────────────────────────┐
│ [logo]                    │ │ (AM) Anna Muster       ▾  │ │ [(Q) Search items...](AM) │
│ Sign in to your account   │ │      anna@example.com     │ │ (All)(Logins)(Cards)(N →  │
│                           │ │                           │ │ Offline · synced 10:42    │
│ Server   [______________] │ │       [vault icon]        │ │ FAVORITES                 │
│ Email    [______________] │ │       Welcome back        │ │ [G] GitHub              ★ │
│ Secret Key [A3-_________] │ │                           │ │     anna@example.com      │
│ Password [___________(o)] │ │ Password [___________(o)] │ │ ALL ITEMS                 │
│                           │ │ [        Unlock         ] │ │ [B] Bank                  │
│ [        Sign in        ] │ │            or             │ │ [R] Router      Not saved │
│ Setting up this device?   │ │ [(#) Unlock w. biometric] │ │ [Items][Vaults][Settings] │
└───────────────────────────┘ └───────────────────────────┘ └───────────────────────────┘
 4 Item detail                 5 Vaults                      6 Account sheet / Settings
┌───────────────────────────┐ ┌───────────────────────────┐ ┌───────────────────────────┐
│ ←                       ⋮ │ │ Vaults               (AM) │ │ ACCOUNTS                  │
│ [G] GitHub              ★ │ │ ┌───────────────────────┐ │ │ (AM) anna@example.com   ✓ │
│     Personal              │ │ │ [k] Personal      42 >│ │ │ (WK) am@work.ex.   Locked │
│ ┌───────────────────────┐ │ │ │ [b] Work  Shared  17 >│ │ │ + Add Account             │
│ │ Username              │ │ │ └───────────────────────┘ │ ├───────────────────────────┤
│ │ anna@example.com  [⧉] │ │ │ ┌───────────────────────┐ │ │ Auto-lock      10 minutes │
│ │ Password              │ │ │ │ (T) Trash          3 >│ │ │ Biometric unlock     [on] │
│ │ ••••••••••    [o] [⧉] │ │ │ └───────────────────────┘ │ │ Lock now                  │
│ │ One-time password     │ │ │                           │ │ Sign out                  │
│ │ 482 913  (17 s)   [⧉] │ │ │                           │ │ Remove Account            │
│ └───────────────────────┘ │ │ [Items][Vaults][Settings] │ │ Version 1.0               │
└───────────────────────────┘ └───────────────────────────┘ └───────────────────────────┘
```

- **1 Sign in.** The address of the Server comes first. The app suggests none and remembers the last one. A remote `http://` address shows the existing warning
  with a switch. "Setting up this device?" opens the camera scanner (step 18); Web and Desktop already show that QR code. States: idle;
  working (fields locked, button shows progress, Back cancels); error under the form (wrong details, unreachable, Account already on this
  device). Success opens Items; if biometrics are `Ready`, a sheet offers them once.
- **2 Unlock.** Starts the biometric prompt by itself once per visit when it is enabled, not after a cancel. The Account name opens the
  Account sheet; only the shown Account is unlocked. States: idle; working; wrong password; password required (30 days); biometrics changed;
  **offline**: password unlock needs the Server (CONTEXT.md, Quick unlock), so the screen says "You are offline. Unlock with biometrics, or
  connect." See question 1. Without Quick unlock material it becomes Sign in with the email filled in.
- **3 Items.** All Vaults of the active Account, favourites first, then by title with `java.text.Collator`. The query goes to Core 150 ms
  after typing stops; category chips filter in Kotlin. Tiles use the name-hashed gradients of DESIGN.md with the first letter. States: loading
  (skeleton rows during the first Sync); empty ("No items yet. Add them on the web or desktop."); no result ("No matching items", clear
  button); offline before the first Sync ("Connect to load your Vaults", retry); offline with data (banner); locked (the gate replaces the
  screen); an Item that cannot be opened (row with that text, no detail). **"Not saved"** is drawn from `status`, but cannot occur before
  editing exists.
- **4 Item detail.** One composable with a field list; five small functions turn the five categories into fields: login, secure note, credit
  card, identity, authenticator, each followed by custom fields, notes, tags. A tap on a row copies it. Secret fields start hidden and hide
  again when the screen leaves the foreground. Hidden: password, card number, CVV, SSN, passport and licence number, password-type custom
  fields. The code asks Core again when `validUntilMs` has passed. Files and passkeys show their names with "Open on the web or desktop".
  Links open only for `https` and `http`. States: loading; ready; missing ("This Item is no longer available", back); locked (gate); "Not
  saved" (banner).
- **5 Vaults.** A Vault opens the Items list limited to it, with its name as title. Trash is a read-only list. A Vault hidden by Travel mode
  is simply absent, because Core does not send it. States as for Items; empty: "No Vaults yet".
- **6 Account sheet and Settings.** The sheet opens from the avatar everywhere; choosing a locked Account leads to Unlock. Settings covers the
  active Account and holds only what this version needs. Auto-lock offers the times Web offers, including Never. Turning biometrics on prompts
  once. Sign out and Remove ask first and say what stays: after Sign out the Account remains and needs Full sign-in; Remove deletes everything
  of it here and nothing on the Server. Both work offline. If Core reports `incomplete`, a dialog says "Some data is still on this device"
  with "Try again" and never claims success.
- **7 Storage error.** Full screen: "Bittery could not open your saved data", Retry, and "Reset local data" with a confirmation that names
  every Account losing unsent changes. The Secret Key and Quick unlock stay.
- **Tablets:** a navigation rail from 600 dp, list and detail side by side from 840 dp. **Dark mode** follows the system. Motion 100 to 150
  ms, none when animations are off.
- **TalkBack:** a row reads as one element ("GitHub, anna@example.com, Login, favourite"). Hidden values read "Password, hidden", with "Show"
  and "Copy" as actions. Codes are read digit by digit and the countdown is silent. Errors and "Copied" are live regions. Section labels are
  headings.

## 6. Tests

| Test | Runs on | Proves |
| --- | --- | --- |
| Contract check `--check`, resource script test (escaping, argument order, colours) | Node, every PR | Generated files fit the repository |
| Core tests for C1 to C10 with the existing harness | Rust, every PR | Behaviour, including: no plaintext published after Lock |
| `RealCoreTest`: JNA on the desktop JVM loads the crate built for the host (A, step 4), in-memory `DeviceKeys`, real Server with Postgres. Sign in, list, search, code, cancel, lock, restart, Remove | JVM, every PR | The real binding, JSON, threads and freeing, without a device |
| ViewModel tests with `FakeCore`: root gate, unlock failures, value reset after Lock | JVM, every PR | The decisions Kotlin makes |
| Manifest list, page-size script, `lintRelease`, release build with R8 | CI, every PR | Packaging and exported components |
| `DeviceKeysTest`: seal, open, restart, lost key | Emulator | The real Keystore |
| `SmokeTest`: sign in, open Item, copy, leave, return, unlock, airplane mode, Sign out, against the real Server | Emulator, Android 11 and 17 | The product works, release-like build with R8 |

The Server for both kinds starts through `apps/web/tests/e2e-launch.mjs`; the emulator reaches it through `adb reverse`, so it counts as
loopback. The tests create their Account (sign-up in Core, ticket 116) and Items through Core requests. Emulator tests run on pull requests
that touch `apps/android` or the native crate, and nightly. By hand before a release, on two real phones: fingerprint, a newly added
fingerprint, recent-apps picture, clipboard clearing with the app in the background, Auto-lock over ten minutes in the pocket. No screenshot
tests and no tests of single composables.

## 7. Order of work

Each step is at most one day for one developer. Steps 1 to 3 need nothing from Core. Screens (5, 6, 8 to 10, 14, 16) can be built against
`FakeCore`; their real check, and all other steps, need ticket 124 up to its step 11 and the additions named.

| # | Step | Visible result | Check |
| --- | --- | --- | --- |
| 1 | Gradle project, resource script, theme, icon | Empty app in German and English, light and dark | `assembleDebug`, script test |
| 2 | Kotlin output of the contract script, `CoreClient`, `FakeCore` | App shows a fake Account | Decode samples written by Rust |
| 3 | Root gate, navigation, bars, banner | All states can be clicked through | ViewModel test |
| 4 | Native crate, `cargo ndk`, `DeviceKeys` storage half, certificate setup | Debug button signs in to a local Server and survives a restart | `RealCoreTest`, `DeviceKeysTest`, page-size script |
| 5 | Sign-in screen, error texts, plain HTTP, local network dialog | Sign in by hand | Wrong password, no network, LAN Server |
| 6 | Unlock screen, Lock now, process death | Kill the app, unlock, same screen returns | ViewModel test, `adb shell am kill` |
| 7 | Core: C2, C3, C5, C8 | Debug screen lists real Items | Rust tests |
| 8 | Items screen with all states | Browse offline | Airplane mode |
| 9 | Search, chips, Vaults, Trash | Find an Item by a word in its note | `RealCoreTest` |
| 10 | Item detail for five categories | Every field of the test Items | Compare with Web |
| 11 | C4, one-time codes, clipboard and its job | Code matches Web; clipboard empties in the background | Emulator |
| 12 | C1 and C9 in Core, biometric half of `DeviceKeys` | Debug button seals and opens with a finger | Rust tests with an in-memory port |
| 13 | Biometric offer, unlock, changed biometrics | Unlock with a finger, also offline | Emulator finger, one phone |
| 14 | Account sheet, second Account, Sign out, Remove, storage error | Two Accounts side by side | `RealCoreTest`: no rows and keys left |
| 15 | C6, C7, lock job, cover, window flags, backup rules, manifest list | Locks in the pocket, black recent-apps picture | Phone, CI |
| 16 | Settings | Auto-lock and biometrics can be changed | ViewModel test |
| 17 | Accessibility and tablets | Full round with TalkBack at 200 % text | Accessibility Scanner |
| 18 | C10, setup code scanner: CameraX 1.7.0 and ZXing core 3.6.0, no Google service | Scan the code from Web, type only the password | Two phones |
| 19 | `SmokeTest` and Android jobs in CI, `cargo deny`, Dependabot for Gradle | Green pull request | CI |
| 20 | Signing, version from `scripts/sync-version.mjs`, release workflow | Installable release | Install over the previous one |

**What later versions need from this one.** Editing adds Operations, so `status`, the "Not saved" banner and Core's answers are already in the
screens; it needs forms and "Save as new Item / Discard". Attachments pass an open file descriptor with the request and take files from the
system picker, never through a cache directory. Sharing and settings are more requests. Autofill and passkeys run in the same process and
Core; `BiometricGate` therefore takes the Activity it is given instead of `MainActivity`, and Core stays locked until an unlock there. Before
offering anything they must verify the calling app: package and signing certificate for browsers, Digital Asset Links for apps, and the origin
for passkeys. Domain matching belongs in Core with the vectors of the Extension.

## 8. Questions for the maintainer

| # | Question | Default until answered |
| --- | --- | --- |
| 1 | May the password open local data while the Server cannot be reached? Today only biometrics can, so without them a person on a plane is locked out after a restart. It needs no new key or format (password, stored Secret Key, email and KDF profile give the master unlock key without the Server (V), and the stored private key proves it), but ADR 0015 and CONTEXT.md must change. A password changed elsewhere would still open the old local data | Follow ADR 0015. **I recommend yes**; only Core and one text change |
| 2 | Application ID, signing owner and place of publishing? The first two can never change afterwards | `com.bittery.mobile`, as the old app. Play internal test first, and the same signed APK on the GitHub release for people without Google |
| 3 | Answered 2026-12-23: which address does the app suggest for the Server? None. There is no hosted one ([ADR 0016](../../docs/adr/0016-bittery-is-only-self-hosted.md)) | Ask for the address first and remember it, as Desktop does |
| 4 | Android 11 as the minimum? Android 12 and later alone are about 78 % of devices (third-party report of Google's October 2026 numbers) | Yes |
| 5 | Dark text on purple buttons in dark mode, unlike DESIGN.md | Yes, for contrast; amend DESIGN.md |
| 6 | Should people be able to allow screenshots? | No |

**Not verified:** nothing was built. That `aws-lc-rs` compiles with this NDK (step 4), the delay of the housekeeping job on real phones (steps
11, 15), `JobService` without `exported` (step 11), and Navigation 3 keeping its state behind the gate (step 3).
