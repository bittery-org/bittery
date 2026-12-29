# Axum HTTP routes and OpenAPI replace Qubit JSON-RPC

Bittery uses Axum and Tower directly. The previous RPC framework coupled routing, batching,
type generation and the client library. Maintaining a fork or another RPC layer would keep
that coupling. HTTP lets each endpoint define its own method, status codes, limits and retry
semantics. Operators and clients can read the same language-independent contract.

## Contract and ownership

The [route registry](../../apps/server/src/http/openapi.rs) builds both the application router
and the committed [OpenAPI document](../../packages/api-contract/openapi.v1.json). The API
lives under `/api/v1`. The unversioned `GET /api/meta` advertises supported API versions,
capabilities and limits. Product releases and API majors have separate lifecycles.

- [Extractors](../../apps/server/src/http/extractors.rs) handle request formats and bearer
  authentication. Domain services authorize actions and [own their SQL](0002-server-services-own-their-sql.md).
  Requests have dedicated input types. Service results supply response schemas unless the wire
  representation differs.
- Errors use `application/problem+json`. Clients branch on HTTP status and
  [stable error codes](../../apps/server/src/shared/error_code.rs). Human-readable details can change.
- The [Rust runtime](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md) owns
  authenticated calls, session renewal, retries and sync. The [TypeScript client](../../packages/api-contract/src/client.ts)
  handles requests that need no account, including server discovery and opening share links.
- [Generated definitions](0012-one-generated-definition-per-cross-language-type.md) follow
  the contract. CI checks route coverage, generation and compatibility against the
  [recorded exceptions](../openapi-breaking-changes.md).

## Writes and retries

Conditional item writes use ETags and `If-Match` where the operation requires a version.
For tracked writes, `Idempotency-Key` carries a stable operation ID. The
[server](../../apps/server/src/domains/operations/mod.rs) binds that ID to the user and
request fingerprint. It commits the effect or terminal rejection, associated events and
outcome together. A lost response can be recovered by replay or lookup. A failed transaction
leaves no outcome. Requests that return one-time secrets reject this header.
[Rotation plans](0013-rotation-plans-coordinate-vault-key-rotation.md) have their own replay rules.

Use explicit bulk operations instead of a generic batch endpoint. The server
[limits](../../apps/server/src/http/limits.rs) item ciphertext to 1 MiB and an import request
to 200 items and 16 MiB. Attachment bodies use separately authorized transfers.

[A vault and a person hold a limited amount](../../apps/server/src/domains/vaults/room.rs), so that
nobody fills the disk of everyone else. A write that does not fit gets the retained rejection
`limit_reached`, and its content waits on the device. Outcomes stay for the life of the user, because
a device may ask for one at any time. So whoever has made 20,000 changes in the last hour waits:
the next one gets `429` and decides nothing. A batch counts once it is applied, so the last one
can go a little beyond that.

## What browsers may keep

Authenticated responses use `Cache-Control: no-store`. So do website icons and the pictures of
vaults and teams: a browser would keep their addresses readable on the disk, and these name the
websites that somebody has a login for. Clients keep the pictures in memory until the next lock.

## Sync after interruptions and restores

[Server-sent events](../../apps/server/src/domains/sync/sse.rs) notify clients of changes.
Durable sync reads paged HTTP bootstrap and change responses. The previous replica remains
available until the replacement is complete.

A [cursor](../../apps/server/src/domains/sync/records.rs) identifies a history, position and
event. An expired position requires a fresh snapshot. A different history or a conflicting
position in the retained log also sets `wasRestored`. Core can then compare local data with
the restored state and distinguish subsequent deletions from work the server lost.

Bittery’s [built-in recovery and rollback](../../apps/server/src/data_folder/backup.rs) and
the [Docker Compose restore command](../../deploy/docker/bittery) change the history ID
to force reconciliation. A [planned move](0020-one-container-brings-its-own-postgres.md)
preserves history.

Restoring a database snapshot directly can preserve the history ID and the last event a
device read while losing a later acknowledged write. [Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/sync.rs)
requests a fresh snapshot if it reaches the end of the log without seeing the expected
events for the item or vault IDs it tracks in `unread`.
[Runtime tests](../../packages/client-runtime/crates/bittery-client-core/src/runtime/restored_server_tests.rs)
cover both missing changes and older snapshots.
