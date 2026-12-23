# 140 — Bittery for developers: SSH, environment variables, MCP

Status: needs-info
Blocked by: 66, 78

The maintainer wants this later (2026-12-23): not before the Core and the new look are done, in pull requests of its own,
and planned with them in detail first. It is written down now only so that nothing stands in its way. Apps with their
environments are a separate area beside the Vaults, not another kind of entry in them.

1. **SSH keys.** A new kind of Item that holds a key pair, made here or imported. The Desktop app is an SSH agent: Git and
   `ssh` ask it to sign, the person allows it with Touch ID or a click, and the private key never leaves Core.
2. **Environment variables** for apps, started with `bittery run` and without a `.env` file on the disk:
   [#211](https://github.com/bittery-org/bittery/issues/211).
3. **MCP.** Tools for AI agents. They may find and use an entry, and the person allows every secret use. An agent
   should get the effect (a signature, a started program, a filled form) and not the secret itself.
4. **Servers and CI**, where nobody unlocks: [#212](https://github.com/bittery-org/bittery/issues/212). The maintainer wants
   to use this on their own servers.

**What they share:** one local door to the unlocked Desktop app with a clear question to the person, "Terminal wants to
use the key 'GitHub'", remembered for a short time, visible in a list, and closed by a Lock. The connection between
Desktop and Extension (step 13 of [124](124-simplify-core.md)) is the first door of this kind; build it so that a second
one can follow, but build nothing for it in advance.

## To decide

- The order. Suggestion: SSH, then environment variables and servers, then MCP, because each uses the door of the one
  before. Environment variables and servers can also come first, because the maintainer needs them at work.
- Whether an agent may ever read a secret in plain text, and how the person sees that.
