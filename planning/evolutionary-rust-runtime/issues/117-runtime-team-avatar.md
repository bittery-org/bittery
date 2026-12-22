# 117 — Team avatar through the Runtime

Status: ready-for-agent
Blocked by: none

Core reads the granted image, uploads it and sets `imageKey`; clearing it is an explicit command. No
upload URL reaches the host. Reuse the Vault image upload with its type list and the 5 MB limit.
Caller: `components/teams/team-settings.tsx`.

## Done when

Uploading and removing an avatar works in the browser after a Runtime sign-in.
