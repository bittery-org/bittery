# Bittery is only self-hosted

Bittery is software that people run themselves. There is no hosted service, so there are no plans, no
billing and no second kind of Server. A Server enables every feature for everyone on it, and what a
person may do depends only on their Role and membership. Limits exist to protect the Server, never to
sell more of it.

The first person who signs up on a new Server becomes its administrator. Everybody else needs an
Invitation; there is no other way to get an Account. A client therefore never has a Server to suggest:
Web uses the Server it was loaded from, and Desktop and the native apps ask for the
address first and remember it. The Extension connects to Desktop on this computer and never asks for a Server address or makes its own trust decision (ADR 0004).

**Consequences.** Code does not ask what kind of Server it runs on, and it keeps no switch for a
hosted service that might return. Offering one again means deciding anew how signup, limits and
payment work. The licence does not change.
