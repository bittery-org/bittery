# Reading the extension session used to recheck the lock deadline

**Superseded by [ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md).**

A suspended browser could miss a timer, so the extension checked its deadline on reads.
[Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/inactivity.rs)
now checks elapsed time before recording activity. Desktop also checks before handling
browser actions. A general read carries no such guarantee.
