//! Controllo della destinazione di un server SMTP scelto dall'utente (protezione SSRF).
//!
//! [`resolve_destination`] risolve l'host, rifiuta tutto ciò che non è pubblico e restituisce
//! l'indirizzo da mettere in `SmtpConfig::connect_addr`: la connessione va proprio lì, senza un
//! secondo giro di DNS (DNS rebinding), mentre il certificato si verifica sul nome. Va richiamata a
//! ogni invio e l'indirizzo restituito non va conservato.

use noct_core::AppState;
use noct_mail::SmtpSecurity;
use noct_security::net::is_blocked;
use std::{fmt, future::Future, io, net::IpAddr, time::Duration};

/// Le sole porte ammesse per l'SMTP di un tenant.
pub const ALLOWED_PORTS: [u16; 4] = [25, 465, 587, 2525];

/// Tempo massimo per la risoluzione del nome.
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(10);

/// Motivo del rifiuto. La variante serve a log e test; all'utente va il testo di `Display`, che non
/// distingue un nome inesistente da uno interno (niente sonde sul DNS privato).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpGuardError {
    /// Porta fuori da [`ALLOWED_PORTS`].
    Port,
    /// Connessione in chiaro richiesta.
    Insecure,
    /// Host vuoto, malformato o indirizzo IP letterale.
    InvalidHost,
    /// Il nome non risolve (errore, nessun indirizzo o tempo scaduto).
    Unresolvable,
    /// Almeno uno degli indirizzi non è pubblico.
    Blocked,
}

impl fmt::Display for SmtpGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Port => "Porta SMTP non ammessa: usa 25, 465, 587 o 2525.",
            Self::Insecure => "La connessione SMTP deve usare TLS o STARTTLS.",
            Self::InvalidHost => "Host SMTP non valido: indica un nome di dominio, non un indirizzo IP.",
            Self::Unresolvable | Self::Blocked => "L'host SMTP non è raggiungibile o non è pubblico.",
        })
    }
}

impl std::error::Error for SmtpGuardError {}

/// `true` solo se `NOCT_SMTP_ALLOW_PRIVATE_HOSTS` è attiva (sviluppo e test), in qualunque modalità
/// di installazione.
pub fn allow_private(st: &AppState) -> bool {
    st.module_flag("newsletter", "allow_private_smtp_hosts").unwrap_or(false)
}

/// Verifica la destinazione e restituisce l'indirizzo a cui connettersi.
///
/// `allow_private` consente IP letterali e indirizzi non pubblici; `allow_plaintext` (interruttore del
/// super admin) consente `security = none`. La porta si controlla sempre.
pub async fn resolve_destination(
    host: &str,
    port: u16,
    security: SmtpSecurity,
    allow_private: bool,
    allow_plaintext: bool,
) -> Result<IpAddr, SmtpGuardError> {
    resolve_with(host, port, security, allow_private, allow_plaintext, |name| async move {
        Ok(tokio::net::lookup_host((name, port)).await?.map(|a| a.ip()).collect())
    })
    .await
}

/// Come [`resolve_destination`], con il resolver passato dal chiamante (test senza DNS).
async fn resolve_with<R, F>(
    host: &str,
    port: u16,
    security: SmtpSecurity,
    allow_private: bool,
    allow_plaintext: bool,
    resolver: R,
) -> Result<IpAddr, SmtpGuardError>
where
    R: FnOnce(String) -> F,
    F: Future<Output = io::Result<Vec<IpAddr>>>,
{
    if !ALLOWED_PORTS.contains(&port) {
        return Err(SmtpGuardError::Port);
    }
    if security == SmtpSecurity::None && !allow_plaintext {
        return Err(SmtpGuardError::Insecure);
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return if allow_private { Ok(ip) } else { Err(SmtpGuardError::InvalidHost) };
    }
    if !is_domain_name(host) {
        return Err(SmtpGuardError::InvalidHost);
    }
    let addrs = within(RESOLVE_TIMEOUT, resolver(host.to_string())).await?;
    // un nome con record misti (pubblici e privati) è sospetto: si rifiuta per intero
    if !allow_private && addrs.iter().any(|ip| is_blocked(*ip)) {
        return Err(SmtpGuardError::Blocked);
    }
    addrs.first().copied().ok_or(SmtpGuardError::Unresolvable)
}

/// Una risoluzione entro `limit`.
async fn within(
    limit: Duration,
    resolution: impl Future<Output = io::Result<Vec<IpAddr>>>,
) -> Result<Vec<IpAddr>, SmtpGuardError> {
    match tokio::time::timeout(limit, resolution).await {
        Ok(Ok(addrs)) => Ok(addrs),
        _ => Err(SmtpGuardError::Unresolvable),
    }
}

/// Un nome di dominio in ASCII (gli IDN in punycode). L'ultima etichetta non può essere un numero:
/// il resolver di sistema leggerebbe forme come `127.1`, `2130706433` o `0x7f000001` come IPv4.
fn is_domain_name(host: &str) -> bool {
    let label_ok = |l: &str| {
        (1..=63).contains(&l.len())
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    let numeric = |l: &str| match l.strip_prefix("0x").or_else(|| l.strip_prefix("0X")) {
        Some(hex) => hex.bytes().all(|b| b.is_ascii_hexdigit()),
        None => l.bytes().all(|b| b.is_ascii_digit()),
    };
    host.len() <= 253 && host.split('.').all(label_ok) && host.rsplit('.').next().is_some_and(|l| !numeric(l))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "smtp.example.com";

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    /// Esegue il controllo con un resolver finto che risponde `addrs`.
    async fn check(host: &str, allow_private: bool, addrs: &[&str]) -> Result<IpAddr, SmtpGuardError> {
        let addrs: Vec<IpAddr> = addrs.iter().map(|s| ip(s)).collect();
        resolve_with(host, 587, SmtpSecurity::StartTls, allow_private, false, |_| async move { Ok(addrs) }).await
    }

    /// Un resolver che non deve essere chiamato.
    async fn unreachable_resolver(_: String) -> io::Result<Vec<IpAddr>> {
        panic!("il resolver non va chiamato")
    }

    #[tokio::test]
    async fn a_public_name_yields_the_first_address() {
        let got = check(HOST, false, &["93.184.216.34", "2606:4700:4700::1111"]).await;
        assert_eq!(got, Ok(ip("93.184.216.34")));
    }

    #[tokio::test]
    async fn only_listed_ports_are_accepted() {
        for port in ALLOWED_PORTS {
            let got =
                resolve_with(HOST, port, SmtpSecurity::Tls, false, false, |_| async { Ok(vec![ip("8.8.8.8")]) }).await;
            assert_eq!(got, Ok(ip("8.8.8.8")), "{port}");
        }
        for port in [0, 22, 80, 443, 1025, 5432, 6379] {
            for allow in [false, true] {
                let got = resolve_with(HOST, port, SmtpSecurity::Tls, allow, false, unreachable_resolver).await;
                assert_eq!(got, Err(SmtpGuardError::Port), "{port}");
            }
        }
    }

    #[tokio::test]
    async fn plaintext_is_refused_even_with_the_flag_on() {
        for allow in [false, true] {
            let got = resolve_with(HOST, 587, SmtpSecurity::None, allow, false, unreachable_resolver).await;
            assert_eq!(got, Err(SmtpGuardError::Insecure));
        }
    }

    #[tokio::test]
    async fn the_plaintext_opt_in_keeps_port_and_address_checks() {
        let none = SmtpSecurity::None;
        let public = |_: String| async { Ok(vec![ip("8.8.8.8")]) };
        assert_eq!(resolve_with(HOST, 25, none, false, true, public).await, Ok(ip("8.8.8.8")));
        let private = |_: String| async { Ok(vec![ip("10.0.0.1")]) };
        assert_eq!(resolve_with(HOST, 25, none, false, true, private).await, Err(SmtpGuardError::Blocked));
        let got = resolve_with("127.0.0.1", 25, none, false, true, unreachable_resolver).await;
        assert_eq!(got, Err(SmtpGuardError::InvalidHost));
        let got = resolve_with(HOST, 1025, none, false, true, unreachable_resolver).await;
        assert_eq!(got, Err(SmtpGuardError::Port));
    }

    #[tokio::test]
    async fn ip_literals_and_malformed_hosts_are_refused_before_resolving() {
        for host in [
            "127.0.0.1",
            "10.0.0.1",
            "8.8.8.8",
            "::1",
            "2606:4700:4700::1111",
            "[::1]",
            "fe80::1%eth0",
            "127.1",
            "2130706433",
            "0x7f000001",
            "0177.0.0.01",
            "10.0.0.0x1",
            "",
            ".",
            "smtp.example.com.",
            "smtp..example.com",
            "-smtp.example.com",
            " smtp.example.com",
            "smtp.example.com:25",
            "user@example.com",
            "smtp://example.com",
            "pòsta.example.com",
        ] {
            let got = resolve_with(host, 587, SmtpSecurity::StartTls, false, false, unreachable_resolver).await;
            assert_eq!(got, Err(SmtpGuardError::InvalidHost), "{host:?}");
        }
        let long = format!("{}com", "a.".repeat(130));
        assert_eq!(check(&long, false, &["8.8.8.8"]).await, Err(SmtpGuardError::InvalidHost));
    }

    #[tokio::test]
    async fn one_blocked_address_refuses_the_whole_name() {
        for blocked in ["127.0.0.1", "10.0.0.1", "169.254.169.254", "::1", "fd00::1", "2002:a00:1::1"] {
            for addrs in [vec![blocked], vec!["8.8.8.8", blocked]] {
                assert_eq!(check(HOST, false, &addrs).await, Err(SmtpGuardError::Blocked), "{addrs:?}");
            }
        }
    }

    #[tokio::test]
    async fn localhost_is_refused_with_the_system_resolver() {
        for host in ["localhost", "LOCALHOST"] {
            let got = resolve_destination(host, 25, SmtpSecurity::StartTls, false, false).await;
            assert_eq!(got, Err(SmtpGuardError::Blocked), "{host}");
        }
    }

    #[tokio::test]
    async fn no_address_or_resolver_error_is_unresolvable() {
        assert_eq!(check(HOST, false, &[]).await, Err(SmtpGuardError::Unresolvable));
        let got =
            resolve_with(HOST, 587, SmtpSecurity::Tls, false, false, |_| async { Err(io::Error::other("dns")) }).await;
        assert_eq!(got, Err(SmtpGuardError::Unresolvable));
    }

    #[tokio::test]
    async fn a_silent_resolver_times_out() {
        let got = within(Duration::from_millis(10), std::future::pending()).await;
        assert_eq!(got, Err(SmtpGuardError::Unresolvable));
    }

    #[tokio::test]
    async fn the_flag_allows_literals_and_private_addresses() {
        assert_eq!(check("127.0.0.1", true, &[]).await, Ok(ip("127.0.0.1")));
        assert_eq!(check("::1", true, &[]).await, Ok(ip("::1")));
        assert_eq!(check("mailhog", true, &["10.0.0.5"]).await, Ok(ip("10.0.0.5")));
        let got = resolve_destination("localhost", 2525, SmtpSecurity::StartTls, true, false).await;
        assert!(got.is_ok_and(|ip| ip.is_loopback()));
    }

    #[test]
    fn blocked_and_unresolvable_look_the_same_to_the_user() {
        assert_eq!(SmtpGuardError::Blocked.to_string(), SmtpGuardError::Unresolvable.to_string());
    }
}
