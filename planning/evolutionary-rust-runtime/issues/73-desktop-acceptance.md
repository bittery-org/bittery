# 73 — Desktop acceptance

Status: ready-for-agent
Blocked by: none

Run the main paths in the packaged macOS app and in Linux (OrbStack VM): all Item categories,
attachments, sharing, Travel, several Accounts, lock and unlock with biometrics, removal. Windows follows under 126.

Background: `../desktop-extension/desktop-acceptance.md`; rows 3, 4 and 11 no longer apply.

## What needs a person at a Mac

Everything else was tried in the packaged app with 66. These need a finger, a lid or a dialog of the system.

1. **Touch ID on.** Settings, "This device", switch on "Unlock with Touch ID". A second line appears that asks after how
   many days the master password is wanted again.
2. **Unlock with a finger.** Lock Bittery. The button in the field says "Touch ID". Click it: the dialog of macOS says that
   Bittery wants to open your items. A finger opens the app.
3. **Finger away.** Lock, click "Touch ID", cancel the dialog: the page stays as it was. Then use a wrong finger until macOS
   gives up: the page asks for the master password, and that works.
4. **Two Accounts.** Add a second one in the menu of the person and switch Touch ID on for only one of them. Lock and use the
   finger: Bittery opens the one and says which one is still locked. The menu shows a lock at that one.
5. **Sleep.** Open an Item with the password shown, and close the lid for a few seconds. After the return the Item may only
   show once you are back in your Mac. With "Lock automatically" at 5 minutes and the lid closed for longer, the lock page
   comes at once and the Item is never seen.
6. **Locked screen.** The same with Control, Command and Q.
7. **Save a file.** Settings, "Export": the dialog asks where the file goes. Cancel: nothing is said to be saved. Save over an
   existing file: macOS asks, and afterwards the new content is there.
8. **Choose a file.** Add a file to an Item, save, and download it again. Both files are the same.
9. **Camera.** Sign in on this Mac as if it were new and choose "Scan the code": macOS asks for the camera once.
10. **Links.** The website of an Item opens in the browser and never in the window of Bittery.
11. **The window.** The top of every page moves it, two clicks make it large, and the three buttons stand beside the name in
    the header. In full screen, too, nothing lies on top of each other.

## Copying

[151](151-clipboard.md) needs a real machine for three systems. Windows: Win+V does not show a copied password,
and it is gone after 30 seconds and after quitting, while a text from another app stays. KDE: Klipper does not show it.
GNOME on Wayland: quit Bittery while another app has the focus, and paste. GNOME may bring its own copy back there.
