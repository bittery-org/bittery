# 74 — The Extension hosts the Runtime

Status: ready-for-agent
Blocked by: 124

Chrome 116+. One offscreen document runs the Runtime Worker with IndexedDB. The service worker only
passes messages; it holds no keys and no policy. Losing the offscreen document means locked.

Background: `../desktop-extension/extension-composition.md`.

## Done when

In real Chrome: sign in, unlock, survive a service-worker restart without losing the unlock, and come
back locked after the offscreen document is destroyed.
