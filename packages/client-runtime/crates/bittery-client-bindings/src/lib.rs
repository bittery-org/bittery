//! Shallow Web bindings over the Client Runtime. They own no policy.
//!
//! Modules that decide something also compile in host tests, because `cargo test` on a native
//! target is the only place those decisions can be checked.

#[cfg(target_arch = "wasm32")]
mod files;
#[cfg(any(target_arch = "wasm32", test))]
mod observation_buffer;
#[cfg(any(target_arch = "wasm32", test))]
mod observation_slots;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(target_arch = "wasm32")]
pub use web::{open_shared_item, WebClientRuntime};
