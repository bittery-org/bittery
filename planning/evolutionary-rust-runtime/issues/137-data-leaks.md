# 137 — Say which passwords are in a data leak

Status: ready-for-agent
Blocked by: 124, 136

The maintainer wants this (2026-12-23), after the simpler Core and the new look. The security page then knows four
problems instead of three: leaked, weak, reused, old. A leaked password is the most urgent one.

- **Core** hashes each password with SHA-1, sends the first five characters and compares the rest itself. So every
  client gets it at once. [breach-detection.md](../../../docs/plans/breach-detection.md) explains the protocol; its
  files and phases are out of date.
- **The Server** passes the five characters on to Have I Been Pwned with padding, so that service sees neither the
  person's address nor how many matches there are. It keeps answers for a while in memory, limits requests per User,
  and logs neither the characters nor the answer.
- The result stays on the device, encrypted like the Items. The Server never learns which Item is affected.
- A check runs after a Sync, at most once a week for each password and after a change. Without a connection the last
  result stays, with its date. A failed check never says "no leak found".
- Whoever runs a Server can turn it off, for example because it has no way out to the internet.
- Emails are not checked, because that would send them to the service.

Default until the maintainer says otherwise: the person turns it on once on the security page, which says in one
sentence what leaves the device.

## Done when

A browser test finds a known leaked password with a fake service, and a Server test shows that nothing but five
characters leaves. The page tells the three cases apart: leaked, not leaked, not checked.
