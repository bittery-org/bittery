use tokio::sync::broadcast;

/// How many notices a slow connection may miss before it has to look for itself.
const CHANNEL_CAPACITY: usize = 128;

/// Wakes every open stream of this Server. A notice only says that it is time to look, and each stream
/// looks for itself. Whoever hangs up drops what it subscribed to, so nobody has to count the connections.
///
/// During an update two Servers may run side by side for a moment, and neither hears the notices of the
/// other. The one that stops ends its streams, and a client whose stream has ended looks right away.
#[derive(Clone)]
pub struct SyncPubSub {
    changed: broadcast::Sender<()>,
    ended: broadcast::Sender<String>,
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
    pub fn new() -> Self {
        Self {
            changed: broadcast::channel(CHANNEL_CAPACITY).0,
            ended: broadcast::channel(CHANNEL_CAPACITY).0,
        }
    }

    pub fn notify_sync(&self) {
        let _ = self.changed.send(());
    }

    /// Call this once the end is committed, because every stream of the User looks at once.
    pub fn notify_sessions_ended(&self, user_id: &str) {
        let _ = self.ended.send(user_id.to_owned());
    }

    pub(crate) fn subscribe(&self) -> Notices {
        Notices {
            changed: self.changed.subscribe(),
            ended: self.ended.subscribe(),
        }
    }
}
