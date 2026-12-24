# 156 — The small window, the keys and the right mouse button

Status: ready-for-agent
Blocked by: 76, 151, 152, 154

What the Extension needs around filling in. Most of the window is the page itself and needs no ticket.

- **Come back where you were:** a page without the desktop app opens the window to unlock. Afterwards the window closes
  and the list stands at the same field. After a copy the window opens again at the same Item for 30 seconds, with the
  next value marked. Core forgets both on Lock.
- **⌘⇧L** (`Ctrl+Shift+L`) fills in the login used last here. If nothing fits, the page is similar to a saved one or
  has no encryption, it only opens the list. The browser lets people change the keys.
- **The right mouse button** offers in a field: fill in, only the user name, only the password, only the code, a strong
  password. It works where Bittery recognises nothing. With several logins it opens the list. Where no login fits it
  fills in nothing and leads to "another login" with both addresses. The browser does not tell an extension that its menu
  is about to open, so the menu has no names in it.
- **QR code of a page:** Bittery takes a picture of the visible page after a click, reads the code on the device and
  shows which login it goes to before it saves. It accepts only codes for one-time codes. The first code is filled in at
  once.
- **Passkeys** ([75](75-extension-passkeys.md)): using and making one is a card with the login it belongs to. "Another
  device" hands the same request to the browser. A request that a page makes without a click never opens the card.
  A new passkey always reports the counter 0. WebAuthn allows that, and Bitwarden does it too: several devices and people
  use one passkey, and a counter that falls behind looks like a copy to the website. This replaces the stored counter in
  75 and in the map once the maintainer agrees.
- **First start:** with the desktop app one click and Touch ID, and the Accounts come with the address of their Server.
  Without it: address, email and master password, Secret Key.
- **Made earlier:** the last three passwords of the generator, from the notes of [154](154-extension-saves.md).

**Left out:** settings that only repeat those of Bittery, and a menu that lists single logins by name.

## Done when

In real Chrome: unlock from a page and go on at the same field; copy user name, password and code with the window closed
in between; read a QR code; fill one field with the right mouse button; make a passkey and hand one to another device.
