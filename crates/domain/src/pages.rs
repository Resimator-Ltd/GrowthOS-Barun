//! Reading public web pages. The only function that does it is in `connect`.

use std::pin::Pin;

use time::OffsetDateTime;

/// So many pages may be read in one step of a task.
pub const MOST_PAGES: u32 = 40;

/// What may be read in one step: the sites that the owner listed for the business, and how many pages are left.
/// It cannot be copied, because a copy would have pages of its own left.
#[derive(Debug, PartialEq, Eq)]
pub struct Visit {
    sites: Vec<String>,
    left: u32,
}

impl Visit {
    /// Each site is a name such as "example.com". Another name under it is another site.
    #[must_use]
    pub const fn new(sites: Vec<String>) -> Self {
        Self {
            sites,
            left: MOST_PAGES,
        }
    }

    #[must_use]
    pub fn may_read(&self, site: &str) -> bool {
        self.sites.iter().any(|one| one == site)
    }

    /// Takes one page off what is left. False when nothing is.
    #[must_use]
    pub fn take_one(&mut self) -> bool {
        let one = self.left.checked_sub(1);
        self.left = one.unwrap_or(0);
        one.is_some()
    }
}

/// What a site answered. All of it is the words of a stranger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Where it was read, written in the usual way.
    pub address: String,
    /// Such as 200, or 404 when there is no such page.
    pub status: u16,
    /// Where the site says that the page is now, when that is on the web. Nobody went there.
    pub moved_to: Option<String>,
    /// Such as "text/html".
    pub kind: Option<String>,
    /// Empty when it is no text, such as a picture, or written in a way that nobody here can read.
    pub text: Option<String>,
    pub at: OffsetDateTime,
}

/// Why a page was not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// It is no address of a public web page.
    NoAddress,
    /// The owner did not list the site for this business.
    NotOnTheList,
    /// The name leads to a machine that is not on the public internet.
    NotPublic,
    /// As many pages were read as may be in one step.
    TooMany,
    /// It is longer than anybody reads.
    TooLong,
    /// Nothing answered, or not in time, or not safely.
    NoAnswer,
}

/// Reads public web pages.
pub trait Pages: Send + Sync {
    /// Reads one page, and nothing that it points to.
    fn read<'a>(
        &'a self,
        visit: &'a mut Visit,
        address: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Page, NotRead>> + Send + 'a>>;
}
