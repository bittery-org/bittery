# 132 — Existing Users can join a Team

Status: ready-for-agent
Blocked by: none

Every User has a Team, even alone. The Server refuses to invite or accept anybody who has one, so only new
Users can join a Team, and nobody can join another one after leaving.

- A User whose Team is personal can be invited and can accept. Accepting replaces the personal Team;
  the personal Vaults stay theirs.
- With a paid personal plan, accepting is refused and the page says to cancel the plan first.
- Replace the text "An account can only belong to one team" and the database step in
  `runtime-invitation-link.spec.ts`.
- Membership of a family or an organization still has to end before joining another one.

## Done when

A test invites an existing User with a personal Vault, who accepts and then sees both the shared Vault and
the personal one. Another test covers the paid plan.
