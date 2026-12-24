# 136 — A better design for every client

Status: claimed
Blocked by: none

The maintainer wants Bittery to be the best looking password manager: modern, clean, not crowded, clear without
explanation. They chose the third prototype (`c2-sheet.html`) on 2026-12-23: dark character, search first, open entry,
copying and unlock as they are there. The other prototypes and the redesign of today's app are out.

On a desktop, Vaults and tags stand in a calm column on the left and the entry opens in the list ("Spalte" in the
prototype). The pages work from 850 px, the smallest Desktop window, with that column.
The maintainer chose the details of the header and the column themselves: words in the header, signs for all entries,
favourites and Vaults, a coloured dot for each tag, a surface behind the chosen row, no numbers.

The maintainer's company has about 50 Vaults, one per customer, and more to come. The customer is the way in. Every place where somebody chooses a Vault, a tag or a
person has to work with 60 Vaults and 1,500 Items as well as with five Vaults, also in the code: a list of that size
must stay quick.

It came before Desktop, because Web, Desktop and Extension share `packages/ui`. It changes views, tokens and texts, not Core.

The maintainer is happy with both prototypes and wants them translated one to one into clean components (2026-12-24). The
design lives on `pivot/rust-client-core` with everything else. The maintainer wants one pull request for all of it.

## Where things live

- `packages/ui`: building blocks on [Base UI](https://base-ui.com), which know nothing about Vaults, Accounts or the
  Runtime. Every colour, distance, radius and duration is a token in `tokens.css`.
- `packages/app`: the pages and what they need from the Runtime. Web and Desktop both show them.
- `apps/web`, `apps/desktop`: the start, the routes and what only that platform has (window, biometric unlock, files).
- `apps/extension`: its own views from the same building blocks.

One version of each part. A new part replaces the old one, and the old one is deleted in the same change. Nobody uses
Bittery yet, so Desktop and Extension may look half new until their turn, but they build and their tests pass.

## Steps

1. Done: **Base UI instead of Radix**, with today's look and behaviour. First delete the parts that nobody uses.
2. Done: **the prototype is final**: `final.html` and `UEBERGABE.md` (values, parts, screens, rules, what is missing) in
   `docs/design-explorations/web-2027`, which Git ignores. The maintainer approves them.
3. Done: **the base**, by one person: tokens, the new `DESIGN.md`, the building blocks, the frame (header, column, bar on the
   phone) and, as the first real page, the list of Items with an open Item. Everybody copies from it afterwards.
4. **The pages**, up to three groups at once:
   - Items: new, edit, search, favourites, tags, Trash, share links, Vaults and their members.
   - Before the app: unlock, sign-in, sign-up, Emergency Kit, Invitation, recovery, the page behind a share link.
   - Around it: security, Team, settings, import and export, administration.
5. **Desktop** is on the new pages, 73 tries them. **Extension** with 74 to 76 and its own prototype. The marketing site
   and the native apps follow later.

What the prototypes show and Bittery cannot do yet is built as well (maintainer, 2026-12-24), except for what they put
off themselves ([140](140-for-developers.md)). Each missing function gets a small ticket: first find out how others
solve it and what the platform allows, then the simplest design that is safe. Core and Server come first, then the page.
Until then the page leaves the function out; no button does nothing. [137](137-data-leaks.md),
[138](138-vault-short-form.md) and [139](139-share-links-say-who-sends.md) are the first three.

A group is ready when each of its screens stands beside the same screen of the prototype, with the same invented data,
in light and dark, on a desktop and on a phone, and two people who have not seen it find no difference that matters.

## Done when

The maintainer has approved each group of pages in light and dark, on a desktop and on a phone, with few and with
many Vaults, and the browser suite passes without screenshots as tests.
