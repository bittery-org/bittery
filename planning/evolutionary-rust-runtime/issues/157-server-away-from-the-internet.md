# 157 — A Server that answers only its own people

Status: resolved
Blocked by: none

What only a real project on Railway can prove belongs to [159](159-railway-template.md).

A new Server is closed. Its address has a secret part behind the `#`, `https://bittery.example.com/open#<20 characters>`,
and without it the Server answers only what a share link needs
([ADR 0018](../../../docs/adr/0018-the-address-opens-the-server.md)). The maintainer has a prototype in the Git-ignored
folder `docs/design-explorations/server-zugang/`.

- **The lock is in the Server**, before anything reads the database. It takes the secret from the header `Bittery-Door`
  or the cookie and decides on the matched route and method, never on the text of the path. Open without it: `/healthz`,
  `/`, `GET /api/meta` and the four `public/share-links` operations. Everything else gets one answer with its own error
  code. `BITTERY_DOOR_KEY` is required everywhere, also in development.
- **`/open`** is a page of Web. It takes the secret out of the address bar and sends it as the header to
  `POST /api/v1/door`, which is behind the lock and answers with the cookie `__Host-bittery-door` (`HttpOnly`, `Secure`,
  `SameSite=Lax`, 400 days, renewed with a Session). No limit on tries, because nobody guesses 99 bits.
- **The closed page** is the same page. It says when the part behind the `#` is missing, takes a pasted address and names
  the ways back: Invitation, Emergency Kit, another device, `./bittery address` or Railway's `BITTERY_ADDRESS`.
- **Core** keeps the secret beside the Server address, not in it, so Accounts and remembered keys depend on the address
  alone. It sends the header to its own Server only. The stored secret changes only after a sign-in with the new one.
- **Pictures:** an `<img>` in Desktop and the Extension cannot send a header. `GET /cdn/…` and `GET /favicon/…` also
  accept `?k=`, an HMAC-SHA256 of a fixed text under the secret, which opens nothing else. Core adds it, never to the
  addresses of the storage.
- **Invitations** are `/open#<secret>/<token>` and go on to `/invite#<token>`. The three `public/team-invitations`
  operations take the token in the body, and no redirect carries it in a query.
- **The whole address** stands in Invitations, on the Emergency Kit and under "Devices", never in a share link.
  After the first sign-in Web offers once to copy it.
- **Desktop** asks for the address first: pasted once, or read from the kit. "Open in the desktop app" stands beside the
  copy button and starts `bittery-app:open?server=<address>`. Any website can do that, so the app shows the host large, in
  ASCII, and sends and changes nothing before the person agrees. `bittery:` stays unregistered: kits carry keys in it.
- **"Who gets in?"** for administrators: the address, a switch that also closes share links, and a check without the
  cookie. The answer of the lock means "closed from here", an ordinary one "open", anything else "unclear".
- **Setup:** the installer makes the secret, knocks without it and stops Bittery if that gets in; `./bittery` has
  `address` and `update`. The Railway template makes it with `secret()` and shows the address in `BITTERY_ADDRESS`.
  Caddy writes unknown headers with every 502, so the bundled one leaves `Bittery-Door` out.
- **Guide:** a private network is clearly stronger; browser histories keep the address; own proxies must not log headers.

## Done when

- A Server test walks every route without the secret, also with encoded slashes and dots; only the listed ones answer.
- A Core test finds the same Account and keys after the secret changed, and no secret in a request to another origin.
- Browser tests open an Invitation from another site, a cut-off address and a share link, and find no secret and no
  Invitation token in any path, query or `Referer`. Desktop and the Extension sign in and show pictures.
- In the Desktop app a link from a website sends nothing until it is confirmed and leaves an existing Account as it was.
- A fresh machine and a fresh Railway project are closed after the documented steps.
