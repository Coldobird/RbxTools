//! The connection code one person shares with the other: where to connect and
//! the secret that proves both sides belong to the same transfer.

use std::net::{Ipv6Addr, SocketAddrV6};

const PREFIX: &str = "rbx1-";
const LENGTH: usize = 1 + 16 + 2 + 16;
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A decoded connection code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectCode {
    pub address: SocketAddrV6,
    pub secret: [u8; 16],
    /// The computer that made the code is the one sending files.
    pub host_sends: bool,
}

impl ConnectCode {
    pub fn encode(&self) -> String {
        let mut bytes = Vec::with_capacity(LENGTH);
        bytes.push(u8::from(self.host_sends));
        bytes.extend_from_slice(&self.address.ip().octets());
        bytes.extend_from_slice(&self.address.port().to_be_bytes());
        bytes.extend_from_slice(&self.secret);
        format!("{PREFIX}{}", base64url(&bytes))
    }

    pub fn decode(text: &str) -> Option<Self> {
        let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = unbase64url(cleaned.strip_prefix(PREFIX)?)?;
        if bytes.len() != LENGTH || bytes[0] > 1 {
            return None;
        }
        let ip: [u8; 16] = bytes[1..17].try_into().ok()?;
        let port = u16::from_be_bytes([bytes[17], bytes[18]]);
        Some(Self {
            address: SocketAddrV6::new(Ipv6Addr::from(ip), port, 0, 0),
            secret: bytes[19..35].try_into().ok()?,
            host_sends: bytes[0] == 1,
        })
    }
}

fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 3);
    for group in bytes.chunks(3) {
        let value = group.iter().enumerate().fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=group.len() {
            out.push(ALPHABET[((value >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

fn unbase64url(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut value, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let digit = ALPHABET.iter().position(|&a| a == c)? as u32;
        value = (value << 6) | digit;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((value >> bits) as u8);
            value &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_reads_back_as_written() {
        let code = ConnectCode {
            address: SocketAddrV6::new("2804:d55:5e12:3c00::1".parse().unwrap(), 47821, 0, 0),
            secret: [7; 16],
            host_sends: true,
        };
        assert_eq!(ConnectCode::decode(&format!(" {} ", code.encode())), Some(code));
    }

    #[test]
    fn text_that_is_not_a_code_is_rejected() {
        assert_eq!(ConnectCode::decode("hello"), None);
        assert_eq!(ConnectCode::decode("rbx1-AAAA"), None);
    }
}
