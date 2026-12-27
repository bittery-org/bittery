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

struct Publication {
    state: AppState,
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
                let socket = TcpListener::bind((config.host.as_str(), *port)).await?;
                Some(Listener::serve(socket, routes))
            }
        };
        Ok(Some(Self(Arc::new(Mutex::new(Publication {
            state: state.clone(),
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
        let saved = match fs::read_to_string(self.setting()) {
            Ok(value) => Some(origin(
                &value,
                &publication.state.config.server.web_app_url,
            )?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        let on = publication
            .listener
            .as_ref()
            .is_some_and(|listener| !listener.task.is_finished());
        Ok((saved, on))
    }

    pub async fn resume(&self) -> Result<(), Failure> {
        if let (Some(value), false) = self.status().await? {
            self.enable(&value, false).await?;
        }
        Ok(())
    }

    pub async fn set(&self, url: Option<&str>) -> Result<(), Failure> {
        if let Some(value) = url {
            return self.enable(value, true).await;
        }
        let service = self.service.upgrade().ok_or("Server stopped")?;
        let mut publication = service.lock().await;
        self.save(None)?;
        publication.stop().await;
        Ok(())
    }

    /// Losing the last Account always closes the socket, even on a read-only disk.
    pub async fn forget(&self) -> Result<(), Failure> {
        let service = self.service.upgrade().ok_or("Server stopped")?;
        let mut publication = service.lock().await;
        publication.stop().await;
        self.remove()?;
        Ok(())
    }

    fn remove(&self) -> io::Result<()> {
        match fs::remove_file(self.setting()) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
            Ok(()) => sync_folder(self.folder.path()),
        }
    }

    /// write_whole can fail after rename, as can the directory sync after unlink.
    /// Keep a rollback copy on the same volume until both the change and its sync succeed.
    fn save(&self, value: Option<&str>) -> io::Result<()> {
        let file = self.setting();
        let unfinished = self.folder.unfinished();
        let previous = unfinished.join(format!("share-{:032x}", rand::random::<u128>()));
        let saved = match fs::copy(&file, &previous) {
            Ok(_) => true,
            Err(error) if error.kind() == io::ErrorKind::NotFound && !file.try_exists()? => false,
            Err(error) => return Err(error),
        };
        let result = match value {
            Some(url) => write_whole(&file, &unfinished, url.as_bytes()),
            None => self.remove(),
        };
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

    async fn enable(&self, value: &str, save: bool) -> Result<(), Failure> {
        let service = self.service.upgrade().ok_or("Server stopped")?;
        let mut publication = service.lock().await;
        if publication.stopped {
            return Err("Server stopped".into());
        }
        let config = &publication.state.config.server;
        let ShareLinks::Desktop(address) = &config.share_links else {
            return Err("Only available on this computer".into());
        };
        let url = origin(value, &config.web_app_url)?;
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
        if save {
            self.save(Some(&url))?;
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
        let folder = recipient::fixture();
        let other = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = other.local_addr().unwrap();
        let config = Config::for_test_with(&[
            ("HOST", "127.0.0.1"),
            ("BITTERY_WEB_DIR", folder.path().to_str().unwrap()),
            ("SHARE_LINK_URL", "https://share.example"),
            ("SHARE_LINK_PORT", &address.port().to_string()),
        ]);
        let configured = with_test_config_value(state, config);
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
        handle.resume().await.unwrap();
        assert_eq!(handle.status().await.unwrap(), (None, false));
        assert!(handle.set(Some(origin)).await.is_err());
        drop(other);
        assert!(handle.set(Some("http://share.example")).await.is_err());
        assert_eq!(handle.status().await.unwrap(), (None, false));
        handle.set(Some(origin)).await.unwrap();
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
        assert!(handle.set(Some(origin)).await.is_err());
        let (service, handle) = start().await;
        handle.resume().await.unwrap();
        assert_eq!(handle.status().await.unwrap(), (Some(origin.into()), true));
        handle.set(None).await.unwrap();
        assert!(client.get(&path).send().await.is_err());
        handle.resume().await.unwrap();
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
            handle.resume().await.unwrap();
            (service, handle)
        };

        // Rename and unlink work, but opening the directory for sync fails.
        let (service, handle) = start().await;
        mode(0o300);
        let result = handle.set(Some("https://first.example")).await;
        mode(0o700);
        assert!(result.is_err());
        service.shutdown().await;
        let (service, handle) = start().await;
        assert_eq!(handle.status().await.unwrap(), (None, false));

        let approved = "https://approved.example";
        handle.set(Some(approved)).await.unwrap();
        for (next, permissions) in [
            (Some("https://second.example"), 0o300),
            (None, 0o300),
            (None, 0o500),
        ] {
            mode(permissions);
            let result = handle.set(next).await;
            mode(0o700);
            assert!(result.is_err());
            assert_eq!(
                handle.status().await.unwrap(),
                (Some(approved.into()), true)
            );
        }
        service.shutdown().await;
        let (service, handle) = start().await;
        assert_eq!(
            handle.status().await.unwrap(),
            (Some(approved.into()), true)
        );
        handle.set(None).await.unwrap();
        service.shutdown().await;
        let (service, handle) = start().await;
        assert_eq!(handle.status().await.unwrap(), (None, false));
        service.shutdown().await;
    }
}
