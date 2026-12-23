# 131 — Try one Cargo workspace

Status: ready-for-agent
Blocked by: 124

Desktop, Runtime and crypto compile the same crates into separate target directories, and every update
touches five lockfiles. Put them into one workspace with one lockfile, and the Server too if its Docker
build stays simple. Profiles exist only at the workspace root, so the small WebAssembly build needs a
profile of its own. The generated WASM crate stays outside.

Measure a clean build, a build after one Core edit, `check:ci:rust` and the size on disk before and
after. Keep the change only if it is clearly faster or smaller.

## Done when

The numbers are in the commit message, or the ticket is closed with the reason in the map.
