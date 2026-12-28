use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    config::Config,
    domains::{
        auth::RequestTurns, sessions::service::SessionService, stored_objects::Room,
        sync::pubsub::SyncPubSub,
    },
    integrations::{
        favicon::{RemoteDocumentFetcher, ReqwestRemoteDocumentFetcher},
        storage::{ObjectStorage, UnavailableObjectStorage},
    },
    shared::rate_limit::{PostgresRateLimiter, RateLimiter},
};

#[derive(Clone)]
pub struct AppState {
    pub(crate) config: Arc<Config>,
    pub(crate) backups: Option<crate::data_folder::DataFolder>,
    pub db_pool: PgPool,
    pub sessions: SessionService,
    pub sync_pubsub: SyncPubSub,
    pub(crate) request_turns: RequestTurns,
    pub rate_limiter: Arc<dyn RateLimiter>,
    pub object_storage: Arc<dyn ObjectStorage>,
    pub remote_documents: Arc<dyn RemoteDocumentFetcher>,
}

impl AppState {
    pub(crate) fn from_pool_with_config(pool: PgPool, config: Arc<Config>) -> Self {
        Self {
            config,
            backups: None,
            db_pool: pool.clone(),
            sessions: SessionService::from_pool(pool.clone()),
            sync_pubsub: SyncPubSub::new(),
            request_turns: RequestTurns::default(),
            rate_limiter: Arc::new(PostgresRateLimiter::new(pool)),
            object_storage: Arc::new(UnavailableObjectStorage::new(None)),
            remote_documents: Arc::new(ReqwestRemoteDocumentFetcher::new()),
        }
    }

    /// What this person may have stored here.
    pub(crate) fn room_of<'a>(&self, user_id: &'a str) -> Room<'a> {
        Room {
            user_id,
            megabytes: self.config.server.file_limit_megabytes,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_pool(pool: PgPool) -> Self {
        Self::from_pool_with_config(pool, Arc::new(Config::for_test()))
    }

    #[cfg(test)]
    pub(crate) fn with_rate_limiter(mut self, rate_limiter: Arc<dyn RateLimiter>) -> Self {
        self.rate_limiter = rate_limiter;
        self
    }

    pub fn with_object_storage(mut self, storage: Arc<dyn ObjectStorage>) -> Self {
        self.object_storage = storage;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_remote_documents(mut self, fetcher: Arc<dyn RemoteDocumentFetcher>) -> Self {
        self.remote_documents = fetcher;
        self
    }

    /// Wake all SSE sync connections so they check for new events.
    pub fn notify_sync(&self) {
        self.sync_pubsub.notify_sync();
    }

    /// Closes the streams of the Sessions that ended. Everybody else keeps theirs.
    pub fn notify_sessions_ended(&self, user_id: &str) {
        self.sync_pubsub.notify_sessions_ended(user_id);
    }

    #[cfg(test)]
    pub(crate) fn database_free_test() -> Self {
        use crate::shared::rate_limit::NoopRateLimiter;
        use sqlx::postgres::PgPoolOptions;

        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://test:test@127.0.0.1:1/bittery_router_shape")
            .expect("fixed database-free test URL should parse");
        Self::from_pool(pool).with_rate_limiter(Arc::new(NoopRateLimiter))
    }
}

/// Extension trait: on `Ok`, wake SSE sync connections.
pub(crate) trait NotifySyncExt<T> {
    fn notify_sync(self, state: &AppState) -> Self;
}

impl<T> NotifySyncExt<T> for Result<T, crate::shared::error::AppError> {
    fn notify_sync(self, state: &AppState) -> Self {
        if self.is_ok() {
            state.notify_sync();
        }
        self
    }
}
