# 121 — Two tabs work side by side

Status: ready-for-agent
Blocked by: none

Maintainer decision, 2026-12-22. Each tab keeps its own Server Session, as on `main`; unlocking a
second tab must not end the first one's Session. Locking one tab locks all tabs of that profile.

## Done when

A browser test unlocks two tabs, writes from both and locks both from one.
