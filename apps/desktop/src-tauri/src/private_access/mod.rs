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
        Arc,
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
    async fn clear(&mut self) {
        self.revision = revision();
        for (_, task) in self.monitors.drain(..) {
            task.abort();
            let _ = task.await;
        }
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
        let grants = self.grants.lock().await;
        let addresses = self.access.addresses().await.map_err(|_| ())?;
        let enabled =
            !addresses.is_empty() || grants.monitors.iter().any(|(_, task)| !task.is_finished());
        let choices = if scan { network::choices() } else { vec![] };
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

    async fn start(&self, id: &str, runtime: &NativeRuntime) -> Result<(), ()> {
        // The entire transition, including OS lookup, binding and registration, is
        // serialized with Off. An older page cannot reuse its selection after Off.
        let mut grants = self.grants.lock().await;
        if !runtime.core().local_account_is_open() {
            return Err(());
        }
        let choice = grants.selected(network::choices(), id)?;
        let addresses = open(&self.access, &choice).await?;
        if !runtime.core().local_account_is_open() {
            grants.clear().await;
            self.access.disable().await.map_err(|_| ())?;
            return Err(());
        }
        grants.monitors.retain(|(_, handle)| !handle.is_finished());
        let monitor = tokio::spawn(monitor(self.access.clone(), choice.clone(), addresses));
        grants.monitors.push((choice, monitor));
        Ok(())
    }

    pub(crate) async fn off(&self) -> Result<(), ()> {
        let mut grants = self.grants.lock().await;
        grants.clear().await;
        self.access.disable().await.map_err(|_| ())
    }
}

async fn open(access: &PrivateAccess, choice: &Network) -> Result<Vec<String>, ()> {
    access
        .listen(choice.listen().map_err(|_| ())?, choice.clone().guard())
        .await
        .map_err(|_| ())
}

// The Server independently invalidates the socket, including any streams, on
// loss of identity. Only the exact approved Wi-Fi association can reopen one.
async fn monitor(access: PrivateAccess, mut network: Network, mut addresses: Vec<String>) {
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
                    ()=&mut discovery=>return,
                    ()=tokio::time::sleep(Duration::from_secs(1))=>{}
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
            let choices = network::choices();
            let mut matching = choices.into_iter().filter(|it| network.recognizes(it));
            let Some(found) = matching.next() else {
                continue;
            };
            if matching.next().is_some() {
                continue;
            }
            if let Ok(ready) = open(&access, &found).await {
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
