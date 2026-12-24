# 75 — Passkeys in Core

Status: ready-for-agent
Blocked by: nothing

Core creates and signs passkeys and matches the relying party. The counter is always 0 (maintainer, 2026-12-24): several
devices and people use one passkey, and WebAuthn allows it. The Extension supplies the origin of the page and shows the choice. Private
keys never reach the background, popup or page.

Background: `../desktop-extension/passkeys.md`.

## Done when

Creating and using a passkey works on a real page, including cancel, lock and restart.
