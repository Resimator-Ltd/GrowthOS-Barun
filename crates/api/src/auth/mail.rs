//! The mail with the sign-in link, and the only mail the program sends without the owner's yes. The
//! owner asks for it, and it goes to the owner's own address and to no other. Every other mail goes
//! through the gate.

use std::future::Future;
use std::pin::Pin;

use axum::http::Uri;
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// One mail, ready to send.
#[derive(Clone)]
pub struct Mail {
    /// The address of the owner.
    pub to: String,
    /// The subject.
    pub subject: String,
    /// The text. It holds the link, so it is never logged.
    pub text: String,
}

/// The mail was not sent. It gives the kind of failure, and never the text of the mail service,
/// because that may name the address.
#[derive(Clone, Copy, Debug, thiserror::Error)]
pub enum MailError {
    /// The settings cannot be used.
    #[error("the mail service must be smtps://, or smtp:// with ?tls=required, or on this machine")]
    Settings,
    /// The mail could not be put together.
    #[error("the mail could not be written")]
    Mail,
    /// The service answered no, with this SMTP code. 535 means a wrong name or password.
    #[error("the mail service refused it with code {0}")]
    Refused(u16),
    /// The service did not answer in time.
    #[error("the mail service did not answer in time")]
    TooSlow,
    /// The connection could not be made safe.
    #[error("the mail service has no valid certificate, or offers no encryption")]
    NotSafe,
    /// Anything else on the way there.
    #[error("the mail service could not be reached")]
    NotReached,
}

impl From<lettre::transport::smtp::Error> for MailError {
    fn from(error: lettre::transport::smtp::Error) -> Self {
        if let Some(code) = error.status() {
            Self::Refused(code.into())
        } else if error.is_timeout() {
            Self::TooSlow
        } else if error.is_tls() {
            Self::NotSafe
        } else {
            Self::NotReached
        }
    }
}

/// Sends the mail with the sign-in link.
pub trait Mailer: Send + Sync {
    /// Sends one mail.
    fn send(&self, mail: Mail) -> Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + '_>>;
}

/// The words are approved in F20.
pub(super) fn sign_in_link(to: String, public_url: &str, token: &str) -> Mail {
    Mail {
        to,
        subject: "Your Growth OS sign-in link".to_owned(),
        // The token is behind a #, so the browser never sends it to a server by itself, and it is in
        // no log and no referrer.
        text: format!(
            "Open this link to sign in to Growth OS. It works for 15 minutes, once. If you did not \
             ask for it, ignore this email.\n\n{public_url}/sign-in#{token}\n"
        ),
    }
}

/// Sends through any mail service that takes SMTP.
pub struct Smtp {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Smtp {
    /// Sends through the service at `url`, such as `smtps://name:password@host:465`, as `from`.
    ///
    /// # Errors
    ///
    /// Returns an error if either makes no sense, or if the mail would leave this machine without
    /// encryption: it holds the link that signs in. The error repeats neither.
    pub fn new(url: &str, from: &str) -> Result<Self, MailError> {
        let address: Uri = url.parse().map_err(|_| MailError::Settings)?;
        let safe = match address.scheme_str() {
            Some("smtps") => true,
            Some("smtp") => {
                address.query() == Some("tls=required")
                    || matches!(address.host(), Some("localhost" | "127.0.0.1" | "[::1]"))
            }
            _ => false,
        };
        if !safe {
            return Err(MailError::Settings);
        }
        Ok(Self {
            transport: AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
                .map_err(|_| MailError::Settings)?
                .build(),
            from: from.parse().map_err(|_| MailError::Settings)?,
        })
    }
}

impl Mailer for Smtp {
    fn send(&self, mail: Mail) -> Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + '_>> {
        Box::pin(async move {
            let message = Message::builder()
                .from(self.from.clone())
                .to(mail.to.parse().map_err(|_| MailError::Mail)?)
                .subject(mail.subject)
                .header(ContentType::TEXT_PLAIN)
                .body(mail.text)
                .map_err(|_| MailError::Mail)?;
            self.transport.send(message).await?;
            Ok(())
        })
    }
}
