use std::{
    net::IpAddr,
    sync::{Arc, RwLock},
};

use super::ConfigError;

#[derive(Clone, Default)]
pub(crate) enum ShareLinks {
    #[default]
    Private,
    Proxy {
        origin: String,
        port: u16,
        proxy: Option<IpAddr>,
    },
    /// Set only while Desktop's loopback listener runs.
    Desktop(Arc<RwLock<Option<String>>>),
}

pub(crate) fn origin(value: &str, private: &str) -> Result<String, ConfigError> {
    let invalid = || {
        ConfigError::new(
            "Share links need a separate HTTPS host, for example https://share.example.com",
        )
    };
    // Reject even empty credentials and paths that a URL parser would silently remove.
    let authority = value.strip_prefix("https://").ok_or_else(invalid)?;
    if authority
        .trim_end_matches('/')
        .contains(['@', '/', '\\', '?', '#'])
        || authority.ends_with("//")
        || authority
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(invalid());
    }
    let url = url::Url::parse(value).map_err(|_| invalid())?;
    let host = url.host_str().ok_or_else(invalid)?.trim_end_matches('.');
    let private = url::Url::parse(private).map_err(|_| invalid())?;
    // Cookies belong to the host, even on another port.
    if url.port() == Some(0)
        || private
            .host_str()
            .is_some_and(|h| h.trim_end_matches('.') == host)
        || !url.host().is_some_and(|name| match name {
            url::Host::Ipv4(ip) => !ip.is_unspecified() && !ip.is_loopback(),
            url::Host::Ipv6(ip) => {
                let ip = IpAddr::V6(ip).to_canonical();
                !ip.is_unspecified() && !ip.is_loopback()
            }
            url::Host::Domain(_) => {
                !host.is_empty()
                    && host != "localhost"
                    && !host.ends_with(".localhost")
                    && !host.contains('*')
            }
        })
    {
        return Err(invalid());
    }
    Ok(url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_separate_https_host_for_recipients() {
        let private = "https://private.example:443/";
        for value in [
            "http://share.example",
            "https://localhost",
            "https://a.localhost.",
            "https://127.1",
            "https://[::ffff:127.0.0.1]",
            "https://0.0.0.0",
            "https://[::]",
            "https://name:password@share.example",
            "https://@share.example",
            "https://PRIVATE.example.:444",
            "https://share.example/open#secret",
            "https://share.example/?pin=123",
            "https://share.example/path/..",
            "https://share.example:0",
            "https://*.example",
            "https:///share.example",
        ] {
            assert!(origin(value, private).is_err(), "{value}");
        }
        assert_eq!(
            origin("https://Share.example:8443/", private).unwrap(),
            "https://share.example:8443"
        );
    }
}
