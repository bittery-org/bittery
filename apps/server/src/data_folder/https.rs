//! A container or a private Desktop listener with an explicit HTTPS address.
//! The private key stays in the volume. A fresh certificate can name a different LAN address.
use super::{write_whole, DataFolder, Failure};
use crate::config::ServerConfig;
use axum::serve::Listener;
use rcgen::{CertificateParams, ExtendedKeyUsagePurpose, KeyPair, KeyUsagePurpose, PublicKeyData};
use sha2::{Digest, Sha256};
use std::{fs, io, net::SocketAddr, sync::Arc, time::Duration};
use time::OffsetDateTime;
use tokio::{
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::timeout,
};
use tokio_rustls::{
    rustls::{self, pki_types::PrivatePkcs8KeyDer},
    server::TlsStream,
    TlsAcceptor,
};

pub(super) const KEY: &str = "tls-key.der";

pub(crate) struct Identity {
    key: KeyPair,
    host: String,
}

impl Identity {
    /// Called only while holding the Server's exclusive folder lock. A damaged key is never replaced.
    pub(crate) fn start(
        folder: &DataFolder,
        config: &mut ServerConfig,
    ) -> Result<Option<Self>, Failure> {
        if !config.direct_https {
            return Ok(None);
        }
        let path = folder.path().join(KEY);
        if !path.try_exists()? {
            let key = KeyPair::generate()?;
            write_whole(&path, &folder.unfinished(), key.serialized_der())?;
        }
        let key = read_key(folder)?;
        config.tls_spki_sha256 = Some(fingerprint(&key));
        let url = url::Url::parse(&config.web_app_url)?;
        let host = match url.host().ok_or("missing HTTPS host")? {
            url::Host::Ipv6(address) => address.to_string(),
            host => host.to_string(),
        };
        Ok(Some(Self { key, host }))
    }

    pub(crate) fn issue(&self, now: OffsetDateTime) -> Result<TlsAcceptor, Failure> {
        let mut params = CertificateParams::new(vec![self.host.clone()])?;
        params.not_before = now - time::Duration::days(1);
        params.not_after = now + time::Duration::days(365);
        params.serial_number = Some(rand::random::<u64>().into());
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let certificate = params.self_signed(&self.key)?;
        let tls = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![certificate.der().clone()],
            PrivatePkcs8KeyDer::from(self.key.serialize_der()).into(),
        )?;
        Ok(TlsAcceptor::from(Arc::new(tls)))
    }
}

pub(super) fn read_key(folder: &DataFolder) -> Result<KeyPair, Failure> {
    let path = folder.path().join(KEY);
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() {
        return Err("tls-key.der must be a regular file".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.mode() & 0o077 != 0 || Some(meta.uid()) != super::own_user() {
            return Err("tls-key.der must be private to the Server user (mode 0600)".into());
        }
    }
    Ok(KeyPair::try_from(fs::read(path)?.as_slice())?)
}

fn fingerprint(key: &KeyPair) -> String {
    hex::encode(Sha256::digest(key.subject_public_key_info()))
}

/// The address command can race the first start. It never makes a key itself.
pub(super) async fn public_pin(folder: &DataFolder) -> Result<String, Failure> {
    for _ in 0..300 {
        if folder.path().join(KEY).try_exists()? {
            return Ok(fingerprint(&read_key(folder)?));
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err("The HTTPS key is not ready. Check the Server log.".into())
}

type Connection = (TlsStream<TcpStream>, SocketAddr);

pub(crate) struct Https {
    socket: TcpListener,
    identity: Identity,
    tls: TlsAcceptor,
    renew_at: OffsetDateTime,
    pending: JoinSet<Option<Connection>>,
}

impl Https {
    pub(crate) fn new(socket: TcpListener, identity: Identity) -> Result<Self, Failure> {
        let now = OffsetDateTime::now_utc();
        Ok(Self {
            socket,
            tls: identity.issue(now)?,
            identity,
            renew_at: now + time::Duration::days(180),
            pending: JoinSet::new(),
        })
    }

    fn renew_if_due(&mut self, now: OffsetDateTime) {
        if now >= self.renew_at {
            match self.identity.issue(now) {
                Ok(tls) => {
                    self.tls = tls;
                    self.renew_at = now + time::Duration::days(180);
                }
                Err(error) => {
                    tracing::error!(%error, "Cannot renew HTTPS certificate");
                    self.renew_at = now + time::Duration::minutes(5);
                }
            }
        }
    }
}

impl Listener for Https {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    async fn accept(&mut self) -> Connection {
        // A slow peer cannot hold up the next Device. Dropping the listener cancels pending handshakes.
        loop {
            tokio::select! {
                result = self.pending.join_next(), if !self.pending.is_empty() => {
                    if let Some(Ok(Some(peer))) = result { return peer; }
                }
                (stream, peer) = Listener::accept(&mut self.socket), if self.pending.len() < 64 => {
                    self.renew_if_due(OffsetDateTime::now_utc());
                    let tls = self.tls.clone();
                    self.pending.spawn(async move {
                        let socket = timeout(Duration::from_secs(10), tls.accept(stream)).await.ok()?.ok()?;
                        Some((socket, peer))
                    });
                }

            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Config, data_folder::tests::TestFolder, domains::door::device_address};
    use tokio_rustls::{rustls::RootCertStore, TlsConnector};

    fn direct(url: &str) -> ServerConfig {
        Config::for_test_with(&[("BITTERY_HTTPS_URL", url)]).server
    }

    /// The client knows only the first public key. Exercise two names and a renewed certificate
    /// through the real listener, with another client stuck before its handshake.
    #[tokio::test]
    async fn one_key_survives_renewal_restart_and_a_new_address() {
        let folder = TestFolder::ready();
        let mut first = direct("https://home.test:3000");
        Identity::start(&folder, &mut first).unwrap().unwrap();
        let pin = public_pin(&folder).await.unwrap();
        assert!(device_address(&first).ends_with(&format!("?pin={pin}")));
        let key = read_key(&folder).unwrap();
        let anchor = CertificateParams::default().self_signed(&key).unwrap();
        let mut roots = RootCertStore::empty();
        roots.add(anchor.der().clone()).unwrap();
        let client = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(client));

        for name in ["home.test", "192.168.1.20"] {
            let mut config = direct(&format!("https://{name}:3000"));
            let identity = Identity::start(&folder, &mut config).unwrap().unwrap();
            assert_eq!(config.tls_spki_sha256.as_ref(), Some(&pin));
            let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let mut listener = Https::new(socket, identity).unwrap();
            let address = listener.local_addr().unwrap();
            let _silent_peer = TcpStream::connect(address).await.unwrap();
            let mut chain = Vec::new();
            for _ in 0..2 {
                let stream = TcpStream::connect(address).await.unwrap();
                let peer = stream.local_addr().unwrap();
                let connect = connector.connect(name.try_into().unwrap(), stream);
                let (client, (_, seen)) = timeout(Duration::from_secs(5), async {
                    tokio::join!(connect, listener.accept())
                })
                .await
                .unwrap();
                assert_eq!(seen, peer);
                let client = client.unwrap();
                chain.push(client.get_ref().1.peer_certificates().unwrap()[0].clone());
                listener.renew_at = OffsetDateTime::now_utc();
            }
            assert_ne!(chain[0], chain[1]);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(folder.path().join(KEY))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        fs::write(folder.path().join(KEY), b"broken").unwrap();
        assert!(Identity::start(&folder, &mut first).is_err());
        assert_eq!(fs::read(folder.path().join(KEY)).unwrap(), b"broken");
    }

    #[test]
    fn a_proxy_and_desktop_keep_their_existing_transport() {
        let folder = TestFolder::ready();
        let pin = "ab".repeat(32);
        let mut proxy = Config::for_test_with(&[("BITTERY_TLS_SPKI_SHA256", &pin)]).server;
        assert!(Identity::start(&folder, &mut proxy).unwrap().is_none());
        assert!(device_address(&proxy).ends_with(&format!("?pin={pin}")));
        let (secrets, _) = folder.take_secrets().unwrap();
        let mut desktop = Config::desktop(&folder, &secrets).unwrap().server;
        assert!(Identity::start(&folder, &mut desktop).unwrap().is_none());
        assert!(!folder.path().join(KEY).exists());
    }
}
