# The website of Bittery

[bittery.com](https://bittery.com), made with TanStack Start, and the help on it.

| | |
|---|---|
| `src/routes` | One file for each page |
| `src/components/landing` | The parts of the first page |
| `src/content/docs` | The help, as MDX. `_categories.ts` has the headings of the groups |
| `src/components/docs/mdx-components.tsx` | What a help page can use: `Callout` (`info`, `tip`, `warning`, `danger`), `Steps`, `Step` |

```bash
pnpm dev:marketing                  # http://localhost:3003
pnpm --filter marketing build       # what is published
pnpm --filter marketing test
pnpm env:check                      # after a change in self-hosting: the variables there are those of the server
```
