//! Email sending. The transport is behind the trait [`Mailer`]; the modules (OTP,
//! newsletter, password reset) do not know SMTP.

use async_trait::async_trait;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, MultiPart, SinglePart, header::ContentType},
    transport::smtp::{
        Error as SmtpError,
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
};
use std::{error::Error as StdError, future::Future, io, net::IpAddr, sync::Mutex, time::Duration};

/// Limit for the TCP connection and for each complete operation (sending or verifying). lettre in
/// async mode applies its own timeout only to the TCP connection: TLS handshake and commands are covered
/// by the limit on the whole operation.
const SMTP_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, thiserror::Error)]
pub enum MailError {
    #[error("SMTP non configurato (impostare NOCT_SMTP_HOST)")]
    NotConfigured,
    #[error("indirizzo non valido `{0}`")]
    InvalidAddress(String),
    #[error("messaggio non valido: {0}")]
    Build(String),
    #[error("indirizzo di connessione fissato: richiede STARTTLS, TLS o il consenso esplicito al testo in chiaro")]
    InsecurePinnedAddress,
    /// `detail` may contain server text: it goes to the logs, never shown to a user.
    #[error("invio fallito: {detail}")]
    Transport { category: SmtpErrorCategory, detail: String },
}

impl MailError {
    /// Fixed error category, without server text: this is what can be shown to a user.
    pub fn category(&self) -> SmtpErrorCategory {
        match self {
            Self::Transport { category, .. } => *category,
            _ => SmtpErrorCategory::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpErrorCategory {
    /// The server name does not resolve.
    Dns,
    /// Connection failed, interrupted or timed out.
    Connect,
    /// STARTTLS missing, handshake failed or invalid certificate.
    Tls,
    /// Credentials rejected or no common authentication mechanism.
    Auth,
    /// The server answered with a 4xx or 5xx code.
    Rejected,
    Other,
}

impl SmtpErrorCategory {
    /// Identificatore stabile.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dns => "dns",
            Self::Connect => "connect",
            Self::Tls => "tls",
            Self::Auth => "auth",
            Self::Rejected => "rejected",
            Self::Other => "other",
        }
    }
}

impl std::fmt::Display for SmtpErrorCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Maps a transport error to a fixed category. The error text only serves to choose the
/// category and does not leave here.
fn classify(error: &SmtpError) -> SmtpErrorCategory {
    use SmtpErrorCategory as C;
    if let Some(code) = error.status() {
        return match code.to_string().as_str() {
            "530" | "534" | "535" | "538" => C::Auth,
            _ => C::Rejected,
        };
    }
    if error.is_tls() {
        return C::Tls;
    }
    if error.is_client() {
        let text = error.source().map(ToString::to_string).unwrap_or_default();
        return if text.contains("STARTTLS") {
            C::Tls
        } else if text.contains("authentication mechanism") {
            C::Auth
        } else {
            C::Other
        };
    }
    classify_sources(error.source())
}

/// Examines the chain of causes of an error without an SMTP code.
fn classify_sources(mut source: Option<&(dyn StdError + 'static)>) -> SmtpErrorCategory {
    use SmtpErrorCategory as C;
    while let Some(err) = source {
        // lettre wraps a handshake error in a second SMTP error
        if err.is::<SmtpError>() {
            return C::Tls;
        }
        if let Some(io) = err.downcast_ref::<io::Error>() {
            let text = io.to_string();
            return if text.contains("failed to lookup address") || text.contains("could not resolve") {
                C::Dns
            } else if io.kind() == io::ErrorKind::InvalidData {
                // rustls reports protocol and certificate errors this way, also after the handshake
                C::Tls
            } else {
                C::Connect
            };
        }
        source = err.source();
    }
    C::Other
}

fn transport_error(error: SmtpError) -> MailError {
    MailError::Transport { category: classify(&error), detail: error.to_string() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    pub to: Vec<String>,
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
    /// Display name of the sender; the address always stays the configured one.
    pub from_name: Option<String>,
}

impl Email {
    pub fn text(to: impl Into<String>, subject: impl Into<String>, body: impl Into<String>) -> Self {
        Self { to: vec![to.into()], subject: subject.into(), text: body.into(), html: None, from_name: None }
    }

    /// `multipart/alternative` message: plain-text fallback and HTML version.
    pub fn alternative(
        to: impl Into<String>,
        subject: impl Into<String>,
        text: impl Into<String>,
        html: impl Into<String>,
    ) -> Self {
        Self { html: Some(html.into()), ..Self::text(to, subject, text) }
    }

    pub fn with_from_name(mut self, name: impl Into<String>) -> Self {
        self.from_name = Some(name.into()).filter(|n| !n.trim().is_empty());
        self
    }
}

#[async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, email: &Email) -> Result<(), MailError>;
    /// Checks that the transport is reachable (for `/health/ready`).
    async fn health(&self) -> Result<(), MailError> {
        Ok(())
    }
    /// False only for the mailer that rejects every send: callers that promise an email (one-time codes)
    /// check it before they answer "code sent".
    fn is_configured(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub password: Option<String>,
    pub security: SmtpSecurity,
    /// Address already validated by the caller: the connection goes there without resolving `host`, which remains the name
    /// used to verify the certificate. Requires TLS, except [`SmtpMailer::new_allowing_plaintext`].
    pub connect_addr: Option<IpAddr>,
    pub from: String,
}

/// Protection of the SMTP channel. The certificate is always verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpSecurity {
    /// Plain text: development catcher (Mailpit/MailHog) or relay on the internal network.
    None,
    /// STARTTLS mandatory (usually port 587).
    StartTls,
    /// Implicit TLS from the connection (usually port 465).
    Tls,
}

pub struct SmtpMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    timeout: Duration,
}

impl SmtpMailer {
    pub fn new(cfg: &SmtpConfig) -> Result<Self, MailError> {
        if cfg.connect_addr.is_some() && cfg.security == SmtpSecurity::None {
            return Err(MailError::InsecurePinnedAddress);
        }
        Self::new_allowing_plaintext(cfg)
    }

    /// Like [`SmtpMailer::new`], but also accepts an address set with [`SmtpSecurity::None`]:
    /// credentials and messages travel in plain text. Only for those who have explicit consent to do so.
    pub fn new_allowing_plaintext(cfg: &SmtpConfig) -> Result<Self, MailError> {
        let from: Mailbox = cfg.from.parse().map_err(|_| MailError::InvalidAddress(cfg.from.clone()))?;
        let server = cfg.connect_addr.map_or_else(|| cfg.host.clone(), |ip| ip.to_string());
        let tls = || TlsParameters::new(cfg.host.clone()).map_err(transport_error);
        let tls = match cfg.security {
            SmtpSecurity::None => Tls::None,
            SmtpSecurity::StartTls => Tls::Required(tls()?),
            SmtpSecurity::Tls => Tls::Wrapper(tls()?),
        };
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(server)
            .tls(tls)
            .port(cfg.port)
            .timeout(Some(SMTP_TIMEOUT));
        if let (Some(user), Some(password)) = (&cfg.user, &cfg.password) {
            builder = builder.credentials(Credentials::new(user.clone(), password.clone()));
        }
        Ok(Self { transport: builder.build(), from, timeout: SMTP_TIMEOUT })
    }

    /// Runs an SMTP operation within the time limit.
    async fn bounded<T>(&self, operation: impl Future<Output = Result<T, SmtpError>>) -> Result<T, MailError> {
        match tokio::time::timeout(self.timeout, operation).await {
            Ok(result) => result.map_err(transport_error),
            Err(_) => {
                Err(MailError::Transport { category: SmtpErrorCategory::Connect, detail: "tempo scaduto".into() })
            }
        }
    }
}

fn build_message(from: &Mailbox, email: &Email) -> Result<Message, MailError> {
    if email.to.is_empty() {
        return Err(MailError::Build("nessun destinatario".into()));
    }
    // The sender name is free text from the user: it is cleaned of line breaks and quotes
    let from = match email.from_name.as_deref() {
        Some(name) => {
            let clean: String =
                name.chars().filter(|c| !c.is_control() && *c != '"' && *c != '<' && *c != '>').collect();
            Mailbox::new(Some(clean.trim().to_string()).filter(|n| !n.is_empty()), from.email.clone())
        }
        None => from.clone(),
    };
    let mut b = Message::builder().from(from).subject(email.subject.clone());
    for to in &email.to {
        b = b.to(to.parse().map_err(|_| MailError::InvalidAddress(to.clone()))?);
    }
    let msg = match &email.html {
        Some(html) => b.multipart(
            MultiPart::alternative()
                .singlepart(SinglePart::builder().header(ContentType::TEXT_PLAIN).body(email.text.clone()))
                .singlepart(SinglePart::builder().header(ContentType::TEXT_HTML).body(html.clone())),
        ),
        None => b.header(ContentType::TEXT_PLAIN).body(email.text.clone()),
    };
    msg.map_err(|e| MailError::Build(e.to_string()))
}

#[async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, email: &Email) -> Result<(), MailError> {
        let msg = build_message(&self.from, email)?;
        self.bounded(self.transport.send(msg)).await.map(|_| ())
    }

    async fn health(&self) -> Result<(), MailError> {
        if self.bounded(self.transport.test_connection()).await? {
            Ok(())
        } else {
            Err(MailError::Transport {
                category: SmtpErrorCategory::Rejected,
                detail: "connessione SMTP rifiutata".into(),
            })
        }
    }
}

/// No SMTP configured: every send fails explicitly (never a
/// silent loss of OTPs or newsletters).
pub struct NotConfiguredMailer;

#[async_trait]
impl Mailer for NotConfiguredMailer {
    async fn send(&self, _email: &Email) -> Result<(), MailError> {
        Err(MailError::NotConfigured)
    }
    fn is_configured(&self) -> bool {
        false
    }
}

/// Collects the messages in memory (tests and development).
#[derive(Default)]
pub struct MemoryMailer {
    sent: Mutex<Vec<Email>>,
}

impl MemoryMailer {
    pub fn sent(&self) -> Vec<Email> {
        self.sent.lock().expect("lock avvelenato").clone()
    }
}

#[async_trait]
impl Mailer for MemoryMailer {
    async fn send(&self, email: &Email) -> Result<(), MailError> {
        build_message(&"test@example.com".parse().expect("indirizzo statico"), email)?;
        self.sent.lock().expect("lock avvelenato").push(email.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    #[test]
    fn only_the_rejecting_mailer_says_it_is_not_configured() {
        assert!(!NotConfiguredMailer.is_configured());
        assert!(MemoryMailer::default().is_configured());
    }

    fn config(port: u16, security: SmtpSecurity) -> SmtpConfig {
        SmtpConfig {
            host: "127.0.0.1".into(),
            port,
            user: None,
            password: None,
            security,
            connect_addr: None,
            from: "Notturni <no-reply@example.com>".into(),
        }
    }

    /// Server that answers the lines with the given responses, in order (the first is the greeting, sent at once),
    /// then returns the next bytes and closes.
    async fn scripted_smtp(replies: &'static [&'static str]) -> (u16, tokio::task::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let mut sock = BufReader::new(sock);
            for (i, reply) in replies.iter().enumerate() {
                if i > 0 {
                    sock.read_line(&mut String::new()).await.unwrap();
                }
                sock.get_mut().write_all(reply.as_bytes()).await.unwrap();
            }
            let mut buf = vec![0; 4096];
            let n = sock.read(&mut buf).await.unwrap();
            buf.truncate(n);
            // non-TLS response: makes a possible handshake fail
            let _ = sock.get_mut().write_all(b"500 not tls\r\n").await;
            buf
        });
        (port, handle)
    }

    async fn send_error(cfg: &SmtpConfig) -> MailError {
        let mailer = SmtpMailer::new(cfg).unwrap();
        mailer.send(&Email::text("lettore@example.com", "s", "b")).await.unwrap_err()
    }

    fn assert_client_hello_for(bytes: &[u8], name: &str) {
        assert_eq!(bytes.first(), Some(&0x16), "atteso un handshake TLS");
        assert!(bytes.windows(name.len()).any(|w| w == name.as_bytes()), "SNI assente");
    }

    #[tokio::test]
    async fn implicit_tls_starts_with_a_handshake() {
        let (port, server) = scripted_smtp(&[]).await;
        let cfg = SmtpConfig { host: "smtp.example.com".into(), ..config(port, SmtpSecurity::Tls) };
        let cfg = SmtpConfig { connect_addr: Some("127.0.0.1".parse().unwrap()), ..cfg };
        let err = send_error(&cfg).await;
        assert_client_hello_for(&server.await.unwrap(), "smtp.example.com");
        assert_eq!(err.category(), SmtpErrorCategory::Tls, "{err}");
    }

    #[tokio::test]
    async fn starttls_on_a_pinned_address_uses_the_host_name() {
        let (port, server) = scripted_smtp(&["220 fake\r\n", "250-fake\r\n250 STARTTLS\r\n", "220 go\r\n"]).await;
        let cfg = SmtpConfig {
            host: "smtp.example.com".into(),
            connect_addr: Some("127.0.0.1".parse().unwrap()),
            ..config(port, SmtpSecurity::StartTls)
        };
        let err = send_error(&cfg).await;
        assert_client_hello_for(&server.await.unwrap(), "smtp.example.com");
        assert_eq!(err.category(), SmtpErrorCategory::Tls, "{err}");
    }

    #[tokio::test]
    async fn starttls_is_mandatory() {
        let (port, server) = scripted_smtp(&["220 fake\r\n", "250 fake\r\n"]).await;
        let err = send_error(&config(port, SmtpSecurity::StartTls)).await;
        assert_eq!(err.category(), SmtpErrorCategory::Tls, "{err}");
        let after = String::from_utf8_lossy(&server.await.unwrap()).into_owned();
        assert!(!after.contains("MAIL FROM"), "{after}");
    }

    #[test]
    fn pinned_address_requires_tls() {
        let cfg = SmtpConfig { connect_addr: Some("127.0.0.1".parse().unwrap()), ..config(25, SmtpSecurity::None) };
        assert!(matches!(SmtpMailer::new(&cfg), Err(MailError::InsecurePinnedAddress)));
    }

    #[tokio::test]
    async fn the_opt_in_sends_in_clear_text_to_the_pinned_address() {
        let (port, server) = fake_smtp().await;
        // the name does not resolve: delivery succeeds only by going through the fixed address
        let cfg = SmtpConfig {
            host: "smtp.example.invalid".into(),
            connect_addr: Some("127.0.0.1".parse().unwrap()),
            ..config(port, SmtpSecurity::None)
        };
        let mailer = SmtpMailer::new_allowing_plaintext(&cfg).unwrap();
        mailer.send(&Email::text("lettore@example.com", "s", "b")).await.unwrap();
        drop(mailer);
        assert!(server.await.unwrap().contains("RCPT TO:<lettore@example.com>"));
    }

    #[tokio::test]
    async fn a_silent_server_times_out() {
        // the listener accepts the connection into the backlog but never sends the greeting
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        for security in [SmtpSecurity::None, SmtpSecurity::Tls] {
            let mut mailer = SmtpMailer::new(&config(port, security)).unwrap();
            assert_eq!(mailer.timeout, SMTP_TIMEOUT);
            mailer.timeout = Duration::from_millis(200);
            let sent = mailer.send(&Email::text("a@example.com", "s", "b")).await.unwrap_err();
            assert_eq!(sent.category(), SmtpErrorCategory::Connect);
            assert_eq!(mailer.health().await.unwrap_err().category(), SmtpErrorCategory::Connect);
        }
    }

    #[tokio::test]
    async fn categories_never_carry_server_text() {
        let cases: [(&'static [&'static str], SmtpErrorCategory); 2] = [
            (&["554 secret-server-text\r\n"], SmtpErrorCategory::Rejected),
            (&["220 fake\r\n", "250 fake\r\n", "550 secret-server-text\r\n"], SmtpErrorCategory::Rejected),
        ];
        for (replies, expected) in cases {
            let (port, server) = scripted_smtp(replies).await;
            let err = send_error(&config(port, SmtpSecurity::None)).await;
            server.abort();
            assert_eq!(err.category(), expected, "{err}");
            assert_eq!(err.category().to_string(), "rejected");
        }
    }

    #[tokio::test]
    async fn authentication_failures_are_recognized() {
        let cases: [&'static [&'static str]; 2] = [
            &["220 fake\r\n", "250-fake\r\n250 AUTH PLAIN\r\n", "535 secret-server-text\r\n"],
            &["220 fake\r\n", "250 fake\r\n"],
        ];
        for replies in cases {
            let (port, server) = scripted_smtp(replies).await;
            let cfg = SmtpConfig {
                user: Some("foo".into()),
                password: Some("bar".into()),
                ..config(port, SmtpSecurity::None)
            };
            let err = send_error(&cfg).await;
            server.abort();
            assert_eq!(err.category(), SmtpErrorCategory::Auth, "{err}");
        }
    }

    #[tokio::test]
    async fn connection_and_dns_failures_are_recognized() {
        // port just freed: nobody listening
        let port = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
        let err = send_error(&config(port, SmtpSecurity::None)).await;
        assert_eq!(err.category(), SmtpErrorCategory::Connect, "{err}");
        // name resolution is not tested live: no network in the tests
        let dns = io::Error::other("failed to lookup address information: Name or service not known");
        assert_eq!(classify_sources(Some(&dns)), SmtpErrorCategory::Dns);
        assert_eq!(classify_sources(None), SmtpErrorCategory::Other);
        assert_eq!(MailError::NotConfigured.category(), SmtpErrorCategory::Other);
    }

    /// Minimal SMTP server: accepts one session and returns the received data.
    async fn fake_smtp() -> (u16, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (r, mut w) = sock.into_split();
            let mut r = BufReader::new(r);
            w.write_all(b"220 fake ESMTP\r\n").await.unwrap();
            let mut transcript = String::new();
            let mut in_data = false;
            let mut line = String::new();
            loop {
                line.clear();
                if r.read_line(&mut line).await.unwrap() == 0 {
                    break;
                }
                transcript.push_str(&line);
                if in_data {
                    if line == ".\r\n" {
                        in_data = false;
                        w.write_all(b"250 queued\r\n").await.unwrap();
                    }
                    continue;
                }
                let cmd = line.trim_end().to_ascii_uppercase();
                if cmd.starts_with("EHLO") || cmd.starts_with("HELO") {
                    w.write_all(b"250 fake\r\n").await.unwrap();
                } else if cmd == "DATA" {
                    in_data = true;
                    w.write_all(b"354 go\r\n").await.unwrap();
                } else if cmd == "QUIT" {
                    w.write_all(b"221 bye\r\n").await.unwrap();
                    break;
                } else {
                    w.write_all(b"250 ok\r\n").await.unwrap();
                }
            }
            transcript
        });
        (port, handle)
    }

    #[tokio::test]
    async fn smtp_mailer_delivers_through_a_real_socket() {
        let (port, server) = fake_smtp().await;
        let mailer = SmtpMailer::new(&config(port, SmtpSecurity::None)).unwrap();
        let mut email = Email::text("lettore@example.com", "Il tuo codice", "123456");
        email.html = Some("<p>123456</p>".into());
        mailer.send(&email).await.unwrap();
        drop(mailer);
        let transcript = server.await.unwrap();
        assert!(transcript.contains("MAIL FROM:<no-reply@example.com>"), "{transcript}");
        assert!(transcript.contains("RCPT TO:<lettore@example.com>"));
        assert!(transcript.contains("Subject: Il tuo codice"));
        assert!(transcript.contains("123456") && transcript.contains("multipart/alternative"));
    }

    #[tokio::test]
    async fn sender_name_is_sanitized_and_the_address_never_changes() {
        let (port, server) = fake_smtp().await;
        let mailer = SmtpMailer::new(&config(port, SmtpSecurity::None)).unwrap();
        // a name with line breaks and a fake address cannot inject headers or change the sender
        let email = Email::alternative("lettore@example.com", "Ciao", "testo", "<p>testo</p>")
            .with_from_name("Redazione\r\nBcc: x@example.com <evil@example.net>");
        mailer.send(&email).await.unwrap();
        drop(mailer);
        let transcript = server.await.unwrap();
        assert!(transcript.contains("MAIL FROM:<no-reply@example.com>"), "{transcript}");
        assert!(!transcript.lines().any(|l| l.starts_with("Bcc:")), "{transcript}");
        assert!(
            transcript.contains("RCPT TO:<lettore@example.com>") && !transcript.contains("RCPT TO:<x@"),
            "{transcript}"
        );
        // the name is encoded (RFC 2047) and the address after it is always the configured one
        assert!(transcript.contains("=?utf-8?b?") && transcript.contains("<no-reply@example.com>"), "{transcript}");
        assert_eq!(Email::text("a@example.com", "s", "b").with_from_name("  ").from_name, None);
    }

    #[tokio::test]
    async fn invalid_addresses_and_empty_recipients_are_rejected() {
        let mem = MemoryMailer::default();
        assert!(matches!(
            mem.send(&Email::text("non-un-indirizzo", "s", "b")).await,
            Err(MailError::InvalidAddress(_))
        ));
        let none = Email { to: vec![], ..Email::text("a@example.com", "s", "b") };
        assert!(matches!(mem.send(&none).await, Err(MailError::Build(_))));
        assert!(mem.sent().is_empty());
        mem.send(&Email::text("a@example.com", "s", "b")).await.unwrap();
        assert_eq!(mem.sent().len(), 1);
    }

    #[tokio::test]
    async fn not_configured_fails_loudly() {
        assert!(matches!(
            NotConfiguredMailer.send(&Email::text("a@example.com", "s", "b")).await,
            Err(MailError::NotConfigured)
        ));
    }
}
