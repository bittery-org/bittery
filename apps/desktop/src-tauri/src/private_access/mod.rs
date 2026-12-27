//! The page chooses a current connection. It cannot provide an address, a port or a TLS key.
mod network;

use crate::{
    local_server::LocalServer,
    tauri_api::{PrivateAccessStatus, PrivateNetwork, StartPrivateAccessArgs},
};
use bittery_client_native::NativeRuntime;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub(crate) async fn private_access_status(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
) -> Result<PrivateAccessStatus, ()> {
    let access = server.private_access().await?;
    let addresses = access.addresses().await.map_err(|_| ())?;
    if !runtime.core().local_account_is_open() {
        return Err(());
    }
    let networks = network::choices()
        .into_iter()
        .map(|choice| PrivateNetwork {
            id: choice.id(),
            name: choice.name,
            origin: format!("https://{}:{}", choice.ip, network::PORT),
        })
        .collect();
    Ok(PrivateAccessStatus {
        networks,
        addresses,
    })
}

#[tauri::command]
pub(crate) async fn start_private_access(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    network_id: String,
) -> Result<(), ()> {
    let args = StartPrivateAccessArgs { network_id };
    let access = server.private_access().await?;
    let choice = network::choices()
        .into_iter()
        .find(|it| it.id() == args.network_id)
        .ok_or(())?;
    if !runtime.core().local_account_is_open() {
        return Err(());
    }
    access
        .listen(choice.listen().map_err(|_| ())?, choice.guard())
        .await
        .map_err(|_| ())?;
    if !runtime.core().local_account_is_open() {
        let _ = access.disable().await;
        return Err(());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn stop_private_access(server: State<'_, LocalServer>) -> Result<(), ()> {
    server
        .private_access()
        .await?
        .disable()
        .await
        .map_err(|_| ())
}
