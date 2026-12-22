# 119 — Answer an invitation link through the Runtime

Status: ready-for-agent
Blocked by: none

`routes/_auth/invite.$token.tsx` uses the existing Core accept and decline commands with the id from
the public invitation read. If the invitation is for another email address, the page says so.

## Done when

Accept and decline work in the browser after a Runtime sign-in.
