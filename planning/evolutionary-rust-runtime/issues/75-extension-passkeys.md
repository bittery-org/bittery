# 75 — Passkeys in Core

Status: ready-for-agent
Blocked by: 74

Core creates and signs passkeys, matches the relying party and stores the counter locally before it
releases an assertion. The Extension supplies the origin of the page and shows the choice. Private
keys never reach the background, popup or page.

Background: `../desktop-extension/passkeys.md`.

## Done when

Creating and using a passkey works on a real page, including cancel, lock and restart.
