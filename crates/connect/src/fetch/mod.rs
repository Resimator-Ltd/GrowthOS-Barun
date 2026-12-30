//! The one function that reads from the web.
//!
//! What it reads is chosen by a model, and a model does what it read. So nothing is left to the address:
//! the site is on the list of the owner, the name leads to a public machine at the moment of connecting,
//! nobody goes where a page points to, and there is a limit on size, time and number.

mod letters;
mod public;
mod words;

use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use growthos_domain::Clock;
use growthos_domain::pages::{NotRead, Page, Pages, Visit};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, CONTENT_ENCODING, CONTENT_TYPE, LOCATION};
use reqwest::{Client, Response, Url, redirect};

/// The whole of one page, from looking up the name to the last byte.
const PATIENCE: Duration = Duration::from_secs(20);
/// In bytes.
const LONGEST: usize = 2 * 1024 * 1024;
/// The longest address, and the longest other thing that is taken from the head of an answer.
const LONGEST_ADDRESS: usize = 2_000;
/// What sites see of who reads.
const READER: &str = "GrowthOS";

/// Reads public web pages for agents.
pub struct Fetch {
    client: Client,
    clock: Arc<dyn Clock>,
    scheme: &'static str,
    patience: Duration,
}

/// This machine has no list of trusted authorities, so no site can prove who it is.
#[derive(Debug, thiserror::Error)]
#[error("this machine has no list of trusted authorities: {0}")]
pub struct NoAuthorities(reqwest::Error);

/// The name leads to a machine that is not public.
#[derive(Debug, thiserror::Error)]
#[error("this name does not lead to a public machine")]
struct NotPublic;

/// Looks names up. It is asked for each connection, and the connection goes to what it says. So a name that
/// leads elsewhere the second time gains nothing.
#[derive(Clone, Default)]
pub(crate) struct Names {
    #[cfg(feature = "testing")]
    test: Option<Arc<TestNames>>,
}

impl Names {
    async fn find(&self, name: &str) -> std::io::Result<Vec<SocketAddr>> {
        #[cfg(feature = "testing")]
        if let Some(test) = &self.test {
            return Ok(test.find(name));
        }
        // Port 0 stands for the usual one.
        Ok(tokio::net::lookup_host((name, 0)).await?.collect())
    }

    /// Whether this is the server of a test, which runs on this machine.
    #[cfg(feature = "testing")]
    fn is_of_test(&self, address: SocketAddr) -> bool {
        self.test
            .as_ref()
            .is_some_and(|test| test.server == address)
    }

    #[cfg(not(feature = "testing"))]
    #[allow(clippy::unused_self)]
    const fn is_of_test(&self, _: SocketAddr) -> bool {
        false
    }
}

impl Resolve for Names {
    fn resolve(&self, name: Name) -> Resolving {
        let names = self.clone();
        Box::pin(async move {
            let found = names.find(name.as_str()).await?;
            // One that is not public is enough to refuse. Nobody with an honest site has such a list.
            let refused = |at: &SocketAddr| !public::is_public(at.ip()) && !names.is_of_test(*at);
            if found.iter().any(refused) {
                return Err(NotPublic.into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// How anything leaves this machine for the web: to public machines only, and never on to where an answer points.
pub(crate) fn way_out(names: Names) -> Result<Client, NoAuthorities> {
    // The one that mail and the database use. Choosing it fails only when somebody chose before, which
    // then counts.
    #[expect(
        deprecated,
        reason = "the other one is a large package of C code that we do not have"
    )]
    let encryption = rustls::crypto::ring::default_provider();
    let _ = encryption.install_default();
    Client::builder()
        .user_agent(READER)
        .redirect(redirect::Policy::none())
        // A proxy from the environment would look the name up itself, and nobody would check where it leads.
        .no_proxy()
        .dns_resolver(names)
        .build()
        .map_err(NoAuthorities)
}

impl Fetch {
    /// # Errors
    ///
    /// This machine has no list of trusted authorities.
    pub fn new(clock: Arc<dyn Clock>) -> Result<Self, NoAuthorities> {
        Self::with(clock, Names::default(), "https", PATIENCE)
    }

    fn with(
        clock: Arc<dyn Clock>,
        names: Names,
        scheme: &'static str,
        patience: Duration,
    ) -> Result<Self, NoAuthorities> {
        Ok(Self {
            client: way_out(names)?,
            clock,
            scheme,
            patience,
        })
    }

    /// Takes an address apart, and refuses what is no public page of a site on the list.
    fn check(&self, visit: &Visit, address: &str) -> Result<Url, NotRead> {
        if address.len() > LONGEST_ADDRESS {
            return Err(NotRead::NoAddress);
        }
        let mut url = Url::parse(address).map_err(|_| NotRead::NoAddress)?;
        let is_plain = url.scheme() == self.scheme
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none();
        // A number instead of a name is never on the list, and would not be looked up.
        let site = url.domain().filter(|_| is_plain);
        let site = site.ok_or(NotRead::NoAddress)?;
        if !visit.may_read(site) {
            return Err(NotRead::NotOnTheList);
        }
        url.set_fragment(None);
        let is_front = url.path() == "/" && url.query().is_none();
        if !is_front && !visit.has_found(url.as_str()) {
            return Err(NotRead::NotFound);
        }
        Ok(url)
    }

    async fn get(&self, url: Url) -> Result<Page, NotRead> {
        let asked = self.client.get(url.clone()).header(
            ACCEPT,
            "text/html, application/xhtml+xml, text/plain;q=0.9, */*;q=0.1",
        );
        let answer = asked.send().await.map_err(|error| why(&error))?;
        let status = answer.status();
        let moved_to = head(&answer, LOCATION.as_str())
            .filter(|_| status.is_redirection())
            .and_then(|to| url.join(to).ok())
            .map(without_mark)
            .filter(|to| matches!(to.scheme(), "http" | "https"))
            .map(String::from)
            .filter(|to| to.len() <= LONGEST_ADDRESS);
        let written = head(&answer, CONTENT_TYPE.as_str()).unwrap_or_default();
        let (kind, said) = written.split_once(';').unwrap_or((written, ""));
        let kind =
            Some(words::seen(kind.trim()).to_ascii_lowercase()).filter(|kind| !kind.is_empty());
        let said = said.to_owned();
        // Nobody asked for it to be packed.
        let is_packed = head(&answer, CONTENT_ENCODING.as_str())
            .map_or(answer.headers().contains_key(CONTENT_ENCODING), |how| {
                !how.trim().eq_ignore_ascii_case("identity")
            });
        let is_text = kind.as_deref().is_some_and(|kind| {
            kind.starts_with("text/") || matches!(kind, "application/xhtml+xml" | "application/xml")
        });
        let source = if is_text && !is_packed {
            letters::read(&said, &read(answer).await?)
        } else {
            None
        };
        // Some letters take more room when they are read.
        if source.as_ref().is_some_and(|text| text.len() > LONGEST) {
            return Err(NotRead::TooLong);
        }
        let is_page = matches!(kind.as_deref(), Some("text/html" | "application/xhtml+xml"));
        let words = match source {
            Some(source) if is_page => {
                let (url, is_xhtml) = (url.clone(), kind.as_deref() != Some("text/html"));
                let read = move || words::of(&source, &url, is_xhtml);
                let words = tokio::task::spawn_blocking(read).await;
                words.ok().flatten().ok_or(NotRead::TooLong)?
            }
            text => words::Words {
                text: text.as_deref().map(words::seen),
                ..words::Words::default()
            },
        };
        Ok(Page {
            address: url.into(),
            status: status.as_u16(),
            moved_to,
            kind,
            title: words.title,
            text: words.text,
            links: words.links,
            at: self.clock.now(),
        })
    }
}

/// An address without what comes after "#", which only says where to look on the page.
fn without_mark(mut address: Url) -> Url {
    address.set_fragment(None);
    address
}

fn head<'a>(answer: &'a Response, name: &str) -> Option<&'a str> {
    let value = answer.headers().get(name)?.as_bytes();
    let value = std::str::from_utf8(value).ok()?;
    (value.len() <= LONGEST_ADDRESS).then_some(value)
}

/// Reads to the end, and stops where it is too long. What the site says about the length is not believed.
async fn read(mut answer: Response) -> Result<Vec<u8>, NotRead> {
    let mut bytes = Vec::new();
    while let Some(more) = answer.chunk().await.map_err(|error| why(&error))? {
        if bytes.len() + more.len() > LONGEST {
            return Err(NotRead::TooLong);
        }
        bytes.extend_from_slice(&more);
    }
    Ok(bytes)
}

/// Whether nothing answered, or we did not want to go there.
fn why(error: &reqwest::Error) -> NotRead {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(one) = cause {
        if one.is::<NotPublic>() {
            return NotRead::NotPublic;
        }
        cause = one.source();
    }
    NotRead::NoAnswer
}

impl Pages for Fetch {
    fn read<'a>(
        &'a self,
        visit: &'a mut Visit,
        address: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Page, NotRead>> + Send + 'a>> {
        Box::pin(async move {
            // Also one that is refused counts, so that nobody tries addresses without end.
            if !visit.take_one() {
                return Err(NotRead::TooMany);
            }
            let url = self.check(visit, address)?;
            let page = tokio::time::timeout(self.patience, self.get(url));
            let page = page.await.unwrap_or(Err(NotRead::NoAnswer))?;
            visit.found(page.moved_to.iter().cloned());
            visit.found(page.links.iter().map(|link| link.address.clone()));
            Ok(page)
        })
    }
}

#[cfg(feature = "testing")]
struct TestNames {
    names: std::collections::HashMap<&'static str, Vec<SocketAddr>>,
    server: SocketAddr,
}

#[cfg(feature = "testing")]
impl TestNames {
    fn find(&self, name: &str) -> Vec<SocketAddr> {
        self.names.get(name).cloned().unwrap_or_default()
    }
}

#[cfg(feature = "testing")]
impl Fetch {
    /// Knows only these names, and reads without encryption. Of all machines that are not public it goes to
    /// this one server. For tests only.
    ///
    /// # Errors
    ///
    /// This machine has no list of trusted authorities.
    pub fn for_test(
        clock: Arc<dyn Clock>,
        server: SocketAddr,
        names: impl IntoIterator<Item = (&'static str, Vec<SocketAddr>)>,
        patience: Duration,
    ) -> Result<Self, NoAuthorities> {
        let names = names.into_iter().collect();
        let test = Some(Arc::new(TestNames { names, server }));
        Self::with(clock, Names { test }, "http", patience)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Never;

    impl Clock for Never {
        fn now(&self) -> time::OffsetDateTime {
            time::OffsetDateTime::UNIX_EPOCH
        }
    }

    /// The other tests have less patience than the program, so its own is looked at here.
    #[test]
    fn fetch_has_twenty_seconds_of_patience_and_reads_only_with_encryption() {
        let fetch = Fetch::new(Arc::new(Never)).unwrap();
        assert_eq!(fetch.patience, Duration::from_secs(20));
        assert_eq!(fetch.scheme, "https");
    }
}
