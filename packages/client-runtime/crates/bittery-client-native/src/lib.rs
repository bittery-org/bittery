//! What every native app hands to the shared Core: requests to the Server, the databases, the files on
//! their way, and the life of the Runtime itself. `bittery-client-core` decides everything; nothing here
//! knows an app framework. An app adds the store for its secrets and its biometric prompt.

mod device_lease;
mod http;
mod local_databases;
mod object_storage;
mod runtime;
mod storage;

pub use device_lease::{DeviceLeaseMode, NativeDeviceLease};
pub use http::{exact_http_client, exact_http_url, NativeHttpExecutor};
pub use runtime::NativeRuntime;
pub use storage::{DeviceSecrets, NativePlatformStorage};
