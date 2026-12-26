# Reading the vault session re-evaluates it, and a read may lock the vault

Superseded by ADR 0014 on 2026-12-24 together with the `vault-session` of the extension. The rule behind it lives on in Core: a timer
that never fired must not keep anything open, so whoever asks for something first learns whether the time is over, and a lock
counts before anything else is cleared up ([ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)).
