# The extension vault session is a pure reducer that imports nothing

Superseded by ADR 0014 on 2026-12-24. The background of the extension used to decide about locking itself, in a reducer without any
import so that it could be tested without mocks. That background is gone: Core decides, and the extension is one of its
hosts ([ADR 0014](0014-evolve-the-existing-product-around-a-shared-rust-runtime.md)).
