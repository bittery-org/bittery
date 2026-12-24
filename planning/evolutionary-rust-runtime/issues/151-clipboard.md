# 151 — A copied password does not stay

Status: ready-for-agent
Blocked by: none for Desktop, 74 for the Extension
Desktop: done, tried on macOS; Windows and Linux still need a real machine. `copy_to_clipboard` takes the text and
whether it is secret. The shared pages copy through `navigator.clipboard`, which does not say it, so on Desktop
everything they copy counts as secret until 66 calls `copyToClipboard` with what the page knows.

After 30 seconds a copied secret is gone. In a browser this works only as soon as the page may write again, which
`packages/ui` already does. Desktop and the Extension can do better, and the systems keep histories that a password must
not land in.

**Desktop**, one command in the Tauri process:

- macOS: marks the value as `org.nspasteboard.ConcealedType` and keeps it on this Mac (`currentHostOnly`), so it does not
  travel to the phone.
- Windows: adds `ExcludeClipboardContentFromMonitorProcessing`, which keeps it out of the history and the cloud.
- Linux: sets `x-kde-passwordManagerHint` to `secret`, which clipboard managers respect if they know it.
- It clears after 30 seconds and when the app quits, but only if nobody has copied something else since. The number of
  changes tells, so Bittery never reads the clipboard.

**Extension:** the offscreen document of 74 copies and clears with the reason `CLIPBOARD`, so it works after the small
window has closed. It cannot see whether something else was copied, so it clears in any case.

**The same everywhere:** passwords, codes, card numbers, PINs, keys and links are secret. User name, website, name and
expiry date are not and stay. A clear is one timer: a new copy starts it again. No setting for the time.

The browser version says "for 30 seconds" only where it can keep that. Otherwise it says that the value goes when the
person comes back to Bittery.

## Done when

A test on macOS copies, reads the marks, waits and finds the clipboard empty, and finds a text untouched that was copied
in between. A test in real Chrome copies from the small window, closes it and finds the clipboard empty.
