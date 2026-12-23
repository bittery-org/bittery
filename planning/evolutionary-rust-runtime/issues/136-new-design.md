# 136 — A better design for every client

Status: needs-info
Blocked by: 135

The maintainer wants Bittery to be the best looking password manager: modern, clean, not crowded, clear without
explanation. Two designs are worked out in parallel until each is excellent (2026-12-23), then the maintainer picks:

- today's app, refined in the real components, with one navigation instead of two;
- the third prototype: one column without a sidebar, search first, the entry opens in place.

The maintainer likes the second round of that prototype (`c2-sheet.html`): dark character, open entry, copying and
unlock stay. The header needs more air and the desktop width a purpose before other pages follow.

It comes after 135, because the billing pages are gone then, and before 66, because Web, Desktop and Extension
share `packages/ui`. It changes views, tokens and texts, not Core.

1. Both show the list with an open login first, in dark and light, and the maintainer decides before other pages
   follow. The prototype lies in `docs/design-explorations/web-2027`.
2. `DESIGN.md` and `packages/ui/src/tokens.css` describe the result. The base components follow, with their
   keyboard and screen reader behaviour.
3. The Web app, page by page: the other entries, unlock and sign-in, then the rest. No page mixes both looks.
4. Desktop and Extension take it over with their cutover (66 and 76), the native apps with 128 and 129. The
   marketing site follows last.

## Done when

The maintainer has approved each group of pages in light and dark, on a desktop and on a phone, and the browser
suite passes without screenshots as tests.
