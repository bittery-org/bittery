//! Listening to the event stream of an Account. What the stream says is only a hint: it tells the
//! worker when to look, and never what is there.
use super::worker::Link;
use super::*;

const MAX_FRAME_BYTES: usize = 64 * 1024;
const MAX_RECONNECT_MS: u64 = 60_000;

/// Tells the worker of one Account to look.
#[derive(Default)]
pub(super) struct Hints {
    told: AtomicBool,
    connected: AtomicBool,
    /// Everything that this stream told about is fetched.
    current: AtomicBool,
    pub(super) heard: tokio::sync::Notify,
}

impl Hints {
    pub(super) fn set_current(&self, is_current: bool) {
        self.current.store(is_current, Ordering::SeqCst);
    }

    fn tell(&self) {
        self.set_current(false);
        self.told.store(true, Ordering::SeqCst);
        self.heard.notify_waiters();
    }

    /// Whether a stream was opened since the last time somebody asked. Then the Server is there.
    pub(super) fn is_connected(&self) -> bool {
        self.connected.swap(false, Ordering::SeqCst)
    }

    pub(super) fn take(&self) -> bool {
        self.told.swap(false, Ordering::SeqCst)
    }
}

impl Runtime {
    /// Keeps a stream open as long as the Account is unlocked. Without one the worker looks whenever
    /// a new one is tried, so a Server behind a proxy that swallows streams is still followed.
    pub(super) async fn listen(&self, link: &Link<'_>, hints: &Hints) {
        let mut failures = 0;
        loop {
            self.until_unlocked(&link.scope.account_id).await;
            hints.tell();
            let opened_at = self.elapsed();
            self.follow_stream(link, hints).await;
            // One that ends right away is no connection, however often it can be opened.
            let was_connected = self.elapsed().saturating_sub(opened_at) >= MAX_RECONNECT_MS;
            failures = if was_connected { 1 } else { failures + 1 };
            let delay = super::worker::backoff_ms(failures).min(MAX_RECONNECT_MS);
            self.rest(delay).await;
        }
    }

    async fn until_unlocked(&self, account_id: &AccountId) {
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            if self.is_unlocked(account_id) {
                return;
            }
            wake.await;
        }
    }

    /// Returns when the stream is over. Why does not matter: the next look at the Server tells.
    async fn follow_stream(&self, link: &Link<'_>, hints: &Hints) {
        let Ok(token) = self.token(link).await else {
            return;
        };
        let cancellation = &link.cancellation;
        let opening = link.http.open_sync_events(&token, cancellation.clone());
        let Ok(mut stream) = opening.await else {
            return;
        };
        drop(token);
        self.note_contact(&link.scope.account_id, true);
        hints.connected.store(true, Ordering::SeqCst);
        // Something may have happened since the last look and before the stream was open.
        hints.tell();
        let mut frames = Frames::default();
        loop {
            let bytes = match stream.next_chunk(cancellation.clone()).await {
                Ok(Some(bytes)) => bytes,
                // It missed its heartbeats. The next request tells whether anybody is there.
                Err(error) if error.code == RuntimeErrorCode::RetryableTransport => {
                    self.note_contact(&link.scope.account_id, false);
                    return;
                }
                _ => return,
            };
            match frames.push(&bytes) {
                Ok(true) => hints.tell(),
                // A beat of a stream that has told nothing else since then.
                Ok(false) if hints.current.load(Ordering::SeqCst) => {
                    self.note_complete(&link.scope).await;
                }
                Ok(false) => {}
                Err(()) => return,
            }
        }
    }
}

/// Reads server-sent events. Every kind of event is a reason to look, and a heartbeat is none.
#[derive(Default)]
struct Frames {
    has_data: bool,
    line: Vec<u8>,
    frame_bytes: usize,
}

impl Frames {
    /// Whether an event was complete. An endless one is an error.
    fn push(&mut self, bytes: &[u8]) -> Result<bool, ()> {
        let mut has_event = false;
        for &byte in bytes {
            self.frame_bytes += 1;
            if self.frame_bytes > MAX_FRAME_BYTES {
                return Err(());
            }
            match byte {
                b'\r' => {}
                b'\n' => {
                    self.has_data |= self.line.starts_with(b"data");
                    if self.line.is_empty() {
                        has_event |= std::mem::take(&mut self.has_data);
                        self.frame_bytes = 0;
                    }
                    self.line.clear();
                }
                _ => self.line.push(byte),
            }
        }
        Ok(has_event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_counts_once_it_is_complete_and_a_heartbeat_never() {
        let mut frames = Frames::default();
        assert_eq!(
            frames.push(b": heartbeat\r\n\r\nevent: sync\r\n"),
            Ok(false)
        );
        assert_eq!(frames.push(b"data: {}\r"), Ok(false));
        assert_eq!(frames.push(b"\n\r\n"), Ok(true));
        assert_eq!(frames.push(b": heartbeat\n\n"), Ok(false));
        assert!(frames.push(&vec![b'x'; MAX_FRAME_BYTES + 1]).is_err());
    }
}
