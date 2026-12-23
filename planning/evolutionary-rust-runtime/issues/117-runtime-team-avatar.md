# 117 — Team avatar through the Runtime

Status: ready-for-agent
Blocked by: none

The same single request as a Vault image (step 6 of 124): Core sends the picture to the Server, which
stores it and sets the key. No client names an object key. The limit stays 5 MB. Removing the picture is an
explicit command. Caller: `components/teams/team-settings.tsx`.

The Server queues a replaced or removed picture in `stored_object_cleanup`, as it does for Vault images.

## Done when

Uploading and removing an avatar works in the browser after a Runtime sign-in, and the old file is gone.
