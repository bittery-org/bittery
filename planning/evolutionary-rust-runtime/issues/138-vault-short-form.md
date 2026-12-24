# 138 — A short form and a colour for a Vault, and an import that finds the short form

Status: ready-for-agent
Blocked by: 124 (steps 10 and 11)
Server: done. Core sends `shortForm` and `color` with `createVault` and `updateVaultMetadata` (`null` clears) and reads
both in `bootstrapSync`. The colours are in `VaultColor`; the client chooses the one used least for a new Vault.
Core: done, except for the import. `createVault` and `updateVault` take `shortForm` and `color`, and each Vault in the
`Items` observation has both. `nextVaultColor` is what a new Vault gets without a choice.

Companies often begin every title with a short form of the customer: "AB · Lindenhof - Basic Auth". The maintainer
wants it at the Vault instead (2026-12-23), so that titles stay clean and the short form still finds everything.

**The short form**

- One optional field of two to five characters at the Vault. Everybody who sees the Vault sees it, and whoever may
  rename the Vault may change it. The Server stores it like the name of the Vault, so it can read it.
- The search offers the Vault with exactly this short form first and combines it with other words: "ab basic".
- Two Vaults may have the same one. Bittery says so and allows it.

**The colour**

- The form of the prototype also lets people choose one of eight colours and more symbols. The colour is a field of the
  Vault like the symbol, from a fixed list, and everybody sees the same one. A new Vault gets the colour used least. A
  picture still replaces both. The Server can read it like the symbol.

**The import**

- It looks at each Vault of the file by itself. If most titles, at least five, begin with the same two to five
  characters and the same separator (`·`, `-`, `|`, `:` or `_`), it suggests this as the short form and shows two titles
  before and after.
- The person decides once for all Vaults, can correct each one, and can leave the titles as they are. Nothing is
  removed without this choice.
- Only the short form and its separator at the beginning go. A title that would be empty stays as it is.
- Moving in with 50 Vaults has to work as a whole: every Vault of the file becomes one here without choosing each by
  hand, the progress is visible, and an import that was interrupted goes on without duplicates.
- For that, this device remembers for the hash of the file which of its Vaults and parts Core has accepted. What is
  accepted is sent later without the page. If the page closed before, the person chooses the same file again, and Bittery
  goes on behind the last accepted part. "Stop" keeps what is there.

The formats that Bittery reads today are enough, with one exception: the export of a Bitwarden organisation is refused
today, and that is where a company has its logins. Each of its collections becomes a Vault. An Item that is in several
collections goes into the first one, and the page names these Items. No format contains members, so the page says
afterwards that the Vaults have to be shared again and leads there.

## Done when

A browser test imports a file with several Vaults, accepts the suggestion for one and refuses it for another. It closes
the page in the middle, chooses the file again and finds every Item once. A second one finds an Item by short form and a
word. Titles in tests are invented.
