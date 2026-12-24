//! What the shared Rust Runtime needs from Tauri and the system. `bittery-client-core` decides
//! everything; these modules store, send, ask and deliver.

mod biometry;
mod connection;
mod device_lease;
mod files;
mod http;
mod local_databases;
mod native;
mod object_storage;
mod renderer;
mod storage;
#[cfg(all(test, unix))]
mod test_open_files;

pub(crate) use http::{exact_http_client, exact_http_url};
pub(crate) use native::NativeRuntime;
pub(crate) use renderer::{development_url, is_app_url, plugin};

use biometry::NativeBiometricPort;
use bittery_client_core::{AuthClientConfig, ClientPlatform};
use std::{path::Path, sync::Arc};
use tauri::{AppHandle, Manager, Runtime};

/// Opens the one Runtime of this process. Its files and its entry in the keychain carry the
/// identifier of the app, so a test build never touches those of the installed one.
pub(crate) async fn open<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Arc<NativeRuntime>, Box<dyn std::error::Error>> {
    let directory = app.path().app_data_dir()?;
    std::fs::create_dir_all(&directory)?;
    let config = AuthClientConfig::new(
        device_id(&directory)?,
        ClientPlatform::Desktop,
        env!("CARGO_PKG_VERSION").into(),
    )
    .map_err(|error| error.message)?;
    let service = &app.config().identifier;
    let runtime = NativeRuntime::open(directory.join("runtime"), service, config).await;
    let runtime = runtime.map_err(|error| error.message)?;
    runtime.use_biometrics(Arc::new(NativeBiometricPort::new(app.clone())));
    Ok(Arc::new(runtime))
}

/// The Server shows this app as one Device by this id. It is no secret and opens nothing.
fn device_id(directory: &Path) -> std::io::Result<String> {
    let path = directory.join("device-id");
    match std::fs::read_to_string(&path) {
        Ok(id) if !id.trim().is_empty() => Ok(id.trim().into()),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => {
            let id = bittery_crypto_core::generate_uuid();
            std::fs::write(&path, &id)?;
            Ok(id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::device_id;

    #[test]
    fn a_device_keeps_its_id_and_an_empty_file_gets_a_new_one() {
        let directory = tempfile::tempdir().unwrap();
        let id = device_id(directory.path()).unwrap();
        assert_eq!(device_id(directory.path()).unwrap(), id);
        std::fs::write(directory.path().join("device-id"), "").unwrap();
        let next = device_id(directory.path()).unwrap();
        assert!(!next.is_empty() && next != id);
    }
}
