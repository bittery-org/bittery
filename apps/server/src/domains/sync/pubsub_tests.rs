//! Two instances of the Server, and a Redis that comes and goes.
use super::*;
use std::{collections::HashMap, net::SocketAddr, sync::Mutex, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{tcp::OwnedReadHalf, TcpListener, TcpStream},
    sync::mpsc,
};

/// As much of Redis as pub/sub needs.
struct TestRedis {
    address: SocketAddr,
    accepting: JoinHandle<()>,
    connections: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

type Subscriptions = Arc<Mutex<HashMap<String, Vec<mpsc::UnboundedSender<Vec<u8>>>>>>;

impl TestRedis {
    async fn start(address: SocketAddr) -> Self {
        let listener = TcpListener::bind(address).await.unwrap();
        let address = listener.local_addr().unwrap();
        let connections: Arc<Mutex<Vec<_>>> = Arc::default();
        let accepted = Arc::clone(&connections);
        let subscriptions = Subscriptions::default();
        let accepting = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let serving = tokio::spawn(serve(stream, Arc::clone(&subscriptions)));
                accepted.lock().unwrap().push(serving);
            }
        });
        Self {
            address,
            accepting,
            connections,
        }
    }

    async fn stop(self) {
        self.accepting.abort();
        let _ = self.accepting.await;
        let connections = std::mem::take(&mut *self.connections.lock().unwrap());
        for connection in connections {
            connection.abort();
            let _ = connection.await;
        }
    }
}

async fn serve(stream: TcpStream, subscriptions: Subscriptions) {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let (answers, mut outgoing) = mpsc::unbounded_channel::<Vec<u8>>();
    loop {
        let command = tokio::select! {
            command = read_command(&mut reader) => command,
            answer = outgoing.recv() => {
                writer.write_all(&answer.unwrap()).await.unwrap();
                continue;
            }
        };
        let Some(command) = command else {
            return;
        };
        let answer = match command[0].to_uppercase().as_str() {
            "SUBSCRIBE" => {
                let mut answer = String::new();
                for (index, channel) in command[1..].iter().enumerate() {
                    let mut known = subscriptions.lock().unwrap();
                    known
                        .entry(channel.clone())
                        .or_default()
                        .push(answers.clone());
                    let (length, count) = (channel.len(), index + 1);
                    answer +=
                        &format!("*3\r\n$9\r\nsubscribe\r\n${length}\r\n{channel}\r\n:{count}\r\n");
                }
                answer
            }
            "PUBLISH" => {
                let (channel, content) = (&command[1], &command[2]);
                let (one, two) = (channel.len(), content.len());
                let message = format!(
                    "*3\r\n$7\r\nmessage\r\n${one}\r\n{channel}\r\n${two}\r\n{content}\r\n"
                );
                let known = subscriptions.lock().unwrap();
                let listeners = known.get(channel).into_iter().flatten();
                let heard = listeners.filter(|it| it.send(message.clone().into()).is_ok());
                format!(":{}\r\n", heard.count())
            }
            "INFO" => "$21\r\nredis_version:7.2.0\r\n\r\n".to_owned(),
            "CLIENT" => ":1\r\n".to_owned(),
            _ => "+OK\r\n".to_owned(),
        };
        if writer.write_all(answer.as_bytes()).await.is_err() {
            return;
        }
    }
}

async fn read_command(reader: &mut BufReader<OwnedReadHalf>) -> Option<Vec<String>> {
    let count = read_number(reader).await?;
    let mut parts = Vec::new();
    for _ in 0..count {
        let mut part = vec![0; read_number(reader).await? + 2];
        reader.read_exact(&mut part).await.ok()?;
        part.truncate(part.len() - 2);
        parts.push(String::from_utf8(part).ok()?);
    }
    Some(parts)
}

/// The number of a line such as `*3` or `$9`.
async fn read_number(reader: &mut BufReader<OwnedReadHalf>) -> Option<usize> {
    let mut line = String::new();
    reader.read_line(&mut line).await.ok()?;
    line.trim_end().get(1..)?.parse().ok()
}

struct Instance {
    pubsub: Arc<SyncPubSub>,
    _shutdown: watch::Sender<bool>,
}

impl Instance {
    /// Does not wait for Redis.
    fn start(address: SocketAddr) -> Self {
        let config = Config::from_url(&format!("redis://{address}")).unwrap();
        let policy = ReconnectPolicy::new_constant(0, 50);
        let pool = Builder::from_config(config)
            .set_policy(policy)
            .build_pool(1)
            .unwrap();
        pool.connect_pool();
        let pubsub = Arc::new(SyncPubSub::with_redis(pool));
        let (_shutdown, stopped) = watch::channel(false);
        pubsub.start_dispatch(stopped).unwrap();
        Self { pubsub, _shutdown }
    }
}

async fn soon<T>(what: &str, future: impl std::future::Future<Output = T>) -> T {
    let done = tokio::time::timeout(Duration::from_secs(10), future).await;
    done.unwrap_or_else(|_| panic!("{what} never came"))
}

/// Tells one instance until the other one hears it.
async fn assert_connected(from: &Instance, to: &Instance) {
    let mut heard = to.pubsub.subscribe().ended;
    let telling = async {
        loop {
            from.pubsub.notify_sessions_ended("somebody");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::select! {
        () = telling => {}
        heard = soon("the notice of the other instance", heard.recv()) => {
            assert_eq!(heard.unwrap(), "somebody");
        }
    }
}

#[tokio::test]
async fn an_instance_hears_the_others_again_when_redis_comes_back() {
    let redis = TestRedis::start("127.0.0.1:0".parse().unwrap()).await;
    let address = redis.address;
    let (one, other) = (Instance::start(address), Instance::start(address));
    assert_connected(&one, &other).await;

    redis.stop().await;
    let mut streams = other.pubsub.subscribe().changed;
    let _redis = TestRedis::start(address).await;

    // Whatever was sent meanwhile is lost, so every stream looks once.
    soon("the look after a new connection", streams.recv())
        .await
        .unwrap();
    assert_connected(&one, &other).await;
}

#[tokio::test]
async fn an_instance_that_starts_before_redis_connects_later() {
    let redis = TestRedis::start("127.0.0.1:0".parse().unwrap()).await;
    let address = redis.address;
    redis.stop().await;
    let early = Instance::start(address);
    tokio::time::sleep(Duration::from_millis(200)).await;

    let _redis = TestRedis::start(address).await;
    assert_connected(&Instance::start(address), &early).await;
}

#[tokio::test]
async fn a_change_wakes_every_stream_once() {
    let redis = TestRedis::start("127.0.0.1:0".parse().unwrap()).await;
    let one = Instance::start(redis.address);
    let other = Instance::start(redis.address);
    assert_connected(&one, &other).await;
    assert_connected(&other, &one).await;

    let mut here = one.pubsub.subscribe().changed;
    let mut there = other.pubsub.subscribe().changed;
    one.pubsub.notify_sync();
    soon("the change on the other instance", there.recv())
        .await
        .unwrap();
    here.try_recv().unwrap();
    // What Redis sends back to the first instance would be here by now.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(here.try_recv().is_err());
    assert!(there.try_recv().is_err());
}
