# `background/session-manager.ts` stays as a facade over `vault-session/`

Superseded by ADR 0014 on 2026-12-24. The file kept old imports working while the lock state of the extension moved. Both are gone, and
Core decides now ([ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)).
