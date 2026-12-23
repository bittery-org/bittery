# 135 — Self-hosted only: remove Bittery Cloud and billing

Status: ready-for-agent
Blocked by: 115, 121, 122

Maintainer decision, 2026-12-23: Bittery is software that people host themselves. The hosted service with its
plans goes away, and `app.bittery.com` is switched off, not kept as a demo. The maintainer agreed to steps 1 to
5. The switch-off itself (step 6) needs a separate go.

The rule for every place in the code: what a self-hosted Server does today is what Bittery does. It already
enables everything without a plan, so checks of plans, limits and modes disappear instead of being replaced.

1. **ADR and words.** A short ADR for the decision. `CONTEXT.md` loses "Bittery Cloud"; "Self-hosted" becomes
   simply the Server. The licence stays.
2. **Server.** Delete `domains/billing`, `integrations/stripe.rs`, `DeploymentMode`, the three `BITTERY_*` mode
   and Cloud settings, entitlements, storage, share, connection and member limits that come from a plan, the
   confirmation of an email at signup, and Team types that only a plan creates. A new migration drops the
   billing columns, types and `stripe_event_log`. Signup stays as it is: the first person becomes the
   administrator, everybody else needs an Invitation.
3. **Core and clients.** Delete the billing commands, entitlements in the Team page, "not in plan" refusals and
   their texts, the Billing page, the checkout after signup and the plan choice.
4. **Server address.** The Web app uses the Server it was loaded from. Desktop, Extension and the native apps
   ask for the address first, remember it and suggest nothing. `VITE_SERVER_URL` remains for development.
5. **Tests, CI and texts.** One browser project against one kind of Server replaces `cloud` and `self-hosted`,
   also in `CLAUDE.md` and `ci.yml`. A fixture creates the Team and the Invitation for each test, because there
   is no open signup. README, documentation and marketing lead to the self-hosting guide instead of
   `app.bittery.com`; prices, waitlist, terms, privacy, FAQ and roadmap follow. Agree with GitHub issue 46.
6. **Switch-off, by the maintainer or after a separate go:** look at what the hosted database and storage still
   hold, back it up or delete it, end the Stripe products, take down the deployment, `api.bittery.com`,
   `app.bittery.com` and the status page, redirect the old address, then delete `deploy/railway`.

Tickets this changes: 123 (upload test against the hosted storage) is deleted with step 2, because five storage
services that people host themselves pass it. 132 loses its part about paid plans. Question 3 of
`android-design.md` is answered by step 4.

## Done when

`git grep -i "stripe\|billing\|entitlement\|bittery cloud\|DeploymentMode"` finds only merged migrations, Git
history and the ADR. A new Server starts with fewer settings than today, and both CI commands and the whole
browser suite pass.
