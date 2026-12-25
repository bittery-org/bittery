# Native iOS app: design

Background for [ticket 129](issues/129-ios-app.md). [android-design.md](android-design.md) holds for iOS as well: the native
interface, what Core decides, the security rules, the order of work. This page says only what is different, and why.

**In one paragraph.** One Xcode project in Swift 6 and SwiftUI, with one target for the app and one for the AutoFill
extension. No packages from others: camera, QR codes, Keychain and biometrics are all in the system. iOS 18 is the minimum.

## 1. Look

The same phone version of the new design. The behaviour is that of iOS:

- **An open Item grows out of its row** with the zoom transition of the system. So it follows the finger on the way back,
  which the card of the Web cannot do.
- **The frame is that of iOS**: the bar at the bottom with the search beside it, the bars at the top, sheets, menus and swiping
  back are the parts of the system. On iOS 26 they are Liquid Glass, on iOS 18 they look as there. What only the newer one can
  do is in `Components/Modern.swift` and nowhere else.
- **What stands in the frame is ours**: signs, letters, colours, rows, fields. It lies on solid ground and never on glass. The
  bars have a hard edge, so that nobody reads through them what was scrolled away, and above an open Item they are solid.
- **The cover in the app switcher and every page before unlocking stay solid**, whatever the system does around them.
- Targets are at least 44 pt high. Text follows Dynamic Type up to the accessibility sizes; the letters in an avatar and the
  words in the bars stop earlier, because they have a fixed place.
- The language is chosen in the settings of iOS, where every app has it. Bittery's own settings lead there.

## 2. Project

```
apps/ios/
  prepare.sh                 writes Generated/: Core, its bindings, texts, colours, signs, fonts
  Config/*.xcconfig          every build setting, with comments
  Bittery.xcodeproj          only targets and folders
  Bittery/                   the app: Core/ Platform/ Theme/ Components/ and one folder for each area
  BitteryTests/ BitteryUITests/
```

- **Readable in Git.** The project names folders, not files (Xcode 16), and its settings are in `.xcconfig` files. A new file
  changes nothing in it, so no project generator is needed.
- **`prepare.sh` runs before Xcode**, not as a build phase. Xcode looks for an XCFramework before the first phase starts, so a
  phase that makes one comes too late.
- **Core is a static library** in an XCFramework for the device and the simulator, Apple silicon only. A static library needs
  no signature of its own, and the linker leaves out what nobody calls.
- **Texts** become a String Catalog. Xcode makes a symbol for each of them, so a missing text or value is a compile error.
- **The protocol** is generated as Swift beside the Kotlin. Requests and projections are enums. Nothing printed or dumped shows
  a value.

## 3. State

- `CoreClient` is a protocol with `request` and `observe`; `NativeCoreClient` and `FakeCore` follow it. Models are
  `@MainActor @Observable`, one for each screen. JSON is read away from the main thread.
- The gate is decided from `runtimeStatus`, as on Android. The places behind it are IDs in memory. After the process ended the
  app starts at the list, so there is no saved state that could hold anything.

## 4. Security, where the means differ

| Need | iOS |
| --- | --- |
| Storage key | 32 random bytes in the Keychain, `WhenUnlockedThisDeviceOnly`, never synchronised. AES-256-GCM from CryptoKit |
| Biometric key | P-256 in the Secure Enclave for each Account, with `.privateKeyUsage` and `.biometryCurrentSet`. The public half seals without a prompt. There is no way around it with the code of the phone |
| Database | Excluded from backups, file protection `complete` |
| New installation | The Keychain outlives a deleted app. If the folder is not there, what is left in the Keychain goes first |
| Auto-lock in the background | iOS can stop the app soon after somebody left it, and then no clock runs in it. It locks when somebody comes back and before anything can be seen, and until then the keys stay in the memory of the stopped app |
| Files of an Item | A file that somebody looks at lies in a folder of its own, excluded from backups and with file protection `complete`. It is deleted when it is closed, with a Lock, and when the app starts. A PDF is shown from the memory, because Quick Look keeps a copy of it that the app cannot delete |
| Share links and invitations | The share sheet of iOS writes an address that it gets into the log of the system, and loads its page for a preview. It gets an object with words of its own instead (`SentLink`). Its copy button is off, because that copy would stay |
| Emergency Kit | The PDF exists in memory until somebody chooses where it goes. The app finds the kit in the keywords of a PDF and not in the picture of its code, because iOS logs what a code in a picture says |
| Text fields | No correction where Items are written, so the keyboard learns no words of them. No Writing Tools in the whole app. Fields with a secret look to iOS like one for a code, so nobody is asked to save it in Apple's password manager |
| App switcher | A window of its own above everything, also above sheets, as soon as the app is no longer active |
| Screenshots | iOS cannot forbid them. While the screen is recorded or mirrored, secrets stay hidden |
| Clipboard | `localOnly` with an expiration of 30 seconds. The system clears it, also when the app is gone |
| Keyboards | Keyboards of other apps are off in the whole app |
| Network | App Transport Security stays on. It does not reach the sockets of Rust, where Core decides about plain HTTP. A Server at home needs the permission for the local network |

## 5. AutoFill extension

The extension is a process of its own that lives for one answer. This is the plan; part 4 begins with a proof of it.

- **It never gets a key from the app.** It opens its own Core, which starts locked, and asks for Face ID, Touch ID or the master
  password each time. So nothing has to carry a lock from the app to it, and a lock of the app cannot be missed.
- **Both use one folder in the App Group.** Core already lets several processes use its databases, and SQLite orders their
  writes. What lies there is sealed or encrypted. The keys for it are in a Keychain group that only these two can read.
- **A sleeping app must not hold a lock on a shared file**, or iOS ends it. Core holds one for its whole life, to keep a reset
  away from others. It has to let go in the background and take it again on return, together with the signals C6 of Android.
  Until then the folder is in the app alone.
- **`ASCredentialIdentityStore`** gets addresses and user names only after the person turned that on, and loses them with
  Sign out, Remove, Travel mode and when it is turned off. Never a password, a code or a title.

## 6. Tests

| Test | Proves |
| --- | --- |
| Contract check, resource script (Node) | Generated files fit the repository |
| Models with `FakeCore` (Swift Testing) | The decisions Swift makes |
| `RealCoreTests` with a real Server, on a simulator | The real binding, JSON, threads and freeing |
| `DeviceKeysTests`, on a simulator | The Keychain |
| `SmokeTests` against the real Server, on a simulator | The product works |

By hand on a real iPhone, because a simulator has no Secure Enclave with a real finger or face: Face ID, a newly added face,
file protection while the phone is locked, the picture in the app switcher, the clipboard after 30 seconds, the camera, Auto-lock
in the pocket.

## 7. Decided

The bundle ID is `com.bittery.mobile`, as on Android, and `com.bittery.mobile.debug` for a debug build beside it. The project
names no team; whoever signs supplies it from outside.
