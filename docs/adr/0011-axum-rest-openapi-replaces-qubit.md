# Axum REST and OpenAPI replace Qubit JSON-RPC

Status: Accepted and carried out. Since [ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md) the
Runtime talks to the Server, with types from the same OpenAPI document. The facade in `packages/api-contract` is left
for the questions of a page that need no Account.
Amended on 2026-12-26: an answer type belongs to the service and is the contract at the same time. A type of its own is
only for an answer where the two differ. Requests keep their own types, because these refuse unknown fields and carry
the limits.
Amended on 2026-12-28: icons and pictures are `no-store` too, and a Vault and a person have a limit.

## Context

Bittery exposes 113 Qubit procedures through `/rpc`. Qubit owns handler registration,
jsonrpsee integration, JSON-RPC behavior, batching, Rust-to-TypeScript generation and the
TypeScript client. Bittery has already vendored and patched Qubit after dependency and
correctness failures.

There are 45 queries, 68 mutations and no subscriptions. Realtime sync already uses
authenticated SSE outside Qubit. Four clients share `packages/core` and connect to
arbitrary self-hosted servers. There are currently no users or deployed compatibility
obligations, so a coordinated pre-launch cutover is possible.

[ADR 0002](0002-server-services-own-their-sql.md) requires domain services to retain SQL
ownership. [ADR 0003](0003-secret-tokens-are-stored-only-as-digests.md) requires out-of-band
secret tokens to be stored only as digests and disclosed once.

## Decision

Bittery will replace `/rpc` with a versioned HTTP API rooted at `/api/v1`.

Runtime routing, extraction and middleware will use Axum and Tower directly. The API will
use resource-oriented HTTP methods where their semantics are honest and explicit command
resources for sign-in ceremonies, recovery, invitations, key rotation and other
workflows.

The Rust transport module is the API authoring source. It owns the Serde request types, Axum
route registration and OpenAPI metadata. An answer type belongs to the service, which derives its
schema, and never to the database. Services retain authorization rules and SQL ownership.

A deterministic OpenAPI 3.1 document will be generated and committed. Utoipa and
utoipa-axum will be used for route and schema registration, with exact version pins. Because
generated schemas cannot be assumed to reproduce every Serde edge case, input and output
DTOs are separate and contract fixtures validate actual serialization and deserialization
against the generated schema.

TypeScript types will be generated with `openapi-typescript`. `openapi-fetch` will be used
only inside `packages/api-contract`. All clients consume a handwritten Bittery facade that
owns authentication, session refresh, version negotiation, errors, retries, query keys and
domain-level operations.

Authenticated device sessions continue using bearer tokens. Middleware resolves a typed
`AuthenticatedPrincipal`. Service-account principals are reserved for a future decision but
are not exposed in v1.

Errors use RFC 9457 `application/problem+json`, normal HTTP status codes and stable Bittery
error codes. Human-readable detail is never parsed by clients.

PATCH uses JSON Merge Patch tri-state semantics. Syncable resources use client-generated
IDs. Optimistic concurrency uses ETag and If-Match. Generic batching is removed. Retryable
non-idempotent commands may use a documented `Idempotency-Key` contract, except operations
returning one-time secrets.

The original response-cache claim/lease protocol was superseded by retained semantic Operation
outcomes, implemented in `apps/server/src/domains/operations`.
Item, Share, Vault, Import, and Rotation writers commit their effect or terminal rejection together
with audit, Sync, and the User-scoped outcome. Replay and lookup return that retained answer;
transaction failures retain nothing. The separate account-deletion proof and one-time-secret
header refusal remain in force. The unused response cache is gone.

All collections are cursor-paginated and bounded by record count and serialized bytes.
Encrypted item ciphertext is capped at 1 MiB. Bulk import is capped at 200 items and 16 MiB.
What a Vault and a person can hold is in `domains/vaults/room.rs`. A write that does not fit gets the retained
rejection `limit_reached`, so its content waits on the Device. Outcomes stay for the life of the User, because a
Device may ask for one at any time. So whoever has made 20,000 changes in the last hour waits: the next one is answered with
`429` and decides nothing. A batch counts once it is applied, so the last one can go a little beyond that.
Attachments continue using authorized presigned storage transfers.

SSE remains the only realtime transport. It carries notifications and control events, not
authoritative data. Durable sync uses cursor-paginated HTTP bootstrap and change endpoints.
A full bootstrap replaces the cache in one step, after every page has arrived. The previous
offline cache remains usable until then.

A place in the event log is the event that a Device has read up to: its number and its own random ID. It counts
for every User, also for one who sees none of the events. The log keeps 30 days and always the last event before
that. If the Server has exactly this event, the Device goes on from there. If it has another one at that number,
or none yet, it was restored from a backup, in whichever way, and the answer says so with `wasRestored`. Then
the Device compares, and keeps what the Server has lost. The answer also names the place before the whole log,
so the Device reads there what somebody has ended since the restore, and does not keep that. If the number is
older than the log, the Device loads everything again, and what is missing was deleted. Every deletion has to
write an event, because a Device takes whatever is missing without one for lost.

`./bittery restore` also gives the log a new ID with `UPDATE sync_history SET id = DEFAULT`, which stands in every
place. A place with another ID is answered with `wasRestored`, even if its event is still there. A Device can
already have something whose event it has not read yet: the Server confirmed its change after the backup was made,
and the Device has read only up to an event before it. So after `./bittery restore` every Device compares
everything once.

A backup that somebody puts back in another way keeps the ID of the log. So a Device notes what it has changed
itself until the log names it, and compares everything once if the Server says that there is nothing new.

`GET /api/meta` advertises supported API majors, preferred major, capabilities and protocol
limits. `/api/v1` is additive and independent of the product release number. Future
deprecation uses standard `Deprecation` and `Sunset` headers.

All authenticated and authentication-related responses use `Cache-Control: no-store`.
`GET /api/meta` also uses `no-store` so compatibility and capability decisions cannot use stale
deployment metadata. Website icons and the pictures of Vaults and Teams use it as well: a browser would keep their
addresses readable on the disk, and these name the websites that somebody has a login for. Clients keep the pictures
in memory until the next Lock. Tracing uses W3C Trace
Context plus a server-generated Bittery request ID.

Non-loopback HTTP is rejected by default. Self-hosted operators may explicitly enable
insecure transport, and each affected client account must confirm it. Recommended
deployments pin server and web to the same release rather than using `latest`.

The implementation will be completed on a dedicated branch and merged as one coordinated
pre-launch cutover. No production dual stack will be maintained. Database changes required
by the transport rewrite must be additive and backward-readable. After the first REST
release, rollback targets a previous REST server, not Qubit.

## Consequences

Qubit, jsonrpsee, ts-rs API generation, JSON-RPC batching and the generated Qubit client are
removed.

The transport layer gains additional DTO and mapping code. This is intentional: wire
representation, bounds, nullability and security behavior become explicit.

HTTP caching, status codes, conditional requests, rate limiting, tracing and pagination
become endpoint-specific and observable.

The checked OpenAPI artifact becomes a compatibility boundary. CI rejects nondeterministic
generation and breaking `/api/v1` changes.

Screens cannot rely on unbounded server responses. Offline screens read the local cache
while background sync drains paginated server data.

## Rejected alternatives

- A maintained Qubit fork retains framework ownership and bus-factor risk.
- Direct jsonrpsee retains RPC semantics but does not solve TypeScript/OpenAPI, caching,
  versioning or structured HTTP behavior.
- A thin internal RPC layer recreates the same framework responsibilities.
- rspc/Specta substitutes another small RPC framework without improving the long-term HTTP
  and public-contract boundary.
- A generic REST batch endpoint recreates RPC and is not permitted.

## Verification

The cutover requires deterministic OpenAPI and TypeScript generation, OpenAPI
breaking-change checks, Serde/schema fixtures, route/spec coverage, live-Postgres
authorization tests, cross-client conformance, sync failure injection,
upload/CDN/webhook security tests and packaged self-host deployment tests.
