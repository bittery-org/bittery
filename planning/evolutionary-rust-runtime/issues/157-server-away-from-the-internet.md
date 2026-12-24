# 157 — A Server that strangers cannot reach

Status: needs-info
Blocked by: 135, 136

For later, once the Runtime and the new design are done. Whoever cannot reach a Server cannot attack it, and since
[ADR 0017](../../../docs/adr/0017-the-server-is-trusted-for-the-keys-of-other-people.md) a Server deserves that. Today the
guide knows one way: a public address, ports 80 and 443 and a certificate from Let's Encrypt.

- **A guide that recommends the private way first.** A private network such as Tailscale or WireGuard: only devices of the
  Team reach the Server, and Web, Desktop, Extension and native apps need nothing new, because the network lies below them.
  Tailscale can also provide the certificate. Try each step on a fresh machine, with all clients.
- **The public way stays**, with a list of what belongs to it: updates, firewall, SSH only with keys, backups.
- **Say what a tunnel does not do.** Cloudflare Tunnel hides the address of the machine, but the name stays open to
  everybody unless Cloudflare Access stands in front. Find out whether Desktop, the Extension and the native apps get
  through its sign-in, and whether Cloudflare sees the traffic in plain text.
- **Share links are the hard part.** They are for people outside, for example customers. Idea: a second public address that
  forwards only what the page of a share link needs, while everything else stays private. Bittery then needs a setting for
  the address in share links. Invitations need the network first, so the guide says to add the device before the link.
- **Nothing of our own.** A tunnel or a VPN is a product of its own with its own weaknesses. Bittery uses what exists.

**To decide:** which of these the installer offers, and whether the second address for share links is worth it.

## Done when

Somebody follows the guide on a new machine and uses all clients, while a scan from outside finds no open port. If the
second address is built, a share link works from outside and every other address answers nothing.
