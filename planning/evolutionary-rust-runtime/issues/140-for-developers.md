# 140 — Bittery for developers

Status: needs-info
Blocked by: none

The maintainer wants this later (2026-12-23): not before the Core and the new look are done, in pull requests of its own,
and planned with them in detail first. Apps with their environments are a separate area beside the Vaults, not another
kind of entry in them. The content is in the issues:

- SSH keys, with the Desktop app as agent: [#213](https://github.com/bittery-org/bittery/issues/213)
- Environment variables for apps: [#211](https://github.com/bittery-org/bittery/issues/211)
- Access for servers and CI, which the maintainer needs at work: [#212](https://github.com/bittery-org/bittery/issues/212)
- MCP for AI agents: [#214](https://github.com/bittery-org/bittery/issues/214)

**What they share** is one local door to the unlocked Desktop app with a clear question to the person. The connection
between Desktop and Extension ([ADR 0004](../../../docs/adr/0004-reachable-desktop-app-owns-lock-state.md)) is the first door of this kind. Build it so that
a second one can follow, but build nothing for it in advance.
