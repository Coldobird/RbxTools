//! One encrypted TCP connection between two group members. Both sides prove
//! they know the code's secret, then every frame is sealed with
//! ChaCha20-Poly1305 under a key fresh to this connection.

use chacha20poly1305::{aead::AeadInPlace, ChaCha20Poly1305, Key, KeyInit, Nonce, Tag};
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const MAGIC: &[u8; 8] = b"RBXSHR03";
const TAG_SIZE: usize = 16;
/// Large enough for a chunk and for the manifest of a folder with millions of
/// files. Frames are read only after the handshake proved the group's secret.
const MAX_FRAME: usize = 256 << 20;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Links send or ping regularly, so this much silence, or a write stuck
/// this long, means the other side is gone.
pub const SILENCE_LIMIT: Duration = Duration::from_secs(60);

pub struct SecureLink {
    writer: LinkWriter,
    reader: LinkReader,
}

/// The sending half of a link. Its frames go one way only, so it can run on
/// a different thread from the [`LinkReader`] of the same connection.
pub struct LinkWriter {
    stream: TcpStream,
    cipher: ChaCha20Poly1305,
    prefix: u8,
    counter: u64,
}

pub struct LinkReader {
    stream: TcpStream,
    cipher: ChaCha20Poly1305,
    prefix: u8,
    counter: u64,
}

impl SecureLink {
    /// The listening side of the handshake.
    pub fn accept(mut stream: TcpStream, secret: &[u8; 16]) -> io::Result<Self> {
        prepare(&stream)?;
        let listener_nonce = random_bytes::<16>();
        let mut hello = MAGIC.to_vec();
        hello.extend_from_slice(&listener_nonce);
        stream.write_all(&hello)?;

        let mut reply = [0u8; 48];
        stream.read_exact(&mut reply)?;
        let connector_nonce: [u8; 16] = reply[..16].try_into().unwrap();
        if reply[16..] != proof(b"join", secret, &listener_nonce, &connector_nonce) {
            return Err(denied());
        }
        stream.write_all(&proof(b"host", secret, &listener_nonce, &connector_nonce))?;
        Self::finish(stream, secret, &listener_nonce, &connector_nonce, true)
    }

    /// The connecting side of the handshake.
    pub fn connect(mut stream: TcpStream, secret: &[u8; 16]) -> io::Result<Self> {
        prepare(&stream)?;
        let mut hello = [0u8; 24];
        stream.read_exact(&mut hello)?;
        if &hello[..8] != MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "That address is not running LoadShare."));
        }
        let listener_nonce: [u8; 16] = hello[8..].try_into().unwrap();
        let connector_nonce = random_bytes::<16>();
        let mut reply = connector_nonce.to_vec();
        reply.extend_from_slice(&proof(b"join", secret, &listener_nonce, &connector_nonce));
        stream.write_all(&reply)?;

        let mut answer = [0u8; 32];
        // A listener that doesn't know the secret hangs up instead of answering.
        stream.read_exact(&mut answer).map_err(|error| match error.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted => denied(),
            _ => error,
        })?;
        if answer != proof(b"host", secret, &listener_nonce, &connector_nonce) {
            return Err(denied());
        }
        Self::finish(stream, secret, &listener_nonce, &connector_nonce, false)
    }

    fn finish(stream: TcpStream, secret: &[u8; 16], listener: &[u8; 16], connector: &[u8; 16], is_listener: bool) -> io::Result<Self> {
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(None)?;
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&proof(b"keys", secret, listener, connector)));
        let (mine, theirs) = if is_listener { (1, 2) } else { (2, 1) };
        Ok(Self {
            reader: LinkReader { stream: stream.try_clone()?, cipher: cipher.clone(), prefix: theirs, counter: 0 },
            writer: LinkWriter { stream, cipher, prefix: mine, counter: 0 },
        })
    }

    pub fn stream(&self) -> &TcpStream {
        &self.writer.stream
    }

    pub fn send_json<T: Serialize>(&mut self, value: &T) -> io::Result<()> {
        self.writer.send_json(value)
    }

    pub fn recv_json<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        self.reader.recv_json()
    }

    /// Separates the two directions so one thread can send while another receives.
    pub fn split(self) -> (LinkWriter, LinkReader) {
        (self.writer, self.reader)
    }
}

impl LinkWriter {
    /// Ends the connection in both directions.
    pub fn shutdown(&self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }

    /// Bounds how long a send may wait on a peer that stopped reading.
    pub fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_write_timeout(timeout)
    }

    /// Seals and sends `frame`. Its contents are overwritten.
    pub fn send(&mut self, frame: &mut [u8]) -> io::Result<()> {
        let nonce = nonce(self.prefix, self.counter);
        self.counter += 1;
        let tag = self
            .cipher
            .encrypt_in_place_detached(&nonce, b"", frame)
            .map_err(|_| io::Error::other("Encryption failed."))?;
        let length = (frame.len() + TAG_SIZE) as u32;
        self.stream.write_all(&length.to_le_bytes())?;
        self.stream.write_all(frame)?;
        self.stream.write_all(&tag)
    }

    pub fn send_json<T: Serialize>(&mut self, value: &T) -> io::Result<()> {
        let mut frame = serde_json::to_vec(value)?;
        self.send(&mut frame)
    }
}

impl LinkReader {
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
        let nonce = nonce(self.prefix, self.counter);
        self.counter += 1;
        self.cipher
            .decrypt_in_place_detached(&nonce, b"", &mut frame[..body], &tag)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "A frame failed its integrity check."))?;
        frame.truncate(body);
        Ok(())
    }

    pub fn recv_json<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        let mut frame = Vec::new();
        self.recv(&mut frame)?;
        Ok(serde_json::from_slice(&frame)?)
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(timeout)
    }
}

fn prepare(stream: &TcpStream) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))
}

fn proof(label: &[u8], secret: &[u8; 16], listener: &[u8; 16], connector: &[u8; 16]) -> [u8; 32] {
    Sha256::new()
        .chain_update(b"rbx-loadshare/3/")
        .chain_update(label)
        .chain_update(secret)
        .chain_update(listener)
        .chain_update(connector)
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
    io::Error::new(io::ErrorKind::PermissionDenied, "The group code did not match.")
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
        let ((mut writer, _), (_, mut reader)) = (host.split(), joiner.split());
        writer.send(&mut b"chunk".to_vec()).unwrap();
        let mut frame = Vec::new();
        reader.recv(&mut frame).unwrap();
        assert_eq!(frame, b"chunk");
    }

    #[test]
    fn messages_bigger_than_a_chunk_arrive_whole() {
        let (host, joiner) = pair([1; 16], [1; 16]);
        let (mut host, mut joiner) = (host.unwrap(), joiner.unwrap());
        let manifest = "x".repeat(crate::addons::loadshare::transfer::manifest::CHUNK_SIZE as usize * 2);
        let sender = thread::spawn(move || joiner.send_json(&manifest).map(|_| manifest));
        let received: String = host.recv_json().unwrap();
        assert_eq!(received, sender.join().unwrap().unwrap());
    }

    #[test]
    fn a_wrong_secret_is_refused() {
        let (host, joiner) = pair([1; 16], [2; 16]);
        assert!(host.is_err());
        assert_eq!(joiner.err().unwrap().to_string(), "The group code did not match.");
    }
}
