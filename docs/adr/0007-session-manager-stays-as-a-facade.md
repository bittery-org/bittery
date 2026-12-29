# The extension session manager was a temporary facade

**Superseded by [ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md).**

The facade kept imports stable while lock decisions moved out of the extension’s background
script. Both the facade and that session implementation have been removed.
