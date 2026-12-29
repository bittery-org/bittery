# Desktop once used a WebAssembly worker for cryptography

**Superseded by [ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md).**

The worker kept live keys out of the window’s JavaScript. Desktop now runs Core natively
in its Rust process. The web app still uses WebAssembly, including the separate page that
Desktop can serve to recipients of share links.
