# Every TypeScript client shares `packages/core`, and platform capabilities arrive by injection

Superseded by ADR 0014 on 2026-12-24. Desktop and the extension shared their Vault logic in a TypeScript package, and each app put its
platform into it. All clients use the Rust Runtime now, whose hosts still bring only their platform along
([ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)). The reason stays the same: in a password
manager two versions of one behaviour are a security bug.
