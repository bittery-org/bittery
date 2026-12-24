use std::sync::Arc;

use fred::clients::SubscriberClient;
use fred::{prelude::*, types::Message};
use tokio::{
    sync::{
        broadcast::{self, error::RecvError},
        watch,
    },
    task::JoinHandle,
};
use tracing::{info, warn};
use uuid::Uuid;

/// How many notices a slow connection may miss before it has to look for itself.
const CHANNEL_CAPACITY: usize = 128;
const SYNC_CHANNEL: &str = "sync:wake";
const SESSIONS_CHANNEL: &str = "sessions:ended";

/// Wakes every open stream, on this instance and with Redis on all others. A notice only says that it
/// is time to look, and each stream looks for itself. Whoever hangs up drops what it subscribed to, so
/// nobody has to count the connections.
#[derive(Clone)]
pub struct SyncPubSub {
    /// Redis also sends an instance its own notices, which its streams know already.
    instance: Arc<str>,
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
            instance: Uuid::new_v4().to_string().into(),
            changed: broadcast::channel(CHANNEL_CAPACITY).0,
            ended: broadcast::channel(CHANNEL_CAPACITY).0,
            redis: None,
        }
    }

    /// Create an instance backed by Redis for cross-instance fan-out. `start_dispatch` connects it.
    pub fn with_redis(pool: Pool) -> Self {
        let config = Config {
            // Otherwise a first attempt that fails is the last one.
            fail_fast: false,
            ..pool.client_config()
        };
        let policy = ReconnectPolicy::new_exponential(0, 100, 30_000, 2);
        Self {
            redis: Some(RedisBackend {
                publish_pool: pool,
                subscriber: SubscriberClient::new(config, None, None, Some(policy)),
            }),
            ..Self::new()
        }
    }

    pub fn notify_sync(&self) {
        let _ = self.changed.send(());
        self.publish(SYNC_CHANNEL, "");
    }

    /// Call this once the end is committed, because every stream of the User looks at once.
    pub fn notify_sessions_ended(&self, user_id: &str) {
        let _ = self.ended.send(user_id.to_owned());
        self.publish(SESSIONS_CHANNEL, user_id);
    }

    fn publish(&self, channel: &'static str, message: &str) {
        let Some(redis) = &self.redis else {
            return;
        };
        let message = format!("{}:{message}", self.instance);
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
        let subscriber = self.redis.as_ref()?.subscriber.clone();
        let pubsub = Arc::clone(self);
        let mut messages = subscriber.message_rx();
        let mut connected = subscriber.reconnect_rx();
        Some(tokio::spawn(async move {
            // It ends together with this task.
            let connection = subscriber.connect();
            while !*shutdown.borrow() {
                tokio::select! {
                    message = messages.recv() => match message {
                        Ok(message) => pubsub.pass_on(&message),
                        // Nobody knows what the missed ones said.
                        Err(RecvError::Lagged(_)) => pubsub.wake_all(),
                        Err(RecvError::Closed) => break,
                    },
                    // Also the first one. A new connection has no subscriptions, and what others sent
                    // in between is lost.
                    server = connected.recv() => {
                        if matches!(server, Err(RecvError::Closed)) {
                            break;
                        }
                        match subscriber.subscribe(vec![SYNC_CHANNEL, SESSIONS_CHANNEL]).await {
                            Ok(()) => pubsub.wake_all(),
                            // The connection is gone again, and the next one comes back here.
                            Err(error) => warn!(error = %error, "failed to subscribe to Redis channels"),
                        }
                    }
                    changed = shutdown.changed() => if changed.is_err() {
                        break;
                    },
                }
            }
            connection.abort();
            info!("Redis pub/sub dispatch loop ended");
        }))
    }

    fn pass_on(&self, message: &Message) {
        let Ok(content) = message.value.clone().convert::<String>() else {
            return;
        };
        let Some((instance, user_id)) = content.split_once(':') else {
            return;
        };
        if instance == &*self.instance {
            return;
        }
        if message.channel == SYNC_CHANNEL {
            let _ = self.changed.send(());
        } else if message.channel == SESSIONS_CHANNEL {
            let _ = self.ended.send(user_id.to_owned());
        }
    }

    /// Something may have happened that nobody told this instance. A stream whose Session has ended
    /// finds that with its next beat.
    fn wake_all(&self) {
        let _ = self.changed.send(());
    }
}

#[cfg(test)]
#[path = "pubsub_tests.rs"]
mod tests;
