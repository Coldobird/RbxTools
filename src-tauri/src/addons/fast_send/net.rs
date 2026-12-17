//! Reaching other computers: this computer's public IPv6 address, the port
//! it listens on, and what a failed connection attempt means for the user.

use super::link::SecureLink;
use serde::Serialize;
use std::io;
use std::net::{Ipv6Addr, SocketAddr, SocketAddrV6, TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

const PREFERRED_PORT: u16 = 47821;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// This computer's public IPv6 address, the one the internet sees.
pub fn public_ipv6() -> Option<Ipv6Addr> {
    let socket = UdpSocket::bind("[::]:0").ok()?;
    // No packet is sent: connecting a UDP socket only picks the route.
    socket.connect("[2001:4860:4860::8888]:53").ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V6(address) if address.ip().segments()[0] & 0xe000 == 0x2000 => Some(*address.ip()),
        _ => None,
    }
}

/// Listens on the usual port, or any free one if another copy holds it.
pub fn listen() -> io::Result<TcpListener> {
    // A group just left frees the port within a few polls of its listener.
    for _ in 0..10 {
        if let Ok(listener) = TcpListener::bind(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, PREFERRED_PORT, 0, 0)) {
            return Ok(listener);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    TcpListener::bind(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 0, 0, 0))
}

/// Who a connection attempt is for, so a failure can say what to do.
#[derive(Clone, Copy)]
pub enum Target {
    /// A member of the group, like the one whose code was pasted.
    Member,
    /// The member sharing an item, when downloading it.
    Sharer,
}

/// Opens an encrypted link to `address` and introduces it with `hello`.
pub fn open<T: Serialize>(address: SocketAddrV6, secret: &[u8; 16], hello: &T, target: Target) -> io::Result<SecureLink> {
    let stream = TcpStream::connect_timeout(&SocketAddr::V6(address), CONNECT_TIMEOUT).map_err(|e| explain(e, target))?;
    let mut link = SecureLink::connect(stream, secret)?;
    link.send_json(hello)?;
    Ok(link)
}

pub const NO_IPV6_HERE: &str = "This computer has no IPv6 internet connection, so it can't reach the group.\n\
What to do: turn on IPv6 in your router's settings (often called \"IPv6\" or \"Dual Stack\"), \
or ask your internet provider to enable it. Check it at test-ipv6.com.";

const MEMBER_NO_ANSWER: &str = "The computer of whoever sent the code didn't answer. Something on their side is blocking incoming connections: \
their router's IPv6 firewall, or a firewall or antivirus on their PC.\n\
What to do: they allow RBX Tools in their antivirus firewall, and allow incoming IPv6 in their router \
(look for \"IPv6 firewall\" or \"pinhole\", TCP port 47821). Or ask someone else in the group for their code.";

const MEMBER_NOT_OPEN: &str = "Their computer answered, but they don't have the group open.\n\
What to do: ask them to open the group in LoadShare, or ask someone else in the group for their code.";

const MEMBER_NO_ROUTE: &str = "Your internet can't find the IPv6 address in that code. It may have changed since they sent it.\n\
What to do: ask for a fresh code and paste it. If it keeps happening, check test-ipv6.com on both computers.";

const SHARER_UNREACHABLE: &str = "Couldn't reach the computer sharing this. Their router or firewall blocks incoming connections, \
or they left the group.\n\
What to do: they allow RBX Tools in their firewall and incoming IPv6 in their router (TCP port 47821), then you try again.";

fn explain(error: io::Error, target: Target) -> io::Error {
    const WSAENETUNREACH: i32 = 10051;
    const WSAEHOSTUNREACH: i32 = 10065;
    let unreachable = matches!(error.kind(), io::ErrorKind::NetworkUnreachable | io::ErrorKind::HostUnreachable)
        || matches!(error.raw_os_error(), Some(WSAENETUNREACH | WSAEHOSTUNREACH));
    let message = match target {
        Target::Sharer => SHARER_UNREACHABLE,
        Target::Member if error.kind() == io::ErrorKind::ConnectionRefused => MEMBER_NOT_OPEN,
        Target::Member if unreachable => MEMBER_NO_ROUTE,
        Target::Member => MEMBER_NO_ANSWER,
    };
    io::Error::other(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_port_says_the_group_is_not_open() {
        // Port 1 serves nothing, and isn't handed out to listeners in tests running alongside.
        let error = open(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 1, 0, 0), &[0; 16], &(), Target::Member).err().unwrap();
        assert_eq!(error.to_string(), MEMBER_NOT_OPEN);
    }
}
