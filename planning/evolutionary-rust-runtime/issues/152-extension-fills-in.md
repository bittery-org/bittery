# 152 — The Extension fills in over several steps

Status: ready-for-agent
Blocked by: 76, 153
Core hands out values with `fillIn`, only for the address that the browser names and only for fields that are there.
What a field is for: done. `fieldPurposes` in `apps/extension/src/lib/field-detection/purpose.ts` gives purpose and value
for each field; `recognizeFields` reads the page for it. The forms and the table are in `apps/extension/tests/lib`.

Somebody chooses a login once. The password on the next page and the code on the one after come by themselves.

**What a field is for**

- First what the page says itself (`autocomplete`: `username`, `current-password`, `new-password`, `one-time-code`,
  `cc-*`, address), then the type, then name and label. The form decides the rest: next to a new password, "email" means
  a new Account and not a login.
- Fields that nobody can see are never filled. A lonely field for a newsletter gets no sign.
- This is one pure function with real forms as tests. It decides nothing about secrets.

**The chain**

- Core remembers for a tab which Item was chosen and gives out the next value only while all of this holds: same tab, the
  page itself and no embedded one, an address that fits the Item like the first, https if the first was https, at most
  three minutes, not locked. If the page names another user name, it ends.
- Nothing is filled in on a page where nobody has chosen. "Sign in at once" is a setting that is off.

**When Bittery recognises nothing**

- "Show the fields": the person clicks the user name and the password once. This browser remembers it for exactly this
  address, with a fingerprint of the form. If that no longer fits, Bittery asks again instead of guessing.

**The list in the page**

- It is a page of the Extension in a frame, in a closed shadow root and in the top layer. It shows names, never a secret
  or a one-time code, and never asks for the master password.
- A website can try to make somebody click the list without seeing it. So a choice counts only as a real click or key, on
  a list that has been visible and uncovered for half a second. Cards and addresses follow the same rule.

**Left out:** fields in embedded pages of another address. Many shops take cards that way; there the person copies from
the small window.

## Done when

In real Chrome: a login over three pages with one choice. The chain stops on another address, after three minutes and in
an embedded page. A page that hides or covers the list gets nothing.
