# 121 — Tabs and Sessions on the Web

Status: ready-for-agent
Blocked by: none

Maintainer decision, 2026-12-22: each tab keeps its own Server Session, as on `main`; unlocking a second tab
must not end the first one's Session. Locking one tab locks all tabs of that profile.

- When a Session has ended, for example because another device revoked it, the app keeps working locally,
  says that changes are not being sent, and offers to enter the master password. Nothing unsent is lost.
- Unlock and sign-in tell a wrong password from a Server that does not answer.

## Done when

A browser test unlocks two tabs, writes from both and locks both from one. Another one revokes a Session,
edits an Item, unlocks again and finds the change on the Server.
