# Bittery is self-hosted

People run the server themselves or choose a hosting provider. Bittery operates no hosted
account service. There are no subscriptions, license checks or paid feature tiers. Keeping
one product avoids separate registration, billing and entitlement rules.

The first user to [register](../../apps/server/src/domains/auth/registration.rs) becomes the
team owner. Further users need invitations. Team and vault roles govern access.

A server can run [inside Desktop or on another machine](0020-one-container-brings-its-own-postgres.md).
Choosing an existing address in Desktop requires no local server. Web uses its own origin.
Native clients can [pair with a server](0018-the-address-opens-the-server.md). The extension
uses the accounts approved in [Desktop](0004-reachable-desktop-app-owns-lock-state.md).

Capabilities depend on the deployment. For example, the built-in server sends no email
and needs a separate address for share links. [Server metadata](../../apps/server/src/http/openapi.rs)
lets clients recognize available features, including after a move.
