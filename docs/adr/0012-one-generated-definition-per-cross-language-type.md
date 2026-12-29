# Generate cross-language types from their source

A role, request or response copied by hand can continue compiling after the producer changes
its meaning. Keep one definition at the producing boundary and generate the representations
used by other languages. Handwritten application code can alias, narrow or adapt those types.

## Which contract to change

| Boundary | Source and consumers |
| --- | --- |
| [HTTP API](0011-axum-rest-openapi-replaces-qubit.md) | Rust routes and schemas produce OpenAPI. `openapi-typescript` generates TypeScript. The [runtime generator](../../packages/client-runtime/scripts/generate-server-contract.mjs) selects the server types Core consumes. |
| Runtime requests, responses and views | Rust definitions produce [JSON Schema and TypeScript, Kotlin and Swift types](../../packages/client-runtime/generated/runtime-protocol). This includes import previews and Desktop–extension messages. |
| Local storage and transport | The runtime also defines separate [persistence](../../packages/client-runtime/generated/persistence), [platform storage](../../packages/client-runtime/generated/platform-storage) and [HTTP transport](../../packages/client-runtime/generated/http-transport) contracts. |
| Native and WebAssembly calls | UniFFI generates native bindings during mobile builds. [wasm-bindgen](../../packages/crypto/core/BUILD.md) exposes the browser runtime. These bindings carry the runtime protocol. |
| Desktop commands | ts-rs generates the [TypeScript command surface](../../apps/desktop/src/generated) for Tauri. This interface is local to Desktop. |

The choice of generator follows the boundary. OpenAPI describes the public HTTP contract.
Tauri commands and native calls do not need public endpoints. Account and vault cryptography
remains in [Rust](0001-single-rust-crypto-core-for-every-platform.md).

## Preventing drift

Use generated types for closed sets such as [roles and categories](../../apps/server/src/db/enums.rs)
and [error codes](../../apps/server/src/shared/error_code.rs). A [facade](../../packages/api-contract/src/facade-types.ts)
can give them shorter names. A host owns its own UI state. If a package cannot depend on a
generated type, check the local declaration with a [compile-time assertion](../../packages/api-contract/src/errors.drift-guard.ts).

Change the source, regenerate and commit the tracked outputs. Run `pnpm contracts:check`
for the API and `pnpm --filter @bittery/client-runtime check:contracts` for the runtime.
[CI](../../.github/workflows/ci.yml) also compares the tracked WebAssembly and Desktop bindings
with fresh builds.
