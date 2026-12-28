# The address opens the Server

Since ADR 0017 a Server deserves that strangers cannot reach it, and since ADR 0016 everybody who runs one does so alone,
often without knowing networks. So the address of a Server has a secret part, and without it the Server answers only the
page of a share link. People get the whole address with their Invitation and find it on their Emergency Kit. Nobody
installs or pays for anything.

    https://bittery.example.com/open#k7qm-x2pd-9rtw-h4vz-c3nb

- **One secret for a Server**, made at the installation. It is a first door and replaces neither the sign-in nor any key.
  Whoever knows it can reach the sign-in, as everybody could before.
- **The Server checks it, and nothing in front of it does.** A proxy compares the path after cleaning it and passes on the
  raw one, so a rule there can let through what it means to stop. The Server decides on the route it matched, and that
  works behind Caddy, Railway and any other proxy.
- **It stands behind the `#`,** like the key of a share link, because no browser sends that part. Clients show it in a
  header, and Web exchanges it once for a cookie. So it is in no path, where hosts such as Railway log it for months. The
  token of an Invitation moves there too.
- **It is not part of who an Account is.** Core keeps it beside the address, so that a new secret changes neither Accounts
  nor the keys that a Device remembers for other people.
- **It is configuration, like `JWT_SECRET`,** and not a token in the sense of ADR 0003: the Server has to show it to
  whoever came in with it, so it cannot keep only a digest. That needs no Session, because a kit is written before its
  Account is there. It never reaches the database.
- **In one container the Server makes it** at the first start (ADR 0020) and keeps it in the data folder. Its log shows the
  whole address that one time, because there is nobody else to say it. `bittery address` shows it later.
- **There is no switch to turn it off.** Share links can be closed as well.

**Rejected.** The secret in the path: simpler, because pictures and every client would work as they are, but every proxy
on the way writes it down. A private network such as Tailscale as the default: it is clearly stronger, because strangers
find nothing, but every person needs one more app and account on every device, and companies pay for each person. The
guide explains it for those who want it, and the lock stays on. A tunnel with a sign-in in front, such as Cloudflare
Access: the connection ends at the provider, who could change the Web app, and our own clients would have to learn its
sign-in. Client certificates: people cannot be expected to install them in a browser and on a phone. A
secret for each person: it needs a database query before the lock, and removing somebody from the Team already ends
their Sessions and their access to shared Vaults.

**Consequences.** The machine stays visible, and strangers reach the code that reads requests and the operations of a
share link. A mistake in the lock has nothing behind it, so a test walks every route. The bundled object storage and
the attachments in a data folder are protected only by their signed addresses. Browser histories keep the whole address, and a proxy that logs headers keeps
the secret; the bundled Caddy leaves it out. A program that cuts a link at the `#` breaks it, so the page says so and
takes a pasted address. Pictures in Desktop cannot send a header and use a derived key that opens only
them. Until clients can change the secret by themselves, a new one means that everybody opens the new address and signs
in again in apps. A client that asks for the address of a Server, as in ADR 0016, asks for the whole one.

## Pairing a native Device

The terminal and the admin page can show `/open#<secret>?pin=<hex>` as a link and QR code. Both
parts stay in the fragment. Only the secret goes into the door header. The pin is SHA-256 of the
leaf certificate's DER SubjectPublicKeyInfo. It authenticates the endpoint only when the person
gets the code from a trusted source. It conveys no Account Secret Key, Session or private key.

Core keeps the pin with the Account's address. Native TLS checks the key, host, validity, usage and
handshake signature before the first HTTP byte. A scan replaces CA trust for this endpoint, even
for a publicly trusted certificate. Connections with different trust never share a pool. A plain
first address uses system trust. Omitting the pin later cannot clear one. Typing another origin cannot
inherit the door secret. A replacement needs the exact new code, confirmation and successful sign-in.
Existing Sessions retain their own trust until then. Separate object storage uses its own system trust.

Web always needs HTTPS the browser trusts. A QR code cannot change a browser's trust store.

An approved Extension can use a paired Account through Desktop (ADR 0004). Desktop's Core
checks the Server key and owns the Session. The Extension never receives the pairing address
or connects to the Server, so the browser does not need to trust the Server's certificate.

## Additional direct routes for a paired Account

An unlocked native Account can explicitly add an HTTPS origin. A fresh pairing link must agree
with the stored key and secret part. A bare route supplies neither. Verify the destination host
and the stored key before HTTP, including when adding a route, on fallback, and for pictures and
folder transfers. Never teach trust from a response, a redirect or discovery. An incorrect key
cannot change an existing pin. Replacing a key still needs the pairing ceremony above.

Only a connection failure before sending a request permits trying it on another route. Once an
HTTP request may have reached the Server, the usual rules for that operation decide how to recover.
A new route changes no Account identity, KDF profile, Session or known keys.

The issuing Account owns the route set for the whole operation, including its file grants.
Changing the set cancels outstanding attempts and its event stream. Store Server pictures under
the paired origin. A private Desktop address may also be rediscovered over local DNS. Treat a
discovered IP as an untrusted hint and check the same key and the IP in the certificate. If a
reassigned address presents a different key, local master-password verification can still open
the existing offline copy. Leave the key warning in place until the paired Server is verified.
No local unlock changes a pin or sends credentials to the reassigned address.

## Links for people outside

An operator may give recipients their own HTTPS origin on a different host. Only this
address goes into new share links. Invitations, pairing, sign-in, storage and Sync keep
their private address. Without this setting an ordinary Server keeps using WEB_APP_URL
for links and opens no other port. On this computer in Desktop, there is no usable
private Web address, so creating links waits until the person turns this on.

An address controls where every new link opens. In Desktop, Core checks the master
password of an unlocked local Account before enabling or changing it. Lock and restart
preserve this choice. The saved approval names the local Account installation that gave it.
Core withdraws publication during removal of that installation or a Device Wipe. A new
sign-in after removal has another local Account ID, so a failed unlink cannot give the
new installation the old approval. A temporary setup cannot resume publication.
Turning off the switch closes the socket even if saving the change fails. Desktop warns
the person in that case, because a restart could resume the address.

The operator terminates browser-trusted HTTPS and forwards only to a separate HTTP
listener. Desktop binds it only on loopback. A pairing code cannot confer browser trust.
There is no hosted copy or relay. The proxy must be trusted with the page that opens the
Item and must replace forwarding headers with the visitor's address. Proxy trust for
this listener is independent of the private one.

The listener has its own router with just the share page, its own build of the assets
and four recipient operations. It has no Web fallback, door, Session handling or metadata
endpoint. The browser uses Web’s WASM module to open the Item. Desktop bundles that
page alongside its Server resources, outside the window’s files. The window still
uses native Core. Changing Host or presenting the secret part can never select another router.
Both addresses use the same database, rate limits and administrator switch. Closing
links now stops every recipient, even someone with a door cookie.

Existing links still work at their private address. Either host accepts any live link,
including one made before publication. Turning publication off removes that listener.
It does not revoke a link. Revoke links that should stay closed before publishing again
or moving to a different host.
