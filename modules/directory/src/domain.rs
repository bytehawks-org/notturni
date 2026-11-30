//! The registrable domain (public suffix plus one label) of a peer name, for the cap per domain.

use noct_federation::fqdn;
use std::net::IpAddr;

/// The registrable domain of the canonical peer name `name`, from the Public Suffix List compiled
/// into the binary. A name that is itself a public suffix counts as its own domain.
///
/// With `allow_private` (development), an IP address or a single label counts as its own domain,
/// port included.
pub fn registrable(name: &str, allow_private: bool) -> String {
    let host = fqdn::host(name);
    if allow_private && (host.parse::<IpAddr>().is_ok() || !host.contains('.')) {
        return name.to_string();
    }
    psl::domain_str(host).unwrap_or(host).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subdomains_share_their_registrable_domain() {
        for (name, domain) in [
            ("example.com", "example.com"),
            ("a.b.example.com", "example.com"),
            ("a.example.co.uk", "example.co.uk"),
            // private section of the list: each user of a shared suffix is separate
            ("x.alice.github.io", "alice.github.io"),
            ("co.uk", "co.uk"),
        ] {
            assert_eq!(registrable(name, false), domain, "{name}");
        }
    }

    #[test]
    fn development_names_are_their_own_domain() {
        for name in ["127.0.0.1:1000", "127.0.0.1:2000", "localhost", "node:8080"] {
            assert_eq!(registrable(name, true), name);
        }
        assert_eq!(registrable("a.example.com:8080", true), "example.com");
    }
}
