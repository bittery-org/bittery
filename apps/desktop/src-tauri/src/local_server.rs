//! A Server belongs to the app, independently of its window, the renderer and any open Account.
use bittery_client_native::{NativeHttpClient, NativeRuntime};
use bittery_server::{DesktopShareLinks, ServerRuntime};
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, Manager, State};
use tokio::{
    sync::{oneshot, watch, Mutex},
    task::JoinHandle,
};

pub(crate) mod backups;

pub(crate) struct LocalServer {
    folder: PathBuf,
    bin: PathBuf,
    client: NativeHttpClient,
    running: Mutex<Option<Running>>,
    quitting: watch::Sender<bool>,
}

struct Running {
    access: Arc<crate::private_access::Controller>,
    backups: bittery_server::BackupControl,
    address: String,
    shares: Arc<DesktopShareLinks>,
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
        // Tauri looks up where the app is, which on Windows gives `\\?\C:\…`. The programs of
        // PostgreSQL find each other through cmd.exe, which cannot open such a path.
        #[cfg(windows)]
        let bin = PathBuf::from(crate::browsers::plain(&bin.to_string_lossy()));
        Self {
            folder,
            bin,
            client,
            running: Mutex::default(),
            quitting: watch::channel(false).0,
        }
    }

    /// Before either the window or the browser bridge can unlock an offline Account.
    pub(crate) fn guard_retired(&self, runtime: &NativeRuntime) {
        runtime
            .core()
            .set_local_server_retired(bittery_server::is_retired(&self.folder));
    }

    /// A successful start may have finished a deliberate recovery, including
    /// after a retry. Only then can new local Accounts sign in here again.
    async fn start_for_setup(&self, runtime: &NativeRuntime) -> Result<String, ()> {
        let address = self.start(runtime).await?;
        self.guard_retired(runtime);
        Ok(address)
    }

    /// The migration marker can exist even if someone chose Back on the first signup page.
    async fn resume(&self, runtime: &NativeRuntime) -> Result<bool, ()> {
        if !runtime.core().has_local_account() || bittery_server::is_retired(&self.folder) {
            return Ok(false);
        }
        self.start(runtime).await.map(|_| true)
    }

    async fn start(&self, runtime: &NativeRuntime) -> Result<String, ()> {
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
        let backups = server.backups().ok_or(())?;
        let resources = self.bin.parent().and_then(|path| path.parent()).ok_or(())?;
        let shares = Arc::new(
            server
                .desktop_share_links(
                    resources.join("recipient"),
                    if cfg!(test) { 57252 } else { 3031 },
                )
                .ok_or(())?,
        );
        let publication = crate::share_links::Publication(shares.clone());
        if runtime
            .core()
            .install_desktop_publication(Arc::new(publication))
            .await
            .is_err()
        {
            let _ = server.run_in_desktop(async {}).await;
            return Err(());
        };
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
            backups,
            address: address.clone(),
            shares,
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
            .filter(|server| !server.task.is_finished())
            .map(|server| server.access.clone())
            .ok_or(())
    }

    pub(crate) async fn share_links(&self) -> Result<Arc<DesktopShareLinks>, ()> {
        self.running
            .lock()
            .await
            .as_ref()
            .filter(|server| !server.task.is_finished())
            .map(|server| server.shares.clone())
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
    window: tauri::WebviewWindow,
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
) -> Result<(), ()> {
    if backups::resume_move(&server, &runtime, &window).await {
        return Ok(());
    }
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
pub(crate) async fn start_local_server(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
) -> Result<String, ()> {
    server.start_for_setup(&runtime).await
}

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
