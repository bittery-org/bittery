//! A Server belongs to the app, independently of its window, the renderer and any open Account.
use bittery_client_native::{NativeHttpClient, NativeRuntime};
use bittery_server::ServerRuntime;
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, Manager, State};
use tokio::{
    sync::{oneshot, watch, Mutex},
    task::JoinHandle,
};

pub(crate) struct LocalServer {
    folder: PathBuf,
    bin: PathBuf,
    client: NativeHttpClient,
    running: Mutex<Option<Running>>,
    quitting: watch::Sender<bool>,
}

struct Running {
    access: Arc<crate::private_access::Controller>,
    address: String,
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

impl LocalServer {
    pub(crate) fn for_app(app: &AppHandle, client: NativeHttpClient) -> tauri::Result<Self> {
        // A PostgreSQL cluster must never roam between computers with a Windows profile.
        let folder = app.path().app_local_data_dir()?.join("server");
        #[cfg(debug_assertions)]
        let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/bundle-resources");
        #[cfg(not(debug_assertions))]
        let resources = app.path().resource_dir()?;
        Ok(Self::new(folder, resources.join("postgresql/bin"), client))
    }

    fn new(folder: PathBuf, bin: PathBuf, client: NativeHttpClient) -> Self {
        Self {
            folder,
            bin,
            client,
            running: Mutex::default(),
            quitting: watch::channel(false).0,
        }
    }

    /// The migration marker can exist even if someone chose Back on the first signup page.
    async fn resume(&self, runtime: &NativeRuntime) -> Result<bool, ()> {
        if !runtime.core().has_local_account() {
            return Ok(false);
        }
        self.start().await.map(|_| true)
    }

    async fn start(&self) -> Result<String, ()> {
        let mut running = self.running.lock().await;
        if *self.quitting.borrow() {
            return Err(());
        }
        if let Some(server) = running.as_ref().filter(|server| !server.task.is_finished()) {
            return Ok(server.address.clone());
        }
        let start = ServerRuntime::on_this_computer(self.folder.clone(), self.bin.clone());
        let mut quit = self.quitting.subscribe();
        let (server, address) = tokio::select! {
            result = start => result.map_err(|error| eprintln!("[server] {error}"))?,
            _ = quit.wait_for(|quitting| *quitting) => return Err(()),
        };
        let access = Arc::new(crate::private_access::Controller::new(
            server.private_access().ok_or(())?,
        ));
        let client = self.client.clone();
        client.set_local_server(Some(server.app()));
        let (stop, stopped) = oneshot::channel();
        let task = tokio::spawn(async move {
            let shutdown = async {
                let _ = stopped.await;
            };
            let result = server.run_in_desktop(shutdown).await;
            client.set_local_server(None);
            if let Err(error) = result {
                eprintln!("[server] {error}");
            }
        });
        *running = Some(Running {
            access,
            address: address.clone(),
            stop,
            task,
        });
        Ok(address)
    }

    #[cfg(test)]
    pub(crate) async fn private_access(&self) -> Result<bittery_server::PrivateAccess, ()> {
        Ok(self.controller().await?.access.clone())
    }
    pub(crate) async fn controller(&self) -> Result<Arc<crate::private_access::Controller>, ()> {
        self.running
            .lock()
            .await
            .as_ref()
            .map(|server| server.access.clone())
            .ok_or(())
    }

    pub(crate) async fn stop(&self) {
        self.quitting.send_replace(true);
        self.end().await;
    }

    async fn end(&self) {
        let mut running = self.running.lock().await;
        if let Some(server) = running.take() {
            let _ = server.access.off().await;
            let _ = server.stop.send(());
            if let Err(error) = server.task.await {
                eprintln!("[server] {error}");
            }
        }
    }
}

/// The window is already open and Core can use the encrypted copy during crash recovery.
#[tauri::command]
pub(crate) async fn resume_local_server(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
) -> Result<(), ()> {
    server.resume(&runtime).await.map(|_| ())
}

#[tauri::command]
pub(crate) async fn abandon_local_setup(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
) -> Result<(), ()> {
    if !runtime.core().has_local_account() {
        server.end().await;
    }
    Ok(())
}

/// No paths, executable names or configuration come from the page.
#[tauri::command]
pub(crate) async fn start_local_server(server: State<'_, LocalServer>) -> Result<String, ()> {
    server.start().await
}

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
