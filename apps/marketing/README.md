# The website of Bittery

[bittery.com](https://bittery.com) in English and German, with the guides. TanStack Start and Nitro render the pages,
the sitemap and both 404 pages at build time. React runs only during the build. In the browser, `src/client.ts` adds
the interactive parts.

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

## Publishing

[Railway Websites](https://docs.railway.com/websites) builds from the repository root with `pnpm --filter marketing build`.
Choose **Static site**, set **Output directory** to `apps/marketing/.output/public`, set **Fallback file** to `none`
and leave **Start command** empty. Railway compresses the files and reads `public/_redirects` from the build output.
It serves `404.html` for missing pages and `de/404.html` for missing pages under `/de/`.

## Animations

A film can be held to look at a single moment: open `/?hold` and call `films[0].draw(3)` in the console. It shows the third
second.
