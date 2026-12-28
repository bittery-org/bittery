# TypeScript clients once shared a core package

**Superseded by [ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md).**

Desktop and the extension once shared vault logic in `packages/core`. The Rust runtime
replaced the package. Hosts still provide platform services so client policy has one owner.
