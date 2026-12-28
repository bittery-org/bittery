//! What the shared Rust Runtime needs from Tauri and the system. `bittery-client-core` decides
//! everything; these modules store, send, ask and deliver.

mod biometry;
mod connection;
pub(crate) mod files;
mod native;
mod renderer;

pub(crate) use renderer::{development_url, is_app_url, plugin};

use crate::keychain::DeviceKey;
use biometry::NativeBiometricPort;
use bittery_client_core::{AuthClientConfig, ClientPlatform};
use bittery_client_native::{device_id, NativeHttpClient, NativeRuntime};
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime};

/// The Server names the Device after it.
const SYSTEM: &str = if cfg!(target_os = "macos") {
    "macOS"
} else if cfg!(windows) {
    "Windows"
} else {
    "Linux"
};

/// Opens the one Runtime of this process. Its files lie under the identifier of the app, so a test build
/// never touches those of the installed one. On Windows they stay on this computer, also for a person whose
/// profile goes along to others.
pub(crate) async fn open<R: Runtime>(
    app: &AppHandle<R>,
    key: DeviceKey,
    client: NativeHttpClient,
) -> Result<Arc<NativeRuntime>, Box<dyn std::error::Error>> {
    let directory = app.path().app_local_data_dir()?;
    open_in(directory, key, client).await
}

pub(crate) async fn open_in(
    directory: std::path::PathBuf,
    key: DeviceKey,
    client: NativeHttpClient,
) -> Result<Arc<NativeRuntime>, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&directory)?;
    let config = AuthClientConfig::new(
        device_id(&directory)?,
        ClientPlatform::Desktop,
        env!("CARGO_PKG_VERSION").into(),
    )
    .and_then(|config| config.with_system(SYSTEM.into()))
    .map_err(|error| error.message)?;
    let directory = directory.join("runtime");
    std::fs::create_dir_all(&directory)?;
    let secrets = Arc::new(key.open(&directory).map_err(|error| error.message)?);
    let runtime = native::open_with_client(directory, secrets.clone(), config, client).await;
    let runtime = runtime.map_err(|error| error.message)?;
    let biometrics = Arc::new(NativeBiometricPort::new(secrets));
    runtime.core().install_biometric_port(biometrics);
    Ok(Arc::new(runtime))
}
