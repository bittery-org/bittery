//! Two settings commands. The renderer never chooses a socket or a directory.
use bittery_client_core::{AccountId, DesktopPublication};
use bittery_client_native::NativeRuntime;
use bittery_server::DesktopShareLinks;
use std::sync::Arc;
use tauri::State;

use crate::{
    local_server::LocalServer,
    tauri_api::{OutsideLinks, SetOutsideLinksArgs},
};

#[tauri::command]
pub(crate) async fn outside_links(
    server: State<'_, LocalServer>,
) -> Result<Option<OutsideLinks>, ()> {
    let links = server.share_links().await?;
    // Keep an unreadable setting removable without sending its contents to the window.
    Ok(links
        .status()
        .await
        .ok()
        .map(|(url, listening)| OutsideLinks { url, listening }))
}

#[tauri::command]
pub(crate) async fn set_outside_links(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    account_id: String,
    master_password: Option<String>,
    url: Option<String>,
) -> Result<(), &'static str> {
    let args = SetOutsideLinksArgs {
        account_id,
        master_password,
        url,
    };
    change(&server, &runtime, args).await
}

pub(crate) async fn change(
    server: &LocalServer,
    runtime: &NativeRuntime,
    args: SetOutsideLinksArgs,
) -> Result<(), &'static str> {
    let links = server.share_links().await.map_err(|_| "unavailable")?;
    let Some(url) = args.url else {
        return links.disable().await.map_err(|_| "not-saved");
    };
    let password = args.master_password.ok_or("denied")?;
    let id = AccountId::from(args.account_id);
    runtime
        .core()
        .publish_outside_links(&id, password.into(), links.enable(id.as_str(), &url))
        .await
        .map_err(|_| "denied")?
        .map_err(|_| "unavailable")
}

pub(crate) struct Publication(pub Arc<DesktopShareLinks>);

#[async_trait::async_trait]
impl DesktopPublication for Publication {
    async fn resume(&self, accounts: &[AccountId]) {
        let local = |owner: &str| accounts.iter().any(|id| id.as_str() == owner);
        if self.0.resume(local).await.is_err() {
            // A missing proxy port must not prevent private use of the Server.
            eprintln!("[server] Could not resume the share listener");
        }
    }

    async fn withdraw(&self, removed: Option<&AccountId>) {
        if self.0.forget(removed.map(AccountId::as_str)).await.is_err() {
            eprintln!("[server] Could not remove the saved share address");
        }
    }
}
