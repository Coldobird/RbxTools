//! Where members post where they are, so a group code never goes stale:
//! whoever opens the group reads which members were online lately and at
//! which address, even if every address changed since the code was sent.
//!
//! The listings live on ntfy.sh, a free public message relay, under a topic
//! named after a hash of the group's secret. They are encrypted with a key
//! made from that secret, so the relay and anyone else see only noise.

use crate::addons::loadshare::code::{base64url, hex, unbase64url};
use super::link::random_bytes;
use chacha20poly1305::{aead::Aead, ChaCha20Poly1305, Key, KeyInit, Nonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::time::Duration;

/// A member's latest address, as posted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    /// Who it is on every visit; see [`crate::addons::loadshare::protocol::MemberInfo::key`].
    pub key: String,
    pub address: SocketAddrV6,
}

/// The world outside the group: this computer's address and the listings.
pub trait Directory: Send + Sync {
    /// This computer's public IPv6 address right now.
    fn my_ip(&self) -> Option<Ipv6Addr>;
    /// Posts where this member is. Best effort.
    fn announce(&self, listing: &Listing);
    /// The members posted lately, newest listing per member.
    fn look_up(&self) -> Vec<Listing>;
}

const RELAY: &str = "https://ntfy.sh";
/// ntfy.sh keeps messages this long, so members re-post well within it.
const KEPT_FOR: &str = "12h";

/// The listings of one group on ntfy.sh.
pub struct Ntfy {
    topic: String,
    cipher: ChaCha20Poly1305,
    client: Option<reqwest::blocking::Client>,
}

impl Ntfy {
    pub fn new(secret: &[u8; 16]) -> Self {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("RBX-Tools/", env!("CARGO_PKG_VERSION")))
            .https_only(true)
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .build()
            .ok();
        Self {
            topic: format!("rbxls{}", hex(&derive(b"rbx-loadshare-topic", secret)[..12])),
            cipher: ChaCha20Poly1305::new(Key::from_slice(&derive(b"rbx-loadshare-listing", secret))),
            client,
        }
    }

    fn seal(&self, listing: &Listing) -> Option<String> {
        let nonce = random_bytes::<12>();
        let plain = serde_json::to_vec(listing).ok()?;
        let sealed = self.cipher.encrypt(Nonce::from_slice(&nonce), plain.as_slice()).ok()?;
        Some(base64url(&[nonce.as_slice(), &sealed].concat()))
    }

    /// A listing from the relay; anything not sealed with this group's key is dropped.
    fn open(&self, message: &str) -> Option<Listing> {
        let bytes = unbase64url(message.trim())?;
        if bytes.len() < 12 {
            return None;
        }
        let (nonce, sealed) = bytes.split_at(12);
        let plain = self.cipher.decrypt(Nonce::from_slice(nonce), sealed).ok()?;
        serde_json::from_slice(&plain).ok()
    }
}

impl Directory for Ntfy {
    fn my_ip(&self) -> Option<Ipv6Addr> {
        super::public_ipv6()
    }

    fn announce(&self, listing: &Listing) {
        let (Some(client), Some(body)) = (&self.client, self.seal(listing)) else { return };
        let _ = client.post(format!("{RELAY}/{}", self.topic)).header("Cache", "yes").body(body).send();
    }

    fn look_up(&self) -> Vec<Listing> {
        let Some(client) = &self.client else { return Vec::new() };
        let url = format!("{RELAY}/{}/json?poll=1&since={KEPT_FOR}", self.topic);
        let Ok(text) = client.get(url).send().and_then(|r| r.error_for_status()).and_then(|r| r.text()) else {
            return Vec::new();
        };
        newest_per_member(
            text.lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .filter(|event| event["event"] == "message")
                .filter_map(|event| self.open(event["message"].as_str()?)),
        )
    }
}

/// Listings in posting order, keeping each member's last one.
fn newest_per_member(listings: impl IntoIterator<Item = Listing>) -> Vec<Listing> {
    let mut newest: Vec<Listing> = Vec::new();
    for listing in listings {
        newest.retain(|l| l.key != listing.key);
        newest.push(listing);
    }
    newest
}

fn derive(purpose: &[u8], secret: &[u8; 16]) -> [u8; 32] {
    Sha256::new().chain_update(purpose).chain_update(secret).finalize().into()
}
