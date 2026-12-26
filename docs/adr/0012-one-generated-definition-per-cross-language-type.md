# One generated definition per cross-language type

A concept that has a Rust definition has exactly one TypeScript definition, and that
definition is generated. Hand-written TypeScript may alias it, narrow it or brand it. It may
not restate it.

Bittery crosses the Rust/TypeScript boundary in four places, and each one already has a
generator: the HTTP API (`openapi.v1.json` → `openapi-typescript` → `packages/api-contract`, and for the
Runtime `generate-server-contract.mjs` → Rust), the functions of the Runtime in the browser (wasm-bindgen →
`packages/crypto/wasm/generated`), the Tauri command surface (ts-rs → `apps/desktop/src/generated`) and the protocol
of the Runtime (JSON Schema → TypeScript, Kotlin and Swift in `packages/client-runtime/generated`). The crypto core has
no boundary of its own: only the Runtime and the Server call it, in Rust. Before this record, generated shapes were
routinely re-typed by hand downstream of the generator — `packages/shared/vault-mapping.ts` restated
the vault shapes, `packages/types` restated fourteen uniffi records, `auth-service.ts`
restated the login responses, and the Tauri commands had no TypeScript representation at all.
The duplicates were not wrong when written. They drift, silently, in the direction that
matters least until it matters most: a role string, a KDF parameter, a login response.

The four layers below are exhaustive. Every type belongs to exactly one of them, and the
layer decides who is allowed to write it.

**Generated wire types** are produced by a generator from a Rust definition and committed.
These include the import formats, previews and drafts that cross the Runtime boundary.
The Rust Runtime reads third-party files and maps their fields once for all hosts.
Nobody edits them and nobody re-declares them. **Facade types** — `api-contract/facade-types.ts`
for the server — give the generated shapes
ergonomic names and retype the fields the wire spells as strings into `Date`, `bigint` or a
branded id. They are thin by construction: an alias, an `Omit`, an intersection. **Client
domain types** local to one host, such as a file picker or an export layout without a Rust
definition, are hand-written. **App and view types** are props, route state and view models; they never
name a server shape.

Where a package genuinely cannot import its generator's output, restating the shape is allowed and a compile-time drift
guard is mandatory: a type-only assertion that fails the build when the generated shape moves, as in
`packages/api-contract/src/errors.drift-guard.ts`. A restatement without a guard is the defect this record exists to prevent.

Generation is only as good as its enforcement, so the drift checks are part of the decision
rather than a consequence of it. CI runs `check:generated` for the TypeScript API types,
diffs freshly generated wasm-bindgen and ts-rs bindings against the committed ones, and rejects
breaking changes to `/api/v1`. Closed sets — roles, item categories, sync event types,
error codes — are Rust enums that reach OpenAPI as string enums, so the
client unions are generated rather than typed twice; `apps/server/src/db/enums.rs` is their
single home.

ts-rs returns for the Tauri seam only. [ADR 0011](0011-axum-rest-openapi-replaces-qubit.md)
removed ts-rs along with Qubit because it was generating the *API* client, where OpenAPI is
the better contract: it is language-neutral, versioned and publishable, and self-hosted
operators consume it. None of that applies to a command surface that is private to one app. What
the desktop app and the browser extension send each other is part of the Runtime protocol
(`FromDesktopApp`, `ToDesktopApp`), and is generated with it. OpenAPI remains the only contract for
`/api/v1`, and ts-rs is confined to seams that never leave the machine.

The cost is real: a schema change now fails the build in more places, and adding a route
means regenerating two artifacts and bumping the count assertions in
`apps/server/src/http/openapi.rs`. That checkpoint is deliberate. The alternative — letting
each client keep a private copy of the server's mind — is how a zero-knowledge product ends
up decrypting with the wrong parameters.
