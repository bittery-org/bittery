# One Rust runtime for all clients

The [client runtime](../../packages/client-runtime/CONTEXT.md) owns authentication, live keys,
the local replica, pending operations and sync. Sharing this implementation prevents clients
from making different decisions about locks, offline writes and retries. We kept the existing
applications and server while replacing the TypeScript implementation. This supersedes
ADRs 0005 through 0010.

## Runtime boundaries

- [Web](../../packages/client-runtime/src/web/composition.ts) runs a worker per tab. Tabs
  share persistent account data, coordinate writes and propagate locks. Each has its own session.
- Desktop, Android and iOS embed [native Core](../../packages/client-runtime/crates/bittery-client-native).
  [iOS AutoFill](../../packages/client-runtime/crates/bittery-client-core/src/runtime/answering.rs)
  runs in another process. It starts locked, opens the app’s store and can answer a limited set of
  requests without creating, renewing or ending a server session.
- The [browser extension](0004-reachable-desktop-app-owns-lock-state.md) uses Desktop’s runtime.
  A recipient opening a share link needs no account runtime.

Hosts provide platform services such as storage and network I/O. User interfaces issue
[typed requests](0012-one-generated-definition-per-cross-language-type.md) and receive views.
The UI API exposes neither session credentials nor live master unlock, vault or account
private keys. An Emergency Kit and a password-confirmed export deliberately disclose the
material the user asked to save. Handle those files as secrets.

## Local presentation

Web and Desktop already have decrypted items for display. They group and search them and
evaluate password quality in TypeScript to avoid a worker round trip per keystroke and shipping
the rating dictionaries in WebAssembly. Mobile hosts ask Core. Shared examples check
[list and search](../../packages/client-runtime/item-list-cases.json),
[password reports](../../packages/app/src/security/password-report.cases.json) and
[priorities](../../packages/app/src/security/protects.cases.json) across implementations.
