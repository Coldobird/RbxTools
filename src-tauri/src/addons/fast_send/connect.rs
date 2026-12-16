//! Opening the connections: one computer listens on its public IPv6 address,
//! the other connects with the code. Either one can be the sender.

use super::link::SecureLink;
use super::shared::{Phase, Shared};
use serde::{Deserialize, Serialize};
use std::io;
use std::net::{Ipv6Addr, SocketAddr, SocketAddrV6, TcpListener, TcpStream, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

/// Parallel data connections: enough to fill a fast line despite latency.
pub const DATA_LINKS: usize = 8;
pub const PREFERRED_PORT: u16 = 47821;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const REST_TIMEOUT: Duration = Duration::from_secs(30);
const DATA_READ_TIMEOUT: Duration = Duration::from_secs(120);

pub struct Links {
    pub control: SecureLink,
    pub data: Vec<SecureLink>,
}

#[derive(Serialize, Deserialize)]
struct Hello {
    control: bool,
    data_links: usize,
}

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

pub fn listen() -> io::Result<TcpListener> {
    TcpListener::bind(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, PREFERRED_PORT, 0, 0))
        .or_else(|_| TcpListener::bind(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 0, 0, 0)))
}

/// Waits for the other computer and accepts its connections.
pub fn host(listener: TcpListener, secret: [u8; 16], shared: &Shared) -> io::Result<Links> {
    listener.set_nonblocking(true)?;
    let mut control: Option<SecureLink> = None;
    let mut data = Vec::new();
    let mut expected = None;
    let mut deadline = None;
    loop {
        shared.check_cancelled()?;
        if let (Some(count), true) = (expected, control.is_some()) {
            if data.len() >= count {
                return Ok(Links { control: control.unwrap(), data });
            }
        }
        if deadline.is_some_and(|d| Instant::now() > d) {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "The other computer stopped connecting."));
        }
        let (stream, address) = match listener.accept() {
            Ok(accepted) => accepted,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e),
        };
        // Strangers and wrong codes fail the handshake and are dropped.
        let Ok(mut link) = SecureLink::accept(stream, &secret) else { continue };
        let Ok(hello) = link.recv_json::<Hello>() else { continue };
        shared.track(link.stream());
        if hello.control {
            shared.set_peer(address.ip().to_string());
            shared.set_phase(Phase::Connecting);
            expected = Some(hello.data_links.clamp(1, 32));
            deadline = Some(Instant::now() + REST_TIMEOUT);
            control = Some(link);
        } else {
            link.set_read_timeout(Some(DATA_READ_TIMEOUT))?;
            data.push(link);
        }
    }
}

/// Connects to the computer that made the code.
pub fn join(address: SocketAddrV6, secret: [u8; 16], shared: &Shared) -> io::Result<Links> {
    let open = |control: bool| -> io::Result<SecureLink> {
        shared.check_cancelled()?;
        let stream = TcpStream::connect_timeout(&SocketAddr::V6(address), CONNECT_TIMEOUT).map_err(unreachable)?;
        shared.track(&stream);
        let mut link = SecureLink::connect(stream, &secret)?;
        link.send_json(&Hello { control, data_links: DATA_LINKS })?;
        if !control {
            link.set_read_timeout(Some(DATA_READ_TIMEOUT))?;
        }
        Ok(link)
    };
    let control = open(true)?;
    shared.set_peer(address.ip().to_string());
    let data = (0..DATA_LINKS).map(|_| open(false)).collect::<io::Result<Vec<_>>>()?;
    Ok(Links { control, data })
}

fn unreachable(_: io::Error) -> io::Error {
    io::Error::other(
        "Couldn't reach the other computer over IPv6. Its router or firewall may block incoming connections. \
         Try the other way around: you make the code and they enter it.",
    )
}
