//! One encrypted TCP connection between the two computers. Both sides prove
//! they know the code's secret, then every frame is sealed with
//! ChaCha20-Poly1305 under a key fresh to this connection.

use super::manifest::CHUNK_SIZE;
use chacha20poly1305::{aead::AeadInPlace, ChaCha20Poly1305, Key, KeyInit, Nonce, Tag};
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const MAGIC: &[u8; 8] = b"RBXSEND1";
const TAG_SIZE: usize = 16;
const MAX_FRAME: usize = CHUNK_SIZE as usize + 64 + TAG_SIZE;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct SecureLink {
    stream: TcpStream,
    cipher: ChaCha20Poly1305,
    send_prefix: u8,
    send_counter: u64,
    recv_counter: u64,
}

impl SecureLink {
    /// The listening side of the handshake.
    pub fn accept(mut stream: TcpStream, secret: &[u8; 16]) -> io::Result<Self> {
        prepare(&stream)?;
        let host_nonce = random_bytes::<16>();
        let mut hello = MAGIC.to_vec();
        hello.extend_from_slice(&host_nonce);
        stream.write_all(&hello)?;

        let mut reply = [0u8; 48];
        stream.read_exact(&mut reply)?;
        let joiner_nonce: [u8; 16] = reply[..16].try_into().unwrap();
        if reply[16..] != proof(b"join", secret, &host_nonce, &joiner_nonce) {
            return Err(denied());
        }
        stream.write_all(&proof(b"host", secret, &host_nonce, &joiner_nonce))?;
        Self::finish(stream, secret, &host_nonce, &joiner_nonce, true)
    }

    /// The connecting side of the handshake.
    pub fn connect(mut stream: TcpStream, secret: &[u8; 16]) -> io::Result<Self> {
        prepare(&stream)?;
        let mut hello = [0u8; 24];
        stream.read_exact(&mut hello)?;
        if &hello[..8] != MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "That address is not running Fast Send."));
        }
        let host_nonce: [u8; 16] = hello[8..].try_into().unwrap();
        let joiner_nonce = random_bytes::<16>();
        let mut reply = joiner_nonce.to_vec();
        reply.extend_from_slice(&proof(b"join", secret, &host_nonce, &joiner_nonce));
        stream.write_all(&reply)?;

        let mut answer = [0u8; 32];
        stream.read_exact(&mut answer)?;
        if answer != proof(b"host", secret, &host_nonce, &joiner_nonce) {
            return Err(denied());
        }
        Self::finish(stream, secret, &host_nonce, &joiner_nonce, false)
    }

    fn finish(stream: TcpStream, secret: &[u8; 16], host: &[u8; 16], joiner: &[u8; 16], is_host: bool) -> io::Result<Self> {
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(None)?;
        let key = proof(b"keys", secret, host, joiner);
        Ok(Self {
            stream,
            cipher: ChaCha20Poly1305::new(Key::from_slice(&key)),
            send_prefix: if is_host { 1 } else { 2 },
            send_counter: 0,
            recv_counter: 0,
        })
    }

    pub fn stream(&self) -> &TcpStream {
        &self.stream
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(timeout)
    }

    /// Seals and sends `frame`. Its contents are overwritten.
    pub fn send(&mut self, frame: &mut [u8]) -> io::Result<()> {
        let nonce = nonce(self.send_prefix, self.send_counter);
        self.send_counter += 1;
        let tag = self
            .cipher
            .encrypt_in_place_detached(&nonce, b"", frame)
            .map_err(|_| io::Error::other("Encryption failed."))?;
        let length = (frame.len() + TAG_SIZE) as u32;
        self.stream.write_all(&length.to_le_bytes())?;
        self.stream.write_all(frame)?;
        self.stream.write_all(&tag)
    }

    /// Receives one frame into `frame`, replacing what it held.
    pub fn recv(&mut self, frame: &mut Vec<u8>) -> io::Result<()> {
        let mut header = [0u8; 4];
        self.stream.read_exact(&mut header)?;
        let length = u32::from_le_bytes(header) as usize;
        if !(TAG_SIZE..=MAX_FRAME).contains(&length) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "The other computer sent a malformed frame."));
        }
        frame.resize(length, 0);
        self.stream.read_exact(frame)?;
        let body = length - TAG_SIZE;
        let tag = Tag::clone_from_slice(&frame[body..]);
        let nonce = nonce(3 - self.send_prefix, self.recv_counter);
        self.recv_counter += 1;
        self.cipher
            .decrypt_in_place_detached(&nonce, b"", &mut frame[..body], &tag)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "A frame failed its integrity check."))?;
        frame.truncate(body);
        Ok(())
    }

    pub fn send_json<T: Serialize>(&mut self, value: &T) -> io::Result<()> {
        let mut frame = serde_json::to_vec(value)?;
        self.send(&mut frame)
    }

    pub fn recv_json<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        let mut frame = Vec::new();
        self.recv(&mut frame)?;
        Ok(serde_json::from_slice(&frame)?)
    }
}

fn prepare(stream: &TcpStream) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))
}

fn proof(label: &[u8], secret: &[u8; 16], host: &[u8; 16], joiner: &[u8; 16]) -> [u8; 32] {
    Sha256::new()
        .chain_update(b"rbx-fast-send/")
        .chain_update(label)
        .chain_update(secret)
        .chain_update(host)
        .chain_update(joiner)
        .finalize()
        .into()
}

fn nonce(prefix: u8, counter: u64) -> Nonce {
    let mut bytes = [0u8; 12];
    bytes[0] = prefix;
    bytes[4..].copy_from_slice(&counter.to_le_bytes());
    *Nonce::from_slice(&bytes)
}

fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "The connection code did not match.")
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("The system random source is unavailable.");
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn pair(host_secret: [u8; 16], joiner_secret: [u8; 16]) -> (io::Result<SecureLink>, io::Result<SecureLink>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let host = thread::spawn(move || SecureLink::accept(listener.accept().unwrap().0, &host_secret));
        let joiner = SecureLink::connect(TcpStream::connect(address).unwrap(), &joiner_secret);
        (host.join().unwrap(), joiner)
    }

    #[test]
    fn frames_arrive_intact_in_both_directions() {
        let (host, joiner) = pair([1; 16], [1; 16]);
        let (mut host, mut joiner) = (host.unwrap(), joiner.unwrap());
        joiner.send_json(&vec![1, 2, 3]).unwrap();
        assert_eq!(host.recv_json::<Vec<i32>>().unwrap(), vec![1, 2, 3]);
        host.send(&mut b"chunk".to_vec()).unwrap();
        let mut frame = Vec::new();
        joiner.recv(&mut frame).unwrap();
        assert_eq!(frame, b"chunk");
    }

    #[test]
    fn a_wrong_secret_is_refused() {
        let (host, joiner) = pair([1; 16], [2; 16]);
        assert!(host.is_err());
        assert!(joiner.is_err());
    }
}
