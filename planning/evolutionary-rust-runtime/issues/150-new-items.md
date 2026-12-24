# 150 — What a new Item needs

Status: ready-for-agent
Blocked by: 124 (steps 10 and 11)
Core: done. `makePassword(recipe)` answers with the password, its strength and the whole recipe. Cards have `pin` and
identities `identityCardNumber`. For a file on a new Item a page calls `createItem` and then `uploadAttachment` with the
answered `itemId`; without a connection only the second fails.

**A password that Bittery makes**

- One function in Core makes every password for every client. It needs no Account.
- Characters: 8 to 40, 16 by default, digits and symbols can be left out. No characters that look alike. Every chosen
  kind occurs at least once.
- Words: 3 to 8, 4 by default, with a hyphen between them and two digits at the end, easy to type on a TV. The lists have
  7,776 words each: the long list of the EFF for English and `de-7776` of dys2p (CC0) for German, checked for hidden
  characters. The language of the app decides. Four words and two digits are about as strong as nine random characters,
  so "strong" starts at five words.
- Every choice is equally likely: random numbers outside the range are thrown away, not folded into it.
- "Strong" is said for a made password by how it was made, for a typed one by the check the security page uses.

**Fields**

- A Credit Card gets a PIN and an Identity the number of an identity card. Both are hidden like a password. They are
  optional fields of the content, which the Server cannot read. They are in an export and in a share link.
- The address stays in its parts: street, postcode, city, country. The prototype has one large field, but filling in a
  form needs the parts. The page may show them as one block.

**Files at once**

- A file can be chosen while the Item is new. Core uploads it as soon as the Server has the Item. The file stays with the
  page until then and is not stored. Without a connection the form says that a file needs one, and the Item is saved
  without it.

**Left out:** a setting for the symbols, other word lists, and rules of single websites.

## Done when

Core tests show that all characters and words occur equally often and that every length keeps its rules. A browser test
saves a new card with a PIN and a file, and finds both after a reload.
