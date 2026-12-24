# 148 — Two people changed the same password: which one counts?

Status: ready-for-agent
Blocked by: none
Core: done, with a first question on the page. An Item in the list has `ownVersion` while the person has to say which
version counts: their content, its time and `differs`, the names of the fields. The entry itself is the version of the
Server, with who changed it. `chooseVersion` takes `own` or `theirs` and the `editGuard` of the entry, and answers `false`
if somebody has changed the Item again since then. No answer loses a passkey. The prototype also shows both passwords
side by side; that is missing.

Step 10 of [124](124-simplify-core.md) keeps the change that lost as "Not saved", to be saved as a new Item or discarded.
For a password that is the wrong question. The person has two passwords and needs to know which one the website takes.

- For a refused edit of an Item that still exists, Core shows both versions: mine, with its time, and the one from the
  Server, with who changed it. It names the fields that differ, so the page asks only about those.
- One request answers it: keep mine or keep theirs. It is an ordinary edit on top of the current version. If the
  passwords differ, the other one goes into the Password history, so both answers can be taken back there.
- If nothing differs, Core drops the change without a question.
- If somebody changes the Item again in the meantime, the question comes back with the new version.
- Everything else that was refused keeps the two ways of step 10: an Item that is gone, a lost right, a Move.

Core does not mix the two versions by itself. A wrong mixture of user name and password would be worse than a question.
Until the person has answered, the list shows the version of the Server.

## Done when

A test with two clients changes one password twice. Each answer leads to one version on both clients, with the other
password in the history, also when the app restarts before the answer.
