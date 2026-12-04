//! SSRF-safe outbound HTTPS client, for requests to hosts chosen by users or by remote peers.
//!
//! Every [`OutboundClient::send`]:
//!
//! * accepts only `https` on the default port, without credentials in the URL;
//! * resolves the host here and rejects it if *any* address is not public
//!   ([`noct_security::net::is_blocked`]);
//! * connects only to the checked addresses, so a second DNS answer cannot redirect the
//!   connection (DNS rebinding). The certificate is still verified against the host name;
//! * ignores system proxies and never follows redirects: a 3xx response is returned as is;
//! * enforces a connect timeout, a total timeout (DNS and body included) and a response size
//!   limit. A larger response is an error, never a truncated body.
//!
//! The development option of [`OutboundClient::new`] also allows non-public addresses, `http`
//! and explicit ports. It must stay off in production.

use bytes::Bytes;
use noct_security::net::is_blocked;
pub use reqwest::{Method, StatusCode, Url, header::HeaderMap};
use reqwest::{
    dns::{Name, Resolve, Resolving},
    header,
};
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

/// Default limit for the TCP and TLS handshake.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Default limit for the whole exchange.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
/// Default limit for the response body, in bytes.
pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 128 * 1024;

/// Headers that the client derives from the URL and the body. A caller value could change the
/// target virtual host or the message framing.
const FORBIDDEN_HEADERS: [header::HeaderName; 4] =
    [header::HOST, header::CONTENT_LENGTH, header::TRANSFER_ENCODING, header::CONNECTION];

/// A request to send. Build it with [`OutboundRequest::new`], then change the fields as needed.
#[derive(Debug, Clone)]
pub struct OutboundRequest {
    pub method: Method,
    pub url: Url,
    pub headers: HeaderMap,
    /// Sent only if not empty.
    pub body: Bytes,
    pub connect_timeout: Duration,
    pub timeout: Duration,
    pub max_response_bytes: usize,
}

impl OutboundRequest {
    /// A request with no headers, no body and the default limits.
    pub fn new(method: Method, url: Url) -> Self {
        Self {
            method,
            url,
            headers: HeaderMap::new(),
            body: Bytes::new(),
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            timeout: DEFAULT_TIMEOUT,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
        }
    }
}

/// A complete response. The status is not interpreted: check it before using the body.
#[derive(Debug, Clone)]
pub struct OutboundResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

/// Why a request was not completed. No variant carries the URL, which may contain user input.
#[derive(Debug, thiserror::Error)]
pub enum OutboundError {
    #[error("invalid URL: a host is required and credentials are not allowed")]
    InvalidUrl,
    #[error("only https is allowed")]
    SchemeNotAllowed,
    #[error("only the default port is allowed")]
    PortNotAllowed,
    #[error("header `{0}` cannot be set by the caller")]
    ForbiddenHeader(header::HeaderName),
    #[error("the host does not resolve")]
    Unresolved,
    #[error("the host resolves to a non-public address")]
    BlockedAddress,
    #[error("the request timed out")]
    Timeout,
    #[error("the response is larger than {0} bytes")]
    TooLarge(usize),
    #[error("HTTP request failed: {0}")]
    Http(#[source] reqwest::Error),
}

impl From<reqwest::Error> for OutboundError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() { Self::Timeout } else { Self::Http(e.without_url()) }
    }
}

/// Fallback resolver that always fails: only the pinned addresses can be used.
struct NoDns;

impl Resolve for NoDns {
    fn resolve(&self, _name: Name) -> Resolving {
        Box::pin(std::future::ready(Err("name resolution outside the pinned addresses".into())))
    }
}

/// The outbound client. It keeps no connection between requests, so each request is
/// resolved and checked again.
#[derive(Debug, Clone, Copy)]
pub struct OutboundClient {
    allow_private: bool,
}

impl OutboundClient {
    /// `allow_private` is a development option: it also allows non-public addresses, `http`
    /// and explicit ports. Pass `false` in production.
    pub fn new(allow_private: bool) -> Self {
        Self { allow_private }
    }

    /// Checks `request`, resolves its host and sends it to a checked address.
    pub async fn send(&self, request: OutboundRequest) -> Result<OutboundResponse, OutboundError> {
        self.check(&request)?;
        let timeout = request.timeout;
        let exchange = async {
            let addrs = resolve(&request.url).await?;
            check_addresses(&addrs, self.allow_private)?;
            self.exchange(request, &addrs).await
        };
        tokio::time::timeout(timeout, exchange).await.map_err(|_| OutboundError::Timeout)?
    }

    /// The checks that need no I/O.
    fn check(&self, request: &OutboundRequest) -> Result<(), OutboundError> {
        let url = &request.url;
        match url.scheme() {
            "https" => {}
            "http" if self.allow_private => {}
            _ => return Err(OutboundError::SchemeNotAllowed),
        }
        if url.host_str().is_none_or(str::is_empty) || !url.username().is_empty() || url.password().is_some() {
            return Err(OutboundError::InvalidUrl);
        }
        // `Url` drops the default port, so any port left here is not the default one
        if url.port().is_some() && !self.allow_private {
            return Err(OutboundError::PortNotAllowed);
        }
        match FORBIDDEN_HEADERS.into_iter().find(|name| request.headers.contains_key(name)) {
            Some(name) => Err(OutboundError::ForbiddenHeader(name)),
            None => Ok(()),
        }
    }

    /// Sends the request to `addrs`, which the caller has already checked.
    async fn exchange(
        &self,
        request: OutboundRequest,
        addrs: &[SocketAddr],
    ) -> Result<OutboundResponse, OutboundError> {
        let host = request.url.host_str().ok_or(OutboundError::InvalidUrl)?;
        let mut builder = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .https_only(!self.allow_private)
            .connect_timeout(request.connect_timeout)
            .timeout(request.timeout)
            .pool_max_idle_per_host(0)
            .dns_resolver(Arc::new(NoDns));
        // a literal IP address is never resolved, so there is nothing to pin
        if literal_ip(host).is_none() {
            builder = builder.resolve_to_addrs(host, addrs);
        }
        let client = builder.build()?;

        let limit = request.max_response_bytes;
        let mut outgoing = client.request(request.method, request.url).headers(request.headers);
        if !request.body.is_empty() {
            outgoing = outgoing.body(request.body);
        }
        let mut response = outgoing.send().await?;

        if response.content_length().is_some_and(|len| len > limit as u64) {
            return Err(OutboundError::TooLarge(limit));
        }
        let status = response.status();
        let headers = response.headers().clone();
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if chunk.len() > limit - body.len() {
                return Err(OutboundError::TooLarge(limit));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(OutboundResponse { status, headers, body: body.into() })
    }
}

/// The address written in `host`, if it is a literal IPv4 or bracketed IPv6 address.
fn literal_ip(host: &str) -> Option<IpAddr> {
    host.trim_start_matches('[').trim_end_matches(']').parse().ok()
}

async fn resolve(url: &Url) -> Result<Vec<SocketAddr>, OutboundError> {
    let host = url.host_str().ok_or(OutboundError::InvalidUrl)?;
    let port = url.port_or_known_default().ok_or(OutboundError::InvalidUrl)?;
    if let Some(ip) = literal_ip(host) {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    let addrs = tokio::net::lookup_host((host, port)).await.map_err(|_| OutboundError::Unresolved)?;
    Ok(addrs.collect())
}

/// One non-public address rejects the whole answer: a host with mixed records is suspect.
fn check_addresses(addrs: &[SocketAddr], allow_private: bool) -> Result<(), OutboundError> {
    if addrs.is_empty() {
        return Err(OutboundError::Unresolved);
    }
    if !allow_private && addrs.iter().any(|a| is_blocked(a.ip())) {
        return Err(OutboundError::BlockedAddress);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        sync::mpsc,
    };

    /// Local server: sends `reply` to each connection and reports what it received. With
    /// `hold` it then keeps the connection open, otherwise it closes it.
    async fn server(reply: impl Into<Vec<u8>>, hold: bool) -> (SocketAddr, mpsc::UnboundedReceiver<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::unbounded_channel();
        let reply = reply.into();
        tokio::spawn(async move {
            let mut open = Vec::new();
            loop {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = sock.read(&mut buf).await.unwrap();
                    got.extend_from_slice(&buf[..n]);
                    // 0x16 starts a TLS handshake: there is no HTTP request to wait for
                    if n == 0 || got[0] == 0x16 || request_is_complete(&got) {
                        break;
                    }
                }
                let _ = tx.send(got);
                let _ = sock.write_all(&reply).await;
                if hold {
                    open.push(sock);
                }
            }
        });
        (addr, rx)
    }

    fn request_is_complete(got: &[u8]) -> bool {
        let text = String::from_utf8_lossy(got).to_ascii_lowercase();
        let Some(end) = text.find("\r\n\r\n") else { return false };
        let len = text[..end]
            .lines()
            .find_map(|l| l.strip_prefix("content-length:"))
            .map_or(0, |v| v.trim().parse::<usize>().unwrap());
        got.len() >= end + 4 + len
    }

    fn ok(body: &str) -> String {
        format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
    }

    fn get(url: &str) -> OutboundRequest {
        OutboundRequest::new(Method::GET, Url::parse(url).unwrap())
    }

    async fn error(client: OutboundClient, request: OutboundRequest) -> OutboundError {
        client.send(request).await.expect_err("the request must fail")
    }

    #[tokio::test]
    async fn production_rejects_blocked_literal_and_resolved_addresses() {
        for url in [
            "https://127.0.0.1/",
            "https://2130706433/",
            "https://0x7f.1/",
            "https://10.0.0.1/",
            "https://172.16.0.1/",
            "https://192.168.1.1/",
            "https://169.254.169.254/latest/meta-data",
            "https://100.64.0.1/",
            "https://0.0.0.0/",
            "https://224.0.0.1/",
            "https://[::1]/",
            "https://[::]/",
            "https://[fe80::1]/",
            "https://[fd00::1]/",
            "https://[::ffff:127.0.0.1]/",
            "https://[64:ff9b::a00:1]/",
            // resolved through the hosts file, no external network
            "https://localhost/",
        ] {
            let e = error(OutboundClient::new(false), get(url)).await;
            assert!(matches!(e, OutboundError::BlockedAddress), "{url}: {e}");
        }
    }

    #[test]
    fn one_blocked_address_rejects_the_whole_answer() {
        let public: SocketAddr = "93.184.216.34:443".parse().unwrap();
        let public_v6: SocketAddr = "[2606:4700:4700::1111]:443".parse().unwrap();
        assert!(check_addresses(&[public, public_v6], false).is_ok());
        for private in ["10.0.0.1:443", "127.0.0.1:443", "[::1]:443", "[fd00::1]:443"] {
            let private: SocketAddr = private.parse().unwrap();
            for answer in [[public, private], [private, public]] {
                assert!(matches!(check_addresses(&answer, false), Err(OutboundError::BlockedAddress)), "{answer:?}");
                assert!(check_addresses(&answer, true).is_ok());
            }
        }
        for allow_private in [false, true] {
            assert!(matches!(check_addresses(&[], allow_private), Err(OutboundError::Unresolved)));
        }
    }

    #[test]
    fn production_accepts_only_https_on_the_default_port() {
        let client = OutboundClient::new(false);
        for url in ["https://example.com/a?b=1", "https://example.com:443/", "https://93.184.216.34/"] {
            assert!(client.check(&get(url)).is_ok(), "{url}");
        }
        for url in ["http://example.com/", "ftp://example.com/", "file:///etc/passwd", "data:text/plain,x"] {
            assert!(matches!(client.check(&get(url)), Err(OutboundError::SchemeNotAllowed)), "{url}");
        }
        for url in ["https://example.com:8443/", "https://example.com:80/"] {
            assert!(matches!(client.check(&get(url)), Err(OutboundError::PortNotAllowed)), "{url}");
        }
        for url in ["https://user@example.com/", "https://:secret@example.com/"] {
            assert!(matches!(client.check(&get(url)), Err(OutboundError::InvalidUrl)), "{url}");
        }
    }

    #[test]
    fn the_development_option_does_not_allow_other_schemes() {
        let client = OutboundClient::new(true);
        assert!(client.check(&get("http://localhost:8080/")).is_ok());
        assert!(matches!(client.check(&get("ftp://localhost/")), Err(OutboundError::SchemeNotAllowed)));
    }

    #[test]
    fn framing_and_host_headers_are_refused() {
        for name in FORBIDDEN_HEADERS {
            let mut request = get("https://example.com/");
            request.headers.insert(name.clone(), "1".parse().unwrap());
            let result = OutboundClient::new(false).check(&request);
            assert!(matches!(result, Err(OutboundError::ForbiddenHeader(n)) if n == name));
        }
    }

    #[tokio::test]
    async fn development_option_sends_method_headers_and_body() {
        let (addr, mut seen) = server(ok("pong"), false).await;
        // `localhost` may resolve to ::1 first: the client must try every checked address
        let mut request = get(&format!("http://localhost:{}/p?q=1", addr.port()));
        request.method = Method::POST;
        request.headers.insert("x-test", "yes".parse().unwrap());
        request.body = Bytes::from_static(b"ping");
        let response = OutboundClient::new(true).send(request).await.unwrap();
        assert_eq!((response.status, &response.body[..]), (StatusCode::OK, &b"pong"[..]));
        let got = String::from_utf8(seen.recv().await.unwrap()).unwrap();
        assert!(got.starts_with("POST /p?q=1 HTTP/1.1\r\n"), "{got}");
        assert!(got.contains("x-test: yes") && got.ends_with("ping"), "{got}");
    }

    #[tokio::test]
    async fn the_connection_goes_to_the_pinned_address_under_the_host_name() {
        let (addr, mut seen) = server(ok("pinned"), false).await;
        // `.invalid` never resolves (RFC 2606): only the pinned address can answer
        let request = get(&format!("http://peer.invalid:{}/", addr.port()));
        let response = OutboundClient::new(true).exchange(request, &[addr]).await.unwrap();
        assert_eq!(&response.body[..], b"pinned");
        let got = String::from_utf8(seen.recv().await.unwrap()).unwrap();
        assert!(got.contains(&format!("host: peer.invalid:{}", addr.port())), "{got}");
    }

    #[tokio::test]
    async fn https_does_not_fall_back_to_plain_text() {
        let (addr, mut seen) = server(ok("plain"), false).await;
        let request = get(&format!("https://{addr}/"));
        let e = error(OutboundClient::new(true), request).await;
        assert!(matches!(e, OutboundError::Http(_)), "{e}");
        // 0x16 is a TLS handshake record
        assert_eq!(seen.recv().await.unwrap()[0], 0x16);
    }

    #[tokio::test]
    async fn redirects_are_returned_and_not_followed() {
        let (target, mut target_seen) = server(ok("secret"), false).await;
        let reply = format!(
            "HTTP/1.1 302 Found\r\nlocation: http://{target}/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        );
        let (addr, _seen) = server(reply, false).await;
        let response = OutboundClient::new(true).send(get(&format!("http://{addr}/"))).await.unwrap();
        assert_eq!(response.status, StatusCode::FOUND);
        assert!(response.body.is_empty());
        assert!(target_seen.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_body_at_the_limit_passes_and_a_larger_one_fails() {
        let chunked = "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n\
                       3\r\nabc\r\n3\r\ndef\r\n0\r\n\r\n";
        let unsized_body = "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\nabcdef";
        for reply in [ok("abcdef"), chunked.to_string(), unsized_body.to_string()] {
            let (addr, _seen) = server(reply.clone(), false).await;
            let mut request = get(&format!("http://{addr}/"));
            request.max_response_bytes = 6;
            let response = OutboundClient::new(true).send(request.clone()).await.unwrap();
            assert_eq!(&response.body[..], b"abcdef", "{reply}");
            request.max_response_bytes = 5;
            let e = error(OutboundClient::new(true), request).await;
            assert!(matches!(e, OutboundError::TooLarge(5)), "{reply}: {e}");
        }
    }

    #[tokio::test]
    async fn a_declared_oversize_body_fails_before_it_arrives() {
        let (addr, _seen) = server("HTTP/1.1 200 OK\r\ncontent-length: 1000000\r\n\r\n", true).await;
        let e = error(OutboundClient::new(true), get(&format!("http://{addr}/"))).await;
        assert!(matches!(e, OutboundError::TooLarge(DEFAULT_MAX_RESPONSE_BYTES)), "{e}");
    }

    #[tokio::test]
    async fn the_total_timeout_covers_headers_and_body() {
        for reply in ["", "HTTP/1.1 200 OK\r\ncontent-length: 10\r\n\r\nabc"] {
            let (addr, _seen) = server(reply, true).await;
            let mut request = get(&format!("http://{addr}/"));
            request.timeout = Duration::from_millis(300);
            let e = error(OutboundClient::new(true), request).await;
            assert!(matches!(e, OutboundError::Timeout), "{reply:?}: {e}");
        }
    }

    #[tokio::test]
    async fn errors_do_not_show_the_url() {
        let (addr, _seen) = server("garbage\r\n\r\n", false).await;
        let e = error(OutboundClient::new(true), get(&format!("http://{addr}/?q=private-term"))).await;
        assert!(!format!("{e} {e:?}").contains("private-term"), "{e:?}");
    }
}
