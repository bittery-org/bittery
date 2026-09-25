# 119 — Invitation link accept and decline through the Runtime

Type: task
Status: needs-triage
Blocked by: 114
Spec: ../web-residual-runtime.md

## Contract

`apps/web/src/routes/_auth/invite.$token.tsx` accepts or declines an Invitation through
`teams.invitations.acceptPublic`/`declinePublic` on the legacy client. Despite the `/public/` path,
the Server handlers take an authenticated request (`apps/server/src/domains/teams/routes.rs`), so
after Runtime Sign-in both actions fail with 401. Only the Invitation GET is public. Move the
token-based accept and decline behind closed, Account-scoped Runtime commands, reusing the existing
Core Invitation response path (`runtime/my_invitations.rs`) where it applies, with no credential
export or generic proxy.

## Before ready-for-agent

Decide which Account answers when several are on the Device or none is unlocked, how the link's
token is carried, and how this relates to [102](102-authenticated-invitations-and-team-key-trust.md)
and recipient provisioning in [107](107-runtime-recipient-provisioning-and-rotation.md).

## Comments

2026-09-25 opened from 114's executable caller inventory; the maintainer chose follow-up tickets.
