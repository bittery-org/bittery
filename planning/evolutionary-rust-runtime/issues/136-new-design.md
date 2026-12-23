# 136 — A better design for every client

Status: needs-info
Blocked by: 135

The maintainer wants Bittery to be the best looking password manager: modern, clean, not crowded, clear without
explanation. They chose the third prototype (`c2-sheet.html`) on 2026-12-23: dark character, search first, open entry,
copying and unlock as they are there. The other prototypes and the redesign of today's app are out.

Still open is the layout on a desktop: Vaults and tags in a column with the entry opening in the list, or the list on
the left with the entry beside it. The prototype shows both and gets the remaining pages next, in small reviewed rounds.

It comes after 135, because the billing pages are gone then, and before 66, because Web, Desktop and Extension
share `packages/ui`. It changes views, tokens and texts, not Core.

1. The prototype shows every page in dark and light, on a desktop and on a phone, and the maintainer approves it before
   code follows. It lies in `docs/design-explorations/web-2027`, which Git ignores.
2. `DESIGN.md` and `packages/ui/src/tokens.css` describe the result. The base components follow, with their
   keyboard and screen reader behaviour.
3. The Web app, page by page: the other entries, unlock and sign-in, then the rest. No page mixes both looks.
4. Desktop and Extension take it over with their cutover (66 and 76), the native apps with 128 and 129. The
   marketing site follows last.

## Done when

The maintainer has approved each group of pages in light and dark, on a desktop and on a phone, and the browser
suite passes without screenshots as tests.
