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
  Bittery/                   the app, with one folder for each area
  BitteryAutoFill/           the AutoFill extension: what iOS asks, and its one page
  Shared/                    in both: Core/ Platform/ Theme/ Components/, the unlock and the choice of a login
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
- What somebody is writing goes to Core a second after the last letter, and at once when they leave the app. Core keeps it sealed
  and only in memory (`KeepDraft`), so the form is open again after a Lock. Chosen files are not part of it, and the form says so.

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

A process of its own that lives for one answer: a password, a one-time code or a passkey. What was proved so far stands at the
end.

**Who holds what, and how long**

| | App | Extension |
| --- | --- | --- |
| Session and keys | In the memory of its Core until a Lock | In the memory of a Core of its own, from the prompt to the answer. Then `shutdown`, and iOS ends the process |
| What it gets from the other one | Nothing | Nothing. Neither a key nor "it is unlocked" |
| Network | Sync | Only the question that Core asks at every unlock: is this Device still signed in, and is Travel mode on. No Sync |

- **It always begins locked** and asks for Face ID, Touch ID or the master password for each answer, also if the app beside it is
  open. iOS first asks for an answer without showing anything. The extension always says that it needs the person.
- **A Lock in the app** therefore has nothing to carry over. The extension has no open Session that could outlive it.
- **While it is locked** its page shows the avatar and the prompt, as the app does. Not how many logins fit, and no names.
- **The app does not have to run.** Both open the same databases in the folder of the App Group. Core has a lease for that:
  shared for everybody who works, alone for a reset. The app lets go of it in the background (`sleep`), because iOS ends a
  sleeping app that holds a lock on a shared file. The extension lets go before it answers.
- **Something new**, a passkey or an address that now belongs to a login, is written like every other change and waits to be
  sent. The website gets its answer once it is stored. The app sends it when it is next opened.
- **Signed out elsewhere** or Travel mode turned on: the question at the unlock finds out, and nothing is filled in. Without a
  connection the last known answer counts, as in the app.

**One device at the Server.** Both have the same device ID and the same stored Session. In the app the master password signs in
again as long as there is a connection, and the Server then ends the Session before it. The extension must not do that. Its Core is
opened as one that only answers (`only_answers`), with these differences, which are Core's and not the host's:

- The master password is checked on the Device, against the private key that is stored there, as without a connection. Face ID
  works like that already. Then Core asks the Server with the stored Session about Travel mode.
- It makes no Session, renews none and ends none, so nothing of it is left at the Server. No worker runs, so there is no Sync.
- If the Server refuses the stored Session, nothing is filled in, and the page leads to the app. Somebody signs in there.

**Wrong passwords.** Five in a row bring a pause of 30 seconds. The count and the end of the pause are in the shared database, for
each Account. Core writes them before it looks at the password, so they count for both processes and after a new start. A clock that is set back does not make the pause longer than 30 seconds.

**Without Face ID in Bittery** every single answer needs the master password. The page says so below the field, with a switch that
is off. Whoever turns it on and then types the right password has Face ID from the next time on.

**What lies in the shared folder.** The same three databases as today, excluded from backups and with file protection
`complete`. Titles, user names, addresses of logins and everything secret are encrypted. Readable are the Accounts with their
Server, the names of Vaults and of the people in them with their emails, the kind of each Item, IDs and times. The extension adds nothing to it. The key of the Device and the biometric keys move
into a Keychain group that only these two targets have, with the same protection as now.

**What iOS gets for its suggestions.** `ASCredentialIdentityStore` belongs to iOS and shows its entries above the keyboard, also
while Bittery is locked. It takes the website, the user name and an ID, and for a passkey its credential ID and user handle, which
the website has got, too. Core names them (`ReadLoginSuggestions`), all addresses of a login and nothing of a Vault that stays at
home.

- Bittery asks on the page that turns AutoFill on, with both answers side by side and none of them chosen: "Show suggestions above
  the keyboard" and "Only open Bittery's list". Beside the first one stands what it means: "iOS then knows on which websites you
  have a login and with which user name, and shows it without Face ID." Later the settings have it.
- Never a password, a code, a title, a note or the name of a Vault. The ID means nothing outside of Bittery.
- Both processes write it, each one change after the other and always the whole list. The app does so while an Account is open,
  and the extension after each unlock.
- It is emptied with Sign out, Remove and when it is turned off, also on the page of the extension. If Travel mode begins while
  the Account is locked, all of its entries go, because nobody can say then which of them belong to a Vault that has gone. The
  next unlock brings back what travels. A Lock leaves them: otherwise there would be none whenever somebody needs them.
- iOS does not say what it has: asked for its list, it answers that there is none. So Bittery keeps the same list itself, sealed
  with the key of the Device in the folder of the databases, and needs it when there are several Accounts.
- What happened on another Device reaches the list when the app or the extension runs again, and not before.

**What Core decides.** `FindLogins` and `FillIn` with the address that iOS names, never with something from the app that asks.
iOS answers for an app only with the websites that this app has proved to be its own. For an app without one the person looks for
the login and sees both names, as with a foreign page in the browser. If iOS did name a website, a second question follows: whether
the login gets this address, and for how many other people that counts. For an app without a website nothing is remembered.

**A page inside of something else.** For a field in a frame Safari names the address of the frame and not that of the page around it.
If iOS names a page, only that counts, and not the websites of the app that shows it.

**What speaks against a login comes first**, also for one that was chosen above the keyboard: that the page has no encryption and
the login was saved with it, or that nothing fits and the address looks like a saved one. Addresses are shown as they are written
(`xn--…`), because letters of another alphabet can look like the usual ones. A question that takes the place of another hears no
yes for half a second.

**How long it stays open.** The master password that somebody types here counts for the period of Face ID as in the app. A list
that stays open closes after the same time as the app and offers to unlock again.

**At home** nobody owns a name, and each port can be another service. Core compares the whole name and the port there. For a
suggestion iOS leaves out the port. So Core names no suggestion for such an address, every choice needs a question that shows
both addresses, and no login keeps an address without its port.

**Pictures.** A few bytes can describe a picture that fills the memory. The app and the extension read its measures first, take
none above 2048 pixels and draw it with 256 at most.

**Passkeys.** iOS hands over a finished hash of the client data, so Core signs what it did not write. It needs a shape only for
`mobile`:

| | iOS gives | Core answers |
| --- | --- | --- |
| Create | RP ID, user name, user handle, hash of 32 bytes, algorithms, excluded credential IDs, whether the person must be verified. No name of the website and no display name | Credential ID, attestation object with `none` |
| Use | RP ID, hash, allowed credential IDs or the one that was chosen, whether the person must be verified. No algorithms | Credential ID, user handle, authenticator data, signature |

- **Algorithm:** ES256 alone, as today. If the list for a new passkey is without it, Core refuses.
- **What the page shows** is the RP ID, which iOS has checked, and never a name that the website gives itself.
- **RP ID:** only from iOS, which has checked it for the app or lets a browser vouch for it. There is no origin, and nothing says
  who asks. Core takes the RP ID as iOS has checked it, and does not look for public suffixes once more.
- **The person is verified** each time, because each answer needs a prompt. Core notes the moment of the unlock in this process. For
  one minute it is good for one passkey answer, and then no more. A host cannot say it.
- **Excluded:** a passkey that is here already needs an answer of its own, because iOS has a code for it.
- Not for now: signing in large blobs or PRF, and passkeys that iOS wants to create without asking (they would change an Item without
  the person).

**What was proved, and what was not**

| | On a simulator (iOS 26.5 and 18.6) | On an iPhone |
| --- | --- | --- |
| App Group and Keychain group without a team in the repository | Yes | Needs a team |
| Memory | 38 MB while locked, at most 49 MB while the key comes out of the master password, and 44 MB with a list of 1,386 Items (debug build) | Open |
| The app shows after `wake` what the extension wrote, and sends it | Yes | Open |
| The extension writes while the app sleeps, and iOS ends neither | Yes | Open |
| Passkeys that iOS does not know from its suggestions | It says that there are none, and offers Bittery one step further | Open |
| The master password reaches no keyboard of another app | A simulator has none | Open |
| The log of the system has no name, website, code or password from the extension | Yes | Open |
| Where the suggestions lie | In the folder that iOS keeps for the app, readable for whoever reads that folder | Whether a backup has them, and iCloud |

If a backup or iCloud has the suggestions, the question to the person has to say it, too.

## 6. Tests

| Test | Proves |
| --- | --- |
| Contract check, resource script (Node) | Generated files fit the repository |
| Models with `FakeCore` (Swift Testing) | The decisions Swift makes |
| `RealCoreTests` with a real Server, on a simulator | The real binding, JSON, threads and freeing |
| `DeviceKeysTests`, on a simulator | The Keychain |
| `SmokeTests` against the real Server, on a simulator (`apps/ios/smoke-test.sh`) | The product works, as it is published |

By hand on a real iPhone, because a simulator has no Secure Enclave with a real finger or face: Face ID, a newly added face,
file protection while the phone is locked, the picture in the app switcher, the clipboard after 30 seconds, the camera, Auto-lock
in the pocket, AutoFill and passkeys in Safari and in other apps, and everything that is open in the table above.

## 7. Decided

The bundle ID is `com.bittery.mobile`, as on Android, and `com.bittery.mobile.debug` for a debug build beside it. The project
names no team; whoever signs supplies it from outside.
