//! A choice is tied to one running Server and one period between presses of Off.
//! No address, port or TLS key comes from the page.
mod discovery;
mod network;

use crate::{
    local_server::LocalServer,
    tauri_api::{
        PrivateAccessStatus, PrivateAccessStatusArgs, PrivateNetwork, StartPrivateAccessArgs,
    },
};
use bittery_client_native::NativeRuntime;
use bittery_server::PrivateAccess;
use network::Network;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Weak,
    },
    time::Duration,
};
use tauri::State;
use tokio::{sync::Mutex, task::JoinHandle};

fn revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub(crate) struct Controller {
    pub(crate) access: PrivateAccess,
    grants: Mutex<Grants>,
}

struct Grants {
    revision: u64,
    monitors: Vec<(Network, JoinHandle<()>)>,
}

impl Drop for Grants {
    fn drop(&mut self) {
        for (_, monitor) in &self.monitors {
            monitor.abort();
        }
    }
}

impl Grants {
    fn selected(&self, choices: Vec<Network>, id: &str) -> Result<Network, ()> {
        choices
            .into_iter()
            .find(|it| it.id(self.revision) == id && !self.includes(it))
            .ok_or(())
    }
    fn includes(&self, choice: &Network) -> bool {
        self.monitors
            .iter()
            .any(|(n, task)| !task.is_finished() && n.recognizes(choice))
    }
    fn clear(&mut self) -> Vec<(Network, JoinHandle<()>)> {
        self.revision = revision();
        let monitors = std::mem::take(&mut self.monitors);
        for (_, task) in &monitors {
            task.abort();
        }
        monitors
    }
}

impl Controller {
    pub(crate) fn new(access: PrivateAccess) -> Self {
        Self {
            access,
            grants: Mutex::new(Grants {
                revision: revision(),
                monitors: vec![],
            }),
        }
    }

    async fn status(&self, scan: bool) -> Result<PrivateAccessStatus, ()> {
        let choices = if scan { network::scan().await } else { vec![] };
        let addresses = self.access.addresses().await.map_err(|_| ())?;
        let grants = self.grants.lock().await;
        let enabled =
            !addresses.is_empty() || grants.monitors.iter().any(|(_, task)| !task.is_finished());
        let networks = choices
            .into_iter()
            .filter(|n| !grants.includes(n))
            .map(|choice| PrivateNetwork {
                id: choice.id(grants.revision),
                origin: choice.origin(),
                wifi: choice.wifi(),
                name: choice.name,
            })
            .collect();
        Ok(PrivateAccessStatus {
            networks,
            addresses,
            enabled,
        })
    }

    async fn start(self: &Arc<Self>, id: &str, runtime: &NativeRuntime) -> Result<(), ()> {
        if !runtime.core().local_account_is_open() {
            return Err(());
        }
        let choices = network::scan().await;
        let (choice, revision, opening) = {
            let grants = self.grants.lock().await;
            if !runtime.core().local_account_is_open() {
                return Err(());
            }
            let choice = grants.selected(choices, id)?;
            let opening = self.submit(&choice)?;
            (choice, grants.revision, opening)
        };
        let addresses = opening.await.map_err(|_| ())?;
        let mut grants = self.grants.lock().await;
        if grants.revision != revision {
            return Err(());
        }
        if !runtime.core().local_account_is_open() {
            drop(grants);
            self.off().await?;
            return Err(());
        }
        grants.monitors.retain(|(_, handle)| !handle.is_finished());
        let task = tokio::spawn(monitor(
            Arc::downgrade(self),
            revision,
            self.access.clone(),
            choice.clone(),
            addresses,
        ));
        grants.monitors.push((choice, task));
        Ok(())
    }

    // Only the nonblocking bind and queue insertion are serialized with Off.
    // The returned future owns no grant lock. Off cancels it in the Server.
    fn submit(
        &self,
        choice: &Network,
    ) -> Result<impl std::future::Future<Output = Result<Vec<String>, ()>> + Send + 'static, ()>
    {
        let opening = self
            .access
            .listen(choice.listen().map_err(|_| ())?, choice.clone().guard());
        Ok(async move { opening.await.map_err(|_| ()) })
    }

    pub(crate) async fn off(&self) -> Result<(), ()> {
        let mut grants = self.grants.lock().await;
        let monitors = grants.clear();
        let disabled = self.access.disable().await.map_err(|_| ());
        drop(grants);
        for (_, task) in monitors {
            let _ = task.await;
        }
        disabled
    }
}

// The Server independently invalidates the socket, including any streams, on
// loss of identity. Only the exact approved Wi-Fi association can reopen one.
async fn monitor(
    owner: Weak<Controller>,
    revision: u64,
    access: PrivateAccess,
    mut network: Network,
    mut addresses: Vec<String>,
) {
    loop {
        let origin = format!("{}/", network.origin());
        let Some(address) = addresses.iter().find(|s| s.starts_with(&origin)) else {
            return;
        };
        {
            let discovery = discovery::answer(&network, address);
            tokio::pin!(discovery);
            loop {
                tokio::select! {
                    () = &mut discovery => return,
                    () = tokio::time::sleep(Duration::from_secs(1)) => {}
                }
                let Ok(current) = access.addresses().await else {
                    return;
                };
                if !current.iter().any(|s| s.starts_with(&origin)) {
                    break;
                }
            }
        }
        if !network.wifi() {
            return;
        }
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let choices = network::scan().await;
            let mut matching = choices.into_iter().filter(|it| network.recognizes(it));
            let Some(found) = matching.next() else {
                continue;
            };
            if matching.next().is_some() {
                continue;
            }
            let opening = {
                let Some(controller) = owner.upgrade() else {
                    return;
                };
                let grants = controller.grants.lock().await;
                if grants.revision != revision {
                    return;
                }
                let Ok(opening) = controller.submit(&found) else {
                    continue;
                };
                opening
            };
            if let Ok(ready) = opening.await {
                network = found;
                addresses = ready;
                break;
            }
        }
    }
}

#[tauri::command]
pub(crate) fn request_private_networks(runtime: State<'_, Arc<NativeRuntime>>) -> Result<(), ()> {
    if !runtime.core().local_account_is_open() {
        return Err(());
    }
    #[cfg(target_os = "macos")]
    network::request_permission();
    Ok(())
}

#[tauri::command]
pub(crate) async fn private_access_status(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    scan: bool,
) -> Result<PrivateAccessStatus, ()> {
    let args = PrivateAccessStatusArgs { scan };
    if !runtime.core().local_account_is_open() {
        return Err(());
    }
    let status = server.controller().await?.status(args.scan).await?;
    runtime
        .core()
        .local_account_is_open()
        .then_some(status)
        .ok_or(())
}

#[tauri::command]
pub(crate) async fn start_private_access(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    network_id: String,
) -> Result<(), ()> {
    let args = StartPrivateAccessArgs { network_id };
    server
        .controller()
        .await?
        .start(&args.network_id, &runtime)
        .await
}

#[tauri::command]
pub(crate) async fn stop_private_access(server: State<'_, LocalServer>) -> Result<(), ()> {
    server.controller().await?.off().await
}
