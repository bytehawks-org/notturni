//! Peer names. An instance is identified by its fully qualified domain name.

/// Longest textual domain name without the final dot.
const MAX_NAME: usize = 253;
const MAX_LABEL: usize = 63;

/// The canonical form of a peer name (lowercase, without the final dot), or `None` if `raw` is not
/// acceptable.
///
/// Strict mode (`allow_private = false`) accepts only a host name with at least two labels whose
/// last label starts with a letter, so that no spelling of an IP address passes. Ports, paths,
/// user information, wildcards and non-ASCII characters (use the `xn--` form) are refused.
///
/// The development mode also accepts a single label, an IPv4 address and an explicit port.
pub fn normalize(raw: &str, allow_private: bool) -> Option<String> {
    // checked before lowercasing: some non-ASCII characters lowercase to ASCII
    if !raw.is_ascii() {
        return None;
    }
    let (host, port) = match raw.split_once(':') {
        Some((host, port)) if allow_private => (host, Some(port)),
        Some(_) => return None,
        None => (raw, None),
    };
    if let Some(port) = port {
        // canonical decimal form only: one peer must have one name
        let canonical = port.parse::<u16>().is_ok_and(|n| n != 0 && n.to_string() == port);
        if !canonical {
            return None;
        }
    }
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let label = |l: &str| {
        !l.is_empty()
            && l.len() <= MAX_LABEL
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    if host.len() > MAX_NAME || !host.split('.').all(label) {
        return None;
    }
    if !allow_private {
        let (_, top) = host.rsplit_once('.')?;
        if !top.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }
    }
    Some(match port {
        Some(port) => format!("{host}:{port}"),
        None => host,
    })
}

/// The host part of a canonical peer name: the name that carries the TXT record.
pub fn host(fqdn: &str) -> &str {
    fqdn.split_once(':').map_or(fqdn, |(host, _)| host)
}

/// The DNS name of the TXT records with the keys of a canonical peer name. A port is not part of it.
pub fn txt_name(fqdn: &str) -> String {
    format!("_notturni-federation.{}", host(fqdn))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_lowercased_and_lose_the_final_dot() {
        assert_eq!(normalize("Peer.Example.COM.", false).as_deref(), Some("peer.example.com"));
        assert_eq!(normalize("xn--caf-dma.example", false).as_deref(), Some("xn--caf-dma.example"));
    }

    #[test]
    fn strict_mode_accepts_only_real_host_names() {
        let long_label = format!("{}.com", "a".repeat(64));
        let long_name = format!("{}com", "a.".repeat(126));
        for bad in [
            "",
            ".",
            "localhost",
            "example",
            "127.0.0.1",
            "127.1",
            "0x7f.0.0.1",
            "127.0.0.0x1",
            "2130706433",
            "[::1]",
            "::1",
            "example.com:443",
            "example.com:8080",
            "example.com/",
            "example.com/path",
            "https://example.com",
            "user@example.com",
            "example.com?q=1",
            "example.com#x",
            "*.example.com",
            "a..example.com",
            "example.com..",
            ".example.com",
            "-a.example.com",
            "a-.example.com",
            "a_b.example.com",
            " example.com",
            "example.com\n",
            "exa%6dple.com",
            "caf\u{e9}.example",
            "\u{212a}.example.com",
            &long_label,
            &long_name,
        ] {
            assert_eq!(normalize(bad, false), None, "{bad:?}");
        }
    }

    #[test]
    fn the_key_record_name_has_no_port() {
        assert_eq!(txt_name("peer.example.com"), "_notturni-federation.peer.example.com");
        assert_eq!(txt_name("localhost:8080"), "_notturni-federation.localhost");
    }

    #[test]
    fn the_development_mode_adds_ports_single_labels_and_ipv4() {
        for good in ["localhost", "localhost:8080", "127.0.0.1:1", "example.com:65535"] {
            assert_eq!(normalize(good, true).as_deref(), Some(good));
        }
        for bad in ["localhost:", "localhost:0", "localhost:080", "localhost:65536", "localhost:+1", "a:1:2", "[::1]:1"]
        {
            assert_eq!(normalize(bad, true), None, "{bad}");
        }
        assert_eq!(host("localhost:8080"), "localhost");
    }
}
