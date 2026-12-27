//! The mail with the sign-in link, and the only mail the program sends without the owner's yes. The
//! owner asks for it, and it goes to the owner's own address and to no other. Every other mail goes
//! through the gate.

use std::future::Future;
use std::pin::Pin;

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

/// The mail was not sent. It says no more, because the cause may name the address.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("the mail with the sign-in link was not sent")]
pub struct MailError;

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
    /// Returns an error if either makes no sense. It does not repeat them, because `url` holds a
    /// password.
    pub fn new(url: &str, from: &str) -> Result<Self, MailError> {
        Ok(Self {
            transport: AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
                .map_err(|_| MailError)?
                .build(),
            from: from.parse().map_err(|_| MailError)?,
        })
    }
}

impl Mailer for Smtp {
    fn send(&self, mail: Mail) -> Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + '_>> {
        Box::pin(async move {
            let message = Message::builder()
                .from(self.from.clone())
                .to(mail.to.parse().map_err(|_| MailError)?)
                .subject(mail.subject)
                .header(ContentType::TEXT_PLAIN)
                .body(mail.text)
                .map_err(|_| MailError)?;
            self.transport.send(message).await.map_err(|_| MailError)?;
            Ok(())
        })
    }
}
