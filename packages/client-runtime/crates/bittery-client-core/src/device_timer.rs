//! The one delay primitive Runtime policy is allowed to wait on.
//!
//! The Runtime already reads Device wall-clock time through `Clock`, but backoff also has to
//! *wait*. Tokio's timer is not an option: on a `wasm32-unknown-unknown` Worker the platform has
//! no Tokio timer driver and `tokio::time::sleep` panics when it is polled. So the delay is its
//! own tiny seam with one implementation per platform, and a test can hold time still without
//! any host wiring.

use async_trait::async_trait;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) trait TimerRequirements: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync> TimerRequirements for T {}

#[cfg(target_arch = "wasm32")]
pub(crate) trait TimerRequirements {}
#[cfg(target_arch = "wasm32")]
impl<T> TimerRequirements for T {}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub(crate) trait DeviceTimer: TimerRequirements {
    /// Resolves no earlier than `milliseconds` from now. A late wake is always allowed; an early
    /// one only costs one wasted Replica read, because eligibility is re-derived from durable
    /// `not_before_ms` and never from the timer.
    async fn sleep_ms(&self, milliseconds: u64);

    /// Time that only runs forward, from any start, also while the Device sleeps. Somebody may set the
    /// clock of the Device back, and nothing may stay open or wait longer by that.
    fn elapsed_ms(&self) -> u64 {
        elapsed_ms()
    }
}

/// `std::time::Instant` stands still while a Mac, a phone or a computer with Linux sleeps.
#[cfg(unix)]
pub fn elapsed_ms() -> u64 {
    #[cfg(target_vendor = "apple")]
    const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC_RAW;
    #[cfg(not(target_vendor = "apple"))]
    const CLOCK: libc::clockid_t = libc::CLOCK_BOOTTIME;
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: it only writes into `now`, which lives until the end.
    let code = unsafe { libc::clock_gettime(CLOCK, &mut now) };
    // Every system that Bittery runs on has it. Without a time nothing could ever lock.
    assert_eq!(
        code, 0,
        "this system has no clock that goes on while it sleeps"
    );
    now.tv_sec as u64 * 1_000 + now.tv_nsec as u64 / 1_000_000
}

#[cfg(windows)]
pub fn elapsed_ms() -> u64 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount64() -> u64;
    }
    // SAFETY: it takes nothing and always answers. It counts the time asleep as well.
    unsafe { GetTickCount64() }
}

/// `performance` lives on the global scope of a Window and of a Worker alike.
#[cfg(target_arch = "wasm32")]
fn elapsed_ms() -> u64 {
    use wasm_bindgen::{JsCast, JsValue};
    let read = || {
        let performance =
            js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("performance"))?;
        let now = js_sys::Reflect::get(&performance, &JsValue::from_str("now"))?;
        now.dyn_into::<js_sys::Function>()?.call0(&performance)
    };
    let read: Result<JsValue, JsValue> = read();
    let now = read.ok().and_then(|now| now.as_f64());
    now.unwrap_or_else(js_sys::Date::now) as u64
}

pub(crate) struct SystemDeviceTimer;

/// How long an ordinary request may take, and how long a download may bring nothing.
pub(crate) const REQUEST_MS: u64 = 30_000;

/// The Server sends a heartbeat every 15 seconds, so a stream that missed three is dead.
pub(crate) const STREAM_SILENCE_MS: u64 = 45_000;

/// Nobody tells how far an upload is. A slow line gets a second more for every 32 KiB.
pub(crate) fn upload_ms(bytes: u64) -> u64 {
    REQUEST_MS + bytes / 32 * 1_000 / 1_024
}

/// `None` when the time was over first.
pub(crate) async fn within<T>(
    timer: &dyn DeviceTimer,
    milliseconds: u64,
    work: impl std::future::Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        value = work => Some(value),
        () = timer.sleep_ms(milliseconds) => None,
    }
}

#[cfg(feature = "binding-test-harness")]
#[doc(hidden)]
pub async fn sleep_device_timer_for_test(milliseconds: u64) {
    SystemDeviceTimer.sleep_ms(milliseconds).await;
}

#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
impl DeviceTimer for SystemDeviceTimer {
    async fn sleep_ms(&self, milliseconds: u64) {
        tokio::time::sleep(std::time::Duration::from_millis(milliseconds)).await;
    }
}

#[cfg(target_arch = "wasm32")]
#[async_trait(?Send)]
impl DeviceTimer for SystemDeviceTimer {
    async fn sleep_ms(&self, milliseconds: u64) {
        use wasm_bindgen::{JsCast, JsValue};

        // `setTimeout` lives on the global scope of a Window and of a Worker alike, and its delay
        // argument is a JavaScript number. Authenticated construction validates this primitive.
        // If hostile host mutation removes it later, park instead of turning bounded backoff into
        // a hot loop that can lose cleanup ownership.
        let global = js_sys::global();
        let Ok(set_timeout) = js_sys::Reflect::get(&global, &JsValue::from_str("setTimeout"))
        else {
            std::future::pending::<()>().await;
            return;
        };
        let Ok(set_timeout) = set_timeout.dyn_into::<js_sys::Function>() else {
            std::future::pending::<()>().await;
            return;
        };
        let Ok(clear_timeout) = js_sys::Reflect::get(&global, &JsValue::from_str("clearTimeout"))
            .and_then(|value| value.dyn_into::<js_sys::Function>())
        else {
            std::future::pending::<()>().await;
            return;
        };
        struct TimeoutLease {
            id: JsValue,
            clear: js_sys::Function,
        }
        impl Drop for TimeoutLease {
            fn drop(&mut self) {
                let _ = self.clear.call1(&JsValue::UNDEFINED, &self.id);
            }
        }
        // Browsers convert setTimeout's delay to a signed 32-bit integer. Keep the full
        // requested wait in this future so large durable deadlines neither overflow into
        // immediate wakes nor complete early after only the first bounded host wait.
        let mut remaining = milliseconds;
        loop {
            let chunk = remaining.min(i32::MAX as u64);
            let delay = JsValue::from_f64(chunk as f64);
            let mut lease = None;
            let promise = js_sys::Promise::new(&mut |resolve, _reject| {
                if let Ok(id) = set_timeout.call2(&JsValue::UNDEFINED, &resolve, &delay) {
                    lease = Some(TimeoutLease {
                        id,
                        clear: clear_timeout.clone(),
                    });
                }
                // Leaving the Promise pending on failure is the fail-closed result.
            });
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
            drop(lease);
            remaining -= chunk;
            if remaining == 0 {
                return;
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn the_time_runs_forward() {
        let begin = elapsed_ms();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let passed = elapsed_ms() - begin;
        assert!((15..10_000).contains(&passed), "{passed}");
    }

    /// The other clock of the system stands still while the computer sleeps, so it never shows more.
    #[cfg(target_vendor = "apple")]
    #[test]
    fn the_time_asleep_counts() {
        let mut awake = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: it only writes into `awake`.
        assert_eq!(
            unsafe { libc::clock_gettime(libc::CLOCK_UPTIME_RAW, &mut awake) },
            0
        );
        assert!(elapsed_ms() >= awake.tv_sec as u64 * 1_000);
    }
}
