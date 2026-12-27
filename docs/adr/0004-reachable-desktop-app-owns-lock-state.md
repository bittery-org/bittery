# The browser uses Desktop's open Accounts

The Extension is a companion to Desktop. A second Runtime in the browser would require a second
Session, a second Replica and another decision about whether to trust a private Server. Only Desktop
talks to the Server, including on a computer that hosts it. Web over trusted HTTPS remains available
where Desktop cannot be installed.

## Connecting

Chrome starts the native messaging host for the allowed Extension ID. The host and Desktop check
the user and the installed peer executable at a private socket or local pipe. The host relays bounded
messages. The browser name comes from the host. Neither the name nor the Extension ID identifies
a browser profile or proves consent.

Only a click in the Extension window can request a connection or ask to open Desktop. Desktop shows
which open Accounts are involved. Unlocking alone grants nothing. The person confirms there with
biometrics or the master password. The question expires after a minute or on disconnect. The first
half second does not count. Competing requests cancel each other. After refusal or timeout the
person can allow another attempt in Desktop settings.

Desktop issues a random local capability after approval. The browser keeps it in profile storage
restricted to trusted Extension contexts. Core keeps its digest with the approved Account generation
in protected Device storage. This lets a new connection prove approval while Desktop still decides
which Accounts are open. Signing out or removing an Account forgets its grant. Switching the
connection off stops listening, removes the browser registrations and revokes approvals.

## Using it

The popup, the Extension frame at a field and browser shortcuts offer the same actions as before.
Only the popup can request approval or unlock. Inline choices require a live list in the same tab.
An offscreen document coordinates the browser UI and clears the clipboard. It holds no Session or
Replica. Core searches the approved Account and returns display rows for the current view. An explicit
copy reads one value. Editing opens one Login. Adding an Account extends the same profile approval.

The service worker gets the active tab, top frame,
document and origin from Chrome. A page may report fields, a submitted Login or a WebAuthn request.
It cannot approve anything. A choice belongs to the shown page and connection. Navigation, cancellation,
a lock or loss of the connection ends outstanding choices. A reconnect starts with fresh state.
The worker checks the page again before delivery and addresses the original document.

A sign-in can span several documents. Each navigation cancels pending requests. After a successful
fill, Core remembers the chosen Login for up to three minutes in the same tab and origin. Each
remaining step is a fresh request for a field that has not been filled yet. Core checks the same
approved Account, Login version and username. A different origin requires another choice.

A submitted password can be offered for saving after a redirect within the same site. The Extension
names the original site, asks explicitly after an origin change and binds the offer to the new
document. Nothing is filled into the destination. An HTTP authentication response can confirm a
previously chosen save on the original challenge only, even when the response redirects elsewhere.

Core matches and checks the chosen Login, releases only requested fields, computes one-time codes,
accepts saves through the ordinary local write path and performs WebAuthn. The wire protocol has
specific questions and answers. It carries no Server address, Account key, Session credential,
private key, stored TOTP seed, Vault projection or general Runtime or HTTP request. A Lock from the browser
locks Desktop too. Desktop owns auto-lock. With a tray or menu bar it discards the window but keeps already unlocked
Accounts with a browser approval available until Lock, inactivity or Quit. It locks other Accounts
and cancels pending setup and unlocks. This applies equally to local and remote Servers.

The native host, the approved Extension and the local user account are trusted. A compromised
Extension can misrepresent choices or origins. A program running as the same user might read the
browser profile, replace programs or inspect memory. Approval limits accidental access by other
profiles. It cannot protect a compromised computer. Disable the connection in Desktop to revoke it.

This replaces the earlier key handoff and Server-issued Extension Session.
