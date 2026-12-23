# 136 — A new design for every client

Status: needs-info
Blocked by: 135

The maintainer wants Bittery to be the best looking password manager. Three clickable prototypes of the Web app
in `docs/design-explorations/web-2027` each show another direction; the maintainer picks one or combines them.

It comes after 135, because the billing pages are gone then, and before 66, because Web, Desktop and Extension
share `packages/ui`. The new look changes views, tokens and texts, not Core.

1. `DESIGN.md` and `packages/ui/src/tokens.css` describe the chosen direction in both themes. The old rules go.
2. The base components in `packages/ui`, with their keyboard and screen reader behaviour.
3. The Web app, page by page: entries first, then unlock and sign-in, then the rest. No page mixes both looks.
4. Desktop and Extension take it over with their cutover (66 and 76), the native apps with 128 and 129. The
   marketing site follows last.

## Done when

The maintainer has approved each group of pages in light and dark, on a desktop and on a phone, and the browser
suite passes without screenshots as tests.
