//! Rules for domains and the verification record.

use regex::Regex;
use std::sync::LazyLock;

pub const CHALLENGE_PREFIX: &str = "_notturni-challenge";

static HOSTNAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([a-z0-9]([a-z0-9-]*[a-z0-9])?\.)+[a-z]{2,}$").expect("regex statica"));

/// Normalizes (lower case, no trailing dot) and validates a domain. Not allowed: the instance itself and
/// its subdomains, IP addresses and names without a TLD.
pub fn validate_domain(raw: &str, instance_fqdn: &str) -> Result<String, String> {
    let domain = raw.trim().to_lowercase().trim_end_matches('.').to_string();
    if !(4..=255).contains(&domain.len()) || !HOSTNAME_RE.is_match(&domain) || domain.split('.').any(|l| l.len() > 63) {
        return Err(noct_core::tr!("custom_domains.domain_format_invalid"));
    }
    let own = instance_fqdn.to_lowercase();
    if domain == own || domain.ends_with(&format!(".{own}")) {
        return Err(noct_core::tr!("custom_domains.domain_is_platform"));
    }
    Ok(domain)
}

/// Second-level public suffixes that are common enough to matter (`example.co.uk` is an apex
/// domain). Not the whole Public Suffix List: a miss only shows the CNAME advice for an apex.
const MULTI_LABEL_SUFFIXES: &[&str] = &[
    "co.uk", "org.uk", "me.uk", "ac.uk", "gov.uk", "ltd.uk", "plc.uk", "com.au", "net.au", "org.au", "co.nz", "org.nz",
    "co.jp", "or.jp", "ne.jp", "com.br", "net.br", "org.br", "com.mx", "co.za", "com.ar", "co.in", "com.tr", "com.cn",
    "com.tw", "com.hk", "com.sg", "co.kr", "co.il", "com.pl", "co.at", "or.at",
];

/// `true` for an apex (registrable) domain such as `example.com` or `example.co.uk`: DNS does not
/// allow a CNAME there, so the domain needs A/AAAA records.
pub fn is_apex(domain: &str) -> bool {
    let labels: Vec<&str> = domain.split('.').collect();
    match labels.len() {
        2 => true,
        3 => MULTI_LABEL_SUFFIXES.contains(&format!("{}.{}", labels[1], labels[2]).as_str()),
        _ => false,
    }
}

/// The addresses of a comma or space separated list, keeping only valid IPv4 (`v6 = false`) or
/// IPv6 addresses.
pub fn addresses(raw: &str, v6: bool) -> Vec<String> {
    raw.split([',', ' ', '\n'])
        .map(str::trim)
        .filter_map(|a| a.parse::<std::net::IpAddr>().ok())
        .filter(|ip| ip.is_ipv6() == v6)
        .map(|ip| ip.to_string())
        .collect()
}

pub fn txt_record_name(domain: &str) -> String {
    format!("{CHALLENGE_PREFIX}.{domain}")
}

pub fn txt_record_value(token: &str) -> String {
    format!("notturni-verify={token}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apex_domains_are_recognized() {
        assert!(is_apex("example.com"));
        assert!(is_apex("example.co.uk"));
        assert!(!is_apex("blog.example.com"));
        assert!(!is_apex("blog.example.co.uk"));
    }

    #[test]
    fn address_lists_keep_only_the_right_family() {
        assert_eq!(addresses(" 192.168.1.10, 2001:db8::1 192.168.1.11,x ", false), ["192.168.1.10", "192.168.1.11"]);
        assert_eq!(addresses("192.168.1.10, 2001:db8::1", true), ["2001:db8::1"]);
        assert!(addresses("", false).is_empty());
    }

    #[test]
    fn domains_are_normalized_and_the_instance_is_reserved() {
        assert_eq!(validate_domain("  Anna.Example.ORG. ", "notturni.eu").unwrap(), "anna.example.org");
        for bad in [
            "",
            "localhost",
            "anna",
            "-a.example.org",
            "a_b.example.org",
            "192.168.1.1",
            "a..example.org",
            "https://anna.example.org",
            "anna.example.org/x",
            "a.b",
            "exa mple.org",
            "anna.example.123",
        ] {
            assert!(validate_domain(bad, "notturni.eu").is_err(), "{bad}");
        }
        assert!(
            validate_domain(&format!("{}.example.org", "a".repeat(64)), "notturni.eu").is_err(),
            "etichetta oltre 63 caratteri"
        );
        for own in ["notturni.eu", "blog.notturni.eu", "NOTTURNI.EU."] {
            let err = validate_domain(own, "notturni.eu").unwrap_err();
            assert!(err.contains("piattaforma"), "{own}: {err}");
        }
        assert!(
            validate_domain("notturni.eu.example.org", "notturni.eu").is_ok(),
            "solo il suffisso esatto è riservato"
        );
        assert!(validate_domain("anotturni.eu", "notturni.eu").is_ok());
    }

    #[test]
    fn challenge_record_has_the_v1_format() {
        assert_eq!(txt_record_name("anna.example.org"), "_notturni-challenge.anna.example.org");
        assert_eq!(txt_record_value("abc"), "notturni-verify=abc");
    }
}
