# Deploy and Host Bittery on Railway

**Bittery** is a password manager for you, your family or your company, on a server of your own. Passwords, notes, cards and
files are encrypted on your device before they reach the server.

## About Hosting Bittery

One click starts everything, and there is nothing to fill in. When it is ready, open the service **Server**, look at its
variable **`BITTERY_ADDRESS`** and open that address in your browser. The first person who signs up becomes the administrator.

The address has a secret part behind the `#`. Without it, strangers get no further than a closed page. Keep the whole address:
you need it for every new device, and everybody you invite gets it with the invitation.

The template starts five services and a bucket:

- **Caddy** is the only public one and leads visitors to the others.
- **Server** keeps the encrypted data and checks who may see it.
- **Web** is the app in the browser.
- **Postgres** and **Valkey** belong to the server.
- **Bucket** holds files, encrypted.

## Common Use Cases

- A team shares passwords without giving them to a password service.
- A family has its own vaults and a shared one.
- Somebody wants to try Bittery before they run it on their own machine.

## Dependencies for Bittery Hosting

- The PostgreSQL of Railway, Valkey and a bucket. All of them are in the template.

### Deployment Dependencies

- [Guide for Railway](https://bittery.com/docs/self-hosting/railway): costs, updates and backups
- [Who gets in](https://bittery.com/docs/self-hosting/address): the secret part of the address
- [All settings](https://bittery.com/docs/self-hosting/configuration)
- [Source code](https://github.com/bittery-org/bittery)

### Implementation Details

**Server** and **Web** must have the same release. Change both images together and never use `latest`.

Email needs the Pro plan, because Railway allows SMTP only there. Everything else works without it, except recovering an
account and share links for certain people.

Railway stands between you and your server. Your passwords are encrypted before they get there, but in the browser you use the
app that comes from there. Whoever does not want that uses the desktop app or a machine of their own.

## Why Deploy Bittery on Railway?

Railway is a singular platform to deploy your infrastructure stack. Railway will host your infrastructure so you don't have to
deal with configuration, while allowing you to vertically and horizontally scale it.

By deploying Bittery on Railway, you are one step closer to supporting a complete full-stack application with minimal burden.
Host your servers, databases, AI agents, and more on Railway.
