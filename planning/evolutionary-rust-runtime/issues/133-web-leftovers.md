# 133 — Small faults on the Web, second part

Status: ready-for-agent
Blocked by: none

- The public share page leaves out what it has no place for: own fields, further websites, addresses, phone numbers
  and passport data. Whoever shares an Item believes that all of it arrives. Show everything that was shared.
- The password generator is in English only.
- An Invitation link to a Server over plain HTTP on another host cannot be read. Look at it again after 135, because
  the Web app then uses the Server it was loaded from, and the question may be gone.
- The authenticator test in `items-crud.spec.ts` failed 2 of 10 times once. Find out why, do not repeat it until it passes.
- The CI check `openapi-diff` reports about 5,000 new error codes as breaking changes. Clients ship with the Server
  and nobody uses the old ones, so it should look only at what a Client of the same version would notice.

## Done when

Each point is fixed or shown to be gone, the first two with a browser test, and `openapi-diff` passes against `main`.
