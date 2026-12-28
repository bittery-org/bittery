use std::{error::Error, fs::File, future::Future, path::PathBuf, sync::Arc, time::Duration};

use super::connections::{self, Limits};
use super::private_access::{PrivateAccess, PrivateServer};
use super::share_listener::{DesktopShareLinks, ShareService};
use crate::data_folder::https::{Certificate, Identity};
use axum::Router;
use tokio::{net::TcpListener, sync::oneshot, time::timeout};
use tracing::warn;

use crate::config::{Config, SmtpTls, ADDRESS_ON_THIS_COMPUTER};
use crate::data_folder::{backup, is_set, postgres::OwnPostgres, DataFolder};
use crate::domains::door;
use crate::http::web_app;
use crate::integrations::storage::object_storage_from_config;
use crate::{create_app, db, AppState, EdgeHttpConfig, JobRunner};

type RuntimeError = Box<dyn Error + Send + Sync>;
const SHUTDOWN_GRACE: Duration = Duration::from_secs(30);
/// Docker ends a container ten seconds after it has asked for the end, and the database needs the last of them. The
/// connections for Sync stay open until somebody ends them, so this is waited for each time.
const SHUTDOWN_GRACE_WITH_DATABASE: Duration = Duration::from_secs(2);

/// Why a Server has ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    AsAsked,
    /// A backup lies ready, and the next start takes it over.
    ForRestore,
}

/// What a Server has that keeps everything in one folder.
struct Own {
    folder: DataFolder,
    postgres: Option<OwnPostgres>,
    /// Until the Server has started.
    alone: Option<File>,
    /// Closed after the database has ended.
    _taken: File,
}

impl Own {
    async fn open(folder: DataFolder) -> Result<Self, RuntimeError> {
        let taken = folder.take()?;
        // Before the database answers. Nobody makes a backup of one that is empty yet, half restored or half changed.
        let alone = folder.work_alone_async().await?;
        if backup::is_retired(folder.path()) && !folder.restore().try_exists()? {
            return Err(
                "This Server has moved. Keep it stopped. If interrupted, repeat the move command."
                    .into(),
            );
        }
        folder.make_ready()?;
        let postgres = if !folder.is_desktop() && is_set("DATABASE_URL") {
            None
        } else {
            Some(OwnPostgres::start(&folder).await?)
        };
        Ok(Self {
            folder,
            postgres,
            alone: Some(alone),
            _taken: taken,
        })
    }
}

/// Owns the complete production server lifetime behind one startup interface.
pub struct ServerRuntime {
    app: Router,
    shares: Option<ShareService>,
    bind_address: String,
    https: Option<Certificate>,
    limits: Limits,
    private: Option<PrivateServer>,
    shutdown_grace: Duration,
    job_runner: Option<JobRunner>,
    own: Option<Own>,
}

impl ServerRuntime {
    pub async fn from_env() -> Result<Self, RuntimeError> {
        let Some(folder) = DataFolder::from_env() else {
            return Self::start(Config::from_env()?, None).await;
        };
        Self::open_folder(folder).await.map(|(server, _)| server)
    }

    /// The Server that lives inside Desktop, and the whole address that opens it.
    /// No environment, no listener at startup and no address in the log.
    pub async fn on_this_computer(
        folder: PathBuf,
        postgres_bin: PathBuf,
    ) -> Result<(Self, String), RuntimeError> {
        Self::open_folder(DataFolder::desktop(folder, postgres_bin)).await
    }

    async fn open_folder(folder: DataFolder) -> Result<(Self, String), RuntimeError> {
        let mut own = Own::open(folder).await?;
        let started = Self::start_in_folder(&own).await;
        own.alone = None;
        match started {
            Ok((mut runtime, address)) => {
                if own.postgres.is_some() {
                    runtime.shutdown_grace = SHUTDOWN_GRACE_WITH_DATABASE;
                }
                runtime.own = Some(own);
                Ok((runtime, address))
            }
            Err(error) => {
                if let Some(postgres) = own.postgres.take() {
                    postgres.stop().await;
                }
                Err(error)
            }
        }
    }

    async fn start_in_folder(own: &Own) -> Result<(Self, String), RuntimeError> {
        // It brings its secrets along, so it comes before them.
        if own.postgres.is_some() {
            backup::take_over(&own.folder).await?;
        } else if own.folder.restore().try_exists()? {
            return Err("A restore is pending. Start with the Server's own database.".into());
        }
        if backup::is_retired(own.folder.path()) {
            return Err("This Server has moved and must stay stopped.".into());
        }
        let (secrets, are_new) = own.folder.take_secrets()?;
        let desktop = own.folder.is_desktop();
        let mut config = if desktop {
            Config::desktop(&own.folder, &secrets)?
        } else {
            Config::from_env_and_folder(&own.folder, &secrets)?
        };
        let https = Identity::start(&own.folder, &mut config.server)?
            .map(Certificate::new)
            .transpose()?;
        let address = door::whole_address(&config.server);
        let is_only_here = config.server.web_app_url == ADDRESS_ON_THIS_COMPUTER;
        // A secret of the environment is known already, and a host may keep this log for long.
        let pairing = config.server.tls_spki_sha256.is_some();
        let shows_address = !desktop && are_new && config.server.door.opens(&secrets.door_key);
        let mut runtime = Self::start(
            config,
            own.postgres
                .as_ref()
                .and(own.alone.as_ref())
                .map(|lock| (&own.folder, lock)),
        )
        .await?;
        backup::record_coverage(&own.folder, own.postgres.is_some())?;
        runtime.https = https;
        // Only once. Whoever reads the log later needs the command, and so the right to give it.
        if pairing {
            println!(
                "For a private pairing link and QR code, run bittery address in the container."
            );
        } else if shows_address {
            println!("\nBittery is ready. Open this address. Its last part is secret:\n\n    {address}\n");
            println!("It is shown again by: bittery address\n");
        }
        if is_only_here {
            println!("The private Server address works only on this computer until you set BITTERY_HTTPS_URL for direct access or WEB_APP_URL behind a proxy.");
        }
        Ok((runtime, address))
    }

    /// With `own_database`, a backup goes there before a new release changes the database.
    async fn start(
        config: Config,
        own_database: Option<(&DataFolder, &File)>,
    ) -> Result<Self, RuntimeError> {
        let config = Arc::new(config);
        let edge_config =
            EdgeHttpConfig::from_server_config(&config.server).map_err(std::io::Error::other)?;
        if config
            .smtp
            .as_ref()
            .is_some_and(|smtp| smtp.tls == SmtpTls::None)
        {
            warn!("SMTP_TLS=none: mails, their codes and the SMTP password travel without encryption. Use it only for a mail server in the same private network");
        }
        if db::may_be_read_on_the_way(&config.database.url) {
            warn!("DATABASE_URL: the connection to the database is not protected against somebody on the way. Add sslmode=verify-full, and sslrootcert if the database has a certificate of its own");
        }
        let bind_address = config.server.bind_address();
        let pool = db::connect_with_config(&config.database)
            .await
            .map_err(db::does_not_open)?;
        if let Some((folder, lock)) = own_database {
            // Before the backup, because this release goes no further with such a database.
            db::assert_accounts_can_be_opened(&pool).await?;
            backup::make_before_migrations(folder, &pool, lock).await?;
        }
        let own_database = own_database.map(|(folder, _)| folder);
        db::run_migrations(&pool).await?;
        if let Some(folder) = own_database {
            folder.note_release()?;
        }

        let object_storage = object_storage_from_config(&config.storage)?;
        let mut state = AppState::from_pool_with_config(pool.clone(), Arc::clone(&config))
            .with_object_storage(object_storage);

        state.backups = own_database.cloned();
        let app = web_app::around(create_app(state.clone(), edge_config), &config)?;
        let private = own_database
            .filter(|folder| folder.is_desktop())
            .map(|_| PrivateServer::new(state.clone()));
        let shares = ShareService::start(&state).await?;
        let mut job_runner = JobRunner::start(pool, state.object_storage, state.remote_documents);
        if let Some(folder) = own_database {
            job_runner.backups(folder.clone());
        }

        Ok(Self {
            app,
            shares,
            bind_address,
            https: None,
            limits: Limits::of(config.server.trust_proxy_mode),
            shutdown_grace: SHUTDOWN_GRACE,
            job_runner: Some(job_runner),
            private,
            own: None,
        })
    }

    pub fn backups(&self) -> Option<backup::BackupControl> {
        self.own
            .as_ref()
            .filter(|o| o.postgres.is_some())
            .map(|o| backup::BackupControl(o.folder.clone()))
    }

    pub fn app(&self) -> Router {
        self.app.clone()
    }

    pub fn private_access(&self) -> Option<PrivateAccess> {
        self.private.as_ref().map(|server| server.access.clone())
    }

    pub fn desktop_share_links(&self, assets: PathBuf, port: u16) -> Option<DesktopShareLinks> {
        let folder = &self.own.as_ref()?.folder;
        let service = self.shares.as_ref()?;
        folder
            .is_desktop()
            .then(|| service.desktop(folder, assets, port))
    }

    pub fn bind_address(&self) -> &str {
        &self.bind_address
    }

    /// The app uses `app()` directly. The same background work and database live until it quits.
    pub async fn run_in_desktop(
        mut self,
        shutdown: impl Future<Output = ()> + Send,
    ) -> Result<Ended, RuntimeError> {
        let result = tokio::select! {
            () = async {
                if let Some(server) = self.private.take() { server.run().await; }
                std::future::pending::<()>().await;
            } => unreachable!(),
            () = shutdown => Ok(Ended::AsAsked),
            ended = own_ended(self.own.as_mut()) => ended,
        };
        self.finish().await;
        result
    }

    pub async fn serve<F>(
        mut self,
        listener: TcpListener,
        shutdown_signal: F,
    ) -> Result<Ended, RuntimeError>
    where
        F: Future<Output = ()> + Send,
    {
        let result = {
            let app = self.app();
            let (http_shutdown_tx, http_shutdown_rx) = oneshot::channel();
            let shutdown = async move {
                let _ = http_shutdown_rx.await;
            };
            let server =
                connections::serve(listener, self.https.take(), app, self.limits, shutdown);
            tokio::pin!(server);

            let ended = tokio::select! {
                () = &mut server => unreachable!("it ends only once it is asked to"),
                () = shutdown_signal => Ok(Ended::AsAsked),
                ended = own_ended(self.own.as_mut()) => ended,
            };
            self.begin_shutdown();
            let _ = http_shutdown_tx.send(());
            if timeout(self.shutdown_grace, &mut server).await.is_err() {
                warn!(
                    grace_seconds = self.shutdown_grace.as_secs_f64(),
                    "HTTP connections exceeded the graceful shutdown period and were terminated"
                );
            }
            ended
        };

        self.finish().await;
        result
    }

    async fn finish(&mut self) {
        if let Some(shares) = self.shares.take() {
            shares.shutdown().await;
        }
        self.shutdown_background_tasks().await;
        if let Some(postgres) = self.own.as_mut().and_then(|own| own.postgres.take()) {
            postgres.stop().await;
        }
    }

    fn begin_shutdown(&self) {
        if let Some(job_runner) = &self.job_runner {
            job_runner.request_shutdown();
        }
    }

    async fn shutdown_background_tasks(&mut self) {
        self.begin_shutdown();
        if let Some(job_runner) = self.job_runner.take() {
            if !job_runner.shutdown(self.shutdown_grace).await {
                warn!(
                    grace_seconds = self.shutdown_grace.as_secs(),
                    "scheduled jobs exceeded the graceful shutdown period and were cancelled"
                );
            }
        }
    }
}

/// Never, for a Server without a folder. A Server without its database has nothing to say, and whoever started the
/// container starts it anew.
async fn own_ended(own: Option<&mut Own>) -> Result<Ended, RuntimeError> {
    let Some(Own {
        folder,
        postgres: Some(postgres),
        ..
    }) = own
    else {
        return std::future::pending().await;
    };
    tokio::select! {
        status = postgres.ended() => Err(format!("PostgreSQL has ended by itself ({})", status?).into()),
        () = backup::is_asked_for(folder) => Ok(Ended::ForRestore),
    }
}

impl Drop for ServerRuntime {
    fn drop(&mut self) {
        self.begin_shutdown();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    use axum::{
        response::sse::{Event, Sse},
        routing::get,
        Router,
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        sync::oneshot,
        time::Duration,
    };

    use super::{Limits, ServerRuntime};
    use crate::JobRunner;

    #[tokio::test]
    async fn server_shutdown_stops_background_tasks() {
        let job_runner = JobRunner::idle_for_test();
        let mut shutdown = job_runner.shutdown_receiver();
        let job_stopped = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&job_stopped);
        let job = tokio::spawn(async move {
            let _ = shutdown.changed().await;
            stopped.store(true, Ordering::SeqCst);
        });
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test listener should bind");
        let runtime = ServerRuntime {
            app: Router::new().route("/", get(|| async { "OK" })),
            bind_address: listener.local_addr().unwrap().to_string(),
            https: None,
            limits: Limits::DIRECT,
            shutdown_grace: Duration::from_secs(1),
            job_runner: Some(job_runner),
            private: None,
            shares: None,
            own: None,
        };
        let (shutdown_tx, shutdown_rx) = oneshot::channel();

        let server = tokio::spawn(runtime.serve(listener, async move {
            let _ = shutdown_rx.await;
        }));
        shutdown_tx.send(()).expect("shutdown should signal");

        tokio::time::timeout(Duration::from_secs(1), server)
            .await
            .expect("server should stop within the grace period")
            .expect("server task should not panic")
            .expect("server should shut down cleanly");
        job.await.expect("the job should end");
        assert!(job_stopped.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn server_shutdown_bounds_an_open_stream_and_still_stops_background_tasks() {
        let job_runner = JobRunner::idle_for_test();
        let mut background_shutdown = job_runner.shutdown_receiver();
        let job_stopped = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&job_stopped);
        let job = tokio::spawn(async move {
            let _ = background_shutdown.changed().await;
            stopped.store(true, Ordering::SeqCst);
        });
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test listener should bind");
        let address = listener.local_addr().unwrap();
        let runtime = ServerRuntime {
            app: Router::new().route(
                "/events",
                get(|| async {
                    Sse::new(async_stream::stream! {
                        yield Ok::<_, std::convert::Infallible>(Event::default().data("open"));
                        std::future::pending::<()>().await;
                    })
                }),
            ),
            bind_address: address.to_string(),
            https: None,
            limits: Limits::DIRECT,
            shutdown_grace: Duration::from_millis(20),
            job_runner: Some(job_runner),
            private: None,
            shares: None,
            own: None,
        };
        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        let server = tokio::spawn(runtime.serve(listener, async move {
            let _ = shutdown_rx.await;
        }));

        let mut connection = TcpStream::connect(address)
            .await
            .expect("stream client should connect");
        connection
            .write_all(b"GET /events HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .expect("stream request should write");
        let mut response = [0_u8; 256];
        let bytes_read =
            tokio::time::timeout(Duration::from_secs(1), connection.read(&mut response))
                .await
                .expect("stream should respond")
                .expect("stream response should read");
        assert!(String::from_utf8_lossy(&response[..bytes_read]).contains("200 OK"));

        shutdown_tx.send(()).expect("shutdown should signal");
        tokio::time::timeout(Duration::from_secs(1), server)
            .await
            .expect("bounded HTTP shutdown should terminate the server")
            .expect("server task should not panic")
            .expect("server should shut down cleanly");
        job.await.expect("the job should end");
        assert!(job_stopped.load(Ordering::SeqCst));
    }

    /// Whoever says nothing, or half of something, loses the connection. A stream that is open stays.
    #[tokio::test]
    async fn half_a_request_does_not_keep_its_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let runtime = ServerRuntime {
            app: Router::new().route("/", get(|| async { "OK" })).route(
                "/events",
                get(|| async {
                    Sse::new(async_stream::stream! {
                        yield Ok::<_, std::convert::Infallible>(Event::default().data("open"));
                        std::future::pending::<()>().await;
                    })
                }),
            ),
            bind_address: address.to_string(),
            https: None,
            limits: Limits {
                silence: Duration::from_millis(200),
                ..Limits::DIRECT
            },
            shutdown_grace: Duration::from_millis(20),
            job_runner: None,
            private: None,
            shares: None,
            own: None,
        };
        let server = tokio::spawn(runtime.serve(listener, std::future::pending()));
        let open = async |said: &[u8]| {
            let mut connection = TcpStream::connect(address).await.unwrap();
            connection.write_all(said).await.unwrap();
            connection
        };
        let mut stream = open(b"GET /events HTTP/1.1\r\nHost: localhost\r\n\r\n").await;
        let mut answer = [0; 1024];
        assert!(stream.read(&mut answer).await.unwrap() > 0);
        let mut halves = Vec::new();
        for said in [&b""[..], b"GET / HTTP/1.1\r\nHost: loc"] {
            halves.push(open(said).await);
        }

        for half in &mut halves {
            let end = tokio::time::timeout(Duration::from_secs(5), half.read(&mut answer)).await;
            assert_eq!(end.expect("it should be closed").unwrap_or(0), 0);
        }
        let still =
            tokio::time::timeout(Duration::from_millis(500), stream.read(&mut answer)).await;
        assert!(still.is_err(), "the stream should stay open");
        server.abort();
    }
}
