# 153 — Which login belongs to which address

Status: ready-for-agent
Blocked by: 76 for the Extension
Core: done. `findLogins` answers for a page, and `setLoginAddress` adds its website to a Login or takes it back. The table of
examples is in `websites.rs`. What a page may be filled in with comes with 76.

A login goes only to the website it was saved for. This rule exists once, in Core, for the Extension and later for the
autofill of the native apps.

- **Exactly this address first.** Only if there is none, logins of the same registered domain, with their address shown.
  Core knows where a domain ends from the full Public Suffix List, including its private part, so two customers of one
  hosting service are strangers. The list comes with each release. For IP addresses, `localhost` and names without a dot
  only the same host and port count.
- **Order:** last used first (145), then by Vault. A line shows what tells the logins apart: the customer, otherwise the
  user name.
- **http:** for a login saved with https, a page without encryption gets a warning and nothing is preselected.

**A similar address**

- Only if nothing fits, Core compares the page with the addresses of the person's own logins, on the device. It warns
  when a saved name of at least five letters is contained as a whole word (`leine-bank-service`), differs by one letter,
  or is the same once letters that look alike count as equal. Chrome looks for the same kinds of names.
- The same name under another ending, such as `.de` and `.com`, is not a warning. It says "not saved for this address".
- The sentence stays "perhaps a fake", because Bittery cannot know. Both addresses stand below each other with the
  difference marked, and "Go to the real page" opens the saved one.

**Another login**

- The person can fill in any login after seeing both addresses. Afterwards Bittery asks whether the address belongs to
  it. "Add" stores it at the Item and so for everybody who sees the Item; the question names how many that are. It can be
  undone. Whoever may only read is not asked.

**Left out:** rules with patterns, a list of known fakes, and lists of companies with several domains. Nothing is sent
anywhere.

## Done when

One table of examples in Core covers exact, same domain, private suffix, port, similar and other ending. In real Chrome
the false bank gets nothing before the second question, and the added address works for a second person.
