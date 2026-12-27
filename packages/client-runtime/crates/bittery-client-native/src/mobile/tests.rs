use super::*;
use crate::{DeviceLeaseMode, NativeDeviceLease, SealedSecrets};
use std::sync::Mutex;

/// A Device whose keys are only a number. Replacing the number loses everything sealed before.
struct Keys(Mutex<u8>);

impl Keys {
    fn new() -> Arc<Self> {
        Arc::new(Self(Mutex::new(7)))
    }
}

#[async_trait::async_trait]
impl DeviceKeys for Keys {
    fn seal(&self, plain: Vec<u8>) -> Result<Vec<u8>, KeyError> {
        let key = *self.0.lock().unwrap();
        let sealed = plain.iter().map(|byte| byte ^ 0xa5);
        Ok([key].into_iter().chain(sealed).collect())
    }
    fn unseal(&self, sealed: Vec<u8>) -> Result<Vec<u8>, KeyError> {
        if sealed.first() != Some(&*self.0.lock().unwrap()) {
            return Err(KeyError::Invalidated);
        }
        Ok(sealed[1..].iter().map(|byte| byte ^ 0xa5).collect())
    }
    fn biometric_status(&self) -> BiometricStatus {
        BiometricStatus::NotEnrolled
    }
    fn seal_for_biometrics(&self, _: String, _: Vec<u8>) -> Result<Vec<u8>, KeyError> {
        Err(KeyError::Unavailable)
    }
    async fn unseal_with_biometrics(
        &self,
        _: String,
        _: Vec<u8>,
        _: String,
    ) -> Result<Vec<u8>, KeyError> {
        Err(KeyError::Unavailable)
    }
    fn forget_biometrics(&self, _: String) -> Result<(), KeyError> {
        Ok(())
    }
}

#[derive(Default)]
struct Seen(Mutex<Vec<String>>);

impl ProjectionSink for Seen {
    fn publish(&self, projection_json: String) -> Result<(), CoreError> {
        self.0.lock().unwrap().push(projection_json);
        Ok(())
    }
    fn retract(&self) -> Result<(), CoreError> {
        self.0.lock().unwrap().clear();
        Ok(())
    }
}

const STATUS: &str = r#"{"type":"runtimeStatus","accountId":null}"#;

fn config(directory: &std::path::Path) -> CoreConfig {
    CoreConfig {
        data_dir: directory.to_str().unwrap().into(),
        app_version: "1.0.0".into(),
        system: Some("Android 16".into()),
        only_answers: false,
    }
}

/// Drives a future without Tokio, as Kotlin and Swift do.
fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    struct Wake(std::thread::Thread);
    impl std::task::Wake for Wake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Arc::new(Wake(std::thread::current())).into();
    let mut context = std::task::Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::park();
    }
}

#[test]
fn an_app_opens_asks_observes_and_ends_without_a_tokio_of_its_own() {
    let directory = tempfile::tempdir().unwrap();
    let core = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    let seen = Arc::new(Seen::default());
    let observation = core.observe(STATUS.into(), seen.clone()).unwrap();
    assert!(seen.0.lock().unwrap()[0].contains(r#""accounts":[]"#));
    let made = run(core.request(
        r#"{"type":"makePassword","recipe":{"type":"characters","length":24,"digits":true,"symbols":true}}"#
            .into(),
    ))
    .unwrap();
    assert!(made.starts_with(r#"{"type":"succeeded","value":{"type":"passwordMade""#));
    drop(observation);
    run(core.shutdown()).unwrap();
    let closed = run(core.request(r#"{"type":"networkReturned"}"#.into())).unwrap();
    assert!(closed.contains("RUNTIME_CLOSED"), "{closed}");
}

#[test]
fn what_is_no_request_is_refused_and_not_repeated() {
    let directory = tempfile::tempdir().unwrap();
    let core = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    let refused =
        run(core.request(r#"{"type":"signIn","masterPassword":"hidden"}"#.into())).unwrap();
    assert!(refused.contains("INVARIANT_VIOLATION") && !refused.contains("hidden"));
    let error = core.observe("{}".into(), Arc::new(Seen::default())).err();
    assert_eq!(error.unwrap().to_string(), "INVARIANT_VIOLATION");
}

#[test]
fn broken_databases_are_told_and_a_reset_brings_an_empty_one() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("replica.sqlite"), b"not a database").unwrap();
    let core = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    let error = core.observe(STATUS.into(), Arc::new(Seen::default())).err();
    assert_eq!(error.unwrap().to_string(), "STORAGE_UNAVAILABLE");
    let refused = run(core.request(r#"{"type":"networkReturned"}"#.into())).unwrap();
    assert!(refused.contains("STORAGE_UNAVAILABLE"));
    let reset = run(core.request(r#"{"type":"resetLocalData"}"#.into())).unwrap();
    assert!(reset.contains("localDataReset"), "{reset}");
    run(core.shutdown()).unwrap();
    let core = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    core.observe(STATUS.into(), Arc::new(Seen::default()))
        .unwrap();
}

#[test]
fn a_picture_is_loaded_and_anything_else_is_none() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        time::{timeout, Duration},
    };

    let directory = tempfile::tempdir().unwrap();
    // No background Sync should compete with the picture for the listener.
    let mut device = config(directory.path());
    device.only_answers = true;
    let core = run(BitteryCore::open(device, Keys::new())).unwrap();
    let (native, workers) = core.parts();
    let server = workers.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let origin = format!("http://{}", server.local_addr().unwrap());
    let url = format!("{origin}/favicon/github.com");
    workers
        .block_on(
            native
                .core()
                .seed_create_vault_binding_test_authority(origin, false),
        )
        .unwrap();

    let load = |head: &str, body: &[u8]| {
        workers.block_on(async {
            let respond = async {
                let (mut stream, _) = server.accept().await.unwrap();
                let mut request = [0; 4096];
                let length = stream.read(&mut request).await.unwrap();
                assert!(request[..length].starts_with(b"GET /favicon/github.com "));
                let header = format!(
                    "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(header.as_bytes()).await.unwrap();
                // Whoever has seen enough hangs up.
                let _ = stream.write_all(body).await;
            };
            timeout(Duration::from_secs(5), async {
                let (picture, ()) = tokio::join!(core.picture(url.clone()), respond);
                picture
            })
            .await
            .expect("the Account's Server should receive the picture request")
        })
    };
    let image = "200 OK\r\nContent-Type: image/png";
    assert_eq!(load(image, b"picture").unwrap(), b"picture");
    assert!(load("200 OK\r\nContent-Type: text/html", b"a page").is_none());
    assert!(load("404 Not Found\r\nContent-Type: image/png", b"no").is_none());
    assert!(load(image, &vec![0; 600 * 1024]).is_none());
    assert!(run(core.picture("file:///etc/hosts".into())).is_none());
}

const SET_TIME: &str = r#"{"type":"setMasterPasswordReentryPeriod","periodMs":"1209600000"}"#;

#[test]
fn a_sleeping_app_locks_no_file_and_stores_only_after_it_is_back() {
    let directory = tempfile::tempdir().unwrap();
    let core = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    let is_free = || {
        let alone = DeviceLeaseMode::Exclusive;
        let lease = NativeDeviceLease::try_acquire(directory.path(), alone);
        lease.unwrap().is_some()
    };
    assert!(!is_free());
    run(core.sleep()).unwrap();
    run(core.sleep()).unwrap();
    assert!(is_free());

    let (done, answer) = std::sync::mpsc::channel();
    let asking = core.clone();
    let waiting = std::thread::spawn(move || {
        let _ = done.send(run(asking.request(SET_TIME.into())).unwrap());
    });
    let early = answer.recv_timeout(std::time::Duration::from_millis(200));
    assert!(early.is_err(), "nothing may be stored while the app sleeps");
    run(core.wake()).unwrap();
    assert!(answer.recv().unwrap().contains("succeeded"));
    waiting.join().unwrap();
    assert!(!is_free());
}

#[test]
fn whoever_slept_through_a_reset_of_another_process_begins_again() {
    let directory = tempfile::tempdir().unwrap();
    let core = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    run(core.sleep()).unwrap();

    std::fs::write(directory.path().join("replica.sqlite"), b"not a database").unwrap();
    let other = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    let reset = run(other.request(r#"{"type":"resetLocalData"}"#.into())).unwrap();
    assert!(reset.contains("localDataReset"), "{reset}");
    run(other.shutdown()).unwrap();

    let refused = run(core.wake()).unwrap_err();
    assert_eq!(refused.to_string(), "STORAGE_UNAVAILABLE");
    let late = run(core.request(SET_TIME.into())).unwrap();
    assert!(late.contains("STORAGE_UNAVAILABLE"), "{late}");
    let _ = run(core.shutdown());
    let core = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    core.observe(STATUS.into(), Arc::new(Seen::default()))
        .unwrap();
}

#[test]
fn an_app_can_end_while_it_sleeps() {
    let directory = tempfile::tempdir().unwrap();
    let core = run(BitteryCore::open(config(directory.path()), Keys::new())).unwrap();
    run(core.sleep()).unwrap();
    run(core.shutdown()).unwrap();
}

#[test]
fn a_secret_opens_only_under_its_name_and_with_its_key() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("secrets.sqlite");
    let keys = Keys::new();
    let sealing: Arc<dyn DeviceKeys> = keys.clone();
    let secrets = SealedSecrets::open(&path, Box::new(sealing)).unwrap();
    use crate::DeviceSecrets;
    for name in ["a%:one", "a%:two", "ab:one"] {
        secrets.set(name, &format!("secret of {name}")).unwrap();
    }
    let read = |name: &str| {
        secrets
            .get(name)
            .map(|value| value.map(|it| it.to_string()))
    };
    assert_eq!(read("a%:one").unwrap().unwrap(), "secret of a%:one");
    assert!(read("none").unwrap().is_none());

    let raw = rusqlite::Connection::open(&path).unwrap();
    let swap = "UPDATE secrets SET sealed = (SELECT sealed FROM secrets WHERE key = 'a%:two')
        WHERE key = 'ab:one'";
    raw.execute(swap, []).unwrap();
    assert_eq!(
        read("ab:one").unwrap_err().code,
        RuntimeErrorCode::StorageUnavailable
    );

    secrets.delete_prefix("a%:").unwrap();
    assert!(read("a%:one").unwrap().is_none());
    assert!(read("ab:one").is_err());

    assert!(!std::fs::read(&path)
        .unwrap()
        .windows(6)
        .any(|part| part == b"a%:one"));

    secrets.set("lost", "secret").unwrap();
    *keys.0.lock().unwrap() = 8;
    assert!(read("lost").unwrap().is_none());
    let stored = std::fs::read(&path).unwrap();
    assert!(!stored.windows(9).any(|part| part == b"secret of"));
}
