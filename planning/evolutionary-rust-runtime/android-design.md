# Native Android app: design

Background for [ticket 128](issues/128-android-app.md). The iOS app (129) follows on the same native crate, so everything
that is not a screen serves both.

**In one paragraph.** One Gradle module in Kotlin and Compose, and a second one with only the smoke test. All behaviour stays in the Rust Core, reached through
`request`, `observe` and `shutdown` with JSON. HTTP, SQLite, time and randomness run in Rust. Kotlin supplies what Rust
cannot do: the Android Keystore with its biometric prompt, a folder and a few signals.

## 1. Look

The phone version of the new design (`DESIGN.md`, `packages/app/src` at a phone's width): the same structure, words,
colours, sizes, distances and order, light and dark. The behaviour is Android's: system back with its preview, system
keyboard, text selection, haptics, edge to edge, sheets that follow the finger. No dynamic colour and no Material look;
Compose Foundation and Material parts lie underneath where they give behaviour for free.

- Targets are at least 48 dp high. Text is in `sp`; at 200 % rows grow and labels wrap, nothing is cut.
- TalkBack reads a row as one element with its actions. Hidden values read "Password, hidden". Codes are read digit by
  digit and the countdown is silent. Errors and "Copied" are live regions, headings are headings.
- Two columns on tablets, list and open Item side by side.
- No movement when animations are off.
- What makes no sense on a phone stays on the Web: importing from other managers and the administration.

## 2. Native interface

The crate `packages/client-runtime/crates/bittery-client-native` holds the native adapters (HTTP, storage, files) and the
life of the Runtime, and Desktop, Android and iOS share it. The UniFFI layer comes into it behind the feature `mobile`.

```rust
impl BitteryCore {                                  // one per process
    pub async fn open(config: CoreConfig, keys: Arc<dyn DeviceKeys>) -> Result<Arc<Self>, CoreError>;
    pub async fn request(&self, request_json: String) -> String;          // always a RuntimeOutcome
    pub fn observe(&self, observation_json: String, sink: Arc<dyn ProjectionSink>) -> Result<Arc<Observation>, CoreError>;
    pub async fn shutdown(&self) -> Result<(), CoreError>;
}
// Freeing an Observation ends it.
pub trait ProjectionSink {
    fn publish(&self, projection_json: String);
    fn retract(&self);                              // nothing of it may be shown any more: the Account locked
}
pub trait DeviceKeys {
    fn seal(&self, plain: Vec<u8>) -> Result<Vec<u8>, KeyError>;
    fn unseal(&self, sealed: Vec<u8>) -> Result<Vec<u8>, KeyError>;
    fn biometric_status(&self) -> BiometricStatus;
    fn seal_for_biometrics(&self, account_id: String, plain: Vec<u8>) -> Result<Vec<u8>, KeyError>;
    async fn unseal_with_biometrics(&self, account_id: String, sealed: Vec<u8>, prompt_message: String) -> Result<Vec<u8>, KeyError>;
    fn forget_biometrics(&self, account_id: String) -> Result<(), KeyError>;
}
```

- **Messages** are the existing Runtime protocol. Its generator also writes Kotlin (`Protocol.kt`, ADR 0012), limited to
  the requests and projections that a screen uses. Every `toString()` returns only the name of the class, so no secret
  reaches a crash report.
- **Errors.** `request` never throws for a failure of the Runtime. One exhaustive `when` turns a `RuntimeErrorCode` into a
  text; the `message` of Core is never shown.
- **Threads.** `publish` runs while Core holds a lock, so Kotlin only does `trySend` there. JSON is parsed on
  `Dispatchers.Default`.
- **Cancellation.** Cancelling the coroutine drops the Rust future, and a guard cancels the request. A Lock can close an
  open biometric prompt in the same way.
- **State.** Every projection is a full state or says what changed since the last one. ViewModels keep it only while somebody
  watches, and a Lock clears it.
- **Lifecycle.** The app opens Core when the first Activity starts and never shuts it down; the process ends instead.

**What Core still has to offer.** Web decides some of this in TypeScript today. It moves to Core in a form that Web can
switch to.

| # | Addition | Why |
| --- | --- | --- |
| C9 | Biometric unlock without a usable Session | ADR 0015 says so; today an expired Session asks for the password |

The list with its search (`itemList`, `itemPlaces`, `searchItems`), the open Item (`openItem`), one value to copy
(`readItemValue`), `findServer`, one-time codes, Auto-lock, the Emergency Kit, the generator, `findLogins` and passkeys are in
Core already. Coming back to the app is `recheckDevice` followed by `networkReturned`; only iOS also needs `sleep` and `wake`.

## 3. What the host supplies

| Need | Who | Decision |
| --- | --- | --- |
| Storage directory | Host | `noBackupFilesDir/bittery`, which Android leaves out of every backup |
| Secret storage | Rust stores, Kotlin seals | Sealed bytes lie in Core's own SQLite file |
| HTTP | Rust | `reqwest` with rustls, as Desktop |
| Certificates | Rust | `rustls-platform-verifier` with the trust store of Android, including authorities the person installed |
| Temporary files | Rust | SQLite `temp_store = MEMORY`; Android has no `/tmp` |
| Network and foreground | Host | `ConnectivityManager` and the one Activity |
| Activity | Host | `Activity.onUserInteraction` → `recordActivity`, at most every 10 s. A key on the screen is no such interaction, so the form of an Item reports it with each draft |
| Files | Host | Open file descriptors of the system picker, never a cache directory |

## 4. Security

- **Storage key.** One AES-256-GCM key in the Keystore, not exportable. It seals what Core marks as secret.
  `setUnlockedDeviceRequired(true)` only from Android 15, because the documentation lists bugs before. If the key is lost,
  Core asks for Full sign-in.
- **Biometric key.** One RSA key pair for each Account in the Keystore; on iOS a P-256 key in the Secure Enclave. Core seals
  its biometric copy again with every password unlock and with a new master password, when no prompt is open. So the public
  half seals without asking anybody. The private half has `setUserAuthenticationRequired(true)`, `AUTH_BIOMETRIC_STRONG` for
  every use and `setInvalidatedByBiometricEnrollment(true)`. The prompt gets the cipher as `CryptoObject`, so the hardware
  refuses to decrypt without a match. No PIN fallback; the second button is "Use password". After a new fingerprint Core
  deletes the sealed copy, and the app offers to turn it on again after the next password unlock.
- **Screenshots and recent apps.** `FLAG_SECURE` on every window, always, in release builds. Debug builds leave it off, so
  that tests can take pictures.
- **Other apps on screen.** `setHideOverlayWindows(true)` from Android 12. No other autofill service sees Bittery's fields.
  From Android 14 the root view is marked accessibility data sensitive.
- **Text fields** with secrets keep their text in the ViewModel, never in the saved instance state, and are cleared after
  each attempt.
- **Clipboard.** Secrets carry `EXTRA_IS_SENSITIVE` and go after 30 s. The process may be frozen by then, so a `JobService`
  does it.
- **Backup and transfer.** Off, and the rules exclude everything as well. On a new phone the person signs in again.
- **Process death.** Keys exist only in memory, so the app starts locked. The saved state holds only the back stack with
  IDs, and the same screen returns after unlocking.
- **A form and a Lock.** What somebody is writing goes to Core one second after they pause. Core keeps it sealed and in memory,
  and the form stands there again after the unlock, without its files. It ends with the process.
- **Lock in the background.** The time keeps running, and the same `JobService` wakes Core at its end. The job never opens
  Core. On return a plain cover hides the content until Core has answered.
  Android decides when a job really runs: a phone that lies still or saves energy may delay it for hours, and some makers
  drop it. The keys then stay in the memory of the frozen process for that long. Nobody gets to see anything, because Core
  locks first when somebody comes back, and if Android ends the process, the keys are gone with it.
- **Components.** Only `MainActivity` and the two system services of part 4 are exported. No deep links: any app can claim a
  scheme. CI compares the exported components of the merged manifest with a fixed list.
- **Network.** Core decides about plain HTTP. `usesCleartextTraffic="false"` stays on for everything else. Apps that target
  Android 17 need `ACCESS_LOCAL_NETWORK` for a Server at home; a dialog explains it before the system asks.
- **Debug and logging.** The debug build has its own application ID. No `Log` calls outside of it, no JSON in exceptions, no
  crash or analytics SDK.
- **Autofill and passkeys.** Core decides which login fits; the app proves who asks: package and signing certificate for
  browsers, Digital Asset Links for apps, the origin for passkeys. Nothing is offered while Core is locked.

## 5. Structure

```
apps/android/                    Gradle root: settings, gradle/libs.versions.toml, wrapper, verification-metadata.xml
  app/src/main/kotlin/com/bittery/mobile/
    core/ platform/ ui/{theme,components,...one folder for each area}
```

- **State.** One ViewModel for each screen with one `StateFlow` of a sealed state. `AppGraph` is a plain class; there is no
  dependency injection framework.
- **Navigation.** Navigation 3. The root decides first, from `runtimeStatus`: loading, broken storage, sign in, unlock, main.
  Unlock is a gate and not a destination, so the back stack survives it. Sign out and Remove clear it.
- **Generated, not copied.** `scripts/generate-mobile-resources.mjs` writes to `build/`: the texts from
  `packages/i18n/messages`, `Tokens.kt` from `packages/ui/src/tokens.css`, the fonts, and vector drawables from `lucide-react`.
  Texts that only the phones need start with `mobile_`.
- **Versions** are in `libs.versions.toml` with checksums in `verification-metadata.xml`. AGP compiles Kotlin itself.
  Android 11 is the minimum, `targetSdk` is 37.
- **Rust.** A Gradle task runs `cargo ndk` for `arm64-v8a` and `x86_64` with a profile `mobile` that is tuned for speed, and
  then the UniFFI generator. Both write to `build/`. Libraries are aligned for 16 KB pages, and a script checks it.
- **R8** is on for release, with rules for JNA, the UniFFI package and `org.rustls.platformverifier`.

## 6. Tests

| Test | Runs on | Proves |
| --- | --- | --- |
| Contract check, resource script | Node | Generated files fit the repository |
| Core tests for the additions | Rust | Behaviour, including: no plaintext after Lock |
| `RealCoreTest` with the crate built for the host, and with a real Server in `scripts/test-with-server.sh` | JVM | The real binding, JSON, threads and freeing, and a whole Account from its sign-up to its last trace |
| ViewModel tests with `FakeCore` | JVM | The decisions Kotlin makes |
| Manifest list, page sizes, folders of the computer that built it, Lint, release build | CI | What is in the published app, and what other apps can start |
| `DeviceKeysTest` | Emulator | The real Keystore |
| `SmokeTest` in the module `smoke`, against the real Server | Emulator, Android 11 and the newest | The published app works. The test has a process of its own, so R8 keeps nothing for it |

By hand before a release, on a real phone: fingerprint, a newly added fingerprint, the recent-apps picture, clipboard
clearing in the background, Auto-lock over ten minutes in the pocket. No screenshot tests and no tests of single
composables.

## 7. Order of work

1. **Foundation.** Gradle project, generated resources, theme; Kotlin protocol, `CoreClient`, `FakeCore`; root gate and
   navigation; the native crate with the storage half of `DeviceKeys`.
2. **Reading.** Address of the Server, sign-in with the Emergency Kit's code from the camera, unlock, all Items with search,
   filters and order, the open Item, one-time codes, copying, Trash, several Accounts, settings, Auto-lock, Sign out,
   Remove, broken storage.
3. **Writing.** New, edit, generator, attachments, moving, "Not saved", Vaults with members, share links, Security,
   invitations, Team, Emergency Kit, new credentials, Travel mode, devices, deleting the Account.
4. **Autofill and passkeys** as system services.
5. **Leaving the workshop.** Smoke test, signing without a key in the repository, version from `scripts/sync-version.mjs`, CI
   jobs that run only when `apps/android` or the native crate changed.

## 8. Decided

The master password opens the app without a connection. The application ID is `com.bittery.mobile`. The app suggests
no Server (ADR 0016). Android 11 is the minimum. Nobody can allow screenshots. Who signs and where it is published is open;
nothing in the repository depends on it.
