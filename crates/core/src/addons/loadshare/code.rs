//! The group code members paste to join: where the member who sent it
//! listens, and the group's secret. Anyone with the code can join; there is
//! no password.

use sha2::{Digest, Sha256};
use std::net::{Ipv6Addr, SocketAddrV6};

/// `rbx3` codes open a share group. `rbx1` was the older two-person code.
const PREFIX: &str = "rbx3-";
const LENGTH: usize = 16 + 2 + 16;
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A decoded group code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupCode {
    pub address: SocketAddrV6,
    pub secret: [u8; 16],
}

impl GroupCode {
    pub fn encode(&self) -> String {
        let mut bytes = Vec::with_capacity(LENGTH);
        bytes.extend_from_slice(&self.address.ip().octets());
        bytes.extend_from_slice(&self.address.port().to_be_bytes());
        bytes.extend_from_slice(&self.secret);
        format!("{PREFIX}{}", base64url(&bytes))
    }

    pub fn decode(text: &str) -> Option<Self> {
        let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = unbase64url(cleaned.strip_prefix(PREFIX)?)?;
        if bytes.len() != LENGTH {
            return None;
        }
        let ip: [u8; 16] = bytes[..16].try_into().ok()?;
        let port = u16::from_be_bytes([bytes[16], bytes[17]]);
        Some(Self {
            address: SocketAddrV6::new(Ipv6Addr::from(ip), port, 0, 0),
            secret: bytes[18..].try_into().ok()?,
        })
    }

    /// The group's identity. Every member's code has it, whatever their
    /// address, so another code updates the saved group instead of adding one.
    pub fn group_id(&self) -> String {
        group_id(&self.secret)
    }
}

/// The identity of the group with `secret`.
pub fn group_id(secret: &[u8; 16]) -> String {
    hex(&Sha256::digest(secret)[..8])
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 3);
    for group in bytes.chunks(3) {
        let value = group.iter().enumerate().fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=group.len() {
            out.push(ALPHABET[((value >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

pub fn unbase64url(text: &str) -> Option<Vec<u8>> {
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

    fn code(port: u16) -> GroupCode {
        GroupCode { address: SocketAddrV6::new("2804:d55:5e12:3c00::1".parse().unwrap(), port, 0, 0), secret: [7; 16] }
    }

    #[test]
    fn a_code_reads_back_as_written() {
        // The interface recognizes a whole code by this length.
        assert_eq!(code(47821).encode().len(), 51);
        assert_eq!(GroupCode::decode(&format!(" {} ", code(47821).encode())), Some(code(47821)));
    }

    #[test]
    fn a_new_address_keeps_the_group() {
        assert_eq!(code(1).group_id(), code(2).group_id());
    }

    #[test]
    fn text_that_is_not_a_code_is_rejected() {
        assert_eq!(GroupCode::decode("hello"), None);
        assert_eq!(GroupCode::decode("rbx3-AAAA"), None);
    }
}
