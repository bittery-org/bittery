<h1 align="center">
  <a href="https://bittery.com"><img src=".github/readme/bittery.svg" width="384" alt="Bittery"></a>
</h1>

<p align="center">
  <strong>Passwords and passkeys on&nbsp;your&nbsp;own&nbsp;server.</strong><br>
  Bittery is an open-source password manager with end-to-end encryption and offline access.
</p>

<p align="center">
  <a href="#get-started"><strong>Get started</strong></a> &nbsp;·&nbsp;
  <a href="https://bittery.com/apps">Apps</a> &nbsp;·&nbsp;
  <a href="https://bittery.com/docs">Docs</a> &nbsp;·&nbsp;
  <a href="#security">Security</a>
</p>

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset=".github/readme/login-dark.png">
  <source media="(max-width: 600px)" srcset=".github/readme/login-light.png">
  <source media="(prefers-color-scheme: dark)" srcset=".github/readme/vault-dark.png">
  <img src=".github/readme/vault-light.png" width="100%" alt="Bittery showing Lena’s GitHub login in her Private vault, with a masked password, a one-time code and the Work tag.">
</picture>

**What does Lena’s server see?** A starred login in a vault called *Private*. If Lena loads [website icons](SECURITY.md#website-icons), her server also sees a request for `github.com`.

Before syncing, her device encrypts the username, the password and the secret behind the six-digit code. Even the *Work* tag is encrypted. A copy of the server database alone can’t reveal any of them.

## Get started

Choose where to run Bittery. All features are included without a subscription.

- **On a home server or NAS.** [One Docker container](https://bittery.com/docs/self-hosting/one-container) includes the web app, server and PostgreSQL. Your devices can sync even when your laptop is asleep.
- **On your own domain.** [Docker Compose](https://bittery.com/docs/self-hosting/docker-compose) sets up HTTPS for the web app on a Linux server.
- **On your computer.** In [Desktop](https://bittery.com/docs/self-hosting/desktop), choose **On this computer** to start a private server without Docker or a domain. Only this computer has access by default.

[Create your account](https://bittery.com/docs/getting-started/create-account) and save your Emergency Kit somewhere safe. The first person to sign up becomes the administrator. If someone invited you, open their invitation link.

### On your devices

To connect to an existing server, [download Desktop](https://bittery.com/apps#desktop) for macOS, Windows or Linux, choose **I have an address** and paste the whole link, including the secret part after `#`. If your server provides browser-trusted HTTPS, you can also open the link in your browser.

- **[Import your passwords](https://bittery.com/docs/getting-started/import-passwords).** In Web or Desktop, open **Settings → Data → Import**. Preview a KeePass database, a 1Password or Bitwarden export, or a browser CSV on your device.
- **Autofill in Chrome, Edge or Brave.** [Connect the extension](https://bittery.com/docs/getting-started/install-extension) to Desktop on the same computer. Press <kbd>⌘⇧L</kbd> on Mac or <kbd>Ctrl+Shift+L</kbd> on Windows and Linux to fill a matching login or choose one.
- **Work offline.** Unlock vaults you’ve already synced. Edits wait on your device until the server is back.
- **Travel light.** Choose which vaults to take with you. [Travel mode](SECURITY.md#travel-mode) removes the others from each device the next time it connects.

## Who gets the next password?

**A guest gets a copy.** Send your Wi-Fi password in a [one-time share link](SECURITY.md#secure-sharing-share-links) that expires in an hour. Your guest can open it without a Bittery account. The link never reveals a later password. If Desktop runs your server, [set up a web address for share links](https://bittery.com/docs/self-hosting/share-links) first.

**Your household gets updates.** Save the Wi-Fi password in a [shared vault](SECURITY.md#shared-vaults-teams). Change it there and everyone in the vault gets the new password on the next sync.

**When a teammate leaves**, you may need to change some passwords. If you manage a shared vault, Bittery shows which ones they could have seen and tracks which ones you’ve changed.

## Security

Your device combines your master password with a randomly generated **Secret Key** to unlock your vaults. The server never receives your master password or full Secret Key. [See what it stores](SECURITY.md#what-the-server-stores).

On the web, you also trust the server to deliver the app. Someone who takes over the server could change the code your browser runs.

### Eight words before you share

When Lena first shares a vault with Jonas, her app asks the server for his public key. A compromised server could substitute its own key and read the vault.

To check the key, Lena calls Jonas and opens his page in **Team**. Jonas reads aloud from **Settings → Access → Your eight words**. They [compare all eight words in order](https://bittery.com/docs/security/zero-knowledge#before-you-share) before Lena grants access.

<p align="center">
  <img src=".github/readme/team-member.png" width="360" alt="Lena sees Jonas’s key as eight words. Mist, Compass, Brush, Shore, Lark, Chalk, Needle, Jacket.">
  <img src=".github/readme/eight-words.png" width="360" alt="Jonas sees the same eight words in the same order in his settings.">
</p>

If even one word differs, don’t share the vault. Tell whoever runs your server.

Bittery hasn’t had an [independent security audit](SECURITY.md#third-party-audits). Read the [security model](SECURITY.md) or [report a vulnerability privately](SECURITY.md#reporting-a-vulnerability).

## Contributing

[Report a bug or suggest a feature](https://github.com/bittery-org/bittery/issues/new/choose). For a first patch, start with the [local setup](CONTRIBUTING.md#local-setup) and [contributor agreement](CONTRIBUTING.md#contributor-license-agreement).

The [Rust client runtime](packages/client-runtime/CONTEXT.md) handles sign-in, keys, offline storage and sync. Web and Desktop [share their UI](packages/app). The [extension](apps/extension) talks to Desktop. The native [Android](apps/android) and [iOS](apps/ios) apps are in development.

## License

The [server](apps/server) uses [AGPL-3.0-only](LICENSE). The client apps, website and all shared packages, including the crypto library, use [GPL-3.0-only](LICENSE-GPL).

The [passphrase word lists](packages/client-runtime/crates/bittery-client-core/src/words/README.md) are adapted from EFF (CC BY 4.0) and dys2p (CC0). If you distribute a modified version, please [choose your own name and logo](TRADEMARK.md).

Copyright © 2025–2026 Bittery.
