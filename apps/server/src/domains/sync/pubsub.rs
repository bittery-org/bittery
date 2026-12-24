use std::sync::Arc;

use fred::clients::SubscriberClient;
use fred::prelude::*;
use tokio::{
    sync::{broadcast, watch},
    task::JoinHandle,
};
use tracing::{info, warn};

/// How many notices a slow connection may miss before it has to look for itself.
const CHANNEL_CAPACITY: usize = 128;
const SYNC_CHANNEL: &str = "sync:wake";
const SESSIONS_CHANNEL: &str = "sessions:ended";

/// Wakes every open stream, on this instance and with Redis on all others. A notice only says that it
/// is time to look, and each stream looks for itself. Whoever hangs up drops what it subscribed to, so
/// nobody has to count the connections.
#[derive(Clone)]
pub struct SyncPubSub {
    changed: broadcast::Sender<()>,
    ended: broadcast::Sender<String>,
    redis: Option<RedisBackend>,
}

#[derive(Clone)]
struct RedisBackend {
    publish_pool: Pool,
    subscriber: SubscriberClient,
}

pub(crate) struct Notices {
    /// Something changed, and clients fetch it with `/sync/changes`.
    pub(crate) changed: broadcast::Receiver<()>,
    /// The User of whom at least one Session ended.
    pub(crate) ended: broadcast::Receiver<String>,
}

impl Default for SyncPubSub {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncPubSub {
    /// Create an in-memory-only instance (no Redis).
    pub fn new() -> Self {
        Self {
            changed: broadcast::channel(CHANNEL_CAPACITY).0,
            ended: broadcast::channel(CHANNEL_CAPACITY).0,
            redis: None,
        }
    }

    /// Create an instance backed by Redis for cross-instance fan-out.
    pub async fn with_redis(pool: Pool) -> Self {
        let config = pool.client_config();
        let subscriber =
            SubscriberClient::new(config, None, None, Some(ReconnectPolicy::default()));
        if let Err(error) = subscriber.init().await {
            warn!(error = %error, "failed to initialize Redis subscriber client");
        }
        Self {
            redis: Some(RedisBackend {
                publish_pool: pool,
                subscriber,
            }),
            ..Self::new()
        }
    }

    pub fn notify_sync(&self) {
        let _ = self.changed.send(());
        self.publish(SYNC_CHANNEL, "1".to_owned());
    }

    /// Call this once the end is committed, because every stream of the User looks at once.
    pub fn notify_sessions_ended(&self, user_id: &str) {
        let _ = self.ended.send(user_id.to_owned());
        self.publish(SESSIONS_CHANNEL, user_id.to_owned());
    }

    fn publish(&self, channel: &'static str, message: String) {
        let Some(redis) = &self.redis else {
            return;
        };
        let pool = redis.publish_pool.clone();
        tokio::spawn(async move {
            if let Err(error) = pool.next().publish::<(), _, _>(channel, message).await {
                warn!(channel, error = %error, "failed to publish to Redis");
            }
        });
    }

    pub(crate) fn subscribe(&self) -> Notices {
        Notices {
            changed: self.changed.subscribe(),
            ended: self.ended.subscribe(),
        }
    }

    /// Start the Redis dispatch loop. Must be called once on startup.
    /// Listens for incoming Redis pub/sub messages and fans them out locally.
    /// Only needed when Redis is configured.
    pub fn start_dispatch(
        self: &Arc<Self>,
        mut shutdown: watch::Receiver<bool>,
    ) -> Option<JoinHandle<()>> {
        let redis = self.redis.as_ref()?;

        let pubsub = Arc::clone(self);
        let subscriber = redis.subscriber.clone();
        let mut message_rx = redis.subscriber.message_rx();
        Some(tokio::spawn(async move {
            if *shutdown.borrow() {
                info!("Redis pub/sub dispatch loop ended");
                return;
            }
            tokio::select! {
                result = subscriber.subscribe(vec![SYNC_CHANNEL, SESSIONS_CHANNEL]) => {
                    if let Err(error) = result {
                        warn!(error = %error, "failed to subscribe to Redis channels");
                    }
                }
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        info!("Redis pub/sub dispatch loop ended");
                        return;
                    }
                }
            }
            loop {
                let message = tokio::select! {
                    message = message_rx.recv() => match message {
                        Ok(message) => message,
                        Err(_) => break,
                    },
                    changed = shutdown.changed() => {
                        if changed.is_err() || *shutdown.borrow() {
                            break;
                        }
                        continue;
                    }
                };
                if message.channel == SYNC_CHANNEL {
                    let _ = pubsub.changed.send(());
                } else if message.channel == SESSIONS_CHANNEL {
                    if let Ok(user_id) = message.value.convert() {
                        let _ = pubsub.ended.send(user_id);
                    }
                }
            }

            info!("Redis pub/sub dispatch loop ended");
        }))
    }
}
