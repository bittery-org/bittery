# The address opens the server

A person with the whole address can reach sign-in. Opening an account still requires its
credentials. The address carries one shared secret per server so a new device can reach a
private installation without a VPN, client certificate or separate identity provider.

```text
https://bittery.example.com/open#<secret>
https://bittery.example.com/open#<secret>/<invitation-token>
https://bittery.example.com/open#<secret>?pin=<hex>
```

The [address parser](../../packages/shared/src/server-address.ts) separates the secret from
the invitation token or certificate pin. Putting these values in the fragment keeps them out
of the initial HTTP request path. [Web](../../apps/web/src/lib/door.ts) removes the fragment
from the address bar and exchanges the secret for an HTTP-only cookie. Native apps send the
secret in the `Bittery-Door` header. Protect copied addresses, browser history and header logs.

The server can show the address again, so it keeps `BITTERY_DOOR_KEY` as recoverable
configuration, separate from [token digests](0003-secret-tokens-are-stored-only-as-digests.md).
An unpaired container can print a newly generated address on first start. With a pin,
[startup](../../apps/server/src/app/startup.rs) directs the operator to `bittery address`.
Replacing the secret requires distributing the new address. It changes no account identity
or remembered [recipient keys](0017-the-server-is-trusted-for-the-keys-of-other-people.md).

## Which requests get through

A proxy and the application can interpret the same path differently. The
[server](../../apps/server/src/domains/door/mod.rs) checks the matched route and method before
reading the body. The API admits the following requests without the shared secret or cookie.

- `GET` and `HEAD` for `/`, `/healthz` and `/api/meta`.
- Four share link operations when the administrator allows recipients.
- Pictures with a derived credential and local file transfers with a valid signed request.

[Static Web files](../../apps/server/src/http/web_app.rs) are served separately. The server
remains visible to the network. A private network can further restrict who reaches it.
See [exposure and secret replacement](../../SECURITY.md#who-reaches-the-server).

## Pairing a native Device

A trusted link or QR code can pin the SHA-256 digest of the leaf certificate’s DER
SubjectPublicKeyInfo. Desktop, Android and iOS then require that key and check the host,
validity, usage and handshake signature before sending HTTP data. The pin replaces issuer
trust for that endpoint. Separate object storage uses system trust. Web always needs
browser trust. An approved [extension](0004-reachable-desktop-app-owns-lock-state.md)
uses Desktop’s connection.

Without a pin at first setup, native clients use system trust. Omitting a saved pin later
cannot remove it. Changing it requires the new code from a trusted source, confirmation
and successful sign-in. Existing sessions retain their own trust until then.
See [connecting to a private server](../../SECURITY.md#connecting-to-a-private-server).

## Additional direct routes for a paired Account

An unlocked account can add an [HTTPS route](../../packages/client-runtime/crates/bittery-client-core/src/runtime/server_routes.rs)
to the same server. A new pairing link must match the saved key and secret. A bare route
supplies only an origin. Discovery on an approved Wi-Fi network is a hint. Every route
must pass the same key and host checks, including for pictures and file transfers.

Only a connection failure before sending a request permits trying it on another route.
After that, the [operation’s retry rules](0011-axum-rest-openapi-replaces-qubit.md) apply.
Changing routes cancels outstanding attempts and the event stream. Account identity, the
replica, session and trust settings stay intact. A key mismatch may still allow
[offline password unlock](0015-keep-biometric-unlock-local.md). The warning and pin remain.

## Links for people outside

An operator can publish a separate HTTPS origin for recipients while keeping sign-in,
invitations, pairing and sync private. The [recipient listener](../../apps/server/src/app/share_listener.rs)
serves only the share page, its assets and four recipient operations. It has its own router
and proxy settings. The proxy must serve the page faithfully and replace forwarding headers.
The recipient’s browser opens the encrypted snapshot locally.

By default a standalone server uses `WEB_APP_URL`. [Desktop’s built-in server](0020-one-container-brings-its-own-postgres.md)
needs a separate address to create links. Its recipient listener binds to loopback behind
a browser-trusted HTTPS proxy. Enabling or changing the address requires the master password
of an unlocked local account. Approval survives a lock or restart. Removing that installation
or wiping the device withdraws approval.

Both listeners use the same database, rate limits and administrator switch. Either can
accept any live link. Turning off publication closes the separate listener. To invalidate
a link, revoke it. See [recipient access](../../SECURITY.md#links-for-people-outside).
