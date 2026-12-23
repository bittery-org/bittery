# 139 — A share link says who sends it and leaves out the one-time code

Status: ready-for-agent
Blocked by: 124, 136

Maintainer decisions, 2026-12-23, from the page that a stranger sees in the prototype:

- **The sender's name** stands on the page before the link is opened, because nobody can tell a real link from a false
  one otherwise. Whoever shares can switch it off for a link. It is the name of the Account, not a free text.
- **A one-time code** is not shared unless the person adds it on purpose. Sharing it hands over the secret, so the other
  person can make codes for good, also after the link has ended. The dialog says that in one sentence. Without it
  neither the page nor the encrypted content of the link has the secret.

The public answer about a link then carries the name, and nothing else that is new. Reading it does not use up a link
that works once.

## Done when

A browser test opens a link as a stranger with and without the name. A Core test shows that the content of a link has no
one-time secret unless it was chosen.
