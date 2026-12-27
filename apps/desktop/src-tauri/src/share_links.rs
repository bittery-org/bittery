//! Two settings commands. The renderer never chooses a socket or a directory.
use bittery_client_native::NativeRuntime;
use std::sync::Arc;
use tauri::State;

use crate::{
    local_server::LocalServer,
    tauri_api::{OutsideLinks, SetOutsideLinksArgs},
};

#[tauri::command]
pub(crate) async fn outside_links(server: State<'_, LocalServer>) -> Result<OutsideLinks, ()> {
    let links = server.share_links().await?;
    let (url, listening) = links.status().await.map_err(|_| ())?;
    Ok(OutsideLinks { url, listening })
}

#[tauri::command]
pub(crate) async fn set_outside_links(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    url: Option<String>,
) -> Result<(), ()> {
    let args = SetOutsideLinksArgs { url };
    if args.url.is_some() && !runtime.core().has_local_account() {
        return Err(());
    }
    server
        .share_links()
        .await?
        .set(args.url.as_deref())
        .await
        .map_err(|_| ())
}
