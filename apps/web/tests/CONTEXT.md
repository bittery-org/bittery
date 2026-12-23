# E2E harness context

Design context for `apps/web/tests` that is too long to live in a code comment.
The fixtures reference this file; keep the two in sync.

## A new document starts locked

The Runtime keeps the keys in memory only, so every page load restores the
Account locked. `gotoRoute` therefore navigates inside the running app once a
page is signed in, and `reloadRoute` is for the tests that are about a new
document: it loads one, unlocks, and continues to the route.

For the same reason there is no shortcut past the sign-in: replaying a profile's
stored values into a new context gives a locked Account, not a signed-in one.

## `gotoRoute` retries the navigation

The router code-splits every route, so a navigation fetches that route's chunk
from the Vite dev server — and late in a long serial run that dev server
occasionally never answers. The document still loads, so nothing throws: the
router simply sits on an empty outlet until the test times out, which reads
exactly like a product bug. Navigating again re-issues those requests.

The retries are bounded and the last attempt asserts unconditionally, so a route
that genuinely never renders still fails — and says where the page ended up,
which is what tells a stalled chunk apart from an unexpected redirect. Each
retry pushes a `route-retry` annotation, so the count in the JSON report
measures how much the dev server is struggling; without it a passing run cannot
be told apart from one that passed only because the helper absorbed a
20-second stall.

`E2E_STRICT_ROUTES=1` drops the retries and asserts on the first attempt, which
is how the papering-over gets switched off to see the raw truth.

## `sync.spec.ts` outlived the loop it tests

The Web cutover (ticket 22) deleted Web's transitional Sync ownership: there is
no `useWebSync`, no assembled `SyncSource` and no SSE stream in the browser any
more, because the Runtime owns Sync ownership for the Accounts it signs in and
two active writers for one Account are forbidden. Live cross-device propagation
is therefore a capability the Web host does not currently have, so this file
cannot pass until the Runtime owns live Sync. It is kept, not deleted, because
what it asserts is still what the product promises; the two client ids it pins
are still minted, one per tab for the transitional REST calls and one per device
for the Runtime.

The same holds for the write kinds ticket 22 left transitional. Update, delete,
favorite, move and share still apply to the repository the vault pages no longer
read, so the specs that assert their result are red by construction until ticket
28 routes them through the Runtime.
