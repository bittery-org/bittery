# 76 — The Extension runs on the Runtime

Status: ready-for-agent
Blocked by: 66, 74, 75

Move autofill, capture, TOTP, popup, content scripts and the Desktop connection to the Runtime in one
switch and delete the old background. Connected to Desktop, the Extension follows its lock state and
keeps its own pending work.

Background: `../desktop-extension/extension-cutover.md`, which lists every existing route.

## Done when

The release package works in Chrome 116 and current Chrome, alone and connected to the migrated
Desktop: sign in, autofill for logins, cards and identities, capture, passkeys, offline write, lock.
