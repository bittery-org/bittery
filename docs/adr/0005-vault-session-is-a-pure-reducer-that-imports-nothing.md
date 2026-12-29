# The extension vault session was a pure reducer

**Superseded by [ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md).**

The extension once isolated lock transitions in a dependency-free reducer to test them
without a browser. [Desktop’s runtime](0004-reachable-desktop-app-owns-lock-state.md) now
owns that state.
