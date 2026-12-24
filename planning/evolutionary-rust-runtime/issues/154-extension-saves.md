# 154 — The Extension saves what is new

Status: ready-for-agent
Blocked by: 76, 153

After signing in with something new, Bittery asks once and never insists. The question itself is there with 76: when to
ask, another password, the suggested Vault and waiting while it is locked. Still missing: the strong password, "never" and
undo.

- **A strong password** at a sign-up is safe before the page is sent: Core notes password, address and time on this
  device, sealed, the last 20 for 30 days. After a successful sign-up it becomes an Item by itself: "Saved in Private.
  Change". If the sign-up fails or is given up, no Item is left behind, and the small window still has the password.
- **When to ask:** after the form was sent and the page went on without the field for the password. Bittery cannot know
  for sure that the website accepted it. A user name typed on an earlier page of the same website counts.
- **Another password** for a login that exists: "Change?", with the old one in the Password history. If several logins
  fit, the person says which.
- **The Vault** is suggested by Core: where the logins of exactly this address are if that is one Vault, then the only
  Vault whose name is in the address, otherwise the private one. The card says who will see it. Nothing is saved in a
  shared Vault without this card.
- **Locked:** what was typed waits in memory for this tab, at most five minutes, and the button says "Unlock and save".
  It goes with the tab, on "Not now" and after the time.
- **"Never for this page"** keeps the address in this browser, sealed like the notes above. The settings list the
  addresses and take them back.
- **Undo** for eight seconds: a new Item goes to the Trash, a changed one gets its old password again. The page does this
  with the requests that exist.

**Left out:** saving cards and addresses from a form, and a list of "never" that follows the person to other browsers.

## Done when

In real Chrome: a sign-up saves the made password, and one that fails does not. A login typed while locked is saved after
unlocking and is gone after five minutes. "Never" stays silent after a restart.
