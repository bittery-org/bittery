# 122 — Web auto-lock works

Status: ready-for-agent
Blocked by: none

Maintainer decision, 2026-12-22. The existing setting takes effect through Core
`SetInactivityTimeout` and `RecordActivity`, with 10 minutes as the default, as on Desktop. Delete
`autolock-web.ts`.

## Done when

A test shows that an idle tab locks and an active one does not.
