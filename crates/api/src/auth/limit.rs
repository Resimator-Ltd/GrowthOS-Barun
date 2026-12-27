//! How often one place may try to sign in.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Mutex, PoisonError};

use time::{Duration, OffsetDateTime};

const TRIES: usize = 10;
const WINDOW: Duration = Duration::minutes(15);

/// The recent tries of each place, in memory. A restart forgets them, which is no great loss: a
/// token cannot be guessed, and the number of mails is limited in the database.
#[derive(Default)]
pub(crate) struct Limit {
    tries: Mutex<HashMap<IpAddr, Vec<OffsetDateTime>>>,
}

impl Limit {
    /// Counts a try from `place`, unless it had its share.
    pub(super) fn allows(&self, place: IpAddr, now: OffsetDateTime) -> bool {
        let mut tries = self.tries.lock().unwrap_or_else(PoisonError::into_inner);
        // Forgets the places that have none left, so that the list cannot grow for ever.
        tries.retain(|_, times| {
            times.retain(|time| now - *time < WINDOW);
            !times.is_empty()
        });
        let times = tries.entry(network(place)).or_default();
        if times.len() >= TRIES {
            return false;
        }
        times.push(now);
        true
    }
}

/// One home or server usually has a whole /64 of IPv6 addresses, so they count as one place.
fn network(place: IpAddr) -> IpAddr {
    match place.to_canonical() {
        IpAddr::V6(address) => IpAddr::V6(Ipv6Addr::from(u128::from(address) & (u128::MAX << 64))),
        v4 @ IpAddr::V4(_) => v4,
    }
}
