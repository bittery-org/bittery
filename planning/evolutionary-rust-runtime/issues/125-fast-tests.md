# 125 — Tests are fast and leave the machine usable

Status: ready-for-agent
Blocked by: none

Baseline on an M3 with 16 GB, 2026-12-22: the Core suite took 1,132 seconds, most of it on about 7 of 8
cores. 36 tests ran longer than a minute. Nearly all of that time was PBKDF2 with the production 600,000
iterations in unoptimized code.

Already done: the crypto crates are optimized in dev and test builds (`.cargo/config.toml`).

Measure first, then take the changes that pay off, in this order:

1. **Derive once.** Tests that only need a signed-in Account share one derived fixture per process.
   Only tests of the ceremony itself run the full key derivation. Iteration counts and the KDF policy
   stay as they are.
2. **Build once.** The Server, Desktop, crypto and Runtime are separate Cargo workspaces, so 290 crate
   versions are compiled two to four times. Use one workspace with one lock file and one target
   directory, unless a concrete obstacle turns up. The WASM build keeps its own size-optimized profile.
3. **Smaller artifacts.** The Core test binary has 150 MB. Try `debug = "line-tables-only"`; less output
   also means less for the virus scanner to read.
4. **No repeated work.** Remove checks that repeat each other in `check:ci` and `check:ci:rust`, such as
   `cargo check` after Clippy, and generators that each start their own build.
5. **Bounded load.** Limit how many packages Turbo tests at once and how many browsers Playwright starts.
6. **Waiting.** Replace fixed sleeps in tests with a signal or a controlled clock.

## Done when

The commit messages record before and after for the Core suite, `check:ci` and `check:ci:rust`: time,
cores used and size of the target directories. The Core suite runs in under a minute on four cores, or
the ticket says what prevents it. No covered behaviour is lost.
