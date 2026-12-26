# The website of Bittery

[bittery.com](https://bittery.com) in English and German, with the guides. TanStack Start writes finished HTML for every
page. React stays on the server: in the browser only `src/client.ts` runs, which adds what moves.

| | |
|---|---|
| `src/pages` | The content of the pages. Every text stands there in both languages: `t("English", "Deutsch")` |
| `src/content` | The guides, the imprint and the privacy policy as Markdown, one folder for each language |
| `src/routes` | The addresses. They differ between the languages, so each page has two short files |
| `src/site` | Header, footer, links, icons and what turns Markdown into guides. `links.ts` has the addresses of the stores |
| `src/excerpts` | The pictures of the app, as pieces of its HTML. They are English, and `de.json` translates them |
| `src/scripts` | Theme, menu and search. `films` has the animations of the first page |

A guide has the same file name in both languages. A quote that starts with `**Important:**` or `**Note:**` is a callout, and a
numbered list whose items start with something bold is a list of steps.

```bash
pnpm dev:marketing                  # http://localhost:3003
pnpm --filter marketing build       # what is published
pnpm --filter marketing test        # also finds links that lead nowhere
pnpm env:check                      # after a change in self-hosting: the variables there are those of the server
```

A film can be held to look at a single moment: open `/?hold` and call `films[0].draw(3)` in the console. It shows the third
second.
