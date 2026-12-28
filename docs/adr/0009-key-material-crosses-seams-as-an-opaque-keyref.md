# TypeScript once passed opaque key references

**Superseded by [ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md).**

An opaque `KeyRef` limited the lifetime and copying of live keys in TypeScript. The Rust
runtime now performs account and vault operations internally. The UI requests those actions
without handling the underlying account or vault keys.
