//! Which place a request comes from, also behind the proxy that a host puts in front of the api.

use std::net::{IpAddr, Ipv6Addr, SocketAddr};

use axum::http::HeaderMap;

/// The addresses that are ours, such as the host's proxy. Only what they say about a visitor counts.
#[derive(Clone, Default)]
pub(crate) struct Proxies(Vec<(IpAddr, u32)>);

impl Proxies {
    /// Reads addresses such as `10.0.0.5` or whole networks such as `10.0.0.0/8`, with commas between.
    pub(crate) fn new(list: &str) -> Option<Self> {
        let parts = list
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty());
        parts.map(network).collect::<Option<_>>().map(Self)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn know(&self, address: IpAddr) -> bool {
        self.0
            .iter()
            .any(|(network, prefix)| matches(*network, *prefix, address))
    }

    /// Finds the visitor. Each proxy adds the address it was called from at the end, so the visitor
    /// is the last one that is not ours. What stands before that can be made up.
    pub(crate) fn visitor(&self, caller: IpAddr, headers: &HeaderMap) -> IpAddr {
        let caller = caller.to_canonical();
        if !self.know(caller) {
            return caller;
        }
        let forwarded = headers.get_all("x-forwarded-for").iter();
        let mut chain = Vec::new();
        for value in forwarded {
            chain.extend(value.as_bytes().split(|byte| *byte == b','));
        }
        let mut nearest = caller;
        for part in chain.into_iter().rev() {
            let text = std::str::from_utf8(part).unwrap_or_default().trim();
            // With or without the port that the visitor called from.
            let with_port = || text.parse().map(|address: SocketAddr| address.ip());
            let Ok(address) = text.parse::<IpAddr>().or_else(|_| with_port()) else {
                break;
            };
            nearest = address.to_canonical();
            if !self.know(nearest) {
                break;
            }
        }
        nearest
    }
}

/// One home or server usually has a whole /64 of IPv6 addresses, so they count as one place.
pub(crate) fn one_place(place: IpAddr) -> IpAddr {
    match place.to_canonical() {
        IpAddr::V6(address) => IpAddr::V6(Ipv6Addr::from(u128::from(address) & (u128::MAX << 64))),
        v4 @ IpAddr::V4(_) => v4,
    }
}

fn network(text: &str) -> Option<(IpAddr, u32)> {
    let (address, prefix) = text.split_once('/').unwrap_or((text, ""));
    let address: IpAddr = address.parse().ok()?;
    let bits = if address.is_ipv4() { 32 } else { 128 };
    let prefix: u32 = if prefix.is_empty() && !text.contains('/') {
        bits
    } else {
        prefix.parse().ok()?
    };
    let (address, bits, prefix) = match address.to_canonical() {
        // An IPv4 address written as IPv6 has 96 bits in front of its own.
        v4 @ IpAddr::V4(_) if address.is_ipv6() => (v4, 32, prefix.checked_sub(96)?),
        address => (address, bits, prefix),
    };
    // A network of everyone would let every visitor say who they are.
    (1..=bits).contains(&prefix).then_some((address, prefix))
}

fn matches(network: IpAddr, prefix: u32, address: IpAddr) -> bool {
    match (network, address) {
        (IpAddr::V4(network), IpAddr::V4(address)) => {
            (u32::from(network) ^ u32::from(address)) >> (32 - prefix) == 0
        }
        (IpAddr::V6(network), IpAddr::V6(address)) => {
            (u128::from(network) ^ u128::from(address)) >> (128 - prefix) == 0
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn visitor(proxies: &str, caller: &str, forwarded: &[&str]) -> String {
        let mut headers = HeaderMap::new();
        for value in forwarded {
            headers.append("x-forwarded-for", value.parse().unwrap());
        }
        let proxies = Proxies::new(proxies).unwrap();
        proxies
            .visitor(caller.parse().unwrap(), &headers)
            .to_string()
    }

    #[test]
    fn only_a_proxy_of_ours_may_say_who_the_visitor_is() {
        let ours = "10.0.0.0/8, 2001:db8::1";
        assert_eq!(
            visitor(ours, "203.0.113.9", &["198.51.100.7"]),
            "203.0.113.9"
        );
        assert_eq!(visitor("", "10.0.0.5", &["198.51.100.7"]), "10.0.0.5");
        assert_eq!(visitor(ours, "10.0.0.5", &["198.51.100.7"]), "198.51.100.7");
        assert_eq!(
            visitor(ours, "::ffff:10.0.0.5", &["198.51.100.7"]),
            "198.51.100.7"
        );
        assert_eq!(
            visitor(ours, "2001:db8::1", &["2001:db8:9::7"]),
            "2001:db8:9::7"
        );
        // Two proxies of ours in a row, and a header sent twice.
        assert_eq!(
            visitor(ours, "10.0.0.5", &["198.51.100.7, 10.1.1.1"]),
            "198.51.100.7"
        );
        assert_eq!(
            visitor(ours, "10.0.0.5", &["1.1.1.1", "198.51.100.7"]),
            "198.51.100.7"
        );
        assert_eq!(
            visitor(ours, "10.0.0.5", &["1.1.1.1, 198.51.100.7"]),
            "198.51.100.7"
        );
        assert_eq!(visitor(ours, "10.0.0.5", &[]), "10.0.0.5");
        assert_eq!(
            visitor(ours, "10.0.0.5", &["1.1.1.1, nonsense"]),
            "10.0.0.5"
        );
    }

    #[test]
    fn the_ways_a_proxy_writes_an_address_are_understood() {
        // Some add the port, and some systems write an IPv4 address as IPv6.
        for (ours, forwarded, expected) in [
            ("10.0.0.0/8", "198.51.100.7:5555", "198.51.100.7"),
            ("10.0.0.0/8", "[2001:db8:9::7]:5555", "2001:db8:9::7"),
            ("::ffff:10.0.0.5", "198.51.100.7", "198.51.100.7"),
            ("::ffff:10.0.0.0/104", "198.51.100.7", "198.51.100.7"),
        ] {
            assert_eq!(visitor(ours, "10.0.0.5", &[forwarded]), expected, "{ours}");
        }
        assert!(
            Proxies::new("::ffff:0:0/96").is_none(),
            "everyone, in another way"
        );
    }

    #[test]
    fn a_list_that_makes_no_sense_is_refused() {
        for list in [
            "x",
            "10.0.0.0/33",
            "10.0.0.0/0",
            "::/0",
            "10.0.0.0/",
            "2001:db8::/129",
            "1.1.1.1;2.2.2.2",
        ] {
            assert!(Proxies::new(list).is_none(), "{list}");
        }
        assert!(Proxies::new(" , ").unwrap().is_empty());
    }
}
