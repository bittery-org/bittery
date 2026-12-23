# 138 — A short form for a Vault, and an import that finds it

Status: ready-for-agent
Blocked by: 124, 136

Companies often begin every title with a short form of the customer: "AB · Lindenhof - Basic Auth". The maintainer
wants it at the Vault instead (2026-12-23), so that titles stay clean and the short form still finds everything.

**The short form**

- One optional field of two to five characters at the Vault. Everybody who sees the Vault sees it, and whoever may
  rename the Vault may change it. The Server stores it like the name of the Vault, so it can read it.
- The search offers the Vault with exactly this short form first and combines it with other words: "ab basic".
- Two Vaults may have the same one. Bittery says so and allows it.

**The import**

- It looks at each Vault of the file by itself. If most titles, at least five, begin with the same two to five
  characters and the same separator (`·`, `-`, `|`, `:` or `_`), it suggests this as the short form and shows two titles
  before and after.
- The person decides once for all Vaults, can correct each one, and can leave the titles as they are. Nothing is
  removed without this choice.
- Only the short form and its separator at the beginning go. A title that would be empty stays as it is.
- Moving in with 50 Vaults has to work as a whole: every Vault of the file becomes one here without choosing each by
  hand, the progress is visible, and an import that was interrupted goes on without duplicates.

The formats that Bittery reads today are enough. They contain no members, so the page says afterwards that the Vaults
have to be shared again and leads there.

## Done when

A browser test imports a file with several Vaults, accepts the suggestion for one and refuses it for another. A second
one finds an Item by short form and a word. Titles in tests are invented.
