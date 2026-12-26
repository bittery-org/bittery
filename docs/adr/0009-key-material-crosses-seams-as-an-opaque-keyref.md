# Key material crosses seams as an opaque `KeyRef`

Superseded by ADR 0014 on 2026-12-24. While TypeScript owned keys, it passed them on as opaque references with an explicit end, so that
no copy of the bytes could stay behind unseen. The packages that did so are gone, and keys never leave the Rust Runtime
([ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)).
