# Bittery is only self-hosted

Bittery is software that people run themselves. There is no hosted service, so there are no plans, no
billing and no second kind of Server. A Server enables every feature for everyone on it, and what a
person may do depends only on their Role and membership. Limits exist to protect the Server, never to
sell more of it.

The first person who signs up on a new Server becomes its administrator. Everybody else needs an
Invitation. Web uses the Server it was loaded from. The native phone apps ask for the address
first and remember it. The Extension uses the Accounts approved in Desktop on this computer,
including those on the in-process Server. It never needs a Server address (ADR 0004).

Desktop offers "On this computer" or the address of an existing Server. With "On this computer"
Desktop starts the same Server with its own PostgreSQL and data folder (ADR 0020). Signup uses
the person's email address as on any Server. No mail has to be sent. Only Desktop can reach this
Server by default. From an open local Account the person may also allow other Devices on selected
private networks (ADR 0020). They pair as in ADR 0018 and sign in with their own Emergency Kit.
The Server stays up when the Vaults lock or the window closes to the menu bar or tray, and ends
when Desktop quits. Closing the window keeps approved Accounts available to the Extension until
Lock or the usual inactivity timeout. Where the desktop has no tray, closing the last window quits
the app.
Connecting to an existing Server needs no local Server.

**Consequences.** Code does not ask what kind of Server it runs on, and it keeps no switch for a
hosted service that might return. Offering one again means deciding anew how signup, limits and
payment work. The licence does not change.
