//! Two settings commands. The renderer never chooses a socket or a directory.
use bittery_client_core::{
    ObservationHandle, ObservationRequest, ObservationSink, RuntimeProjection, LOCAL_ORIGIN,
};
use bittery_client_native::NativeRuntime;
use bittery_server::DesktopShareLinks;
use std::sync::Arc;
use tauri::State;
use tokio::sync::mpsc;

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
        return links.set(None).await.map_err(|_| "unavailable");
    };
    let password = args.master_password.ok_or("denied")?;
    runtime
        .core()
        .publish_outside_links(
            &args.account_id.into(),
            password.into(),
            links.set(Some(&url)),
        )
        .await
        .map_err(|_| "denied")?
        .map_err(|_| "unavailable")
}

/// Runtime observations arrive under Core's lock. Queue the removal even if another
/// Account is added before the filesystem is available.
struct Accounts(mpsc::Sender<()>);
impl ObservationSink for Accounts {
    fn publish(&self, projection: RuntimeProjection) {
        let RuntimeProjection::RuntimeStatus(status) = projection else {
            return;
        };
        if !status.closed
            && !status.accounts.iter().any(|account| {
                account
                    .display_identity
                    .as_ref()
                    .is_some_and(|identity| identity.server_url == LOCAL_ORIGIN)
            })
        {
            let _ = self.0.try_send(());
        }
    }
    fn retract(&self) {}
}

pub(crate) async fn watch_accounts(
    runtime: &NativeRuntime,
    links: Arc<DesktopShareLinks>,
) -> Result<Arc<ObservationHandle>, ()> {
    let (gone, mut events) = mpsc::channel(1);
    let observation = runtime
        .core()
        .observe(
            ObservationRequest::RuntimeStatus { account_id: None },
            Arc::new(Accounts(gone)),
        )
        .map_err(|_| ())?;
    // The first observation is synchronous. Temporary setup never resumes a stale approval.
    if events.try_recv().is_ok() {
        links.forget().await.map_err(|_| ())?;
    } else if links.resume().await.is_err() {
        eprintln!("[server] Could not start the share listener");
    }
    tokio::spawn(async move {
        while events.recv().await.is_some() {
            if links.forget().await.is_err() {
                eprintln!("[server] Could not remove the saved share address");
            }
        }
    });
    Ok(observation)
}
