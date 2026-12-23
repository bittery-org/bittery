# 117 — Team avatar through the Runtime

Status: ready-for-agent
Blocked by: none

Core reads the granted image, uploads it and sets `imageKey`; clearing it is an explicit command. No
upload URL reaches the host. Reuse the Vault image upload with its type list and the 5 MB limit.
Caller: `components/teams/team-settings.tsx`.

The Server queues a replaced or removed avatar in `stored_object_cleanup`, as it does for Vault images.

## Done when

Uploading and removing an avatar works in the browser after a Runtime sign-in, and the old file is gone.
