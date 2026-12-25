# 152 — The Extension fills in over several steps

Status: ready-for-agent
Blocked by: 153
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

**The chain:** done. Core decides in `runtime/fill_steps.rs`, and `fill-desk.ts` watches the tab.

**When Bittery recognises nothing:** done. `lib/field-detection/shown.ts` finds the fields again that somebody showed, and
`shown-desk.ts` keeps them for exactly this address.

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
