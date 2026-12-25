# Desktop renderer crypto runs in a WASM worker

Superseded by ADR 0014 on 2026-12-24. The window of the desktop app once did its own cryptography in a worker. It has none any more: the
Runtime runs in the Rust process of the app and calls the Rust Core directly
([ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)). The reason stays the same: living keys do
not belong into the JavaScript of a window.
