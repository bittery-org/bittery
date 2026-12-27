//! What every native app hands to the shared Core: requests to the Server, the databases, the files on
//! their way, and the life of the Runtime itself. `bittery-client-core` decides everything; nothing here
//! knows an app framework. An app adds the store for its secrets and its biometric prompt.

mod client;
mod device_id;
mod device_lease;
mod http;
mod local_databases;
#[cfg(feature = "mobile")]
pub mod mobile;
mod object_storage;
mod runtime;
mod sealed_secrets;
mod storage;
mod storage_gate;

pub use client::NativeHttpClient;
pub use device_id::device_id;
pub use device_lease::{DeviceLeaseMode, NativeDeviceLease};
pub use http::{exact_http_client, exact_http_url, NativeHttpExecutor};
pub use runtime::{works_without_storage, NativeRuntime};
pub use sealed_secrets::{SealedSecrets, SealingKey};
pub use storage::{DeviceSecrets, NativePlatformStorage};

#[cfg(feature = "mobile")]
uniffi::setup_scaffolding!();
