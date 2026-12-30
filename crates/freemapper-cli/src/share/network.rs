// SPDX-License-Identifier: AGPL-3.0-or-later

//! The address a share listens on.

use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, UdpSocket};

use crate::text::{text, v};

/// Reserved for documents, so it belongs to nobody: the route to it is that of the default network.
const ELSEWHERE: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 9);

/// The address the person `asked` for, else that of the default network. It must belong to a local
/// network: a share is not encrypted, and the app talks to no other address.
pub fn pick(asked: Option<Ipv4Addr>) -> anyhow::Result<Ipv4Addr> {
    match asked.or_else(|| of_route_to(ELSEWHERE)) {
        Some(address) if is_local(address) => Ok(address),
        Some(address) => {
            let args = [("address", v(address))];
            Err(anyhow::anyhow!(text("cli-share-not-local", &args)))
        }
        None => Err(anyhow::anyhow!(text("cli-share-no-network", &[]))),
    }
}

/// The address this computer would send to `target` from. Connecting a UDP socket only asks the
/// system for the route; no packet leaves.
fn of_route_to(target: SocketAddrV4) -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(target).ok()?;
    usable(socket.local_addr().ok()?.ip())
}

/// `address` as one a share can name: IPv4, and not the placeholder for "any".
fn usable(address: IpAddr) -> Option<Ipv4Addr> {
    match address {
        IpAddr::V4(address) if !address.is_unspecified() => Some(address),
        _ => None,
    }
}

/// The ranges the app accepts, too.
fn is_local(address: Ipv4Addr) -> bool {
    address.is_private() || address.is_link_local() || address.is_loopback()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placeholder_and_ipv6_are_no_address_to_share_on() {
        let own = Ipv4Addr::new(192, 168, 1, 2);
        assert_eq!(usable(own.into()), Some(own));
        assert_eq!(usable(Ipv4Addr::UNSPECIFIED.into()), None);
        assert_eq!(usable(std::net::Ipv6Addr::LOCALHOST.into()), None);
    }

    #[test]
    fn the_address_is_that_of_the_route_to_the_target() {
        let target = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9);
        assert_eq!(of_route_to(target), Some(Ipv4Addr::LOCALHOST));
    }

    #[test]
    fn only_addresses_of_local_networks_are_taken() {
        for local in [
            "192.168.178.23",
            "10.1.2.3",
            "172.16.0.1",
            "169.254.7.7",
            "127.0.0.1",
        ] {
            let address = local.parse().expect("an address");
            assert_eq!(pick(Some(address)).expect(local), address);
        }
        for other in ["8.8.8.8", "172.32.0.1", "0.0.0.0", "100.64.0.1"] {
            let error = pick(Some(other.parse().expect("an address"))).expect_err(other);
            assert!(error.to_string().contains(other), "{error}");
        }
    }
}
