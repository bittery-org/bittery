# A reachable desktop app decides about locking, and the extension can ask it

While the desktop app can be reached, it alone decides which of its Accounts are open in the browser. Two halves that lock
on their own would soon disagree, and nobody could tell whether "locked" is true.

- **State:** the app sends all of it in one message each time something changes: its Accounts with the addresses of their
  Servers, whether each is open, and the colours. There are no single events that could get lost. An address goes over
  without its secret part ([ADR 0018](0018-the-address-opens-the-server.md)).
- **Locking:** an Account that is locked in the app is locked in the extension, which shows no field for the password. The
  lock in the extension counts there at once, for every Account, and asks the app to lock as well.
- **Unlocking** once is enough. While an Account is open in the app, the extension fetches its key by itself, also after the
  start of the browser and after a short break of the connection. Only after a lock by hand in the extension it stays closed
  until the app has locked as well and is open again, or until a click of the person.
- **Asking the app to open**, with Touch ID or by its window, happens only after a click of the person in the extension
  itself. A website can never cause it. At most a website wakes the extension, which then follows what the person has opened
  in the app already, and still hands out nothing without a click in its list.
- **Use** in the browser counts as use of the app, reported at most every ten seconds. For an Account that the app has
  opened, only the clock of the app counts.
- **The end of the connection** locks at once what the app had opened. After that the extension works alone, with its own
  field for the password.
- **An Account that only the extension knows** is its own business. The app says nothing about it.
- **Off means off:** the app has a switch for the connection, on from the beginning. Off, its entries in the browsers are
  gone and nothing listens.

What crosses over is only the Master Unlock Key of an Account that the extension is signed in to already. No Session token
and no password does. Core in the extension opens the Account with it as after biometrics: the key counts once it opens the
stored private key, and the extension keeps its own Session.

A browser forgets a Session when it ends, and the key alone cannot sign in again. So while the app has an Account, Core
also keeps the Session of the extension on the computer, sealed under that same Master Unlock Key. It is of use only to whoever
unlocks the Account, and after seven days without the browser the Server does not take it any more. It goes with a sign-out, and
as soon as the app does not have the Account any more or somebody disconnects the two. For that the app says goodbye with a last
state without Accounts. When the connection only ends, the Session stays, or the next start of the browser would ask for the
password.

Chrome lets only the service worker talk to a native program, and that program stands in between as well. So Core seals for
Core. The extension makes a new P-256 key pair for each request. The app derives a key with HKDF-SHA256 and seals with
AES-256-GCM. The Secret Key of the Account goes into the derivation: both sides have it, also while locked, and it never
crosses over. So only who is signed in to the Account can open the answer, and a public key that somebody in between puts in
place of the right one is worth nothing. The id of the extension, the request, the Account, its Server and its user are
bound to the answer. It opens once, for 30 seconds, and nobody stores it. The app seals only while the Account is open, and a
lock between question and answer makes the answer worthless. Sealing is no request of the protocol of the Runtime, because the
window of the app may show the Secret Key and could open the answer with it.

The app and its native host accept only each other: the same user, and the file that was installed with the other. They meet in
a private folder and limit the size and number of messages. The app writes its entry into the browsers only from a place where it
stays, so not from an AppImage or a disk image.

**This does not protect against a program that runs with the rights of the same person.** The Secret Key lies in the browser
profile, and every program can start the native host. So while the app is open and connected, such a program can ask for the
Master Unlock Key and gets it, without reading memory and without replacing files. On a Mac that is more than it could do without
the connection. We accept it: a look at who has started the native host would only make it a little harder, and the switch turns
the connection off for whoever does not want it.

Until 2026-12-24 this record had the opposite rule for one half: the extension could neither lock nor ask, because the
protocol had only one direction.
