//! What group members say to each other. Every connection starts with a
//! [`Hello`]; links between members then carry [`Mesh`] messages both ways,
//! and download connections carry [`Upload`] answers.

use super::manifest::Manifest;
use serde::{Deserialize, Serialize};
use std::net::SocketAddrV6;

/// The first message on every connection, from the side that connected.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Hello {
    /// A member reaching another: who it is this session, who it is for
    /// good (`key`), the port where it accepts connections, and the group's
    /// name, unless it's still joining. Older versions don't send the name.
    Member {
        id: u32,
        key: String,
        name: String,
        port: u16,
        #[serde(default)]
        group: String,
    },
    /// Link `index` of `links` parallel links of one download of `item`.
    Download { item: String, session: u64, index: usize, links: usize },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Mesh {
    /// The answer to [`Hello::Member`]: the group's name and who answered.
    Welcome { group: String, id: u32, key: String, name: String, port: u16 },
    /// What the sender shares and which members it's linked to, sent after
    /// every change. A higher `sequence` is newer. `group` is the group's
    /// name, if the sender knows it; older versions don't send it.
    State {
        sequence: u64,
        items: Vec<ItemInfo>,
        members: Vec<(u32, SocketAddrV6)>,
        #[serde(default)]
        group: String,
    },
    Ping,
    Bye,
}

/// The sharer's answers on link 0 of a download.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Upload {
    Offer { manifest: Manifest },
    /// The item isn't shared anymore.
    Gone,
    /// The sharer's files changed since they shared them, so they stopped sharing it.
    Changed,
}

/// The downloader's answer to an [`Upload::Offer`]: the chunks it still needs.
#[derive(Serialize, Deserialize)]
pub struct Need {
    pub ranges: Vec<(u64, u64)>,
}

/// The longest member name, in characters.
pub const NAME_LIMIT: usize = 32;

/// `name` without leading, trailing or repeated spaces.
pub fn tidy_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A name from the network, tidied and cut to length.
pub fn clip_name(name: &str) -> String {
    tidy_name(name).chars().take(NAME_LIMIT).collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberInfo {
    /// Who it is this session.
    pub id: u32,
    /// Who it is on every visit.
    pub key: String,
    pub name: String,
    /// Where it accepts downloads.
    pub address: SocketAddrV6,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInfo {
    pub id: String,
    /// The sharing member; whoever receives the item fills it in.
    pub owner: u32,
    pub name: String,
    pub total_bytes: u64,
    pub file_count: u64,
    pub folder: bool,
}
