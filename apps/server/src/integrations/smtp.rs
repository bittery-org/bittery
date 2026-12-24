//! Hands mails to the SMTP server that the settings name.
use std::{error::Error as _, io::ErrorKind, time::Duration};

use lettre::{
    message::header::ContentType,
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
        extension::ClientId,
    },
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};
use tokio::{sync::Semaphore, time::timeout};
use tracing::{error, warn};
use uuid::Uuid;

use crate::config::{SmtpConfig, SmtpTls};

/// For a whole conversation. `lettre` itself only limits the time to connect.
const SEND_TIMEOUT: Duration = Duration::from_secs(15);
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(10),
    Duration::from_secs(60),
];

/// Mails under way. More than that are given up, so that a dead mail server cannot fill the memory.
static UNDER_WAY: Semaphore = Semaphore::const_new(64);

pub(crate) struct Mail {
    pub(crate) to: String,
    pub(crate) subject: &'static str,
    pub(crate) body: String,
}

/// Why a mail did not go out, in words that name neither the address nor the content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MailProblem {
    /// Nobody answers at this host and port, or not in time.
    Unreachable,
    /// The mail server offers no TLS, or its certificate does not count.
    NoTls,
    /// The mail server does not accept the user name and password.
    SignInRefused,
    /// The mail server does not take the mail, for example because of the sender.
    Refused,
    Other,
}

pub(crate) struct SendError {
    pub(crate) problem: MailProblem,
    /// What the mail server or the connection said, for the log. It names no recipient and no
    /// credentials.
    pub(crate) detail: String,
}

impl SendError {
    fn new(problem: MailProblem, detail: impl ToString) -> Self {
        Self {
            problem,
            detail: detail.to_string(),
        }
    }
}

/// Returns at once. A mail that fails is tried again a few times and then only logged.
pub(crate) fn send_in_background(config: SmtpConfig, kind: &'static str, mail: Mail) {
    let Ok(permit) = UNDER_WAY.try_acquire() else {
        error!(
            kind,
            "Too many mails are under way, so this one is not sent"
        );
        return;
    };
    tokio::spawn(async move {
        let _permit = permit;
        let mut delays = RETRY_DELAYS.iter();
        while let Err(SendError { problem, .. }) = send(&config, &mail).await {
            let Some(delay) = delays.next() else {
                error!(kind, ?problem, "A mail could not be sent");
                return;
            };
            warn!(
                kind,
                ?problem,
                "A mail could not be sent and is tried again"
            );
            tokio::time::sleep(*delay).await;
        }
    });
}

pub(crate) async fn send(config: &SmtpConfig, mail: &Mail) -> Result<(), SendError> {
    let other = |error: &dyn std::error::Error| SendError::new(MailProblem::Other, error);
    let domain = config.from.email.domain();
    let message = Message::builder()
        .message_id(Some(format!("<{}@{domain}>", Uuid::new_v4())))
        .from(config.from.clone())
        // Parsing the address keeps line breaks, and with them further headers, out of the mail.
        .to(mail.to.parse().map_err(|error| other(&error))?)
        .subject(mail.subject)
        .header(ContentType::TEXT_PLAIN)
        .body(mail.body.clone())
        .map_err(|error| other(&error))?;

    let tls = || TlsParameters::new(config.host.clone()).map_err(|error| classify(&error));
    // The "dangerous" builder starts without TLS, which is why every case is set here.
    let mut transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host)
        .port(config.port)
        .hello_name(ClientId::Domain(domain.to_owned()))
        .tls(match config.tls {
            SmtpTls::FromTheStart => Tls::Wrapper(tls()?),
            SmtpTls::StartTls => Tls::Required(tls()?),
            SmtpTls::None => Tls::None,
        });
    if let Some((username, password)) = &config.credentials {
        transport = transport.credentials(Credentials::new(username.clone(), password.clone()));
    }
    match timeout(SEND_TIMEOUT, transport.build().send(message)).await {
        Ok(answer) => answer.map(drop).map_err(|error| {
            let mut error = classify(&error);
            // Mail servers like to quote what they refuse.
            let credentials = config
                .credentials
                .iter()
                .flat_map(|(name, word)| [name, word]);
            for private in credentials.chain([&mail.to]) {
                error.detail = error.detail.replace(private.as_str(), "…");
            }
            error
        }),
        Err(elapsed) => Err(SendError::new(MailProblem::Unreachable, elapsed)),
    }
}

fn classify(error: &lettre::transport::smtp::Error) -> SendError {
    // `lettre` has no kind of its own for a server without STARTTLS.
    let has_no_starttls = error.is_client() && error.to_string().contains("STARTTLS");
    let problem = match error.status().map(u16::from) {
        Some(530 | 534 | 535 | 538) => MailProblem::SignInRefused,
        Some(_) => MailProblem::Refused,
        None if error.is_tls() || has_no_starttls || is_failed_handshake(error) => {
            MailProblem::NoTls
        }
        None if error.is_client() || error.is_response() => MailProblem::Other,
        None => MailProblem::Unreachable,
    };
    SendError::new(problem, error)
}

/// `rustls` reports a failed handshake as invalid data on the connection.
fn is_failed_handshake(error: &lettre::transport::smtp::Error) -> bool {
    let mut cause = error.source();
    while let Some(error) = cause {
        let io = error.downcast_ref::<std::io::Error>();
        if io.is_some_and(|error| error.kind() == ErrorKind::InvalidData) {
            return true;
        }
        cause = error.source();
    }
    false
}
