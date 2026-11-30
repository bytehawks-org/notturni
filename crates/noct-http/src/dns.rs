//! DNS TXT lookup with bounded results, for records published by other instances.
//!
//! DNSSEC is not validated here: an answer from this module is not proof of authenticity.
//! [`probe_txt_ad`] only reports what the queried resolver says about its own validation.

use hickory_resolver::{
    Resolver, TokioResolver,
    config::{ConnectionConfig, NameServerConfig, ResolverConfig},
    net::runtime::TokioRuntimeProvider,
    proto::{
        op::{Message, MessageType, Query, ResponseCode},
        rr::{Name, RData, Record, RecordType},
    },
    system_conf,
};
use std::{net::SocketAddr, time::Duration};
use tokio::net::UdpSocket;

/// Largest accepted number of TXT records for one name.
pub const MAX_TXT_RECORDS: usize = 16;
/// Largest accepted size of one record, after its strings are joined.
pub const MAX_TXT_BYTES: usize = 512;

#[derive(Debug, thiserror::Error)]
pub enum DnsError {
    #[error("invalid DNS server `{0}`: expected `ip` or `ip:port`")]
    InvalidServer(String),
    #[error("invalid DNS name")]
    InvalidName,
    #[error("the DNS lookup timed out")]
    Timeout,
    #[error("more than {MAX_TXT_RECORDS} TXT records")]
    TooManyRecords,
    #[error("a TXT record is larger than {MAX_TXT_BYTES} bytes")]
    RecordTooLarge,
    #[error("DNS lookup failed: {0}")]
    Lookup(String),
}

fn server_addr(server: &str) -> Result<SocketAddr, DnsError> {
    server
        .parse::<SocketAddr>()
        .or_else(|_| server.parse().map(|ip| SocketAddr::new(ip, 53)))
        .map_err(|_| DnsError::InvalidServer(server.to_string()))
}

/// `server` is `ip` or `ip:port`; empty means the system resolver.
fn resolver(server: &str, timeout: Duration) -> Result<TokioResolver, DnsError> {
    let server = server.trim();
    let failed = |e: &dyn std::fmt::Display| DnsError::Lookup(e.to_string());
    let mut builder = if server.is_empty() {
        Resolver::builder_tokio().map_err(|e| failed(&e))?
    } else {
        let addr = server_addr(server)?;
        let mut udp = ConnectionConfig::udp();
        udp.port = addr.port();
        let mut tcp = ConnectionConfig::tcp();
        tcp.port = addr.port();
        let name_server = NameServerConfig::new(addr.ip(), true, vec![udp, tcp]);
        let config = ResolverConfig::from_parts(None, vec![], vec![name_server]);
        Resolver::builder_with_config(config, TokioRuntimeProvider::default())
    };
    builder.options_mut().timeout = timeout;
    builder.options_mut().attempts = 1;
    builder.build().map_err(|e| failed(&e))
}

/// The TXT records of `name`, one string per record: the character strings of a record are
/// joined without separator. `name` is always treated as fully qualified.
///
/// A name that does not exist, or has no TXT record, gives an empty list. Records that are not
/// UTF-8 are skipped. `timeout` limits the whole lookup. Each call uses a new resolver, so no
/// answer is cached between calls.
///
/// `server` is `ip` or `ip:port`; empty means the system resolver.
pub async fn lookup_txt(server: &str, timeout: Duration, name: &str) -> Result<Vec<String>, DnsError> {
    let name = checked_name(name)?;
    let resolver = resolver(server, timeout)?;
    let answer = tokio::time::timeout(timeout, resolver.lookup(format!("{name}."), RecordType::TXT))
        .await
        .map_err(|_| DnsError::Timeout)?;
    let answer = match answer {
        Ok(answer) => answer,
        Err(e) if e.is_no_records_found() => return Ok(Vec::new()),
        Err(e) => return Err(DnsError::Lookup(e.to_string())),
    };

    txt_values(answer.answers())
}

/// `name` without the final dot, if it is an acceptable domain name.
fn checked_name(name: &str) -> Result<&str, DnsError> {
    let name = name.strip_suffix('.').unwrap_or(name);
    // 253 is the longest textual domain name without the final dot
    if name.is_empty() || name.len() > 253 || name.split('.').any(|label| label.is_empty() || label.len() > 63) {
        return Err(DnsError::InvalidName);
    }
    Ok(name)
}

/// The bounded TXT values of an answer section.
fn txt_values(answers: &[Record]) -> Result<Vec<String>, DnsError> {
    let mut records = Vec::new();
    let txt = answers.iter().filter_map(|record| match &record.data {
        RData::TXT(txt) => Some(txt),
        _ => None,
    });
    for (index, record) in txt.enumerate() {
        if index >= MAX_TXT_RECORDS {
            return Err(DnsError::TooManyRecords);
        }
        if record.txt_data.iter().map(|part| part.len()).sum::<usize>() > MAX_TXT_BYTES {
            return Err(DnsError::RecordTooLarge);
        }
        let joined: Vec<u8> = record.txt_data.iter().flat_map(|part| part.iter().copied()).collect();
        if let Ok(value) = String::from_utf8(joined) {
            records.push(value);
        }
    }
    Ok(records)
}

/// The answer of one resolver to a TXT query that asked for the AD (authentic data) flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdAnswer {
    /// The resolver set AD: it says that it validated the answer with DNSSEC. This process verifies
    /// nothing. The flag is only as trustworthy as the resolver and the network path to it.
    pub authentic: bool,
    pub records: Vec<String>,
}

/// Largest datagram read by [`probe_txt_ad`]. The query has no EDNS, so a conforming resolver
/// truncates a larger answer, and a truncated answer is an error.
const MAX_UDP_BYTES: usize = 4096;

/// The first name server of `/etc/resolv.conf` (or of the system), with its port.
fn system_server() -> Result<SocketAddr, DnsError> {
    let (config, _) = system_conf::read_system_conf().map_err(|e| DnsError::Lookup(e.to_string()))?;
    let server = config.name_servers().first().ok_or_else(|| DnsError::Lookup("no system resolver".into()))?;
    let port = server.connections.first().map_or(53, |c| c.port);
    Ok(SocketAddr::new(server.ip, port))
}

/// Asks `server` (empty: the first system resolver) for the TXT records of `name` with one UDP
/// query that has the AD bit set (RFC 6840, 5.7). It is a signal for information only: use
/// [`lookup_txt`] for the records that a decision depends on.
pub async fn probe_txt_ad(server: &str, timeout: Duration, name: &str) -> Result<AdAnswer, DnsError> {
    let name = checked_name(name)?;
    let name = Name::from_ascii(format!("{name}.")).map_err(|_| DnsError::InvalidName)?;
    let server = match server.trim() {
        "" => system_server()?,
        server => server_addr(server)?,
    };
    let failed = |e: &dyn std::fmt::Display| DnsError::Lookup(e.to_string());
    let question = Query::query(name, RecordType::TXT);
    let mut query = Message::query();
    query.metadata.recursion_desired = true;
    query.metadata.authentic_data = true;
    query.add_query(question.clone());
    let bytes = query.to_vec().map_err(|e| failed(&e))?;

    let exchange = async {
        let local = if server.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
        let socket = UdpSocket::bind(local).await.map_err(|e| failed(&e))?;
        // a connected socket receives only the datagrams of the server
        socket.connect(server).await.map_err(|e| failed(&e))?;
        socket.send(&bytes).await.map_err(|e| failed(&e))?;
        let mut buffer = [0u8; MAX_UDP_BYTES];
        loop {
            let length = socket.recv(&mut buffer).await.map_err(|e| failed(&e))?;
            let Ok(reply) = Message::from_vec(&buffer[..length]) else { continue };
            let ours = reply.metadata.id == query.metadata.id
                && reply.metadata.message_type == MessageType::Response
                && reply.queries.first() == Some(&question);
            if ours {
                return Ok(reply);
            }
        }
    };
    let reply: Message = tokio::time::timeout(timeout, exchange).await.map_err(|_| DnsError::Timeout)??;
    if reply.metadata.truncation || reply.metadata.response_code != ResponseCode::NoError {
        return Err(DnsError::Lookup("no complete answer".into()));
    }
    Ok(AdAnswer { authentic: reply.metadata.authentic_data, records: txt_values(&reply.answers)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::UdpSocket;

    /// One TXT record, as the list of its character strings.
    type TxtRecord = Vec<Vec<u8>>;

    const NAME: &str = "_notturni-federation.peer.example.org";
    const TIMEOUT: Duration = Duration::from_secs(2);

    /// Local UDP server: answers `records` for [`NAME`] and NXDOMAIN for every other name.
    async fn fake_dns(records: Vec<TxtRecord>) -> String {
        fake_dns_ad(records, false).await
    }

    /// [`fake_dns`] that sets the AD flag if `authentic`, only for a query that asks for it.
    async fn fake_dns_ad(records: Vec<TxtRecord>, authentic: bool) -> String {
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = socket.local_addr().unwrap();
        tokio::spawn(async move {
            let mut buf = [0u8; 512];
            loop {
                let (n, from) = socket.recv_from(&mut buf).await.unwrap();
                let query = &buf[..n];
                let (mut labels, mut i) = (Vec::new(), 12);
                while query[i] != 0 {
                    let len = query[i] as usize;
                    labels.push(String::from_utf8_lossy(&query[i + 1..i + 1 + len]).to_lowercase());
                    i += len + 1;
                }
                let found = labels.join(".") == NAME;
                let answers = if found { records.len() as u16 } else { 0 };
                let mut reply = query[..2].to_vec(); // id
                // QR, RD and RA set; RCODE 0, or 3 (NXDOMAIN)
                let ad = if authentic && query[3] & 0x20 != 0 { 0x20 } else { 0 };
                reply.extend_from_slice(&[0x81, ad | if found { 0x80 } else { 0x83 }, 0, 1]);
                reply.extend_from_slice(&answers.to_be_bytes());
                reply.extend_from_slice(&[0, 0, 0, 0]);
                reply.extend_from_slice(&query[12..i + 5]); // question
                for record in records.iter().take(answers.into()) {
                    let data: Vec<u8> =
                        record.iter().flat_map(|s| std::iter::once(s.len() as u8).chain(s.iter().copied())).collect();
                    // pointer to the question name, type TXT, class IN, TTL 30
                    reply.extend_from_slice(&[0xC0, 0x0C, 0, 16, 0, 1, 0, 0, 0, 30]);
                    reply.extend_from_slice(&(data.len() as u16).to_be_bytes());
                    reply.extend_from_slice(&data);
                }
                socket.send_to(&reply, from).await.unwrap();
            }
        });
        addr.to_string()
    }

    fn record(parts: &[&[u8]]) -> TxtRecord {
        parts.iter().map(|p| p.to_vec()).collect()
    }

    #[tokio::test]
    async fn strings_are_joined_per_record() {
        let server =
            fake_dns(vec![record(&[b"v=nf1; ", b"k=ed25519"]), record(&[b"second"]), record(&[&[0xff, 0xfe]])]).await;
        let mut got = lookup_txt(&server, TIMEOUT, &format!("{NAME}.")).await.unwrap();
        got.sort();
        assert_eq!(got, ["second", "v=nf1; k=ed25519"]);
    }

    #[tokio::test]
    async fn a_missing_name_gives_no_records() {
        let server = fake_dns(vec![record(&[b"x"])]).await;
        assert!(lookup_txt(&server, TIMEOUT, "other.example.org").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn record_count_is_bounded() {
        let many = |n: usize| (0..n).map(|i| record(&[format!("r{i}").as_bytes()])).collect::<Vec<_>>();
        let server = fake_dns(many(MAX_TXT_RECORDS)).await;
        assert_eq!(lookup_txt(&server, TIMEOUT, NAME).await.unwrap().len(), MAX_TXT_RECORDS);
        let server = fake_dns(many(MAX_TXT_RECORDS + 1)).await;
        assert!(matches!(lookup_txt(&server, TIMEOUT, NAME).await, Err(DnsError::TooManyRecords)));
    }

    #[tokio::test]
    async fn record_size_is_bounded_across_its_strings() {
        let full = [b'a'; 255];
        let rest = [b'b'; MAX_TXT_BYTES - 2 * 255];
        let server = fake_dns(vec![record(&[&full, &full, &rest])]).await;
        assert_eq!(lookup_txt(&server, TIMEOUT, NAME).await.unwrap()[0].len(), MAX_TXT_BYTES);
        let server = fake_dns(vec![record(&[&full, &full, &rest, b"c"])]).await;
        assert!(matches!(lookup_txt(&server, TIMEOUT, NAME).await, Err(DnsError::RecordTooLarge)));
    }

    #[tokio::test]
    async fn a_silent_server_fails() {
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let server = socket.local_addr().unwrap().to_string();
        let result = lookup_txt(&server, Duration::from_millis(200), NAME).await;
        assert!(matches!(result, Err(DnsError::Timeout | DnsError::Lookup(_))), "{result:?}");
    }

    #[tokio::test]
    async fn the_probe_reports_the_ad_flag_of_the_resolver() {
        for authentic in [true, false] {
            let server = fake_dns_ad(vec![record(&[b"v=nf1; ", b"x"])], authentic).await;
            let answer = probe_txt_ad(&server, TIMEOUT, NAME).await.unwrap();
            assert_eq!(answer, AdAnswer { authentic, records: vec!["v=nf1; x".into()] });
        }
        let server = fake_dns_ad(Vec::new(), true).await;
        assert!(probe_txt_ad(&server, TIMEOUT, "other.example.org").await.is_err());
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let silent = socket.local_addr().unwrap().to_string();
        let result = probe_txt_ad(&silent, Duration::from_millis(200), NAME).await;
        assert!(matches!(result, Err(DnsError::Timeout)), "{result:?}");
    }

    #[tokio::test]
    async fn invalid_server_and_name_are_refused() {
        for server in ["dns.example.org", "127.0.0.1:x"] {
            let result = lookup_txt(server, TIMEOUT, NAME).await;
            assert!(matches!(result, Err(DnsError::InvalidServer(_))), "{server}: {result:?}");
        }
        for name in ["", ".", "a..b", &"a".repeat(64), &"a.".repeat(130)] {
            let result = lookup_txt("127.0.0.1:9", TIMEOUT, name).await;
            assert!(matches!(result, Err(DnsError::InvalidName)), "{name}: {result:?}");
        }
    }

    #[test]
    fn a_server_without_port_is_accepted() {
        for server in ["192.0.2.1", "2001:db8::1", "[2001:db8::1]:5353"] {
            assert!(resolver(server, TIMEOUT).is_ok(), "{server}");
        }
    }
}
