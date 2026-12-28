//! A second socket owns only the recipient router. The only control Desktop gets is
//! to publish that router behind a local proxy, or to close it again.
use std::{
    fs, io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{Arc, Weak},
};

use axum::{
    extract::Request,
    http::StatusCode,
    middleware::{self, Next},
    response::IntoResponse,
    Router,
};
use tokio::{
    net::TcpListener,
    sync::{watch, Mutex},
    task::JoinHandle,
};

use crate::{
    config::share_links::{origin, ShareLinks},
    data_folder::{sync_folder, write_whole, DataFolder},
    http::recipient,
    AppState,
};

type Failure = Box<dyn std::error::Error + Send + Sync>;

struct Listener {
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl Listener {
    fn serve(listener: TcpListener, routes: Router) -> Self {
        let (stop, ending) = watch::channel(false);
        let cancel = ending.clone();
        let routes = routes
            .layer(middleware::from_fn(move |request: Request, next: Next| {
                let mut cancel = cancel.clone();
                async move {
                    tokio::select! {
                        biased;
                        _ = cancel.wait_for(|done| *done) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
                        response = next.run(request) => response,
                    }
                }
            }));
        let task = tokio::spawn(async move {
            let service = routes.into_make_service_with_connect_info::<SocketAddr>();
            let shutdown = async move {
                let mut ending = ending;
                let _ = ending.wait_for(|done| *done).await;
            };
            let _ = axum::serve(listener, service)
                .with_graceful_shutdown(shutdown)
                .await;
        });
        Self { stop, task }
    }

    async fn close(self) {
        self.stop.send_replace(true);
        // A slow reader must not hold up the database shutdown.
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), self.task).await;
    }
}

pub(crate) struct ShareService(Arc<Mutex<Publication>>);

/// Account IDs identify installations on this Device. Removing an Account
/// and signing back in gives it a new ID, even on the same Server.
#[derive(serde::Serialize, serde::Deserialize)]
struct Approval {
    account: String,
    url: String,
}

enum Saved {
    Off,
    Unreadable,
    Approved(Approval),
}

struct Publication {
    state: AppState,
    saved: Saved,
    listener: Option<Listener>,
    stopped: bool,
}

impl ShareService {
    pub(crate) async fn start(state: &AppState) -> Result<Option<Self>, Failure> {
        let config = &state.config.server;
        let listener = match &config.share_links {
            ShareLinks::Private => return Ok(None),
            ShareLinks::Desktop(_) => None,
            ShareLinks::Proxy { port, proxy, .. } => {
                let folder = config.web_dir.as_ref().ok_or("Missing share page")?;
                let routes = recipient::router(state, &folder.join("recipient"), *proxy)?;
                let socket = TcpListener::bind(config.bind_address_on(*port)).await?;
                Some(Listener::serve(socket, routes))
            }
        };
        Ok(Some(Self(Arc::new(Mutex::new(Publication {
            state: state.clone(),
            saved: Saved::Off,
            listener,
            stopped: false,
        })))))
    }

    pub(super) fn desktop(
        &self,
        folder: &DataFolder,
        assets: PathBuf,
        port: u16,
    ) -> DesktopShareLinks {
        DesktopShareLinks {
            service: Arc::downgrade(&self.0),
            folder: folder.clone(),
            assets,
            port,
        }
    }

    pub(crate) async fn shutdown(self) {
        let mut publication = self.0.lock().await;
        publication.stopped = true;
        publication.stop().await;
    }
}

impl Publication {
    async fn stop(&mut self) {
        if let ShareLinks::Desktop(address) = &self.state.config.server.share_links {
            *address.write().unwrap() = None;
        }
        if let Some(listener) = self.listener.take() {
            listener.close().await;
        }
    }
}

/// A handle cannot keep a Server running after Desktop quits.
pub struct DesktopShareLinks {
    service: Weak<Mutex<Publication>>,
    folder: DataFolder,
    assets: PathBuf,
    port: u16,
}

impl DesktopShareLinks {
    fn setting(&self) -> PathBuf {
        self.folder.path().join("share-link-url")
    }

    /// The saved origin and whether the local proxy can reach its listener.
    pub async fn status(&self) -> Result<(Option<String>, bool), Failure> {
        let service = self.service.upgrade().ok_or("Server stopped")?;
        let publication = service.lock().await;
        let saved = match &publication.saved {
            Saved::Off => None,
            Saved::Unreadable => return Err("Cannot read the saved share address".into()),
            Saved::Approved(approval) => Some(approval.url.clone()),
        };
        let on = publication
            .listener
            .as_ref()
            .is_some_and(|listener| !listener.task.is_finished());
        Ok((saved, on))
    }

    /// Only a still-installed local Account may resume the address it approved.
    pub async fn resume(&self, installed: impl FnOnce(&str) -> bool) -> Result<(), Failure> {
        let service = self.service.upgrade().ok_or("Server stopped")?;
        let mut publication = service.lock().await;
        // A failed read can work on the next start. Keep withdrawal available until
        // we know there is no saved approval or have validated the whole setting.
        publication.stop().await;
        publication.saved = Saved::Unreadable;
        let bytes = match fs::read(self.setting()) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                publication.saved = Saved::Off;
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        };
        let approved: Approval = serde_json::from_slice(&bytes)?;
        if !installed(&approved.account) {
            self.remove()?;
            publication.saved = Saved::Off;
            return Ok(());
        }
        let url = origin(&approved.url, &publication.state.config.server.web_app_url)?;
        // Show an approved address in Settings even if the proxy port is busy.
        publication.saved = Saved::Approved(approved);
        self.start(&mut publication, url, None).await
    }

    pub async fn enable(&self, account: &str, value: &str) -> Result<(), Failure> {
        let service = self.service.upgrade().ok_or("Server stopped")?;
        let mut publication = service.lock().await;
        let url = origin(value, &publication.state.config.server.web_app_url)?;
        self.start(&mut publication, url, Some(account)).await
    }

    /// Stop serving before touching the disk. If removal fails the person can
    /// see the saved address and retry without turning the listener back on.
    pub async fn disable(&self) -> Result<(), Failure> {
        let service = self.service.upgrade().ok_or("Server stopped")?;
        let mut publication = service.lock().await;
        publication.stop().await;
        self.remove()?;
        publication.saved = Saved::Off;
        Ok(())
    }

    /// A discarded installation can never consent again, even if unlink fails.
    /// No Account means a Wipe, which covers every installation.
    pub async fn forget(&self, removed: Option<&str>) -> Result<(), Failure> {
        let service = self.service.upgrade().ok_or("Server stopped")?;
        let mut publication = service.lock().await;
        if let Some(id) = removed {
            if !matches!(&publication.saved, Saved::Approved(approval) if approval.account == id) {
                return Ok(());
            }
        }
        publication.stop().await;
        publication.saved = Saved::Off;
        self.remove()?;
        Ok(())
    }

    fn remove(&self) -> io::Result<()> {
        match fs::remove_file(self.setting()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            // A previous attempt may have unlinked the file but failed to sync the directory.
            _ => sync_folder(self.folder.path()),
        }
    }

    /// write_whole can fail after rename. Keep the prior choice until sync succeeds.
    fn save(&self, approval: &Approval) -> io::Result<()> {
        let bytes = serde_json::to_vec(approval)?;
        let file = self.setting();
        let unfinished = self.folder.unfinished();
        let previous = unfinished.join(format!("share-{:032x}", rand::random::<u128>()));
        let saved = match fs::copy(&file, &previous) {
            Ok(_) => true,
            Err(error) if error.kind() == io::ErrorKind::NotFound && !file.try_exists()? => false,
            Err(error) => return Err(error),
        };
        let result = write_whole(&file, &unfinished, &bytes);
        if result.is_err() {
            if saved {
                fs::rename(previous, file)?;
                sync_folder(self.folder.path())?;
            } else {
                self.remove()?;
            }
        } else if saved {
            let _ = fs::remove_file(previous);
        }
        result
    }

    async fn start(
        &self,
        publication: &mut Publication,
        url: String,
        account: Option<&str>,
    ) -> Result<(), Failure> {
        if publication.stopped {
            return Err("Server stopped".into());
        }
        let config = &publication.state.config.server;
        let ShareLinks::Desktop(address) = &config.share_links else {
            return Err("Only available on this computer".into());
        };
        let listener = if publication
            .listener
            .as_ref()
            .is_none_or(|listener| listener.task.is_finished())
        {
            let local = Ipv4Addr::LOCALHOST;
            let routes =
                recipient::router(&publication.state, &self.assets, Some(IpAddr::V4(local)))?;
            let socket = TcpListener::bind((local, self.port)).await?;
            Some((socket, routes))
        } else {
            None
        };
        if let Some(account) = account {
            let approval = Approval {
                account: account.into(),
                url: url.clone(),
            };
            self.save(&approval)?;
            publication.saved = Saved::Approved(approval);
        }
        // If saving failed, the new socket drops without serving even one request.
        let running = listener.map(|(socket, routes)| Listener::serve(socket, routes));
        *address.write().unwrap() = Some(url);
        if running.is_some() {
            publication.listener = running;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Config, test_support::with_test_config_value};

    #[tokio::test]
    async fn recipient_listener_is_optional_and_stops_with_its_server() {
        let state = AppState::database_free_test();
        assert!(ShareService::start(&state).await.unwrap().is_none());
        for host in ["127.0.0.1", "[::1]"] {
            check_recipient_port(&state, host).await;
        }
    }

    async fn check_recipient_port(state: &AppState, host: &str) {
        let folder = recipient::fixture();
        let other = TcpListener::bind(format!("{host}:0")).await.unwrap();
        let address = other.local_addr().unwrap();
        let config = Config::for_test_with(&[
            ("HOST", host),
            ("BITTERY_WEB_DIR", folder.path().to_str().unwrap()),
            ("SHARE_LINK_URL", "https://share.example"),
            ("SHARE_LINK_PORT", &address.port().to_string()),
        ]);
        let configured = with_test_config_value(state.clone(), config);
        assert!(ShareService::start(&configured).await.is_err());
        drop(other);
        let service = ShareService::start(&configured).await.unwrap().unwrap();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let page = format!("http://{address}/share/abcdefghijklmnopqrstuvwxyzABCDEF");
        let answer = client.get(&page).send().await.unwrap();
        assert!(answer.status().is_success());
        assert!(answer
            .text()
            .await
            .unwrap()
            .contains("/recipient/recipient.js"));
        assert_eq!(
            client
                .get(format!("http://{address}/api/meta"))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        service.shutdown().await;
        assert!(client.get(&page).send().await.is_err());
        TcpListener::bind(address).await.unwrap();
    }

    #[tokio::test]
    async fn desktop_recipient_listener_resumes_without_ever_serving_the_private_app() {
        let folder = recipient::fixture();
        let assets = folder.path().join("recipient");
        let other = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = other.local_addr().unwrap();
        let mut config = Config::for_test_with(&[("WEB_APP_URL", "http://127.0.0.1:0")]);
        config.server.share_links = ShareLinks::Desktop(Default::default());
        let state = with_test_config_value(AppState::database_free_test(), config);
        let start = async || {
            let service = ShareService::start(&state).await.unwrap().unwrap();
            let handle = service.desktop(&folder, assets.clone(), address.port());
            (service, handle)
        };
        let (service, handle) = start().await;
        let origin = "https://share.example";
        handle.resume(|id| id == "local").await.unwrap();
        assert_eq!(handle.status().await.unwrap(), (None, false));
        assert!(handle.enable("local", origin).await.is_err());
        drop(other);
        assert!(handle
            .enable("local", "http://share.example")
            .await
            .is_err());
        assert_eq!(handle.status().await.unwrap(), (None, false));
        handle.enable("local", origin).await.unwrap();
        assert_eq!(handle.status().await.unwrap(), (Some(origin.into()), true));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let path = format!("http://{address}/api/v1/door");
        assert_eq!(
            client
                .get(&path)
                .header("bittery-door", crate::test_support::TEST_DOOR_KEY)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        service.shutdown().await;
        assert!(handle.enable("local", origin).await.is_err());
        let (service, handle) = start().await;
        handle.resume(|id| id == "local").await.unwrap();
        assert_eq!(handle.status().await.unwrap(), (Some(origin.into()), true));
        handle.disable().await.unwrap();
        assert!(client.get(&path).send().await.is_err());
        handle.resume(|id| id == "local").await.unwrap();
        assert_eq!(handle.status().await.unwrap(), (None, false));
        service.shutdown().await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn recipient_can_withdraw_an_unreadable_setting_before_restart() {
        use std::os::unix::fs::PermissionsExt;
        let folder = recipient::fixture();
        let port = TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut config = Config::for_test_with(&[("WEB_APP_URL", "http://127.0.0.1:0")]);
        config.server.share_links = ShareLinks::Desktop(Default::default());
        let state = with_test_config_value(AppState::database_free_test(), config);
        let start = async || {
            let service = ShareService::start(&state).await.unwrap().unwrap();
            let handle = service.desktop(&folder, folder.path().join("recipient"), port);
            (service, handle)
        };
        let (service, handle) = start().await;
        handle
            .enable("local", "https://approved.example")
            .await
            .unwrap();
        service.shutdown().await;
        let file = folder.path().join("share-link-url");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        for damaged in [
            None,
            Some("{"),
            Some(r#"{"account":"local","url":"not an address"}"#),
        ] {
            if let Some(contents) = damaged {
                fs::write(&file, contents).unwrap();
            }
            let (service, handle) = start().await;
            assert!(handle.resume(|_| true).await.is_err());
            assert!(handle.status().await.is_err());
            assert!(TcpListener::bind(("127.0.0.1", port)).await.is_ok());
            handle.disable().await.unwrap();
            assert_eq!(handle.status().await.unwrap(), (None, false));
            service.shutdown().await;
        }
        let (service, handle) = start().await;
        handle.resume(|_| true).await.unwrap();
        assert_eq!(handle.status().await.unwrap(), (None, false));
        service.shutdown().await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn recipient_failed_setting_changes_do_not_take_effect_on_restart() {
        use std::os::unix::fs::PermissionsExt;
        let folder = recipient::fixture();
        let mode =
            |value| fs::set_permissions(folder.path(), fs::Permissions::from_mode(value)).unwrap();
        let port = TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let start = async || {
            let mut config = Config::for_test_with(&[("WEB_APP_URL", "http://127.0.0.1:0")]);
            config.server.share_links = ShareLinks::Desktop(Default::default());
            let state = with_test_config_value(AppState::database_free_test(), config);
            let service = ShareService::start(&state).await.unwrap().unwrap();
            let handle = service.desktop(&folder, folder.path().join("recipient"), port);
            handle.resume(|id| id == "local").await.unwrap();
            (service, handle)
        };

        // Rename and unlink work, but opening the directory for sync fails.
        let (service, handle) = start().await;
        mode(0o300);
        let result = handle.enable("local", "https://first.example").await;
        mode(0o700);
        assert!(result.is_err());
        service.shutdown().await;
        let (service, handle) = start().await;
        assert_eq!(handle.status().await.unwrap(), (None, false));

        let approved = "https://approved.example";
        handle.enable("local", approved).await.unwrap();
        mode(0o300);
        let change = handle.enable("local", "https://second.example").await;
        mode(0o700);
        assert!(change.is_err());
        assert_eq!(
            handle.status().await.unwrap(),
            (Some(approved.into()), true)
        );
        service.shutdown().await;
        let (service, handle) = start().await;
        assert_eq!(
            handle.status().await.unwrap(),
            (Some(approved.into()), true)
        );
        // A read-only folder can prevent unlink. The socket must close before trying.
        mode(0o500);
        let off = handle.disable().await;
        mode(0o700);
        assert!(!handle.status().await.unwrap().1);
        assert!(TcpListener::bind(("127.0.0.1", port)).await.is_ok());
        assert!(off.is_err());
        handle.disable().await.unwrap();
        // An unlink that succeeded but failed its directory sync cannot roll back to On.
        handle.enable("local", approved).await.unwrap();
        mode(0o300);
        let off = handle.disable().await;
        let retry = handle.disable().await;
        mode(0o700);
        assert!(off.is_err());
        assert!(retry.is_err(), "the directory still cannot be synced");
        assert!(!handle.status().await.unwrap().1);
        handle.disable().await.unwrap();
        assert_eq!(handle.status().await.unwrap(), (None, false));
        service.shutdown().await;
        let (service, handle) = start().await;
        assert_eq!(handle.status().await.unwrap(), (None, false));
        service.shutdown().await;
    }
}
