use std::{
    error::Error,
    future::{Future, IntoFuture},
    net::SocketAddr,
    sync::Arc,
    time::Duration,
};

use axum::Router;
use sqlx::migrate::MigrateError;
use tokio::{net::TcpListener, sync::oneshot, time::timeout};
use tracing::warn;

use crate::config::{Config, SmtpTls};
use crate::integrations::storage::object_storage_from_config;
use crate::{create_app, db, AppState, EdgeHttpConfig, JobRunner};

type RuntimeError = Box<dyn Error + Send + Sync>;
const JOB_SHUTDOWN_GRACE: Duration = Duration::from_secs(30);
const HTTP_SHUTDOWN_GRACE: Duration = Duration::from_secs(30);

fn database_does_not_open(error: sqlx::Error) -> RuntimeError {
    match error {
        sqlx::Error::PoolTimedOut => {
            "The database does not answer. Is PostgreSQL running, and does DATABASE_URL lead to it?"
                .into()
        }
        other => other.into(),
    }
}

fn database_does_not_fit(error: MigrateError) -> RuntimeError {
    match error {
        MigrateError::VersionMissing(_) => "A newer release of Bittery has changed this database, and this one cannot read it. Start the newer release, or go back with a backup from before: ./bittery restore backups/…".into(),
        other => other.into(),
    }
}

/// Owns the complete production server lifetime behind one startup interface.
pub struct ServerRuntime {
    app: Router,
    bind_address: String,
    http_shutdown_grace: Duration,
    job_runner: Option<JobRunner>,
}

impl ServerRuntime {
    pub async fn from_env() -> Result<Self, RuntimeError> {
        let config = Arc::new(Config::from_env()?);
        let edge_config =
            EdgeHttpConfig::from_server_config(&config.server).map_err(std::io::Error::other)?;
        if config
            .smtp
            .as_ref()
            .is_some_and(|smtp| smtp.tls == SmtpTls::None)
        {
            warn!("SMTP_TLS=none: mails, their codes and the SMTP password travel without encryption. Use it only for a mail server in the same private network");
        }
        let bind_address = config.server.bind_address();
        let pool = db::connect_with_config(&config.database)
            .await
            .map_err(database_does_not_open)?;
        db::run_migrations_with_config(&pool, &config.database)
            .await
            .map_err(database_does_not_fit)?;

        let object_storage = object_storage_from_config(&config.storage)?;
        let state = AppState::from_pool_with_config(pool.clone(), Arc::clone(&config))
            .with_object_storage(object_storage);

        let job_runner = JobRunner::start(
            pool,
            state.object_storage.clone(),
            state.remote_documents.clone(),
        );
        let app = create_app(state, edge_config);

        Ok(Self {
            app,
            bind_address,
            http_shutdown_grace: HTTP_SHUTDOWN_GRACE,
            job_runner: Some(job_runner),
        })
    }

    pub fn app(&self) -> Router {
        self.app.clone()
    }

    pub fn bind_address(&self) -> &str {
        &self.bind_address
    }

    pub async fn serve<F>(
        mut self,
        listener: TcpListener,
        shutdown_signal: F,
    ) -> Result<(), std::io::Error>
    where
        F: Future<Output = ()> + Send,
    {
        let result = {
            let app = self.app();
            let (http_shutdown_tx, http_shutdown_rx) = oneshot::channel();
            let server = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(async move {
                let _ = http_shutdown_rx.await;
            })
            .into_future();
            tokio::pin!(server);

            tokio::select! {
                result = &mut server => result,
                () = shutdown_signal => {
                    self.begin_shutdown();
                    let _ = http_shutdown_tx.send(());
                    match timeout(self.http_shutdown_grace, &mut server).await {
                        Ok(result) => result,
                        Err(_) => {
                            warn!(
                                grace_seconds = self.http_shutdown_grace.as_secs_f64(),
                                "HTTP connections exceeded the graceful shutdown period and were terminated"
                            );
                            Ok(())
                        }
                    }
                }
            }
        };

        self.shutdown_background_tasks().await;
        result
    }

    fn begin_shutdown(&self) {
        if let Some(job_runner) = &self.job_runner {
            job_runner.request_shutdown();
        }
    }

    async fn shutdown_background_tasks(&mut self) {
        self.begin_shutdown();
        if let Some(job_runner) = self.job_runner.take() {
            if !job_runner.shutdown(JOB_SHUTDOWN_GRACE).await {
                warn!(
                    grace_seconds = JOB_SHUTDOWN_GRACE.as_secs(),
                    "scheduled jobs exceeded the graceful shutdown period and were cancelled"
                );
            }
        }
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

    use super::{database_does_not_fit, database_does_not_open, MigrateError, ServerRuntime};
    use crate::JobRunner;

    #[test]
    fn a_database_that_does_not_answer_or_is_too_new_says_what_to_do() {
        let silent = database_does_not_open(sqlx::Error::PoolTimedOut).to_string();
        assert!(silent.contains("Is PostgreSQL running"), "{silent}");
        let newer = database_does_not_fit(MigrateError::VersionMissing(20991231000000)).to_string();
        assert!(newer.contains("./bittery restore"), "{newer}");
    }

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
            http_shutdown_grace: Duration::from_secs(1),
            job_runner: Some(job_runner),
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
            http_shutdown_grace: Duration::from_millis(20),
            job_runner: Some(job_runner),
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
}
