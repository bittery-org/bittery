# 137 — Say which passwords are in a data leak

Status: ready-for-agent
Blocked by: none
Core: done, with a first version of the switch on the page. `useItems().leakCheck` has `isOn` and `checkedAt`, and every Item
has `leak`: "leaked", "clear", "unchecked", or `null` while the check is off. `setLeakCheck` turns it on and off for this
device. Turning it off forgets every answer.

The maintainer wants this (2026-12-23), after the simpler Core and the new look. The security page then knows three
problems: leaked, reused, weak. A leaked password is the most urgent one. "Old" goes: the prototype no longer shows it,
and NIST forbids asking for a new password without a reason (SP 800-63B-4, 3.1.1.2).

- **Core** hashes each password with SHA-1, sends the first five characters to Have I Been Pwned and compares the rest
  itself. The request asks for padding and carries no name, cookie or key. Entries with the count 0 are padding and not
  leaks.
- **It asks the service directly, not through the Server.** The plan was a detour, so that the service does not see the
  person's address. But the five characters make guessing a password up to twelve times easier for somebody who knows
  whose it is ([Li et al., 2019](https://arxiv.org/abs/1905.13737)). The Server knows that. The service sees an address
  on the internet and, from a browser, the address of the Server. It is also less to build: no route, no cache, no
  limit. The Web has to allow this one address.
- The Server learns nothing. The result stays on the device, sealed like the record of what was used last.
- A check runs after a Sync, once for each new or changed password and otherwise at most once a month. One answer has
  about 45 KB, so 1,300 passwords are 60 MB: Core sends each beginning once, in random order and spread out, and goes on
  where it stopped. Without a connection the last result stays, with its date. A failed check never says "no leak
  found".
- The person turns it on for each device on the security page and can turn it off there. One sentence names the service
  and what leaves the device.
- Emails are not checked, because that would send them to the service.

[breach-detection.md](../../../docs/plans/breach-detection.md) explains the protocol; the rest of it is out of date.

## Done when

A browser test finds a known leaked password with a fake service and ignores a padded entry. A Core test shows that
nothing but five characters leaves, and nothing before the person agreed. The page tells the three cases apart: leaked,
not leaked, not checked.
