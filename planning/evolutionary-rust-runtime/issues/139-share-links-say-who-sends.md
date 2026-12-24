# 139 — A share link says who sends it, and all of them are on one page

Status: ready-for-agent
Blocked by: 124 (steps 10 and 11)
Server: done. Core sends `showSenderName` with `createShareLink` (without it the name stays hidden), reads `senderName`
in `getPublicShareInfo`, and asks `listOwnShareLinks` (`GET /share-links`, in pages) for the open links of the person.
Core: done. `createShare` takes `showSenderName` and `includeOneTimeSecret`, both off without a choice.
`useRuntimeOwnShareLinks` lists the links with the names of their Items. The page of a stranger starts no Runtime and
reads `senderName` and `reason` from `getPublicShareInfo` itself.

Maintainer decisions, 2026-12-23, from the page that a stranger sees in the prototype:

- **The sender's name** stands on the page before the link is opened, because nobody can tell a real link from a false
  one otherwise. Whoever shares can switch it off for a link. It is the name of the Account, not a free text.
- **A one-time code** is not shared unless the person adds it on purpose. Sharing it hands over the secret, so the other
  person can make codes for good, also after the link has ended. The dialog says that in one sentence. Without it
  neither the page nor the encrypted content of the link has the secret.

The public answer about a link then carries the name, and nothing else that is new. Reading it does not use up a link
that works once. The page names the Server, not the Team, because everybody with the link can read it. A name is chosen
by its owner, so it helps to recognise a link and proves nothing; the page does not call it verified.

**All my links**

- One page lists the open links that the person made, over all Vaults: Item, who may open it, until when, how often it
  was opened. Today Core can ask only for one Item at a time. The Server lists them for their creator, and Core adds the
  titles. Owners and admins still see the links of others at the Item.
- "Opened" means that somebody fetched the content. The Server cannot say who, and the text does not claim it.

**When a link ends**

- The page says that the data is no longer there. So the Server deletes the encrypted content and the wrapped key as soon
  as a link is revoked, used up or expired. For 30 days it keeps only why it ended, so that the page can explain it.

## Done when

A browser test opens a link as a stranger with and without the name, and revokes it from the page with all links. A
Server test finds no content left after each of the three ends. A Core test shows that the content of a link has no
one-time secret unless it was chosen.
