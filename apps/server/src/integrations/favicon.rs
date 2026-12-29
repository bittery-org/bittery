use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::{Arc, LazyLock},
    time::Duration,
};

use regex::Regex;
use reqwest::{
    dns::{Addrs, Name, Resolve, Resolving},
    header::CONTENT_TYPE,
    redirect::Policy,
    Client, Response,
};
use tokio::time::timeout;
use url::{Host, Url};

const FETCH_TIMEOUT_SECONDS: u64 = 5;
/// For the page and all its icons together.
const WEBSITE_TIMEOUT_SECONDS: u64 = 15;
const MAX_PAGE_BYTES: usize = 1_000_000;
const MAX_ICON_BYTES: usize = 100 * 1024;
const MAX_REDIRECTS: usize = 5;
const MAX_ICONS_OF_A_PAGE: usize = 8;
const MAX_ICONS_COMPARED: usize = 100;
const PICTURE_TYPES: [&str; 8] = [
    "image/avif",
    "image/gif",
    "image/jpeg",
    "image/png",
    "image/svg+xml",
    "image/vnd.microsoft.icon",
    "image/webp",
    "image/x-icon",
];

#[derive(Clone, Copy)]
pub enum RemoteDocumentKind {
    Html,
    Image,
}

pub struct RemoteDocument {
    pub data: Vec<u8>,
    pub content_type: String,
}

#[async_trait::async_trait]
pub trait RemoteDocumentFetcher: Send + Sync {
    async fn fetch(
        &self,
        url: &str,
        kind: RemoteDocumentKind,
    ) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>>;
}

pub struct ReqwestRemoteDocumentFetcher {
    client: Client,
}

impl ReqwestRemoteDocumentFetcher {
    pub fn new() -> Self {
        Self::with_resolver(SystemResolver)
    }

    fn with_resolver(resolver: impl Resolve + 'static) -> Self {
        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(FETCH_TIMEOUT_SECONDS))
                .redirect(redirects())
                .no_proxy()
                .dns_resolver(PublicAddresses(Arc::new(resolver)))
                .build()
                .expect("favicon http client should build"),
        }
    }
}

/// Follows a redirect only to where a first request could go too.
fn redirects() -> Policy {
    Policy::custom(|attempt| {
        if attempt.previous().len() > MAX_REDIRECTS || !is_website(attempt.url()) {
            attempt.stop()
        } else {
            attempt.follow()
        }
    })
}

/// A website has a name and answers over https on its usual port. An address as the host would never
/// reach the resolver.
fn is_website(url: &Url) -> bool {
    url.scheme() == "https" && url.port().is_none() && matches!(url.host(), Some(Host::Domain(_)))
}

struct SystemResolver;

impl Resolve for SystemResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0)).await?;
            Ok(Box::new(found.collect::<Vec<_>>().into_iter()) as Addrs)
        })
    }
}

/// Leaves only public addresses. The client connects to what comes out of here.
struct PublicAddresses(Arc<dyn Resolve>);

impl Resolve for PublicAddresses {
    fn resolve(&self, name: Name) -> Resolving {
        let found = self.0.resolve(name);
        Box::pin(async move {
            let public: Vec<SocketAddr> = found
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if public.is_empty() {
                return Err("the host has no public address".into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    let is_special = address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_documentation()
        || matches!(
            (a, b, c),
            (0, ..) | (100, 64..=127, _) | (192, 0, 0) | (192, 88, 99) | (198, 18 | 19, _)
        )
        // Multicast, reserved and broadcast.
        || a >= 224;
    !is_special
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let segments = address.segments();
    let embedded = match segments {
        // Networks without IPv4 reach it through this prefix.
        [0x64, 0xff9b, 0, 0, 0, 0, high, low] => {
            Some(Ipv4Addr::from((u32::from(high) << 16) | u32::from(low)))
        }
        _ => address.to_ipv4_mapped(),
    };
    if let Some(embedded) = embedded {
        return is_public_v4(embedded);
    }
    let is_special = matches!(
        (segments[0], segments[1]),
        // Protocol assignments with Teredo, documentation, 6to4 and documentation again.
        (0x2001, 0..=0x01ff | 0x0db8) | (0x2002, _) | (0x3fff, 0..=0x0fff)
    );
    segments[0] & 0xe000 == 0x2000 && !is_special
}

#[async_trait::async_trait]
impl RemoteDocumentFetcher for ReqwestRemoteDocumentFetcher {
    async fn fetch(
        &self,
        url: &str,
        kind: RemoteDocumentKind,
    ) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>> {
        let url = Url::parse(url)?;
        if !is_website(&url) {
            return Ok(None);
        }
        read_document(self.client.get(url).send().await?, kind).await
    }
}

async fn read_document(
    mut response: Response,
    kind: RemoteDocumentKind,
) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>> {
    if !response.status().is_success() {
        return Ok(None);
    }
    let content_type = sanitize_content_type(
        response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        response.url().path(),
    );
    match kind {
        RemoteDocumentKind::Html if !content_type.contains("text/html") => return Ok(None),
        RemoteDocumentKind::Image if !PICTURE_TYPES.contains(&content_type.as_str()) => {
            return Ok(None)
        }
        _ => {}
    }
    let most = match kind {
        RemoteDocumentKind::Html => MAX_PAGE_BYTES,
        RemoteDocumentKind::Image => MAX_ICON_BYTES,
    };
    if response
        .content_length()
        .is_some_and(|size| size > most as u64)
    {
        return Ok(None);
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if data.len() + chunk.len() > most {
            return Ok(None);
        }
        data.extend_from_slice(&chunk);
    }
    if data.is_empty() {
        return Ok(None);
    }
    Ok(Some(RemoteDocument { data, content_type }))
}

pub fn normalize_favicon_domain(input: &str) -> Option<String> {
    let candidate = input.trim().to_ascii_lowercase();
    if candidate.is_empty() || candidate.len() > 255 {
        return None;
    }
    let candidate_url = if candidate.contains("://") {
        candidate.clone()
    } else {
        format!("https://{candidate}")
    };

    let hostname = url::Url::parse(&candidate_url)
        .ok()?
        .host_str()?
        .to_ascii_lowercase()
        .trim_end_matches('.')
        .to_string();

    if hostname.is_empty()
        || hostname.len() > 253
        || !hostname
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    {
        return None;
    }

    let labels = hostname.split('.');
    for label in labels {
        if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
            return None;
        }
    }

    Some(hostname)
}

pub(crate) async fn fetch_favicon_document(
    fetcher: &dyn RemoteDocumentFetcher,
    domain: &str,
) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>> {
    let find = async {
        for candidate in resolve_candidate_urls(fetcher, domain).await? {
            if let Ok(Some(document)) = fetcher.fetch(&candidate, RemoteDocumentKind::Image).await {
                return Ok(Some(document));
            }
        }
        Ok(None)
    };
    timeout(Duration::from_secs(WEBSITE_TIMEOUT_SECONDS), find).await?
}

async fn resolve_candidate_urls(
    fetcher: &dyn RemoteDocumentFetcher,
    domain: &str,
) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>> {
    let direct_favicon = format!("https://{domain}/favicon.ico");
    let homepage_url = format!("https://{domain}/");
    let apple_touch_icon = format!("https://{domain}/apple-touch-icon.png");

    let mut html_icon_links = Vec::new();
    if let Some(document) = fetcher
        .fetch(&homepage_url, RemoteDocumentKind::Html)
        .await?
    {
        html_icon_links =
            extract_icon_links(&String::from_utf8_lossy(&document.data), &homepage_url);
    }

    // Like a browser: what the page names comes before the address that everybody guesses.
    let mut candidates = html_icon_links;
    candidates.push(direct_favicon);
    candidates.push(apple_touch_icon);
    Ok(candidates)
}

/// The icons that a page names first, eight at most, the bigger ones before the smaller and those without a
/// size last.
fn extract_icon_links(html: &str, base_url: &str) -> Vec<String> {
    static RE_LINK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<link\b[^>]*>"#).expect("link regex should compile"));
    static RE_REL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"\brel\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("rel regex should compile")
    });
    static RE_HREF: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"\bhref\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("href regex should compile")
    });
    static RE_SIZES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"\bsizes\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("sizes regex should compile")
    });

    let mut links: Vec<(u32, String)> = Vec::new();
    for tag_match in RE_LINK.find_iter(html) {
        let tag = tag_match.as_str();
        let Some(rel_capture) = RE_REL.captures(tag) else {
            continue;
        };
        let rel_value = rel_capture
            .get(1)
            .or_else(|| rel_capture.get(2))
            .map(|value| value.as_str().to_ascii_lowercase())
            .unwrap_or_default();
        // Not the "mask-icon", which is a shape without colours.
        if !rel_value.split_ascii_whitespace().any(|rel| {
            matches!(
                rel,
                "icon" | "apple-touch-icon" | "apple-touch-icon-precomposed"
            )
        }) {
            continue;
        }

        let Some(href_capture) = RE_HREF.captures(tag) else {
            continue;
        };
        let Some(href) = href_capture
            .get(1)
            .or_else(|| href_capture.get(2))
            .map(|value| value.as_str().trim())
        else {
            continue;
        };

        if let Ok(resolved) = url::Url::parse(base_url).and_then(|base| base.join(href)) {
            let link = resolved.to_string();
            if is_website(&resolved) && links.iter().all(|(_, known)| *known != link) {
                let size = RE_SIZES
                    .captures(tag)
                    .and_then(|sizes| sizes.get(1).or_else(|| sizes.get(2)))
                    .map_or(0, |sizes| largest_size(sizes.as_str()));
                links.push((size, link));
                // Each one is compared with all before it, and the page decides how many there are.
                if links.len() == MAX_ICONS_COMPARED {
                    break;
                }
            }
        }
    }

    // Stable, so icons of the same size keep the order of the page.
    links.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
    links.truncate(MAX_ICONS_OF_A_PAGE);
    links.into_iter().map(|(_, link)| link).collect()
}

/// The width of the largest picture in a `sizes` attribute such as `16x16 32x32`.
fn largest_size(sizes: &str) -> u32 {
    sizes
        .split_ascii_whitespace()
        .filter_map(|size| {
            if size.eq_ignore_ascii_case("any") {
                return Some(u32::MAX);
            }
            size.split(['x', 'X']).next()?.parse().ok()
        })
        .max()
        .unwrap_or(0)
}

fn sanitize_content_type(content_type: Option<&str>, path: &str) -> String {
    content_type
        .and_then(|value| value.split(';').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_else(|| infer_content_type(path))
}

fn infer_content_type(path: &str) -> String {
    if path.ends_with(".png") {
        "image/png".to_string()
    } else if path.ends_with(".svg") {
        "image/svg+xml".to_string()
    } else if path.ends_with(".ico") {
        "image/x-icon".to_string()
    } else {
        "application/octet-stream".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    /// Answers every name with one address.
    struct Always(SocketAddr);

    impl Resolve for Always {
        fn resolve(&self, _name: Name) -> Resolving {
            let address = self.0;
            Box::pin(async move { Ok(Box::new([address].into_iter()) as Addrs) })
        }
    }

    fn was_called(server: &TcpListener) -> bool {
        server.set_nonblocking(true).unwrap();
        server.accept().is_ok()
    }

    #[tokio::test]
    async fn an_icon_comes_only_from_a_website_with_a_public_address() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        for address in ["127.0.0.1", "::ffff:127.0.0.1"] {
            let address = SocketAddr::new(address.parse().unwrap(), port);
            let fetcher = ReqwestRemoteDocumentFetcher::with_resolver(Always(address));
            for url in [
                "https://example.com/favicon.ico".to_owned(),
                "http://example.com/favicon.ico".to_owned(),
                format!("https://example.com:{port}/favicon.ico"),
                format!("https://127.0.0.1:{port}/favicon.ico"),
                format!("http://127.0.0.1:{port}/favicon.ico"),
                format!("https://[::1]:{port}/favicon.ico"),
            ] {
                let answer = fetcher.fetch(&url, RemoteDocumentKind::Image).await;
                assert!(!matches!(answer, Ok(Some(_))), "{url}");
                assert!(!was_called(&server), "{url} at {address}");
            }
        }
    }

    #[tokio::test]
    async fn a_redirect_leads_only_to_a_website() {
        let target = TcpListener::bind("127.0.0.1:0").unwrap();
        let location = format!("http://{}/", target.local_addr().unwrap());
        let (url, server) = spawn_response(
            format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n")
                .into_bytes(),
        );
        let client = Client::builder()
            .redirect(redirects())
            .timeout(std::time::Duration::from_secs(2))
            .build()
            .unwrap();

        let answer = client.get(url).send().await.unwrap();

        assert_eq!(answer.status(), 302);
        assert!(!was_called(&target));
        server.join().unwrap();
    }

    #[test]
    fn special_address_ranges_are_not_public() {
        for special in [
            "0.0.0.0",
            "10.1.2.3",
            "100.64.0.1",
            "100.127.255.255",
            "127.0.0.2",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.0.0.8",
            "192.0.2.1",
            "192.88.99.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:10.0.0.1",
            "::7f00:1",
            "64:ff9b::7f00:1",
            "64:ff9b:1::1",
            "100::1",
            "2001::1",
            "2001:db8::1",
            "2002:7f00:1::",
            "3fff::1",
            "fc00::1",
            "fd12::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
        ] {
            assert!(!is_public(special.parse().unwrap()), "{special}");
        }
        for public in [
            "1.1.1.1",
            "100.63.0.1",
            "100.128.0.1",
            "172.32.0.1",
            "192.0.1.1",
            "198.20.0.1",
            "223.255.255.255",
            "::ffff:1.1.1.1",
            "64:ff9b::101:101",
            "2001:4860:4860::8888",
            "2606:4700::1111",
            "2a00:1450::1",
        ] {
            assert!(is_public(public.parse().unwrap()), "{public}");
        }
    }

    #[tokio::test]
    async fn only_known_picture_types_are_icons() {
        for (content_type, is_icon) in [("image/png", true), ("image/x-unknown", false)] {
            let (url, server) = spawn_response(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: 1\r\n\r\nx"
                )
                .into_bytes(),
            );
            let response = reqwest::get(&url).await.unwrap();
            let icon = read_document(response, RemoteDocumentKind::Image)
                .await
                .unwrap();
            assert_eq!(icon.is_some(), is_icon, "{content_type}");
            server.join().unwrap();
        }
    }

    struct StubFetcher {
        fail: bool,
    }

    #[async_trait::async_trait]
    impl RemoteDocumentFetcher for StubFetcher {
        async fn fetch(
            &self,
            _url: &str,
            kind: RemoteDocumentKind,
        ) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>> {
            if self.fail {
                return Err("remote failure".into());
            }
            Ok(
                matches!(kind, RemoteDocumentKind::Html).then(|| RemoteDocument {
                    data: br#"<link rel="icon" href="/brand.png">"#.to_vec(),
                    content_type: "text/html".into(),
                }),
            )
        }
    }

    #[test]
    fn normalizes_valid_domains() {
        assert_eq!(
            normalize_favicon_domain("HTTPS://Example.COM./favicon.ico"),
            Some("example.com".to_string())
        );
    }

    #[test]
    fn rejects_invalid_domains() {
        assert_eq!(normalize_favicon_domain("not a domain"), None);
        assert_eq!(normalize_favicon_domain("-example.com"), None);
    }

    #[tokio::test]
    async fn candidate_resolution_uses_injected_fetcher() {
        let candidates = resolve_candidate_urls(&StubFetcher { fail: false }, "example.com")
            .await
            .expect("stub fetch should succeed");
        assert!(candidates.contains(&"https://example.com/brand.png".to_string()));
    }

    #[tokio::test]
    async fn the_icons_of_the_page_come_first_and_the_bigger_ones_before_the_smaller() {
        struct Page;
        #[async_trait::async_trait]
        impl RemoteDocumentFetcher for Page {
            async fn fetch(
                &self,
                _url: &str,
                _kind: RemoteDocumentKind,
            ) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>>
            {
                Ok(Some(RemoteDocument {
                    data: br#"
                        <link rel="mask-icon" href="/shape.svg">
                        <link rel="shortcut icon" href="/unknown.ico">
                        <link rel="icon" sizes="16x16 32x32" href="/32.png">
                        <link rel="icon" sizes="192x192" href="/192.png">
                        <link sizes='180x180' rel="apple-touch-icon" href="/180.png">
                        <link rel="icon" sizes="192x192" href="/192.png">
                    "#
                    .to_vec(),
                    content_type: "text/html".into(),
                }))
            }
        }

        let candidates = resolve_candidate_urls(&Page, "example.com").await.unwrap();

        assert_eq!(
            candidates,
            [
                "https://example.com/192.png",
                "https://example.com/180.png",
                "https://example.com/32.png",
                "https://example.com/unknown.ico",
                "https://example.com/favicon.ico",
                "https://example.com/apple-touch-icon.png",
            ]
        );
    }

    #[test]
    fn a_page_with_many_icons_is_asked_for_eight_of_the_first_hundred() {
        let page: String = (1..=500)
            .map(|size| format!(r#"<link rel="icon" sizes="{size}x{size}" href="/{size}.png">"#))
            .collect();
        let links = extract_icon_links(&page, "https://example.com/");
        assert_eq!(links.len(), 8);
        assert_eq!(links[0], "https://example.com/100.png");
    }

    #[tokio::test]
    async fn candidate_resolution_propagates_fetch_failures() {
        assert!(
            resolve_candidate_urls(&StubFetcher { fail: true }, "example.com")
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn an_icon_can_be_smaller_than_a_page() {
        for (kind, content_type, size, fits) in [
            (RemoteDocumentKind::Image, "image/png", 100 * 1024, true),
            (
                RemoteDocumentKind::Image,
                "image/png",
                100 * 1024 + 1,
                false,
            ),
            (RemoteDocumentKind::Html, "text/html", 100 * 1024 + 1, true),
        ] {
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {size}\r\n\r\n"
            );
            let (url, server) = spawn_response([head.as_bytes(), &vec![b'x'; size]].concat());
            let read = read_document(reqwest::get(&url).await.unwrap(), kind).await;
            assert_eq!(
                read.is_ok_and(|document| document.is_some()),
                fits,
                "{content_type} {size}"
            );
            server.join().expect("server should finish");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_website_has_so_much_time_for_everything_together() {
        /// Each request ends just before its own limit.
        struct Slow;
        #[async_trait::async_trait]
        impl RemoteDocumentFetcher for Slow {
            async fn fetch(
                &self,
                _url: &str,
                _kind: RemoteDocumentKind,
            ) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>>
            {
                tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                Ok(None)
            }
        }
        let started = tokio::time::Instant::now();
        assert!(fetch_favicon_document(&Slow, "example.com").await.is_err());
        assert_eq!(started.elapsed().as_secs(), 15);
    }

    #[tokio::test]
    async fn production_fetcher_rejects_declared_oversized_documents() {
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",
            MAX_ICON_BYTES + 1
        );
        let (url, server) = spawn_response(response.into_bytes());
        let result = read_document(reqwest::get(&url).await.unwrap(), RemoteDocumentKind::Image)
            .await
            .expect("request should complete");
        assert!(result.is_none());
        server.join().expect("server should finish");
    }

    #[tokio::test]
    async fn production_fetcher_stops_streaming_oversized_chunked_documents() {
        let chunk = vec![b'x'; MAX_ICON_BYTES / 2 + 1];
        let mut response =
            b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nTransfer-Encoding: chunked\r\n\r\n"
                .to_vec();
        for _ in 0..2 {
            response.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
            response.extend_from_slice(&chunk);
            response.extend_from_slice(b"\r\n");
        }
        response.extend_from_slice(b"0\r\n\r\n");
        let (url, server) = spawn_response(response);
        let result = read_document(reqwest::get(&url).await.unwrap(), RemoteDocumentKind::Image)
            .await
            .expect("request should complete");
        assert!(result.is_none());
        server.join().expect("server should finish");
    }

    fn spawn_response(response: Vec<u8>) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("test server should bind");
        let address = listener.local_addr().expect("test address should load");
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("request should connect");
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            stream.write_all(&response).expect("response should write");
        });
        (format!("http://{address}/document"), handle)
    }
}
