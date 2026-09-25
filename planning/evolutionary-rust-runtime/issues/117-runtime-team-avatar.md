# 117 — Team avatar through the Runtime

Type: task
Status: needs-triage
Blocked by: 113
Spec: ../web-residual-runtime.md

## Contract

Team avatar upload and removal in `components/teams/team-settings.tsx` still run through
`useTeamAvatar` (`packages/core/src/hooks/team/use-team-avatar.ts`) on the legacy authenticated
client: it asks the Server for a presigned upload (`teams.createImageUpload`), PUTs the image bytes
to storage, then sets the Team's `imageKey` (`teams.update`). After Runtime Sign-in the legacy
client holds no Session, so both actions fail with 401.

Move them behind closed, Account-scoped, online-only Runtime commands on the 113 pattern
(`ForegroundServerFlow`, the shared success-command transport, `useRuntimeServerCommand`), with no
credential export, generic authenticated proxy or legacy credential mirror. Removal may reuse
`UpdateTeam`'s merge-patch only if clearing `imageKey` stays an explicit, typed choice.

## Before ready-for-agent

Decide who carries the image bytes: Core receiving the bytes over the Runtime protocol and
performing the presigned upload itself (no upload URL reaches the host), or Core returning a
presigned URL that the host uploads to. Fix the size and content-type bounds and the lost-reply
behaviour between the upload and the `imageKey` update. Existing Team avatar browser behaviour is
the acceptance baseline.

## Comments

2026-09-25 opened during 114: the regenerated Web caller inventory found this authenticated legacy
caller outside 107, 115 and 116. The maintainer chose a separate ticket over widening 114.
