# 136 — A better design for every client

Status: needs-info
Blocked by: none

The maintainer wants Bittery to be the best looking password manager: modern, clean, not crowded, clear without
explanation. They chose the third prototype (`c2-sheet.html`) on 2026-12-23: dark character, search first, open entry,
copying and unlock as they are there. The other prototypes and the redesign of today's app are out.

On a desktop, Vaults and tags stand in a calm column on the left and the entry opens in the list ("Spalte" in the
prototype). The remaining pages follow there, in small reviewed rounds.
The maintainer chose the details of the header and the column themselves: words in the header, signs for all entries,
favourites and Vaults, a coloured dot for each tag, a surface behind the chosen row, no numbers.

The maintainer's company has about 50 Vaults, one per customer, and more to come. The customer is the way in. Every place where somebody chooses a Vault, a tag or a
person has to work with 60 Vaults and 1,500 Items as well as with five Vaults, also in the code: a list of that size
must stay quick.

It comes before 66, because Web, Desktop and Extension share `packages/ui`. It changes views, tokens and texts, not Core.

1. The prototype shows every page in dark and light, on a desktop and on a phone, and the maintainer approves it before
   code follows. It lies in `docs/design-explorations/web-2027`, which Git ignores.
2. `DESIGN.md` and `packages/ui/src/tokens.css` describe the result. The base components follow, with their
   keyboard and screen reader behaviour.
3. The Web app, page by page: the other entries, unlock and sign-in, then the rest. No page mixes both looks.
   Build the pages where Desktop can use them as they are: only the start of the app, the window, biometric unlock and
   files differ. They work from 850 px, the smallest Desktop window, with the column of Vaults.
4. Desktop and Extension take it over with their cutover (66 and 76), the native apps with 128 and 129. The
   marketing site follows last.

The maintainer decided on 2026-12-23 that no code is written before the prototype is finished and they say so.

## Done when

The maintainer has approved each group of pages in light and dark, on a desktop and on a phone, with few and with
many Vaults, and the browser suite passes without screenshots as tests.
