//! Shallow Web bindings over the Client Runtime. They own no policy.
//!
//! Modules that decide something also compile in host tests, because `cargo test` on a native
//! target is the only place those decisions can be checked.

#[cfg(any(target_arch = "wasm32", test))]
mod account_retirement;
#[cfg(any(target_arch = "wasm32", test))]
mod observation_buffer;
#[cfg(any(target_arch = "wasm32", test))]
mod observation_slots;
#[cfg(any(target_arch = "wasm32", feature = "generators"))]
mod vault_image_control;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(any(target_arch = "wasm32", feature = "generators"))]
mod web_attachment_artifact_control;
#[cfg(any(target_arch = "wasm32", test))]
mod web_attachment_artifact_policy;
#[cfg(target_arch = "wasm32")]
mod web_attachment_artifact_store;
#[cfg(any(target_arch = "wasm32", test))]
mod web_attachment_move_bridge;
#[cfg(target_arch = "wasm32")]
#[allow(
    dead_code,
    reason = "download handles retain explicit cancellation for the closed transfer contract; Runtime abandonment uses Drop"
)]
mod web_binary_transfer;
#[cfg(any(target_arch = "wasm32", test))]
mod web_binary_transfer_abandonment;
#[cfg(any(target_arch = "wasm32", feature = "generators", test))]
#[cfg_attr(test, allow(dead_code))]
mod web_binary_transfer_control;
#[cfg(any(target_arch = "wasm32", test))]
mod web_binary_transfer_policy;
#[cfg(target_arch = "wasm32")]
mod web_recovery_bridge;
#[cfg(target_arch = "wasm32")]
mod web_vault_image_bridge;

#[cfg(target_arch = "wasm32")]
pub use web::WebClientRuntime;
#[cfg(all(target_arch = "wasm32", feature = "binding-test-harness"))]
pub use web_attachment_move_bridge::WebAttachmentMoveBridgeTestHarness;

#[cfg(feature = "generators")]
pub use vault_image_control::{
    vault_image_control_contract_fixture, vault_image_control_contract_schema,
};
#[cfg(feature = "generators")]
#[doc(hidden)]
pub use web_attachment_artifact_control::{
    artifact_control_contract_fixture, artifact_control_contract_schema,
};
#[cfg(feature = "generators")]
#[doc(hidden)]
pub use web_binary_transfer_control::{
    transfer_control_contract_fixture, transfer_control_contract_schema,
};
