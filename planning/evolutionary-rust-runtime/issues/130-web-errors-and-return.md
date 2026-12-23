# 130 — Readable errors, and back to the same page after unlocking

Status: ready-for-agent
Blocked by: 124

Faults the browser suite shows and no other ticket covers:

- Messages show raw codes such as "The Runtime rejected the call: RETRYABLE_TRANSPORT". Map each error
  class to a translated text in one place that every client can use. `network-failures.spec.ts` fails
  seven tests, mostly because of this.
- A page load starts locked, and unlocking always leads to the Dashboard, for example after coming
  back from Stripe. Return to the requested page. Accept only paths inside the app.
- `teams.spec.ts`: the resend test finds two "Pending" entries, and the four tests after it do not run.
- Without attachments in the plan, a person can still choose a file and then reads "Maximum size is 0B".
  Say before that the plan has no attachments.
- `network-failures.spec.ts`: "a slow API delays the route" is outdated, because pages now open from local
  data. "A request that never answers" needs the deadlines of step 10 of 124.

## Done when

`network-failures.spec.ts` and `teams.spec.ts` pass, and a test reloads a page, unlocks and lands on it.
