//! Controlli di rete senza I/O, condivisi dai moduli che contattano host scelti dagli utenti
//! (anteprima dei link, sincronizzazione Git, SMTP dei tenant): quali indirizzi non vanno mai raggiunti.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

fn v4_blocked(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_unspecified()
        || o[0] == 0
        || o[0] >= 240 // riservato
        || (o[0] == 100 && (64..128).contains(&o[1])) // CGNAT
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // IETF
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) // benchmark
        || (o[0] == 192 && o[1] == 0 && o[2] == 2)
        || (o[0] == 198 && o[1] == 51 && o[2] == 100)
        || (o[0] == 203 && o[1] == 0 && o[2] == 113) // documentazione
        || (o[0] == 192 && o[1] == 88 && o[2] == 99) // 6to4 relay anycast (deprecated, RFC 7526)
}

/// L'IPv4 scritto in due segmenti consecutivi di un indirizzo IPv6.
fn embedded_v4(high: u16, low: u16) -> Ipv4Addr {
    Ipv4Addr::from((u32::from(high) << 16) | u32::from(low))
}

fn v6_blocked(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return v4_blocked(v4);
    }
    let seg = ip.segments();
    // ::/96: non specificato, loopback e indirizzi IPv4-compatibili (deprecati, RFC 4291)
    if seg[..6] == [0; 6] {
        return true;
    }
    // IPv4-translated ::ffff:0:0:0/96 (SIIT, RFC 2765)
    if seg[..6] == [0, 0, 0, 0, 0xffff, 0] {
        return true;
    }
    // 6to4 2002::/16 (RFC 3056): conta l'IPv4 incorporato
    if seg[0] == 0x2002 {
        return v4_blocked(embedded_v4(seg[1], seg[2]));
    }
    // Teredo 2001::/32 (RFC 4380): server in chiaro, client con i bit invertiti
    if seg[0] == 0x2001 && seg[1] == 0 {
        return v4_blocked(embedded_v4(seg[2], seg[3])) || v4_blocked(embedded_v4(!seg[6], !seg[7]));
    }
    ip.is_loopback()
        || ip.is_multicast()
        || (seg[0] & 0xfe00) == 0xfc00 // unique local
        || (seg[0] & 0xffc0) == 0xfe80 // link local
        || (seg[0] & 0xffc0) == 0xfec0 // site local (deprecato, RFC 3879)
        || (seg[0] == 0x2001 && seg[1] == 0x0db8) // documentazione
        // NAT64: covers 64:ff9b::/96 (RFC 6052) and 64:ff9b:1::/48 (RFC 8215)
        || (seg[0] == 0x0064 && seg[1] == 0xff9b)
        || seg[..4] == [0x0100, 0, 0, 0] // discard only 100::/64 (RFC 6666)
        || seg[..3] == [0x2001, 0x0002, 0] // benchmarking 2001:2::/48 (RFC 5180)
        || (seg[0] == 0x3fff && (seg[1] & 0xf000) == 0) // documentation 3fff::/20 (RFC 9637)
        || seg[0] == 0x5f00 // SRv6 SIDs 5f00::/16 (RFC 9602)
}

/// `true` per gli indirizzi che non devono mai essere raggiunti da un fetch pubblico.
pub fn is_blocked(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4_blocked(v4),
        IpAddr::V6(v6) => v6_blocked(v6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn ipv6_forms_embedding_ipv4_are_checked() {
        for s in [
            "::127.0.0.1",
            "::10.0.0.1",
            "::8.8.8.8",
            "::ffff:0:127.0.0.1",
            "2002:7f00:1::1",            // 6to4 di 127.0.0.1
            "2002:a00:1::",              // 6to4 di 10.0.0.1
            "2002:a9fe:a9fe::1",         // 6to4 di 169.254.169.254
            "2002:c0a8:101::1",          // 6to4 di 192.168.1.1
            "2001:0:a00:1::f7f7:f7f7",   // Teredo con server privato
            "2001:0:808:808::f5ff:fffe", // Teredo con client 10.0.0.1
            "64:ff9b::7f00:1",           // NAT64
            "64:ff9b:1::a00:1",          // NAT64 locale
        ] {
            assert!(is_blocked(ip(s)), "{s} deve essere bloccato");
        }
        // 6to4 e Teredo con soli IPv4 pubblici restano raggiungibili
        for s in ["2002:808:808::1", "2001:0:808:808::f7f7:f7f7"] {
            assert!(!is_blocked(ip(s)), "{s} è pubblico");
        }
    }

    #[test]
    fn private_and_reserved_addresses_are_blocked() {
        for s in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.5.4",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "240.0.0.1",
            "198.18.0.1",
            "::1",
            "::",
            "fe80::1",
            "fec0::1",
            "fc00::1",
            "fd12::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "2001:db8::1",
        ] {
            assert!(is_blocked(ip(s)), "{s} deve essere bloccato");
        }
        for s in ["8.8.8.8", "1.1.1.1", "93.184.216.34", "2606:4700:4700::1111", "::ffff:8.8.8.8"] {
            assert!(!is_blocked(ip(s)), "{s} è pubblico");
        }
    }

    #[test]
    fn special_purpose_ranges_are_blocked_up_to_their_boundaries() {
        // first and last address of each range
        for s in [
            "192.88.99.0",
            "192.88.99.255",
            "100::",
            "100::ffff:ffff:ffff:ffff",
            "2001:2::",
            "2001:2:0:ffff:ffff:ffff:ffff:ffff",
            "3fff::",
            "3fff:fff:ffff:ffff:ffff:ffff:ffff:ffff",
            "5f00::",
            "5f00:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            "64:ff9b:1::",
            "64:ff9b:1:ffff:ffff:ffff:ffff:ffff",
        ] {
            assert!(is_blocked(ip(s)), "{s} must be blocked");
        }
        // the addresses next to each range stay reachable
        for s in [
            "192.88.98.255",
            "192.88.100.0",
            "ff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            "100:0:0:1::",
            "2001:1:ffff:ffff:ffff:ffff:ffff:ffff",
            "2001:2:1::",
            "3ffe:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            "3fff:1000::",
            "5eff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            "5f01::",
        ] {
            assert!(!is_blocked(ip(s)), "{s} is public");
        }
    }
}
