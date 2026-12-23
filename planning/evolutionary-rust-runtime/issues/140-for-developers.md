# 140 — Bittery for developers: SSH, environment variables, MCP

Status: needs-info
Blocked by: 66, 78

The maintainer wants this later (2026-12-23). It is written down now so that the Core, the Desktop app and the new look
do not stand in its way. Each part becomes a ticket of its own with a design and a security review before it starts.

1. **SSH keys.** A new kind of Item that holds a key pair, made here or imported. The Desktop app is an SSH agent: Git and
   `ssh` ask it to sign, the person allows it with Touch ID or a click, and the private key never leaves Core.
2. **Environment variables.** A new kind of Item for the variables of an app or a service, or references to fields of
   Items. A command line program starts another program with them (`bittery run -- pnpm dev`), so no `.env` file with
   secrets is on the disk. It asks the unlocked Desktop app and keeps nothing.
3. **MCP.** Tools for AI agents. They may find and use an entry, and the person allows every secret use. An agent
   should get the effect (a signature, a started program, a filled form) and not the secret itself.
4. **Servers and CI** have no person who unlocks. That needs an account for a machine with access to single Vaults, and
   a key that can be taken back. It comes last.

**What they share:** one local door to the unlocked Desktop app with a clear question to the person, "Terminal wants to
use the key 'GitHub'", remembered for a short time, visible in a list, and closed by a Lock. The connection between
Desktop and Extension (step 13 of [124](124-simplify-core.md)) is the first door of this kind; build it so that a second
one can follow, but build nothing for it in advance.

## To decide

- The order. Suggestion: SSH, then environment variables, then MCP, because each uses the door of the one before.
- Whether an agent may ever read a secret in plain text, and how the person sees that.
