//! How often one place may try to sign in.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Mutex, PoisonError};

use time::{Duration, OffsetDateTime};

/// How many tries one place has, within how long.
const LIMITS: [(usize, Duration); 2] = [(10, Duration::minutes(15)), (20, Duration::DAY)];
const MEMORY: Duration = Duration::DAY;

/// More places than this at once is an attack. Then the oldest are forgotten to make room.
const PLACES: usize = 10_000;

/// The recent tries of each place, in memory. A restart forgets them, which is no great loss: a
/// token cannot be guessed, and the number of links is limited in the database.
#[derive(Default)]
pub(crate) struct Limit {
    tries: Mutex<HashMap<IpAddr, Vec<OffsetDateTime>>>,
}

impl Limit {
    /// Counts a try from `place`, unless it had its share.
    pub(super) fn allows(&self, place: IpAddr, now: OffsetDateTime) -> bool {
        let mut tries = self.tries.lock().unwrap_or_else(PoisonError::into_inner);
        if tries.len() >= PLACES {
            make_room(&mut tries, now);
        }
        let times = tries.entry(network(place)).or_default();
        times.retain(|time| now - *time < MEMORY);
        let full = |(most, within): (usize, Duration)| {
            times.iter().filter(|time| now - **time < within).count() >= most
        };
        if LIMITS.into_iter().any(full) {
            return false;
        }
        times.push(now);
        true
    }
}

/// Forgets every place whose tries are over, or else the half that tried longest ago. It looks at
/// all of them, but at most once for every few thousand new places.
fn make_room(tries: &mut HashMap<IpAddr, Vec<OffsetDateTime>>, now: OffsetDateTime) {
    tries.retain(|_, times| times.last().is_some_and(|last| now - *last < MEMORY));
    if tries.len() < PLACES / 2 {
        return;
    }
    let mut last: Vec<OffsetDateTime> = tries.values().filter_map(|t| t.last().copied()).collect();
    last.sort_unstable();
    let middle = last.get(last.len() / 2).copied().unwrap_or(now);
    tries.retain(|_, times| times.last().is_some_and(|last| *last > middle));
}

/// One home or server usually has a whole /64 of IPv6 addresses, so they count as one place.
fn network(place: IpAddr) -> IpAddr {
    match place.to_canonical() {
        IpAddr::V6(address) => IpAddr::V6(Ipv6Addr::from(u128::from(address) & (u128::MAX << 64))),
        v4 @ IpAddr::V4(_) => v4,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::macros::datetime;

    use super::*;

    #[test]
    fn auth_counts_a_whole_ipv6_network_as_one_place() {
        let now = datetime!(2026-12-25 10:15 UTC);
        let limit = Limit::default();
        for last in 0..10 {
            let place = format!("2001:db8:1:2:3::{last}").parse().unwrap();
            assert!(limit.allows(place, now));
        }
        assert!(!limit.allows("2001:db8:1:2:ffff::1".parse().unwrap(), now));
        assert!(limit.allows("2001:db8:1:3::1".parse().unwrap(), now));
        // One IPv4 address, however it is written, is one place, and its neighbour is another.
        for _ in 0..10 {
            assert!(limit.allows("::ffff:192.0.2.1".parse().unwrap(), now));
        }
        assert!(!limit.allows("192.0.2.1".parse().unwrap(), now));
        assert!(limit.allows("192.0.2.2".parse().unwrap(), now));
    }

    #[test]
    fn auth_remembers_only_so_many_places() {
        let limit = Limit::default();
        let start = datetime!(2026-12-25 10:15 UTC);
        for number in 0..30_000_u32 {
            let place = IpAddr::from((0x0A00_0000 + number).to_be_bytes());
            assert!(limit.allows(place, start + Duration::milliseconds(number.into())));
        }
        assert!(limit.tries.lock().unwrap().len() <= PLACES);
        // All at the same moment, too.
        for number in 0..30_000_u32 {
            let place = IpAddr::from((0x0B00_0000 + number).to_be_bytes());
            assert!(limit.allows(place, start + Duration::MINUTE));
        }
        assert!(limit.tries.lock().unwrap().len() <= PLACES);
    }
}
