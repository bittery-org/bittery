# 136 — A better design for every client

Status: needs-info
Blocked by: 135

The maintainer wants Bittery to be the best looking password manager: modern, clean, not crowded, clear without
explanation. Of three prototypes they chose the third (2026-12-23): one column without a sidebar, search first, the
entry opens in place. It keeps today's compact, exact character, and it is worked out until it is excellent.

It comes after 135, because the billing pages are gone then, and before 66, because Web, Desktop and Extension
share `packages/ui`. It changes views, tokens and texts, not Core.

1. The prototype: list, open login, search, unlock and phone first, then every other page. The maintainer decides
   on both. It lies in `docs/design-explorations/web-2027`.
2. `DESIGN.md` and `packages/ui/src/tokens.css` describe the result. The base components follow, with their
   keyboard and screen reader behaviour.
3. The Web app, page by page: the other entries, unlock and sign-in, then the rest. No page mixes both looks.
4. Desktop and Extension take it over with their cutover (66 and 76), the native apps with 128 and 129. The
   marketing site follows last.

## Done when

The maintainer has approved each group of pages in light and dark, on a desktop and on a phone, and the browser
suite passes without screenshots as tests.
